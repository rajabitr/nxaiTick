// A feed for any exchange with a REST endpoint for history and, optionally, a WebSocket
// for live data, described by URL templates and a field mapping instead of code.

import type { Bar, BarsRequest, BarsResult, DataFeed, FeedState, StreamRequest, SymbolInfo, Tick, Timers } from '../feed.js';
import { realTimers } from '../feed.js';
import { intervalMs, parseInterval } from '../interval.js';
import { ReconnectingSocket } from '../socket.js';
import { type NetworkOptions, barOf, feedError, fetchOf, fill, getJson, parseMessage, pollLive, pollPeriod } from './common.js';

/** Where a field is in a row: an index for rows that are arrays, a name for objects. */
export type FieldRef = number | string;

export interface RestWsOptions extends NetworkOptions {
  /**
   * The history URL. `{symbol}`, `{interval}` (the feed's interval name), `{from}`, `{to}`
   * (the time range, inclusive, in `timeUnit`) and `{limit}` are filled in.
   */
  historyUrl: string;
  /** The stream URL, with `{symbol}` and `{interval}`. Left out, live data is polled. */
  streamUrl?: string;
  /** Sent on every open of the stream, with `{symbol}` and `{interval}` filled in. */
  subscribeMessage?: string;
  /** Turns one stream message (parsed JSON) into data, or undefined to ignore it. */
  message?: (message: unknown, request: StreamRequest) => Tick | Bar | (Tick | Bar)[] | undefined;
  /** Where the rows are in a history answer. Default: the answer is the list of rows. */
  rows?: (body: unknown) => unknown;
  /** Field positions or names in a row. Default `[time, open, high, low, close, volume]` as indexes 0 to 5. */
  fields?: { time: FieldRef; open: FieldRef; high: FieldRef; low: FieldRef; close: FieldRef; volume?: FieldRef };
  /** The unit of times in rows and in `{from}` / `{to}`. Default `'ms'`. */
  timeUnit?: 's' | 'ms';
  /** The intervals the feed serves, by the chart's names. Default `['1m']`. */
  intervals?: string[];
  /** The feed's name for each chart interval name, when it differs (`{ '1h': '60' }`). */
  intervalNames?: Record<string, string>;
  /** The most rows one history request returns. Default 1000. */
  maxLimit?: number;
  /**
   * Whether a history answer is the oldest page: the chart then stops asking for older bars.
   * Called with the parsed answer, the number of rows in it and the number asked for.
   * Default: a page with fewer rows than asked for is the last one. Give this when the
   * server may return short pages before the start of its history, or says so in a field.
   */
  isLastPage?: (body: unknown, rows: number, limit: number) => boolean;
  /** What `resolveSymbol` answers. Default: any symbol, named as given. */
  symbols?: (symbol: string) => Partial<SymbolInfo> | undefined;
  /** How often live data is polled when there is no stream. Default the interval, 5 s to 60 s. */
  pollMs?: number;
}

const LABEL = 'restWs';
const DEFAULT_FIELDS = { time: 0, open: 1, high: 2, low: 3, close: 4, volume: 5 };

/** Whether a bar or tick from the `message` function has finite numbers: a price that is not a number is dropped. */
const usable = (item: Tick | Bar): boolean =>
  item !== null && typeof item === 'object' && 'price' in item
    ? Number.isFinite(item.time) && Number.isFinite(item.price)
    : item !== null && typeof item === 'object' && [item.time, item.open, item.high, item.low, item.close].every(Number.isFinite) && (item.volume === undefined || Number.isFinite(item.volume));

/** The value at `ref` of a row that is an array or an object. */
const at = (row: unknown, ref: FieldRef): unknown =>
  row !== null && typeof row === 'object' ? (row as Record<string | number, unknown>)[ref] : undefined;

/**
 * A feed built from URL templates and a field mapping.
 *
 * History ends where a page has fewer rows than were asked for, unless `isLastPage` says
 * otherwise: a server that caps pages below `maxLimit` needs `maxLimit` set to its cap.
 *
 * ```ts
 * restWs({
 *   historyUrl: 'https://example.com/klines?s={symbol}&i={interval}&end={to}&limit={limit}',
 *   streamUrl: 'wss://example.com/ws/{symbol}@{interval}',
 *   message: (m) => m.k && { time: m.k.t, open: +m.k.o, high: +m.k.h, low: +m.k.l, close: +m.k.c, volume: +m.k.v },
 * });
 * ```
 */
export function restWs(options: RestWsOptions): DataFeed {
  if (typeof options?.historyUrl !== 'string') throw feedError(LABEL, 'historyUrl is required');
  const fetch = fetchOf(options, LABEL);
  const timers: Timers = options.timers ?? realTimers();
  const fields = options.fields ?? DEFAULT_FIELDS;
  const scale = options.timeUnit === 's' ? 1000 : 1;
  const intervals = options.intervals ?? ['1m'];
  const names = options.intervalNames ?? {};
  const maxLimit = options.maxLimit ?? 1000;
  const feedName = (name: string): string => names[name] ?? name;

  const rowBar = (row: unknown): Bar | undefined => {
    const bar = barOf(at(row, fields.time), at(row, fields.open), at(row, fields.high), at(row, fields.low), at(row, fields.close), fields.volume === undefined ? undefined : at(row, fields.volume));
    if (bar) bar.time *= scale;
    return bar;
  };

  const isLastPage = options.isLastPage ?? ((_body: unknown, rows: number, limit: number) => rows < limit);
  const history = async (symbol: string, name: string, toMs: number, limit: number, signal?: AbortSignal): Promise<{ bars: Bar[]; noMore: boolean }> => {
    const parsed = parseInterval(name);
    if (!parsed || !intervals.includes(name)) throw feedError(LABEL, `no ${name} bars`);
    const fromMs = Math.max(0, toMs - limit * intervalMs(parsed) + 1);
    const url = fill(options.historyUrl, {
      symbol,
      interval: feedName(name),
      from: Math.floor(fromMs / scale),
      to: Math.floor(toMs / scale),
      limit,
    });
    const body = await getJson(fetch, LABEL, url, { signal });
    const rows = options.rows ? options.rows(body) : body;
    if (!Array.isArray(rows)) throw feedError(LABEL, `the history from ${url} is not a list of rows`);
    const bars: Bar[] = [];
    for (const row of rows) {
      const bar = rowBar(row);
      if (bar && bar.time <= toMs) bars.push(bar);
    }
    bars.sort((a, b) => a.time - b.time);
    return { bars, noMore: isLastPage(body, rows.length, limit) === true };
  };

  return {
    async resolveSymbol(symbol) {
      const given = options.symbols ? options.symbols(symbol) : {};
      if (!given) throw feedError(LABEL, `symbol ${symbol} not found`);
      return { name: symbol, baseIntervals: [...intervals], ...given };
    },

    async getBars(request: BarsRequest): Promise<BarsResult> {
      const limit = Math.max(1, Math.min(maxLimit, Math.floor(request.limit)));
      const parsed = parseInterval(request.interval);
      // A window of exactly `limit` bar starts: up to `before`, or up to now, which holds the
      // start of the forming bar.
      const to = request.before !== undefined ? request.before - 1 : timers.now();
      return history(request.symbol, request.interval, to, limit, request.signal);
    },

    subscribe(request: StreamRequest, onData, onState?: (state: FeedState) => void) {
      const values = { symbol: request.symbol, interval: feedName(request.interval) };
      if (options.streamUrl) {
        const map = options.message ?? ((message: unknown) => rowBar(message));
        const socket = new ReconnectingSocket({
          url: fill(options.streamUrl, values),
          WebSocket: options.WebSocket,
          timers,
          random: options.random,
          onOpen: (open) => {
            if (options.subscribeMessage) open.send(fill(options.subscribeMessage, values, false));
          },
          onMessage(data) {
            const message = parseMessage(data);
            if (message === undefined) return;
            let mapped: ReturnType<NonNullable<RestWsOptions['message']>>;
            try {
              mapped = map(message, request);
            } catch {
              return; // A mapper that fails on a message it does not know ignores it.
            }
            for (const item of Array.isArray(mapped) ? mapped : mapped ? [mapped] : []) if (usable(item)) onData(item);
          },
          onState: (state) => onState?.(state === 'open' ? 'live' : 'reconnecting'),
        });
        return () => socket.close();
      }
      const parsed = parseInterval(request.interval);
      const every = options.pollMs ?? pollPeriod(parsed ? intervalMs(parsed) : 60_000);
      return pollLive(timers, every, async (signal) => (await history(request.symbol, request.interval, timers.now(), 2, signal)).bars, onData, onState);
    },
  };
}

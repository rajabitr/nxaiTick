// The feed controller: drives a `DataFeed` for a chart. Shared by every adapter; no DOM.
//
// It loads the first page of history, answers the core's NeedHistory events with older
// pages, forwards live data, fills the gap after a reconnect, and reports the feed's state.
// It never builds a candle and never decides when to load: the core does both.

import type { Bar, DataFeed, FeedState, SymbolInfo, Tick, Timers } from './feed.js';
import { type Interval, chooseBase, interval, intervalMs, parseInterval } from './interval.js';
import { FEED_ENDED, FEED_LIVE, FEED_RECONNECTING, FEED_STALE, PRICE_PRECISION_AUTO } from './protocol.js';
import { resolveTimeZone, zoneTable } from './timezone.js';
import type { Mirror } from './studies.js';
import { Clock, periodOfMs } from './buckets.js';

/** Where the controller sends its commands. The chart queues them for the core. */
export interface FeedSink {
  setSymbol(pricePrecision: number, sessionStartSeconds: number, name: string, description: string): void;
  setTimeZone(entries: number[]): void;
  setBars(bars: Bar[], intervalMs: number, pricePrecision: number): void;
  setInterval(unit: number, count: number): void;
  updateBars(bars: Bar[]): void;
  prependBars(bars: Bar[], noMore: boolean): void;
  tick(timeMs: number, price: number, size: number): void;
  setFeedState(state: number): void;
}

export interface FeedControllerOptions {
  feed: DataFeed;
  sink: FeedSink;
  timers: Timers;
  /** An IANA name or 'UTC', already resolved. Default 'UTC'. */
  timeZone?: string;
  /**
   * Use the time zone the feed gives for the symbol (`SymbolInfo.timeZone`) instead of
   * `timeZone`, when it names one that `Intl` knows. Default false.
   */
  symbolTimeZone?: boolean;
  onState?(state: FeedState): void;
  onError?(error: Error): void;
  /** Bars in the first page of history. Default 1000. */
  initialBars?: number;
  /** The most bars asked for in one request. Default 1000. */
  pageBars?: number;
  /** With no live data for this long while connected, the feed is stale. Default from the interval. */
  staleAfterMs?: number;
  /** Tries of one request before it fails. Default 3. */
  tries?: number;
  /** A number in [0, 1), for the jitter of retry delays. Default `Math.random`. */
  random?: () => number;
}

const STATE_CODES: Record<FeedState, number> = {
  live: FEED_LIVE,
  stale: FEED_STALE,
  reconnecting: FEED_RECONNECTING,
  ended: FEED_ENDED,
};

const DAY = 86_400_000;
/** The time-zone table reaches this far past the newest bar, so live data rarely extends it. */
const ZONE_AHEAD = 30 * DAY;
/** Live data held while history or a gap fill is on its way. Older entries are dropped first. */
const MAX_BUFFER = 10_000;
/** A gap fill pages back at most this many times; a longer gap reloads the history. */
const MAX_GAP_PAGES = 5;

/**
 * The stale threshold for a base interval: twice the interval, at least one minute and at
 * most ten. Exchanges send kline updates every second or two while trades happen, so a
 * minute of silence on a connected socket is unusual; a quiet market can still trip it.
 */
export function staleThreshold(baseMs: number): number {
  return Math.min(600_000, Math.max(60_000, 2 * baseMs));
}

/**
 * Bars a feed gave, made safe for the core: entries that are not bars or have a value that
 * is not finite are dropped, times are whole milliseconds, the result is sorted and a time
 * that occurs twice keeps its last bar. A missing volume is 0.
 */
export function cleanBars(bars: readonly unknown[]): Bar[] {
  const out: Bar[] = [];
  for (const entry of bars) {
    const bar = cleanBar(entry);
    if (bar) out.push(bar);
  }
  // Feeds deliver in order; sorting is only needed when they do not.
  let sorted = true;
  for (let i = 1; i < out.length; i++) if (out[i].time <= out[i - 1].time) sorted = false;
  if (sorted) return out;
  const byTime = new Map<number, Bar>();
  for (const bar of out) byTime.set(bar.time, bar);
  return [...byTime.values()].sort((a, b) => a.time - b.time);
}

function cleanBar(entry: unknown): Bar | undefined {
  if (entry === null || typeof entry !== 'object') return undefined;
  const { time, open, high, low, close, volume } = entry as Bar;
  const values = [time, open, high, low, close, volume ?? 0];
  if (!values.every((value) => typeof value === 'number' && Number.isFinite(value))) return undefined;
  const ms = Math.floor(time);
  if (!Number.isSafeInteger(ms)) return undefined;
  return { time: ms, open, high, low, close, volume: volume ?? 0 };
}

const isBar = (data: Tick | Bar): data is Bar => typeof (data as Bar).open === 'number';

/** One load of a symbol at an interval. A newer load makes it inactive. */
interface Session {
  active: boolean;
  symbol: string;
  info?: SymbolInfo;
  base?: Interval;
  baseName: string;
  baseMs: number;
  display: Interval;
  precision: number;
  /** Times of the oldest and newest bars the core has, in base bars. */
  first?: number;
  last?: number;
  loaded: boolean;
  noMore: boolean;
  buffer: (Tick | Bar)[];
  paging: boolean;
  pageToken: number;
  failures: number;
  gapFilling: boolean;
  /** Whether the feed's connection is up, as it last said. A feed that says nothing is up. */
  connected: boolean;
  /** The connection dropped since the last gap fill: bars may be missing. */
  needsGap: boolean;
  /** The feed said 'ended': no more live data will come. */
  ended: boolean;
  /** The state last reported. Nothing is reported before the history is in. */
  state?: FeedState;
  /** The feed was live at some point. 'ended' is sent to the core only then: plain history never shows "Ended". */
  live: boolean;
  lastDataAt: number;
  staleTimer?: unknown;
  zoneFrom: number;
  zoneTo: number;
  /** Live data that was older than the newest bar and was dropped. */
  dropped: number;
}

/** Counters, for monitoring and the smoke scripts. */
export interface FeedStats {
  pages: number;
  liveMessages: number;
  dropped: number;
  gapFills: number;
  reconnects: number;
}

/**
 * Drives a `DataFeed` for one chart. `load` replaces whatever was loading or loaded; `stop`
 * ends it. Every answer is checked against the load that asked for it, so a late answer for
 * an old symbol or interval is dropped.
 */
export class FeedController {
  private session: Session | undefined;
  private unsubscribe: (() => void) | undefined;
  private readonly aborts = new Set<AbortController>();
  private readonly pending = new Set<unknown>();
  private zone: string;
  readonly stats: FeedStats = { pages: 0, liveMessages: 0, dropped: 0, gapFills: 0, reconnects: 0 };

  constructor(private readonly options: FeedControllerOptions) {
    this.zone = options.timeZone ?? 'UTC';
  }

  /** The feed's state as last reported, or undefined before the first load. */
  get state(): FeedState | undefined {
    return this.session?.state;
  }

  /** The time of the oldest and newest bars sent, for the time-zone table. */
  get range(): [number, number] | undefined {
    const s = this.session;
    return s?.first === undefined || s.last === undefined ? undefined : [s.first, s.last];
  }

  /**
   * Loads `symbol` at `intervalName`: resolves the symbol, sends SetSymbol, SetTimeZone,
   * the first page of history (SetBars) and SetInterval, then follows live data. Resolves
   * when those commands are queued, or at once when a later `load` or `stop` replaces this
   * one. Rejects when the symbol cannot be resolved, no listed interval can build the one
   * asked for, or the history fails after its retries.
   */
  async load(symbol: string, name: string): Promise<void> {
    const display = interval(name);
    if (typeof symbol !== 'string' || symbol === '') throw new Error(`nxaiTick: symbol ${JSON.stringify(symbol)} is not a name`);
    this.stop();
    const s: Session = {
      active: true,
      symbol,
      baseName: '',
      baseMs: 0,
      display,
      precision: PRICE_PRECISION_AUTO,
      loaded: false,
      noMore: false,
      buffer: [],
      paging: false,
      pageToken: 0,
      failures: 0,
      gapFilling: false,
      connected: true,
      needsGap: false,
      ended: false,
      live: false,
      lastDataAt: this.options.timers.now(),
      zoneFrom: 0,
      zoneTo: 0,
      dropped: 0,
    };
    this.session = s;
    try {
      await this.start(s, symbol, name, display);
    } catch (error) {
      // An answer for a load that was replaced, or aborted by `stop`, is no error.
      if (!s.active) return;
      this.stop();
      throw error;
    }
  }

  private async start(s: Session, symbol: string, name: string, display: Interval): Promise<void> {
    const info = await this.options.feed.resolveSymbol(symbol);
    if (!s.active) return;
    if (!info || !Array.isArray(info.baseIntervals)) {
      throw new Error(`nxaiTick: the feed's resolveSymbol(${JSON.stringify(symbol)}) gave no baseIntervals`);
    }
    // The base interval: the displayed one when the feed lists it, otherwise the largest
    // listed one that divides it. The core combines base bars into displayed ones, and the
    // largest base keeps history requests small.
    const base = chooseBase(display, info.baseIntervals);
    if (!base) {
      throw new Error(
        `nxaiTick: ${symbol} has no interval that ${name} can be built from ` +
          `(the feed lists ${info.baseIntervals.join(', ') || 'none'})`,
      );
    }
    s.info = info;
    s.base = base;
    if (this.options.symbolTimeZone && typeof info.timeZone === 'string') {
      try {
        this.zone = resolveTimeZone(info.timeZone);
      } catch {
        // A name Intl does not know: the chart's time zone stays.
      }
    }
    // The name as the feed lists it ('1D' for '1d', say).
    s.baseName = info.baseIntervals.find((listed) => {
      const parsed = parseInterval(listed);
      return parsed?.unit === base.unit && parsed.count === base.count;
    })!;
    s.baseMs = intervalMs(base);
    const precision = info.pricePrecision;
    s.precision = Number.isInteger(precision) && precision! >= 0 && precision! <= 12 ? precision! : PRICE_PRECISION_AUTO;

    // Live data starts now and is held until the history is in, so nothing falls between.
    const unsubscribe = this.options.feed.subscribe(
      { symbol, interval: s.baseName },
      (data) => this.onData(s, data),
      (state) => this.onFeedState(s, state),
    );
    if (s.active) this.unsubscribe = unsubscribe;
    else unsubscribe();

    const result = await this.fetchBars(s, undefined, this.options.initialBars ?? 1000);
    if (!s.active) return;
    const bars = cleanBars(result.bars);
    this.stats.pages++;
    s.first = bars[0]?.time;
    s.last = bars.at(-1)?.time;
    const sink = this.options.sink;
    const session = Math.floor(info.sessionStartSeconds ?? 0);
    sink.setSymbol(s.precision, session >= 0 && session < 86_400 ? session : 0, String(info.name ?? symbol), String(info.description ?? ''));
    this.sendZone(s);
    sink.setBars(bars, s.baseMs, s.precision);
    sink.setInterval(display.unit, display.count);
    if (result.noMore || bars.length === 0) {
      s.noMore = true;
      sink.prependBars([], true);
    }
    s.loaded = true;
    if (s.needsGap && s.connected) {
      // The connection dropped and came back while the history was loading.
      void this.gapFill(s);
    } else {
      this.flush(s);
      this.settle(s);
    }
  }

  /** Ends the current load: aborts its requests, stops live data and clears its timers. */
  stop(): void {
    const s = this.session;
    if (s) s.active = false;
    for (const controller of this.aborts) controller.abort();
    this.aborts.clear();
    for (const handle of this.pending) this.options.timers.clearTimeout(handle);
    this.pending.clear();
    const unsubscribe = this.unsubscribe;
    this.unsubscribe = undefined;
    if (unsubscribe) {
      try {
        unsubscribe();
      } catch (error) {
        this.report(error);
      }
    }
  }

  /** Changes the time zone. The table is sent again when a symbol is loaded. */
  setTimeZone(zone: string): void {
    this.zone = zone;
    const s = this.session;
    if (s?.active && s.loaded) this.sendZone(s);
  }

  /**
   * The core's NeedHistory: it wants about `count` displayed bars older than `beforeMs`.
   * Answers once with a PrependBars: older bars, or none with "no more". A failed request is
   * tried again with backoff; when every try fails the answer is an empty PrependBars
   * without "no more", so the core may ask again, and the next request waits longer.
   */
  async needHistory(_beforeMs: number, count: number): Promise<void> {
    const s = this.session;
    if (!s?.active || !s.loaded || s.paging) return;
    const sink = this.options.sink;
    if (s.noMore || s.first === undefined) {
      sink.prependBars([], true);
      return;
    }
    s.paging = true;
    const token = ++s.pageToken;
    // The core counts displayed bars; the feed counts base bars.
    const perDisplayed = Math.max(1, Math.round(intervalMs(s.display) / s.baseMs));
    const limit = Math.min(this.options.pageBars ?? 1000, Math.max(1, Math.ceil(count * perDisplayed)));
    try {
      if (s.failures > 0) await this.sleep(s, this.backoff(s.failures - 1));
      // The oldest base bar, not `beforeMs`: a displayed bucket may start before it.
      const before = s.first;
      const result = await this.fetchBars(s, before, limit);
      if (!s.active || token !== s.pageToken) return;
      this.stats.pages++;
      const bars = cleanBars(result.bars).filter((bar) => bar.time < before);
      const noMore = result.noMore || bars.length === 0;
      s.failures = 0;
      if (bars.length > 0) {
        s.first = bars[0].time;
        this.ensureZone(s, s.first);
      }
      s.noMore = noMore;
      sink.prependBars(bars, noMore);
    } catch (error) {
      if (!s.active || token !== s.pageToken) return;
      s.failures++;
      sink.prependBars([], false);
      this.report(error);
    } finally {
      if (token === s.pageToken) s.paging = false;
    }
  }

  // ---- Live data ----

  private onData(s: Session, data: Tick | Bar): void {
    if (!s.active || data === null || typeof data !== 'object') return;
    this.stats.liveMessages++;
    s.lastDataAt = this.options.timers.now();
    if (!s.loaded || s.gapFilling) {
      if (s.buffer.length >= MAX_BUFFER) s.buffer.shift();
      s.buffer.push(data);
      return;
    }
    if (s.state === 'stale') this.setState(s, 'live');
    this.apply(s, data);
  }

  /** Sends one piece of live data, unless the core already has newer bars. */
  private apply(s: Session, data: Tick | Bar): void {
    const sink = this.options.sink;
    if (isBar(data)) {
      const bar = cleanBar(data);
      if (!bar) return;
      if (s.last !== undefined && bar.time < s.last) {
        s.dropped++;
        this.stats.dropped++;
        return;
      }
      sink.updateBars([bar]);
      s.last = bar.time;
      s.first ??= bar.time;
    } else {
      const time = Math.floor(data.time);
      const size = data.size ?? 0;
      if (!Number.isSafeInteger(time) || !Number.isFinite(data.price) || !(size >= 0 && size < Infinity)) return;
      if (s.last !== undefined && time < s.last) {
        s.dropped++;
        this.stats.dropped++;
        return;
      }
      sink.tick(time, data.price, size);
      // Where the core's newest candle starts, for paging and gap fills. Fixed-length
      // buckets align to the epoch plus the session start, as in the core.
      const offset = (s.info?.sessionStartSeconds ?? 0) * 1000;
      const start = Math.floor((time - offset) / s.baseMs) * s.baseMs + offset;
      if (s.last === undefined || start > s.last) s.last = start;
      s.first ??= s.last;
    }
    this.ensureZone(s, s.last!);
  }

  /** Sends the live data held while history was loading, dropping what history covers. */
  private flush(s: Session): void {
    const held = s.buffer;
    s.buffer = [];
    for (const data of held) this.apply(s, data);
  }

  private onFeedState(s: Session, state: FeedState): void {
    if (!s.active) return;
    if (state === 'reconnecting') {
      if (s.connected) this.stats.reconnects++;
      s.connected = false;
      s.needsGap = true;
      if (s.loaded) this.setState(s, 'reconnecting');
    } else if (state === 'live') {
      s.connected = true;
      if (!s.loaded || s.gapFilling) return;
      if (s.needsGap) void this.gapFill(s);
      else this.settle(s);
    } else if (state === 'ended') {
      s.ended = true;
      if (s.loaded) this.setState(s, 'ended');
    } else if (state === 'stale' && s.loaded) {
      this.setState(s, 'stale');
    }
  }

  /** Reports what the feed is doing once nothing is being loaded or filled. */
  private settle(s: Session): void {
    this.setState(s, s.ended ? 'ended' : s.connected ? 'live' : 'reconnecting');
  }

  /**
   * After a reconnect: asks for the bars from the newest one the core has to now, sends them
   * as one UpdateBars, then the live data held meanwhile, then reports 'live'. A gap longer
   * than a few pages reloads the history instead.
   */
  private async gapFill(s: Session): Promise<void> {
    s.gapFilling = true;
    s.needsGap = false;
    this.stats.gapFills++;
    const sink = this.options.sink;
    try {
      const pages: Bar[][] = [];
      let before: number | undefined;
      let reached = false;
      for (let page = 0; page < MAX_GAP_PAGES && !reached; page++) {
        const missing = s.last === undefined ? Infinity : Math.ceil((this.options.timers.now() - s.last) / s.baseMs) + 2;
        const limit = Math.min(this.options.pageBars ?? 1000, Math.max(2, missing));
        const result = await this.fetchBars(s, before, limit);
        if (!s.active) return;
        this.stats.pages++;
        const bars = cleanBars(result.bars);
        pages.unshift(bars);
        reached = bars.length === 0 || result.noMore || s.last === undefined || bars[0].time <= s.last;
        before = bars[0]?.time;
      }
      const last = s.last;
      if (!reached && last !== undefined) {
        // Too long a gap to page through: the newest page replaces the series.
        const newest = pages.at(-1)!;
        s.pageToken++;
        s.paging = false;
        s.noMore = false;
        s.first = newest[0]?.time;
        s.last = newest.at(-1)?.time;
        this.sendZone(s);
        sink.setBars(newest, s.baseMs, s.precision);
        sink.setInterval(s.display.unit, s.display.count);
      } else {
        const fresh = cleanBars(pages.flat()).filter((bar) => last === undefined || bar.time >= last);
        if (fresh.length > 0) {
          sink.updateBars(fresh);
          s.last = fresh.at(-1)!.time;
          s.first ??= fresh[0].time;
          this.ensureZone(s, s.last);
        }
      }
    } catch (error) {
      if (!s.active) return;
      // Live data resumes anyway; the gap stays until the chart is reloaded.
      this.report(error);
    }
    s.gapFilling = false;
    this.flush(s);
    // The connection may have dropped again meanwhile: fill again once it is back.
    if (s.needsGap && s.connected) void this.gapFill(s);
    else this.settle(s);
  }

  // ---- State ----

  private setState(s: Session, state: FeedState): void {
    if (!s.active) return;
    if (s.staleTimer !== undefined) {
      this.clear(s.staleTimer);
      s.staleTimer = undefined;
    }
    if (state === 'live') this.armStale(s);
    if (s.state === state) return;
    s.state = state;
    if (state === 'live') s.live = true;
    // A feed that ends without ever being live is plain history: the core shows no notice.
    this.options.sink.setFeedState(STATE_CODES[state === 'ended' && !s.live ? 'live' : state]);
    this.options.onState?.(state);
  }

  /** Checks for silence while connected: no data for the threshold makes the feed stale. */
  private armStale(s: Session): void {
    const limit = this.options.staleAfterMs ?? staleThreshold(s.baseMs);
    const check = (): void => {
      s.staleTimer = undefined;
      if (!s.active || (s.state !== 'live' && s.state !== 'stale')) return;
      const quiet = this.options.timers.now() - s.lastDataAt;
      if (quiet >= limit) {
        if (s.state === 'live') this.setState(s, 'stale');
        return;
      }
      s.staleTimer = this.later(check, limit - quiet);
    };
    s.staleTimer = this.later(check, Math.max(0, limit - (this.options.timers.now() - s.lastDataAt)));
  }

  // ---- Time zone ----

  /** Sends the table for the loaded range, with a day before it and a month after. */
  private sendZone(s: Session): void {
    const now = this.options.timers.now();
    s.zoneFrom = (s.first ?? now) - DAY;
    s.zoneTo = Math.max(s.last ?? now, now) + ZONE_AHEAD;
    this.options.sink.setTimeZone(zoneTable(this.zone, s.zoneFrom, s.zoneTo));
  }

  /** Extends the table when `time` is outside it, or within a day of its end. */
  private ensureZone(s: Session, time: number): void {
    if (this.zone === 'UTC') return;
    if (time < s.zoneFrom || time > s.zoneTo - DAY) this.sendZone(s);
  }

  // ---- Requests and timers ----

  /** getBars with retries. Each try can be aborted by `stop`. */
  private async fetchBars(s: Session, before: number | undefined, limit: number) {
    const tries = this.options.tries ?? 3;
    for (let attempt = 0; ; attempt++) {
      const controller = new AbortController();
      this.aborts.add(controller);
      try {
        const result = await this.options.feed.getBars({
          symbol: s.symbol,
          interval: s.baseName,
          ...(before === undefined ? {} : { before }),
          limit,
          signal: controller.signal,
        });
        if (!result || !Array.isArray(result.bars)) {
          throw new Error(`nxaiTick: the feed's getBars gave ${JSON.stringify(result)}, not { bars, noMore }`);
        }
        return result;
      } catch (error) {
        if (!s.active || attempt + 1 >= tries) throw error;
      } finally {
        this.aborts.delete(controller);
      }
      await this.sleep(s, this.backoff(attempt));
    }
  }

  /** 1 s doubling to 30 s, ±20%. */
  private backoff(attempt: number): number {
    const random = this.options.random ?? Math.random;
    return Math.round(Math.min(30_000, 1000 * 2 ** attempt) * (1 + 0.2 * (2 * random() - 1)));
  }

  /** Waits `ms`. Never settles when `stop` comes first, so nothing after it runs. */
  private sleep(s: Session, ms: number): Promise<void> {
    return new Promise((resolve) => {
      if (s.active) this.later(resolve, ms);
    });
  }

  private later(callback: () => void, ms: number): unknown {
    const handle = this.options.timers.setTimeout(() => {
      this.pending.delete(handle);
      callback();
    }, ms);
    this.pending.add(handle);
    return handle;
  }

  private clear(handle: unknown): void {
    this.pending.delete(handle);
    this.options.timers.clearTimeout(handle);
  }

  private report(error: unknown): void {
    this.options.onError?.(error instanceof Error ? error : new Error(String(error)));
  }
}

/** Sends to `sink`, and changes `mirror`, the chart's copy of the series, as the core changes its own. */
export function mirrorSink(sink: FeedSink, mirror: Mirror): FeedSink {
  const touch = (from: number): void => {
    mirror.version++;
    mirror.from = Math.min(mirror.from, from);
  };
  const fold = (time: number, bar?: Bar, price = 0, size = 0): void => {
    const rows = mirror.bars as Bar[];
    const last = rows[rows.length - 1];
    if (last && time < last.time) return;
    if (!bar) {
      if (!(Number.isFinite(price) && Number.isFinite(size) && size >= 0)) return;
      const start = new Clock(mirror.zone, mirror.session).start(periodOfMs(mirror.ms), time);
      bar =
        last && start <= last.time
          ? { ...last, high: Math.max(last.high, price), low: Math.min(last.low, price), close: price, volume: (last.volume ?? 0) + size }
          : { time: start, open: price, high: price, low: price, close: price, volume: size };
    }
    if (last && bar.time === last.time) rows[rows.length - 1] = bar;
    else rows.push(bar);
    touch(bar.time);
  };
  return {
    setSymbol(precision, session, name, description) {
      if (mirror.session !== session * 1000) touch(-Infinity);
      mirror.session = session * 1000;
      sink.setSymbol(precision, session, name, description);
    },
    setTimeZone(entries) {
      mirror.zone = entries;
      touch(-Infinity);
      sink.setTimeZone(entries);
    },
    setBars(bars, ms, precision) {
      // A copy: the mirror grows in place, and the core may not have taken `bars` yet.
      mirror.bars = (bars as Bar[]).slice();
      mirror.ms = ms;
      mirror.loads++;
      touch(-Infinity);
      sink.setBars(bars, ms, precision);
    },
    setInterval(unit, count) {
      mirror.interval = { unit, count };
      touch(-Infinity);
      sink.setInterval(unit, count);
    },
    updateBars(bars) {
      for (const bar of bars as Bar[]) fold(bar.time, bar);
      sink.updateBars(bars);
    },
    prependBars(bars, noMore) {
      if (bars.length > 0) {
        mirror.bars = (bars as Bar[]).concat(mirror.bars as Bar[]);
        touch(-Infinity);
      }
      sink.prependBars(bars, noMore);
    },
    tick(time, price, size) {
      sink.tick(time, price, size);
      fold(time, undefined, price, size);
    },
    setFeedState: (state) => sink.setFeedState(state),
  };
}

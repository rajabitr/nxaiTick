// Shared by the adapters, and by nothing else: the chart itself never imports it.

import type { Bar, Timers } from '../feed.js';

/** The part of a fetch `Response` the adapters use. */
export interface ResponseLike {
  readonly ok: boolean;
  readonly status: number;
  text(): Promise<string>;
}

/** The part of `fetch` the adapters use. */
export type FetchLike = (
  url: string,
  init?: { method?: string; headers?: Record<string, string>; body?: string; signal?: AbortSignal },
) => Promise<ResponseLike>;

/** Network access, injected in tests. Left out, the globals are used. */
export interface NetworkOptions {
  fetch?: FetchLike;
  WebSocket?: new (url: string) => import('../socket.js').SocketLike;
  timers?: Timers;
  /** A number in [0, 1), for the jitter of reconnect delays. Default `Math.random`. */
  random?: () => number;
}

/** The `fetch` to use: the one given, or the global one. */
export function fetchOf(options: NetworkOptions, label: string): FetchLike {
  const given = options.fetch ?? (globalThis as { fetch?: FetchLike }).fetch;
  if (typeof given !== 'function') throw new Error(`nxaiTick: ${label}: no fetch: pass one in the options`);
  return given;
}

/** An error of an adapter: `nxaiTick: <label>: <message>`. */
export const feedError = (label: string, message: string): Error => new Error(`nxaiTick: ${label}: ${message}`);

/**
 * Fetches `url` and parses its body as JSON. An HTTP error rejects with the status, the URL
 * and the server's own message when the body has one (`msg`, `errmsg`, `error` or
 * `message`). A body that is not JSON rejects too.
 */
export async function getJson(
  fetch: FetchLike,
  label: string,
  url: string,
  init?: Parameters<FetchLike>[1],
): Promise<unknown> {
  const response = await fetch(url, init);
  const text = await response.text();
  let body: unknown;
  try {
    body = JSON.parse(text);
  } catch {
    if (!response.ok) {
      // A server may answer an error with plain text; say what it said, in a few words.
      const said = text.replace(/\s+/g, ' ').trim().slice(0, 120);
      throw feedError(label, `HTTP ${response.status} from ${url}${said ? `: ${said}` : ''}`);
    }
    throw feedError(label, `the answer from ${url} is not JSON: ${text.slice(0, 80)}`);
  }
  if (!response.ok) {
    const said = serverMessage(body);
    throw feedError(label, `HTTP ${response.status} from ${url}${said ? `: ${said}` : ''}`);
  }
  return body;
}

/** The error message in a JSON error body, if it has one. */
export function serverMessage(body: unknown): string | undefined {
  if (body === null || typeof body !== 'object') return typeof body === 'string' ? body : undefined;
  const record = body as Record<string, unknown>;
  for (const key of ['msg', 'errmsg', 'error', 'message']) {
    if (typeof record[key] === 'string') return record[key] as string;
  }
  return undefined;
}

/** A number from a JSON value that is a number or a numeric string, or NaN. */
export const num = (value: unknown): number =>
  typeof value === 'number' ? value : typeof value === 'string' && value.trim() !== '' ? Number(value) : Number.NaN;

/** A bar from its six values, or undefined when one of them is not a finite number. */
export function barOf(time: unknown, open: unknown, high: unknown, low: unknown, close: unknown, volume: unknown): Bar | undefined {
  const bar = { time: num(time), open: num(open), high: num(high), low: num(low), close: num(close), volume: volume === undefined ? 0 : num(volume) };
  for (const value of Object.values(bar)) if (!Number.isFinite(value)) return undefined;
  return bar;
}

/** Decimal places of a tick size such as `'0.01000000'` (2) or `'0.5'` (1). Undefined if it is not one. */
export function decimalsOf(tickSize: unknown): number | undefined {
  if (typeof tickSize !== 'string' || !/^\d+(\.\d+)?$/.test(tickSize) || !(Number(tickSize) > 0)) return undefined;
  const fraction = tickSize.split('.')[1]?.replace(/0+$/, '') ?? '';
  return Math.min(12, fraction.length);
}

/** Replaces each `{name}` in `template` with `values[name]`, URL-encoded when `encode`. */
export function fill(template: string, values: Record<string, string | number>, encode = true): string {
  return template.replace(/\{(\w+)\}/g, (whole, name: string) => {
    if (!(name in values)) return whole;
    const value = String(values[name]);
    return encode ? encodeURIComponent(value) : value;
  });
}

/** Parses a JSON text from a socket, or undefined for anything that is not JSON text. */
export function parseMessage(data: unknown): unknown {
  if (typeof data !== 'string') return undefined;
  try {
    return JSON.parse(data);
  } catch {
    return undefined;
  }
}

/**
 * Live data without a stream: calls `newest` every `everyMs` and passes its bars on. A
 * failure reports 'reconnecting' once, and the next success 'live', so the chart fills the
 * gap. Returns the function that stops it, which also aborts a request on its way.
 */
export function pollLive(
  timers: Timers,
  everyMs: number,
  newest: (signal: AbortSignal) => Promise<Bar[]>,
  onData: (bar: Bar) => void,
  onState?: (state: 'live' | 'reconnecting') => void,
): () => void {
  let stopped = false;
  let failing = false;
  let timer: unknown;
  let controller: AbortController | undefined;
  const poll = async (): Promise<void> => {
    timer = undefined;
    controller = new AbortController();
    try {
      const bars = await newest(controller.signal);
      if (stopped) return;
      if (failing) {
        failing = false;
        onState?.('live');
      }
      for (const bar of bars) onData(bar);
    } catch {
      if (stopped) return;
      if (!failing) {
        failing = true;
        onState?.('reconnecting');
      }
    }
    if (!stopped) timer = timers.setTimeout(() => void poll(), everyMs);
  };
  timer = timers.setTimeout(() => void poll(), everyMs);
  return () => {
    stopped = true;
    controller?.abort();
    if (timer !== undefined) timers.clearTimeout(timer);
  };
}

/** The default polling period for an interval of `ms`: the interval, 5 s to 60 s. */
export const pollPeriod = (ms: number): number => Math.min(60_000, Math.max(5_000, ms));

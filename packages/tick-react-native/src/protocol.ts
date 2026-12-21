// The message protocol between the React Native side and the chart page in the WebView.
// Both ends import this file. It is described for users in the package README.
//
// Every postMessage carries one batch: `{"nxt":1,"m":[message, …]}` as a JSON string. `nxt`
// is the protocol version; an end that gets another version answers with an error and
// ignores the batch. Values that JSON cannot carry are wrapped in an object with one `$` key:
// `{"$n":"NaN"}` (also "Infinity" and "-Infinity"), `{"$h":3}` a handle made by an earlier
// call, `{"$feed":1}` the feed of the React Native side, `{"$error":{"name","message",…}}` an
// error. Typed arrays travel as arrays and dates as milliseconds.

/** The version of the protocol. Both ends must speak the same one. */
export const PROTOCOL_VERSION = 1;

/** Create options that can cross the bridge: those of `createChart` without functions and bytes. */
export interface RemoteCreateOptions {
  theme?: 'dark' | 'light';
  timeZone?: string;
  symbol?: string;
  interval?: string;
  fontFamily?: string;
  initialBars?: number;
  pageBars?: number;
  staleAfterMs?: number;
  calendar?: 'gregorian' | 'jalali';
  priceAxis?: 'right' | 'left';
  precision?: number | 'auto';
}

/** Messages from React Native to the page. */
export type ToPage =
  /** Creates the chart. The first message after `hello`; once per page load. */
  | { t: 'create'; options: RemoteCreateOptions; feed: boolean }
  /**
   * Calls a method by its path (`'setTheme'`, `'signals.set'`, `'handle.set'`). With `id`, the
   * page answers with `result`. With `ret`, the handle the call returns is kept under that
   * number. `handle` names the handle a `handle.*` call is for.
   */
  | { t: 'call'; path: string; args: unknown[]; id?: number; ret?: number; handle?: number }
  /** Starts or stops sending a chart event. */
  | { t: 'on'; event: string }
  | { t: 'off'; event: string }
  /** The answer to `feedCall`. */
  | { t: 'feedResult'; id: number; ok: boolean; value?: unknown; error?: unknown }
  /** Live data and feed state for subscription `sub`. */
  | { t: 'feedData'; sub: number; data: unknown }
  | { t: 'feedState'; sub: number; state: string }
  /** Destroys the chart. */
  | { t: 'destroy' };

/** Messages from the page to React Native. */
export type FromPage =
  /** The page is loaded and listens. Sent again after the WebView reloads the page. */
  | { t: 'hello'; version: number }
  /** The chart painted its first frame with the core loaded. */
  | { t: 'ready' }
  /** The answer to a `call` with an `id`. */
  | { t: 'result'; id: number; ok: boolean; value?: unknown; error?: unknown }
  /** A chart event the React Native side subscribed to. */
  | { t: 'event'; event: string; value: unknown }
  /** A problem not tied to a call: a message the page could not read, a chart that failed. */
  | { t: 'error'; error: unknown }
  /** The chart asks the feed: `method` is `resolveSymbol`, `getBars` or `searchSymbols`. */
  | { t: 'feedCall'; id: number; method: string; args: unknown[] }
  /** The chart no longer wants the answer to `feedCall` `id`. */
  | { t: 'feedCancel'; id: number }
  | { t: 'feedSubscribe'; sub: number; request: unknown }
  | { t: 'feedUnsubscribe'; sub: number };

/** Events that keep only their last value within one batch. */
export const COALESCED_EVENTS = new Set(['crosshair', 'range']);

/** A value with a `$h` key on the wire: what a handle is when sent. */
export interface HandleRef {
  readonly $h: number;
}

/** Turns `messages` into the JSON of one batch. `handleOf` gives the number of a handle object, if it is one. */
export function encodeBatch(messages: readonly unknown[], handleOf?: (value: object) => number | undefined): string {
  return JSON.stringify({ nxt: PROTOCOL_VERSION, m: messages }, function replacer(this: Record<string, unknown>, key, value) {
    const raw = this[key];
    if (typeof raw === 'number') return Number.isFinite(raw) ? raw : { $n: String(raw) };
    if (raw === null || typeof raw !== 'object') return value;
    if (raw instanceof Date) return raw.getTime();
    if (ArrayBuffer.isView(raw)) return Array.from(raw as unknown as ArrayLike<number>, (n) => (Number.isFinite(n) ? n : { $n: String(n) }));
    if (raw instanceof Error) return { $error: errorFields(raw) };
    const handle = handleOf?.(raw);
    if (handle !== undefined) return { $h: handle };
    return value;
  });
}

/** The fields of an error that are sent: name, message, and its own plain fields (such as `code`). */
export function errorFields(error: Error): Record<string, unknown> {
  const fields: Record<string, unknown> = { name: error.name, message: error.message };
  for (const [k, v] of Object.entries(error)) if (v === null || typeof v !== 'object') fields[k] = v;
  return fields;
}

/** An error built from what `errorFields` sent. */
export function toError(fields: unknown): Error {
  if (fields instanceof Error) return fields;
  const record = (fields && typeof fields === 'object' ? fields : { message: String(fields) }) as Record<string, unknown>;
  const error = new Error(String(record.message ?? 'nxaiTick: unknown error'));
  for (const [k, v] of Object.entries(record)) if (k !== 'message') (error as unknown as Record<string, unknown>)[k] = v;
  return error;
}

export interface DecodeHooks {
  /** A `$h` reference: the handle it names. */
  handle?: (n: number) => unknown;
  /** A `$feed` reference. */
  feed?: () => unknown;
}

/**
 * Reads one batch. Throws for text that is not a batch, with the reason; returns the version
 * it carries and its messages, with the `$` wrappers turned back into values.
 */
export function decodeBatch(json: string, hooks: DecodeHooks = {}): { version: number; messages: unknown[] } {
  const batch = JSON.parse(json, (_key, value) => {
    if (value === null || typeof value !== 'object' || Array.isArray(value)) return value;
    const keys = Object.keys(value);
    if (keys.length !== 1 || keys[0][0] !== '$') return value;
    switch (keys[0]) {
      case '$n':
        return Number(value.$n);
      case '$h':
        return hooks.handle ? hooks.handle(value.$h) : value;
      case '$feed':
        return hooks.feed ? hooks.feed() : value;
      case '$error':
        return toError(value.$error);
      default:
        return value;
    }
  });
  if (!batch || typeof batch !== 'object' || typeof batch.nxt !== 'number' || !Array.isArray(batch.m)) {
    throw new Error('nxaiTick bridge: a message is not a batch {"nxt":version,"m":[…]}');
  }
  return { version: batch.nxt, messages: batch.m };
}

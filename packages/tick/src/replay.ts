// Replay and values (M6): `chart.replay`, `chart.values` and `handle.values`. The chart loads
// this module the first time one of them is used. The replay bar is replay-bar.ts. The wire format is "Replay", "QueryValues",
// "Values", "ReplayState" and "NeedSubBars" in docs/reference/protocol.md.

import type { DataFeed } from './feed.js';
import { intervalMs, parseInterval } from './interval.js';
import { type Bar, type BarColumns, type Bars, HEADER_LEN, barCount, malformed, readInt64, writeBarsAt, writeHeader, writeInt64 } from './protocol.js';

// ---- The wire ----

export const CMD_QUERY_VALUES = 0x001d;
export const CMD_REPLAY_START = 0x0040;
export const CMD_REPLAY_STOP = 0x0041;
export const CMD_REPLAY_PLAY = 0x0042;
export const CMD_REPLAY_PAUSE = 0x0043;
export const CMD_REPLAY_STEP = 0x0044;
export const CMD_REPLAY_SEEK = 0x0045;
export const CMD_ADVANCE = 0x0046;
export const CMD_SET_SUB_BARS = 0x0047;
export const CMD_REPLAY_PICK = 0x0048;
export const EVENT_VALUES = 0x0207;
export const EVENT_REPLAY_STATE = 0x0230;
export const EVENT_NEED_SUB_BARS = 0x0231;

/** The most bars one QueryValues asks for, and the most plots a Values carries. */
export const MAX_VALUE_BARS = 65_536;
export const MAX_VALUE_PLOTS = 64;

/** Bits of the `flags` of a ReplayState. */
export const REPLAY_SUB_BARS = 1;
export const REPLAY_PICKING = 2;

export const QUERY_VALUES_LEN = HEADER_LEN + 16;
export const REPLAY_START_LEN = HEADER_LEN + 16;
/** ReplayStop and ReplayPause. */
export const REPLAY_EMPTY_LEN = HEADER_LEN;
/** ReplayPlay, ReplayStep, ReplaySeek, Advance and ReplayPick. */
export const REPLAY_8_LEN = HEADER_LEN + 8;

/** The size in bytes of a SetSubBars with `count` bars. */
export const setSubBarsLength = (count: number): number => HEADER_LEN + 16 + 48 * count;

/** Writes a QueryValues: `request_id, source_id` (0 the main series), `from_index i32, count`. */
export function writeQueryValues(view: DataView, offset: number, requestId: number, sourceId: number, from: number, count: number): number {
  writeHeader(view, offset, CMD_QUERY_VALUES, 16);
  view.setUint32(offset + 8, requestId, true);
  view.setUint32(offset + 12, sourceId, true);
  view.setInt32(offset + 16, from, true);
  view.setUint32(offset + 20, count, true);
  return QUERY_VALUES_LEN;
}

/** Writes a ReplayStart: `at_ms i64, sub_interval_ms i64` (0, no sub-bars). */
export function writeReplayStart(view: DataView, offset: number, atMs: number, subIntervalMs: number): number {
  writeHeader(view, offset, CMD_REPLAY_START, 16);
  writeInt64(view, offset + 8, atMs);
  writeInt64(view, offset + 16, subIntervalMs);
  return REPLAY_START_LEN;
}

/** Writes a ReplayStop (`CMD_REPLAY_STOP`) or a ReplayPause (`CMD_REPLAY_PAUSE`): no payload. */
export function writeReplayEmpty(view: DataView, offset: number, tag: number): number {
  writeHeader(view, offset, tag, 0);
  return REPLAY_EMPTY_LEN;
}

/** Writes a ReplayPlay (`speed`) or an Advance (`elapsed_ms`): one f64. */
export function writeReplayF64(view: DataView, offset: number, tag: number, value: number): number {
  writeHeader(view, offset, tag, 8);
  view.setFloat64(offset + 8, value, true);
  return REPLAY_8_LEN;
}

/** Writes a ReplayStep: `steps i32, reserved`. */
export function writeReplayStep(view: DataView, offset: number, steps: number): number {
  writeHeader(view, offset, CMD_REPLAY_STEP, 8);
  view.setInt32(offset + 8, steps, true);
  view.setUint32(offset + 12, 0, true);
  return REPLAY_8_LEN;
}

/** Writes a ReplaySeek: `at_ms i64`. */
export function writeReplaySeek(view: DataView, offset: number, atMs: number): number {
  writeHeader(view, offset, CMD_REPLAY_SEEK, 8);
  writeInt64(view, offset + 8, atMs);
  return REPLAY_8_LEN;
}

/** Writes a ReplayPick: `on u32` (1 or 0), `reserved`. */
export function writeReplayPick(view: DataView, offset: number, on: boolean): number {
  writeHeader(view, offset, CMD_REPLAY_PICK, 8);
  view.setUint32(offset + 8, on ? 1 : 0, true);
  view.setUint32(offset + 12, 0, true);
  return REPLAY_8_LEN;
}

/** Writes a SetSubBars: `count, reserved, interval_ms i64`, then the bars, 48 bytes each as in SetBars. */
export function writeSetSubBars(view: DataView, offset: number, intervalMs: number, bars: Bars): number {
  const count = barCount(bars);
  writeHeader(view, offset, CMD_SET_SUB_BARS, 16 + 48 * count);
  view.setUint32(offset + 8, count, true);
  view.setUint32(offset + 12, 0, true);
  writeInt64(view, offset + 16, intervalMs);
  writeBarsAt(view, offset + 24, bars, count);
  return setSubBarsLength(count);
}

/** A Values: the answer to QueryValues `requestId`, plot by plot. */
export interface WireValues {
  requestId: number;
  sourceId: number;
  from: number;
  /** `values[plot][i]` is the plot at bar `from + i`; NaN where it has no value. */
  values: number[][];
}

/** A ReplayState. */
export interface WireReplayState {
  /** 0 off, 1 paused, 2 playing, 3 ended. */
  mode: number;
  flags: number;
  cursor: number;
  speed: number;
  index: number;
}

/** What `readReplayEvent` reports. */
export interface ReplayEventSink {
  values(values: WireValues): void;
  state(state: WireReplayState): void;
  needSubBars(fromMs: number, toMs: number, intervalMs: number): void;
}

/**
 * Reads one Values, ReplayState or NeedSubBars event, given as `EventSink.other` gives it,
 * and reports it to `sink`. Returns false for another tag. Throws, with offset `at`, for
 * one that breaks a rule.
 */
export function readReplayEvent(tag: number, view: DataView, payload: number, payloadLen: number, at: number, sink: ReplayEventSink): boolean {
  const bad = (): never => {
    throw malformed('events', at, 'bad payload');
  };
  const u32 = (o: number): number => view.getUint32(payload + o, true);
  if (tag === EVENT_VALUES) {
    if (payloadLen < 24) bad();
    const plots = u32(12);
    const count = u32(16);
    if (plots > MAX_VALUE_PLOTS || count > MAX_VALUE_BARS || u32(20) !== 0 || payloadLen !== 24 + 8 * plots * count) bad();
    const values: number[][] = [];
    for (let p = 0; p < plots; p++) {
      const row: number[] = (values[p] = []);
      for (let i = 0; i < count; i++) row.push(view.getFloat64(payload + 24 + 8 * (p * count + i), true));
    }
    sink.values({ requestId: u32(0), sourceId: u32(4), from: view.getInt32(payload + 8, true), values });
  } else if (tag === EVENT_REPLAY_STATE) {
    const index = payloadLen === 32 ? view.getInt32(payload + 24, true) : bad();
    if (u32(0) > 3 || u32(4) > 3 || index < -1 || u32(28) !== 0) bad();
    sink.state({ mode: u32(0), flags: u32(4), cursor: readInt64(view, payload + 8), speed: view.getFloat64(payload + 16, true), index });
  } else if (tag === EVENT_NEED_SUB_BARS) {
    if (payloadLen !== 24) bad();
    const from = readInt64(view, payload);
    const to = readInt64(view, payload + 8);
    const ms = readInt64(view, payload + 16);
    if (to <= from || ms <= 0) bad();
    sink.needSubBars(from, to, ms);
  } else return false;
  return true;
}

// ---- The API ----

/** What a replay is doing. */
export type ReplayMode = 'off' | 'paused' | 'playing' | 'ended';

/** What `chart.replay.state` holds and `on('replay')` reports. */
export interface ReplayState {
  mode: ReplayMode;
  /** The time of the newest step shown (a bar, or with sub-bars a sub-bar); null when off. */
  cursor: number | null;
  /** The index of the last bar shown in the displayed series; −1 when off. */
  index: number;
  /** Steps per second; 0 is one step per animation frame. Kept when off. */
  speed: number;
  /** Sub-bar simulation is on. */
  subBars: boolean;
  /** Picking the start with the pointer is on. */
  picking: boolean;
}

/** Sub-bars for a chart without a feed: the bars of `intervalMs` with times in `[from, to)`. */
export type SubBarSource = (from: number, to: number, intervalMs: number) => Promise<Bars>;

export interface ReplayStartOptions {
  /** The last bar shown: a time in milliseconds or a Date. The last step at or before it is shown. */
  at: number | Date;
  /**
   * Sub-bar simulation: the interval of the sub-bars, a name such as `'5m'` or milliseconds,
   * shorter than the chart's bars. They come from the chart's feed, or from `subBars`.
   * Starting again at the cursor with another interval cannot keep a bar that is forming:
   * with sub-bars turned off it is shown whole.
   */
  subInterval?: string | number;
  /** Where sub-bars come from when the chart has no feed. */
  subBars?: SubBarSource;
}

/** `chart.replay`: play the chart's history back from a bar. Mistakes are reported through `on('error')`. */
export interface Replay {
  /** Starts a replay, paused, with the bars up to `at` shown. During a replay, starts again there. */
  start(at: number | Date | ReplayStartOptions): void;
  /** Leaves the replay: every bar is shown, live data that came meanwhile included. */
  stop(): void;
  /** Plays at `speed` steps per second (0.1 to 1000, or 0 for one per frame). Left out: the last speed. Does nothing at the end. */
  play(options?: { speed?: number }): void;
  pause(): void;
  /** `n` steps forward (default 1). */
  step(n?: number): void;
  /** `n` steps back (default 1). */
  back(n?: number): void;
  /** Moves to a time, as a load: no alert fires. Playing goes on from there. */
  seek(at: number | Date): void;
  /**
   * Lets the user pick the start: a press in the plot starts a replay at that bar, with the
   * sub-bar interval of the replay that is on (none when off).
   */
  pick(on?: boolean): void;
  /**
   * The state. The mode, the speed and the sub-bars change at once with a call, and a start
   * sets the cursor to its time; the core's cursor, the index and picking come with the next
   * frame, when the core reports them.
   */
  readonly state: ReplayState;
}

/** Which bars `values` reads: indexes of the displayed series, 0 the oldest. */
export interface ValuesOptions {
  /** The first bar. Default 0; below 0 counts as 0. */
  from?: number;
  /** How many bars, at most 65,536. Default 65,536. The answer stops at the last bar shown. */
  count?: number;
}

/** What the replay module needs from the chart. */
export interface ReplayHost {
  /** Queues a command in the order of the chart's calls. */
  command(len: number, name: string, write: (view: DataView, offset: number) => void): void;
  /** Queues a command now, inside a frame, after everything else of that frame. */
  queue(len: number, name: string, write: (view: DataView, offset: number) => void): void;
  emit(name: string, value: unknown): boolean;
  error(error: Error): void;
  /** Asks for a frame at the next display refresh. */
  schedule(): void;
  /** Runs a frame now. */
  frame(): void;
  /** Milliseconds, for the clock. */
  now(): number;
  /** The number of bars the chart has, and their interval in milliseconds. */
  bars(): [number, number];
  /** The chart's feed and symbol, if it has a feed. */
  feed(): { feed: DataFeed; symbol: string } | undefined;
}

export const MODES: readonly ReplayMode[] = ['off', 'paused', 'playing', 'ended'];
const show = (value: unknown): string => (typeof value === 'string' ? JSON.stringify(value) : String(value));

/** The state before the core reports one. */
export const REPLAY_OFF: ReplayState = Object.freeze({ mode: 'off', cursor: null, index: -1, speed: 1, subBars: false, picking: false });

/** Sub-bars asked of a feed in one request. */
const PAGE = 1000;
/** While the page is hidden there are no animation frames; a timer drives the clock instead. */
const HIDDEN_MS = 250;

/** A time in milliseconds from a number or a Date, or an error that names `what`. */
function timeOf(value: unknown, what: string): number {
  const ms = value instanceof Date ? value.getTime() : value;
  if (typeof ms === 'number' && Number.isSafeInteger(Math.round(ms))) return Math.round(ms);
  throw new Error(`nxaiTick: ${what} ${show(value)} is not a time in milliseconds or a Date`);
}

/** A whole number from `low` to `high`, or an error that names `what`. */
function whole(value: unknown, low: number, high: number, what: string): number {
  if (Number.isInteger(value) && (value as number) >= low && (value as number) <= high) return value as number;
  throw new Error(`nxaiTick: ${what} ${show(value)} is not a whole number from ${low} to ${high}`);
}

/** A sub-bar interval → `[ms, name]`; the name is what the feed is asked for. */
function subOf(value: unknown): [number, string | undefined] {
  if (typeof value === 'string') {
    const parsed = parseInterval(value);
    if (parsed && parsed.unit <= 4) return [intervalMs(parsed), value];
  } else if (Number.isSafeInteger(value) && (value as number) > 0) {
    const ms = value as number;
    const unit = [86_400_000, 3_600_000, 60_000, 1000].find((u) => ms % u === 0);
    return [ms, unit ? `${ms / unit}${'dhms'[[86_400_000, 3_600_000, 60_000, 1000].indexOf(unit)]}` : undefined];
  }
  throw new Error(`nxaiTick: subInterval ${show(value)} is not an interval such as '1m' or '5m', nor milliseconds above 0`);
}

/** The bars of `bars` with times in `[from, to)`, finite and in increasing time: what SetSubBars takes. */
function within(bars: Bars, from: number, to: number): Bar[] {
  const rows: Bar[] = [];
  const columns = bars as BarColumns;
  const count = barCount(bars);
  for (let i = 0; i < count; i++) {
    const bar = Array.isArray(bars)
      ? (bars as Bar[])[i]
      : { time: columns.time[i], open: columns.open[i], high: columns.high[i], low: columns.low[i], close: columns.close[i], volume: columns.volume?.[i] ?? 0 };
    const { time, open, high, low, close } = bar;
    const volume = bar.volume ?? 0;
    if (!(Number.isSafeInteger(time) && time >= from && time < to && time > (rows.at(-1)?.time ?? -Infinity))) continue;
    if ([open, high, low, close, volume].every(Number.isFinite)) rows.push({ time, open, high, low, close, volume });
  }
  return rows;
}

/**
 * The replay and the values of one chart. The chart calls `run` in the order of the calls,
 * once this module is loaded; mistakes are reported through `host.error`.
 */
export class ChartReplay {
  state: ReplayState = REPLAY_OFF;
  /** The host keeps the clock running: it sends an Advance with each frame. */
  private playing = false;
  /** When the last Advance was sent, or when play was asked for. */
  private last = 0;
  private timer: ReturnType<typeof setTimeout> | undefined;
  /** Value requests to send with the next frame, and those sent, by request id. */
  private queries: [number, number, number, (values: number[][]) => void, (error: Error) => void][] = [];
  private waiting = new Map<number, [(values: number[][]) => void, (error: Error) => void]>();
  private nextRequest = 1;
  /** The sub-bars of the replay: their interval (0 none), the name the feed knows it by, a source for a chart without a feed. */
  subMs = 0;
  private subName: string | undefined;
  private subSource: SubBarSource | undefined;
  /** Grows when fetched sub-bars are no longer wanted. */
  private token = 0;
  /** Sub-bar requests, one after the other, so that their bars go oldest first. */
  private chain: Promise<void> = Promise.resolve();
  private readonly onVisibility = (): void => {
    if (this.playing) this.next();
  };

  constructor(private readonly host: ReplayHost) {
    globalThis.document?.addEventListener?.('visibilitychange', this.onVisibility);
  }

  /** A call by the name of its method. */
  run(method: string, _id: undefined, args: unknown[]): void {
    try {
      (this as unknown as Record<string, (...a: unknown[]) => void>)[method](...args);
    } catch (error) {
      this.host.error(error instanceof Error ? error : new Error(String(error)));
    }
  }

  start(options: unknown): void {
    const given = (options !== null && typeof options === 'object' && !(options instanceof Date) ? options : { at: options }) as ReplayStartOptions;
    const at = timeOf(given.at, 'replay start');
    const [ms, name] = given.subInterval === undefined || given.subInterval === 0 ? [0, undefined] : subOf(given.subInterval);
    if (given.subBars !== undefined && typeof given.subBars !== 'function') throw new Error('nxaiTick: subBars is not a function');
    // Checked here: the core refuses the whole buffer of commands for these.
    const [count, base] = this.host.bars();
    if (count === 0) throw new Error('nxaiTick: a replay needs bars on the chart');
    if (ms >= base) throw new Error(`nxaiTick: sub-bars of ${ms} ms are not shorter than the chart's bars (${base} ms)`);
    if (ms !== this.subMs) this.token++;
    this.subMs = ms;
    this.subName = name;
    this.subSource = given.subBars;
    this.playing = false;
    this.host.command(REPLAY_START_LEN, 'ReplayStart', (view, offset) => writeReplayStart(view, offset, at, ms));
    this.guess({ mode: 'paused', cursor: at, subBars: ms > 0, picking: false });
  }

  stop(): void {
    this.playing = false;
    this.token++;
    this.host.command(REPLAY_EMPTY_LEN, 'ReplayStop', (view, offset) => writeReplayEmpty(view, offset, CMD_REPLAY_STOP));
    this.guess({ mode: 'off', cursor: null, index: -1, subBars: false });
  }

  play(options?: { speed?: unknown }): void {
    const speed = options?.speed ?? this.state.speed;
    if (!(speed === 0 || (typeof speed === 'number' && speed >= 0.1 && speed <= 1000))) {
      throw new Error(`nxaiTick: replay speed ${show(speed)} is not a number of steps per second from 0.1 to 1000, or 0`);
    }
    // At the end of the history the core stays ended: there is nothing to play.
    if (this.state.mode === 'ended') return;
    this.playing = true;
    this.last = this.host.now();
    this.host.command(REPLAY_8_LEN, 'ReplayPlay', (view, offset) => writeReplayF64(view, offset, CMD_REPLAY_PLAY, speed));
    if (this.state.mode !== 'off') this.guess({ mode: 'playing', speed });
  }

  pause(): void {
    this.playing = false;
    this.host.command(REPLAY_EMPTY_LEN, 'ReplayPause', (view, offset) => writeReplayEmpty(view, offset, CMD_REPLAY_PAUSE));
    if (this.state.mode === 'playing') this.guess({ mode: 'paused' });
  }

  step(n: unknown = 1): void {
    const steps = whole(n, -0x80000000, 0x7fffffff, 'replay step');
    this.host.command(REPLAY_8_LEN, 'ReplayStep', (view, offset) => writeReplayStep(view, offset, steps));
    // A step back from the end leaves the end.
    if (steps < 0 && this.state.mode === 'ended') this.guess({ mode: 'paused' });
  }

  /**
   * What a call does to the state, before the core reports it with the next frame: `state` is
   * right at once for the mode, the speed and the sub-bars. A start sets the cursor to its time;
   * the core's cursor, the step at or before it, comes with the frame.
   */
  private guess(change: Partial<ReplayState>): void {
    this.state = { ...this.state, ...change };
  }

  back(n: unknown = 1): void {
    this.step(-whole(n, -0x7fffffff, 0x7fffffff, 'replay back'));
  }

  seek(at: unknown): void {
    const ms = timeOf(at, 'replay seek');
    this.host.command(REPLAY_8_LEN, 'ReplaySeek', (view, offset) => writeReplaySeek(view, offset, ms));
    if (this.state.mode === 'ended') this.guess({ mode: 'paused' });
  }

  pick(on: unknown = true): void {
    const value = !!on;
    this.host.command(REPLAY_8_LEN, 'ReplayPick', (view, offset) => writeReplayPick(view, offset, value));
  }

  /** Asks for the values of source `id` (0 the main series); sent with the next frame, after the sources' own data. */
  values(id: number, options: ValuesOptions | undefined, resolve: (values: number[][]) => void, reject: (error: Error) => void): void {
    try {
      const from = whole(options?.from ?? 0, -0x80000000, 0x7fffffff, 'values from');
      const count = whole(options?.count ?? MAX_VALUE_BARS, 0, MAX_VALUE_BARS, 'values count');
      this.queries.push([id, Math.max(0, from), count, resolve, reject]);
      this.host.schedule();
    } catch (error) {
      reject(error as Error);
    }
  }

  /** Before each frame: the value requests, and while playing the clock. */
  beforeFrame(): void {
    for (const [id, from, count, resolve, reject] of this.queries.splice(0)) {
      const request = this.nextRequest++;
      if (this.nextRequest > 0xffffffff) this.nextRequest = 1;
      this.waiting.set(request, [resolve, reject]);
      this.host.queue(QUERY_VALUES_LEN, 'QueryValues', (view, offset) => writeQueryValues(view, offset, request, id, from, count));
    }
    if (!this.playing) return;
    const now = this.host.now();
    // Finite and not negative, as Advance takes it; the core counts at most 1000 ms.
    const elapsed = Math.min(1000, Math.max(0, now - this.last) || 0);
    this.last = now;
    this.host.queue(REPLAY_8_LEN, 'Advance', (view, offset) => writeReplayF64(view, offset, CMD_ADVANCE, elapsed));
    this.next();
  }

  /** The next frame of the clock: at the next display refresh, or by a timer while the page is hidden. */
  private next(): void {
    if (globalThis.document?.hidden) {
      this.timer ??= setTimeout(() => {
        this.timer = undefined;
        if (this.playing) this.host.frame();
      }, HIDDEN_MS);
    } else this.host.schedule();
  }

  /** An event of the core: read now, while its bytes are there, and reported after the frame. */
  event(tag: number, view: DataView, payload: number, payloadLen: number, at: number): void {
    readReplayEvent(tag, view, payload, payloadLen, at, {
      values: ({ requestId, values }) => {
        const pending = this.waiting.get(requestId);
        this.waiting.delete(requestId);
        if (pending) queueMicrotask(() => pending[0](values));
      },
      state: ({ mode, flags, cursor, speed, index }) => {
        const state: ReplayState = {
          mode: MODES[mode],
          cursor: mode ? cursor : null,
          index,
          speed,
          subBars: (flags & REPLAY_SUB_BARS) !== 0,
          picking: (flags & REPLAY_PICKING) !== 0,
        };
        const was = this.playing;
        this.playing = mode === 2;
        if (this.playing && !was) {
          this.last = this.host.now();
          this.next();
        }
        // A replay the user picked has the sub-bars of the one before it, or none.
        if (!state.subBars && this.subMs) this.token++;
        this.state = state;
        queueMicrotask(() => this.host.emit('replay', state));
      },
      needSubBars: (from, to, ms) => this.needSubBars(from, to, ms),
    });
  }

  /** Answers a NeedSubBars from the source of the replay, or from the chart's feed; with neither, not at all. */
  private needSubBars(from: number, to: number, ms: number): void {
    if (ms !== this.subMs) return;
    const token = this.token;
    const source = this.subSource;
    const name = this.subName;
    const send = (bars: Bar[]): void => {
      if (token === this.token && bars.length > 0) {
        this.host.command(setSubBarsLength(bars.length), 'SetSubBars', (view, offset) => writeSetSubBars(view, offset, ms, bars));
      }
    };
    this.chain = this.chain
      .then(async () => {
        if (token !== this.token) return;
        if (source) return send(within(await source(from, to, ms), from, to));
        const feed = this.host.feed();
        if (!feed || !name) return;
        // Oldest first, a page at a time, so that the bars nearest the cursor come first.
        for (let start = from; start < to && token === this.token; ) {
          const end = Math.min(to, start + PAGE * ms);
          const { bars } = await feed.feed.getBars({ symbol: feed.symbol, interval: name, before: end, limit: Math.ceil((end - start) / ms) });
          send(within(bars, start, end));
          start = end;
        }
      })
      .catch((error) => {
        if (token === this.token) this.host.error(error instanceof Error ? error : new Error(String(error)));
      });
  }

  /** The chart is destroyed: value requests that wait are refused, and the clock stops. */
  destroy(): void {
    this.playing = false;
    this.token++;
    clearTimeout(this.timer);
    globalThis.document?.removeEventListener?.('visibilitychange', this.onVisibility);
    const error = new Error('nxaiTick: the chart was destroyed before the values came');
    for (const [, reject] of this.waiting.values()) reject(error);
    for (const query of this.queries) query[4](error);
    this.waiting.clear();
    this.queries = [];
  }
}

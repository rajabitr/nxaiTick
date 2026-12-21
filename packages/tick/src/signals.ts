// Signals, alerts and pattern detection of one chart: `chart.signals`, `chart.detect`, the
// alerts of a drawing handle and their events. The chart loads this module, after the
// drawings module, the first time one of them is used. The wire format is in
// signal-protocol.ts.

import { show } from './color.js';
import type { DrawingHandle, DrawingStyle, ToolName } from './drawings.js';
import { propertiesOf, toolName, toolOf, whole } from './drawings.js';
import {
  ALL_ALERTS,
  CLEAR_ALL,
  CLEAR_ID,
  CLEAR_TYPE,
  LEVELS_PRESET,
  MAX_LABEL,
  MAX_POINTS,
  MAX_SIGNALS,
  MAX_TARGETS,
  MAX_TEMPLATE_ANCHORS,
  MAX_TEMPLATES,
  MAX_TYPE,
  REMOVE_ALERT_LEN,
  SIGNALS_MERGE,
  SIGNALS_REPLACE,
  SOURCE_ENTRY,
  SOURCE_STOP,
  SOURCE_TARGET,
  TEMPLATE_LABEL,
  type Template,
  type WireCandidate,
  type WireSignal,
  clearSignalsLength,
  readSignalEvent,
  setAlertLength,
  setSignalMapLength,
  setSignalsLength,
  writeClearSignals,
  writeRemoveAlert,
  writeSetAlert,
  writeSetSignalMap,
  writeSetSignals,
} from './signal-protocol.js';

/** Which signals a template draws, and which way a signal points. `'any'`: every signal, or no direction. */
export type SignalDirection = 'long' | 'short' | 'any';

/** Where a template anchor takes its price: a level of the signal, or the index of one of its points. */
export type SignalPrice = 'entry' | 'stop' | `target${1 | 2 | 3 | 4 | 5 | 6 | 7 | 8}` | number;

/**
 * Where an anchor of a template comes from: the time of point `point` (default: the anchor's
 * own index) moved by `offset` bars of the displayed interval, and the price `price` (default:
 * that point's). A bare number `n` is `{ point: n }`.
 */
export type TemplateAnchor = number | { point?: number; price?: SignalPrice; offset?: number };

/** One drawing of a signal type. */
export interface ToolTemplate {
  tool: ToolName;
  anchors: readonly TemplateAnchor[];
  style?: DrawingStyle;
  /** The drawing's `text` is the signal's label. Only for a tool that has `text`. */
  labelText?: boolean;
  /**
   * The pane the drawing goes in (a pane id, or a source whose pane is meant), its prices read
   * on that pane's scale. Default 0, the main pane. A pane the chart does not have draws nothing.
   */
  pane?: number | { readonly pane: number | undefined };
  /** Default `'any'`. */
  direction?: SignalDirection;
}

/**
 * The entry, stop and target levels of a signal: a position box from the entry to the first
 * target, and a labeled line for each level, from the time of the first anchor to that of the
 * second. Default anchors: from point 0 to 20 bars after it. Its style may have `lineColor`
 * (the entry), `stopColor`, `targetColor`, `lineWidth`, `textColor` and `fontSize`.
 */
export interface LevelsTemplate {
  preset: 'levels';
  anchors?: readonly [TemplateAnchor, TemplateAnchor];
  style?: DrawingStyle;
  /** As `ToolTemplate.pane`: every drawing of the preset goes in it. */
  pane?: number | { readonly pane: number | undefined };
  direction?: SignalDirection;
}

export type SignalTemplate = ToolTemplate | LevelsTemplate;

/** Something the application computed and wants shown. The mapping table of its `type` draws it. */
export interface Signal {
  /** A whole number from 1 to 4294967295. A signal replaces the one with its id. */
  id: number;
  /** 1 to 64 bytes of UTF-8. */
  type: string;
  /** Default `'any'`. */
  direction?: SignalDirection;
  /** At most 16: times in milliseconds and prices. */
  points: readonly { time: number; price: number }[];
  entry?: number;
  stop?: number;
  /** At most 8. */
  targets?: readonly number[];
  /** At most 256 bytes of UTF-8. */
  label?: string;
}

/** The signal overlay of a chart: `chart.signals`. Mistakes are reported through `on('error')`. */
export interface Signals {
  /** The templates of signal type `type`, replacing its templates; an empty list removes them. */
  setMap(type: string, templates: readonly SignalTemplate[]): void;
  /** The templates of several types at once: `{ breakout: [...], retest: [...] }`. */
  setMap(map: Record<string, readonly SignalTemplate[]>): void;
  /** Replaces every signal, or with `merge` replaces those with the same id and adds the others. At most 10,000. */
  set(signals: readonly Signal[], options?: { merge?: boolean }): void;
  /** Removes every signal, the signal `id`, or the signals of type `type`. */
  clear(options?: { id?: number; type?: string }): void;
}

/** An alert on a line-like drawing: `handle.setAlert(options)`. */
export interface AlertOptions {
  /** Default `'cross'`: either way. */
  when?: 'cross-up' | 'cross-down' | 'cross';
  /** Default `'once'`: the alert is spent after it fired. */
  repeat?: 'once' | 'once-per-bar' | 'every';
  /** The edge of a `parallel_channel`: 0 the line through its first two anchors (default), 1 the parallel one, 2 the middle. */
  edge?: 0 | 1 | 2;
  /** At most 256 bytes of UTF-8; the `alert` event carries it. */
  label?: string;
  /** A whole number from 1 to 4294967294; an alert with this id is replaced. Default the next one the chart hands out. */
  id?: number;
}

/** What `on('alert')` reports. */
export interface AlertEvent {
  alertId: number;
  drawingId: number;
  /** The time of the bar or the tick whose price crossed. */
  time: number;
  price: number;
  /** The line's price at `time`. */
  linePrice: number;
  direction: 'up' | 'down';
  /** The price came from a replay step (`chart.replay`), not from the feed. */
  replayed: boolean;
  label: string;
}

/** What the detector looks for. */
export type DetectKind = 'trend_line' | 'channel' | 'compression' | 'swing' | 'level';

export interface DetectOptions {
  /** Default every kind. */
  kinds?: readonly DetectKind[];
  /** The bars from `from` to `to`, times in milliseconds (at most the newest 20,000). Default every bar. */
  from?: number;
  to?: number;
  /** 0 to 1; higher finds more. Default 0.5. */
  sensitivity?: number;
}

/** A pattern the detector found: an ordinary drawing that is not on the chart until `add`. */
export interface Candidate {
  /** 0 to 1: how convincing it is. */
  score: number;
  kind: DetectKind;
  /** `'support'`, `'ascending channel'`, `'rising wedge'`, `'upswing'`, … */
  label: string;
  /** The times of the bars the pattern was fitted to. */
  pivots: number[];
  tool: ToolName;
  anchors: { time: number; price: number }[];
  /** Adds it as a drawing, with the host's next id. */
  add(style?: DrawingStyle): DrawingHandle;
}

/** What the signals of a chart need from it. */
export interface SignalHost {
  command(len: number, name: string, write: (view: DataView, offset: number) => void): void;
  emit(name: string, value: unknown): boolean;
  error(error: Error): void;
  /** `chart.drawings.add`. */
  add(tool: ToolName | number, anchors: readonly { time: number; price: number }[], style?: DrawingStyle): DrawingHandle;
  /** Runs the detector of `nxt-detect.wasm` over the displayed bars, as of the replay's cursor. */
  detect(kinds: number, from: number, to: number, sensitivity: number): Promise<WireCandidate[]>;
}

export const DETECT_KINDS: readonly DetectKind[] = ['trend_line', 'channel', 'compression', 'swing', 'level'];
const DIRECTIONS = ['any', 'long', 'short'];
const CONDITIONS = ['', 'cross-up', 'cross-down', 'cross'];
const REPEATS = ['once', 'once-per-bar', 'every'];
const TARGET = /^target([1-8])$/;
const encoder = new TextEncoder();

/** `value` as UTF-8 of `low` to `high` bytes, or an error that names `what`. */
function utf8(value: unknown, low: number, high: number, what: string): Uint8Array {
  const bytes = typeof value === 'string' ? encoder.encode(value) : undefined;
  if (bytes && bytes.length >= low && bytes.length <= high) return bytes;
  throw new Error(`nxaiTick: ${what} ${show(value)} is not a string of ${low} to ${high} bytes`);
}

/** One of `names` → its index (`undefined` → `fallback`), or an error. An empty name is not one. */
function choice(value: unknown, names: readonly string[], fallback: number, what: string): number {
  const index = value === undefined ? fallback : names.indexOf(value as string);
  if (index >= 0 && names[index]) return index;
  throw new Error(`nxaiTick: ${what} ${show(value)} is not one of ${names.filter(Boolean).join(', ')}`);
}

const list = (value: unknown, max: number, what: string): unknown[] => {
  if (Array.isArray(value) && value.length <= max) return value;
  throw new Error(`nxaiTick: ${what} is not a list of at most ${max}`);
};

const finite = (value: unknown, what: string): number => {
  if (typeof value === 'number' && Number.isFinite(value)) return value;
  throw new Error(`nxaiTick: ${what} ${show(value)} is not a finite number`);
};

/** A price source of a template anchor → its number on the wire. */
function sourceOf(price: unknown, point: number, what: string): number {
  if (price === undefined) return point;
  if (price === 'entry') return SOURCE_ENTRY;
  if (price === 'stop') return SOURCE_STOP;
  const target = typeof price === 'string' ? price.match(TARGET)?.[1] : undefined;
  if (target) return SOURCE_TARGET + +target - 1;
  if (typeof price === 'number') return whole(price, 0, MAX_POINTS - 1, `${what} price point`);
  throw new Error(`nxaiTick: ${what} price ${show(price)} is not 'entry', 'stop', 'target1' to 'target8' or a point from 0 to 15`);
}

/** A pane id, or a source whose pane is meant → a pane id. Left out: the main pane. */
function paneOf(pane: unknown, what: string): number {
  const id = pane !== null && typeof pane === 'object' ? (pane as { pane?: unknown }).pane : (pane ?? 0);
  return whole(id, 0, 0xfffffffe, `${what} pane`);
}

/** The templates of the API → the templates of the wire. */
export function templatesOf(templates: unknown): Template[] {
  return list(templates, MAX_TEMPLATES, 'the templates').map((template, i) => {
    const what = `template ${i}`;
    if (template === null || typeof template !== 'object') throw new Error(`nxaiTick: ${what} is not an object such as { tool: 'trend_line', anchors: [0, 1] }`);
    const { tool, preset, anchors, style, labelText, direction, pane } = template as ToolTemplate & LevelsTemplate;
    if (preset !== undefined && preset !== 'levels') throw new Error(`nxaiTick: ${what} has preset ${show(preset)}; the presets are levels`);
    const refs = preset ? (anchors ?? [0, { point: 0, offset: 20 }]) : anchors;
    return {
      tool: preset ? LEVELS_PRESET : toolOf(tool),
      flags: labelText ? TEMPLATE_LABEL : 0,
      direction: choice(direction, DIRECTIONS, 0, `${what} direction`),
      ...(pane === undefined ? {} : { pane: paneOf(pane, what) }),
      anchors: list(refs, MAX_TEMPLATE_ANCHORS, `${what}: the anchors`).map((ref, k) => {
        const at = `${what} anchor ${k}`;
        const { point = k, price, offset = 0 } = (typeof ref === 'number' ? { point: ref } : (ref ?? {})) as Exclude<TemplateAnchor, number>;
        const index = whole(point, 0, MAX_POINTS - 1, `${at} point`);
        return { point: index, source: sourceOf(price, index, at), offset: whole(offset, -0x80000000, 0x7fffffff, `${at} offset`) };
      }),
      properties: propertiesOf(style),
    };
  });
}

/** The signals of the API → the signals of the wire. */
export function signalsOf(signals: unknown): WireSignal[] {
  return list(signals, MAX_SIGNALS, 'the signals').map((signal, i) => {
    const s = (signal ?? {}) as Signal;
    const what = `signal ${i}`;
    const level = (value: unknown, name: string): number | undefined => (value === undefined ? undefined : finite(value, `${what} ${name}`));
    return {
      id: whole(s.id, 1, 0xffffffff, `${what} id`),
      direction: choice(s.direction, DIRECTIONS, 0, `${what} direction`),
      points: list(s.points, MAX_POINTS, `${what}: the points`).map((point, k) => {
        const { time, price } = (point ?? {}) as { time?: unknown; price?: unknown };
        if (!(typeof time === 'number' && Number.isSafeInteger(Math.round(time)))) throw new Error(`nxaiTick: ${what} point ${k} has time ${show(time)}, not milliseconds`);
        return { time: Math.round(time), price: finite(price, `${what} point ${k} price`) };
      }),
      entry: level(s.entry, 'entry'),
      stop: level(s.stop, 'stop'),
      targets: list(s.targets ?? [], MAX_TARGETS, `${what}: the targets`).map((target, k) => finite(target, `${what} target ${k + 1}`)),
      type: utf8(s.type, 1, MAX_TYPE, `${what} type`),
      label: utf8(s.label ?? '', 0, MAX_LABEL, `${what} label`),
    };
  });
}

/**
 * The signals, alerts and detection of one chart. The chart calls `run` in the order of the
 * calls, once this module is loaded; mistakes are reported through `host.error`.
 */
export class ChartSignals {
  /** Detections that wait, refused when the chart is destroyed. */
  private detects = new Set<(error: Error) => void>();

  constructor(private readonly host: SignalHost) {}

  /** A call by the name of its method: `setAlert` comes with the drawing's id and the alert's. */
  run(method: string, id: number | undefined, args: unknown[]): void {
    try {
      (this as unknown as Record<string, (...a: unknown[]) => void>)[method](...(id === undefined ? args : [id, ...args]));
    } catch (error) {
      this.host.error(error instanceof Error ? error : new Error(String(error)));
    }
  }

  setMap(type: unknown, templates?: unknown): void {
    if (type !== null && typeof type === 'object') {
      for (const [name, list] of Object.entries(type)) this.setMap(name, list);
      return;
    }
    const bytes = utf8(type, 1, MAX_TYPE, 'signal type');
    const wire = templatesOf(templates);
    this.host.command(setSignalMapLength(bytes, wire), 'SetSignalMap', (view, at) => writeSetSignalMap(view, at, bytes, wire));
  }

  set(signals: unknown, options?: { merge?: unknown }): void {
    const wire = signalsOf(signals);
    const mode = options?.merge ? SIGNALS_MERGE : SIGNALS_REPLACE;
    this.host.command(setSignalsLength(wire), 'SetSignals', (view, at) => writeSetSignals(view, at, mode, wire));
  }

  clear(options?: { id?: unknown; type?: unknown }): void {
    const { id, type } = options ?? {};
    if (id !== undefined && type !== undefined) throw new Error('nxaiTick: signals.clear takes an id or a type, not both');
    const bytes = type === undefined ? new Uint8Array(0) : utf8(type, 1, MAX_TYPE, 'signal type');
    const scope = id !== undefined ? CLEAR_ID : type !== undefined ? CLEAR_TYPE : CLEAR_ALL;
    const which = id === undefined ? 0 : whole(id, 1, 0xffffffff, 'signal id');
    this.host.command(clearSignalsLength(bytes), 'ClearSignals', (view, at) => writeClearSignals(view, at, scope, which, bytes));
  }

  setAlert(drawingId: unknown, options: AlertOptions | undefined, alertId: unknown): void {
    const { when, repeat, edge = 0, label = '' } = options ?? {};
    const drawing = whole(drawingId, 1, ALL_ALERTS - 1, 'drawing id');
    const alert = whole(alertId, 1, ALL_ALERTS - 1, 'alert id');
    const condition = choice(when, CONDITIONS, 3, 'alert when');
    const again = choice(repeat, REPEATS, 0, 'alert repeat');
    const side = whole(edge, 0, 2, 'alert edge');
    const bytes = utf8(label, 0, MAX_LABEL, 'alert label');
    this.host.command(setAlertLength(bytes.length), 'SetAlert', (view, at) => writeSetAlert(view, at, alert, drawing, side, condition, again, bytes));
  }

  removeAlert(alertId: unknown): void {
    const alert = alertId === 'all' ? ALL_ALERTS : whole(alertId, 1, ALL_ALERTS - 1, 'alert id');
    this.host.command(REMOVE_ALERT_LEN, 'RemoveAlert', (view, at) => writeRemoveAlert(view, at, alert));
  }

  /** Asks the detector; `resolve` gets the candidates with the events of the frame that answers. */
  detect(options: DetectOptions | undefined, resolve: (found: Candidate[]) => void, reject: (error: Error) => void): void {
    const { kinds = DETECT_KINDS, from = -8.64e15, to = 8.64e15, sensitivity = 0.5 } = options ?? {};
    let mask = 0;
    try {
      for (const kind of list(kinds, DETECT_KINDS.length, 'the kinds')) mask |= 1 << choice(kind, DETECT_KINDS, -1, 'detect kind');
      if (!mask) throw new Error(`nxaiTick: detect needs at least one kind of ${DETECT_KINDS.join(', ')}`);
      for (const [name, value] of [['from', from], ['to', to]] as const) {
        if (!Number.isSafeInteger(value)) throw new Error(`nxaiTick: detect ${name} ${show(value)} is not a time in milliseconds`);
      }
      if (to < from) throw new Error(`nxaiTick: detect to ${to} is before from ${from}`);
      if (!(typeof sensitivity === 'number' && sensitivity >= 0 && sensitivity <= 1)) throw new Error(`nxaiTick: sensitivity ${show(sensitivity)} is not a number from 0 to 1`);
    } catch (error) {
      return reject(error as Error);
    }
    this.detects.add(reject);
    this.host.detect(mask, from, to, sensitivity).then(
      (found) => this.detects.delete(reject) && resolve(found.map((c) => this.candidate(c))),
      (error) => this.detects.delete(reject) && reject(error),
    );
  }

  /** An event of the core: read now, while its bytes are there, and reported after the frame. */
  event(tag: number, view: DataView, payload: number, payloadLen: number, at: number): void {
    readSignalEvent(tag, view, payload, payloadLen, at, {
      alert: (fired) => {
        const value: AlertEvent = { ...fired, direction: fired.direction === 1 ? 'up' : 'down' };
        queueMicrotask(() => this.host.emit('alert', value));
      },
      clicked: (id) => queueMicrotask(() => this.host.emit('signal:click', { id })),
      // The web core has no detector: `detect` runs nxt-detect.wasm instead.
      detected: () => {},
    });
  }

  private candidate({ score, kind, label, pivots, record }: WireCandidate): Candidate {
    const anchors = record.anchors.map(({ time, price }) => ({ time, price }));
    return {
      score,
      kind: DETECT_KINDS[Math.log2(kind)],
      label,
      pivots,
      tool: toolName(record.tool) as ToolName,
      anchors,
      add: (style) => this.host.add(record.tool, anchors, style),
    };
  }

  /** The chart is destroyed: detections that wait are refused. */
  destroy(): void {
    for (const reject of this.detects) reject(new Error('nxaiTick: the chart was destroyed before the detection came'));
    this.detects.clear();
  }
}

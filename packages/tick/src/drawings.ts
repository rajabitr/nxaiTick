// The drawings of one chart: `chart.drawings`, the keys the chart forwards, and the events of
// the drawings engine. The chart loads this module the first time `chart.drawings` is used,
// so a chart without drawings never downloads it. The wire format is in drawing-protocol.ts.

import { parseColor, show } from './color.js';
import {
  ALL_DRAWINGS,
  type Anchor,
  DRAW_PATH,
  DRAWING_HIDDEN,
  DRAWING_LOCKED,
  DRAWING_SELECTED,
  DRAWING_UNSELECTABLE,
  DRAWING_NO_EXPORT,
  DRAWING_NO_UNDO,
  type DrawingRecord,
  EXPORT_DRAWINGS_LEN,
  IMPORT_REPLACE,
  KEEP_PANE,
  KEY_LEN,
  KIND_BOOLEAN,
  KIND_COLOR,
  KIND_INTEGER,
  KIND_LEVELS,
  KIND_STRING,
  type Level,
  MAX_ANCHORS,
  MAX_LEVELS,
  MAX_TEXT,
  PROPERTY_KINDS,
  PROPERTY_NAMES,
  PROPERTY_RANGES,
  type PropertyValue,
  REDO_LEN,
  REJECT_NAMES,
  REMOVE_DRAWING_LEN,
  REORDER_DRAWING_LEN,
  SCREEN_TOOLS,
  SET_DRAWING_FLAGS_LEN,
  SET_MAGNET_LEN,
  SET_TOOL_LEN,
  TOOLS as CORE_TOOLS,
  TOOL_STAYS,
  UNDO_LEN,
  addDrawingLength,
  importDrawingsLength,
  inRange,
  paintPath,
  readDrawingEvent,
  setToolDefaultsLength,
  updateDrawingLength,
  writeAddDrawing,
  writeExportDrawings,
  writeImportDrawings,
  writeKey,
  writeRedo,
  writeRemoveDrawing,
  writeReorderDrawing,
  writeSetDrawingFlags,
  writeSetMagnet,
  writeSetTool,
  writeSetToolDefaults,
  writeUndo,
  writeUpdateDrawing,
} from './drawing-protocol.js';
import { extraOps } from './painter.js';
import { MOD_ALT, MOD_CONTROL, MOD_META, MOD_SHIFT } from './protocol.js';
import type { AlertOptions, Candidate } from './signals.js';

/** The name of a tool, as `setTool` and `add` take it: `'trend_line'`, `'fib_retracement'`, … */
export type ToolName = string;

/** A place on the chart: a time in milliseconds and a price. Screen-anchored tools take `{ x, y }`, fractions of the plot from its top left. */
export type DrawingAnchor = { time: number; price: number } | { x: number; y: number };

/** A level of a Fibonacci tool. */
export interface DrawingLevel {
  ratio: number;
  color: string | number;
  /** Default true. */
  visible?: boolean;
  /** Left out, the ratio is written. */
  label?: string;
}

/**
 * The style of a drawing: the properties of the core, in camelCase. A tool takes only some of
 * them (see the table of tools). `add`, `update` and `setDefaults` send a property the tool
 * does not take, and the core refuses the whole call: `drawing:rejected`, code 3. `import`
 * is different: the core keeps such a property in the drawing's JSON, unused, and writes it
 * back on export. `arrow_start` and `arrow_end` (keys 15 and 16) belong to no tool, so they
 * are not here.
 */
export interface DrawingStyle {
  lineColor?: string | number;
  /** CSS pixels, above 0 and at most 16. */
  lineWidth?: number;
  lineDash?: 'solid' | 'dashed' | 'dotted';
  /** A color with an alpha of 0 is no fill. */
  fillColor?: string | number;
  textColor?: string | number;
  /** 4 to 96 CSS pixels. */
  fontSize?: number;
  extendLeft?: boolean;
  extendRight?: boolean;
  showLabels?: boolean;
  levels?: DrawingLevel[];
  /** At most 4096 bytes of UTF-8. A line feed starts a new line. */
  text?: string;
  textAlign?: 'left' | 'center' | 'right';
  backgroundColor?: string | number;
  borderColor?: string | number;
  /** 0 to 255, the number of a built-in icon. */
  icon?: number;
  targetColor?: string | number;
  stopColor?: string | number;
  showMiddle?: boolean;
  reverse?: boolean;
  showPrice?: boolean;
  showStats?: boolean;
  /** Above 0, at most 100: the stop of a position tool as a share of the distance to the target. */
  stopRatio?: number;
  /** Above 0: price units per bar of `gannbox_fixed`. */
  scaleRatio?: number;
}

/** A drawing as the events report it. Colors are `'#rrggbbaa'`. */
export interface Drawing {
  id: number;
  /** The tool's name, or its number for a tool this version does not name. */
  tool: ToolName | number;
  pane: number;
  z: number;
  locked: boolean;
  hidden: boolean;
  selected: boolean;
  /** False when the user cannot hover, select, move, edit or delete it. */
  selectable: boolean;
  /** True when `export` leaves it out. */
  excludeFromExport: boolean;
  /** True when it is no step of the undo history. */
  excludeFromUndo: boolean;
  anchors: DrawingAnchor[];
  style: DrawingStyle;
}

export interface AddOptions {
  /** A pane id, or a source whose pane is meant. Default the main pane, 0. */
  pane?: number | { readonly pane: number | undefined };
  locked?: boolean;
  hidden?: boolean;
  /**
   * False: the user cannot hover, select, move, edit or delete the drawing by pointer, key
   * or eraser, and a press on it goes on to what is under it (other drawings, the chart).
   * Code still changes it. Default true.
   */
  selectable?: boolean;
  /** True: `export` leaves the drawing out of its document. Default false. */
  excludeFromExport?: boolean;
  /**
   * True: creating, changing and removing the drawing are not steps of the undo history, and
   * undo and redo never add, remove or change it. Default false.
   */
  excludeFromUndo?: boolean;
  /** A whole number from 1 to 2147483647. Default the next one the chart hands out. */
  id?: number;
  /** Higher is painted on top. Default 0. */
  z?: number;
}

/** One drawing, by id. Its methods do nothing once it was removed, except report the refusal. */
export interface DrawingHandle {
  readonly id: number;
  /** New anchors (left out or null: kept) and some properties (the others stay). */
  update(anchors?: readonly DrawingAnchor[] | null, style?: DrawingStyle): void;
  remove(): void;
  /** A locked drawing cannot be moved, edited or deleted by the user. Default true. */
  lock(locked?: boolean): void;
  /** A hidden drawing is not painted and cannot be hit. Default true. */
  hide(hidden?: boolean): void;
  select(): void;
  toFront(): void;
  toBack(): void;
  /**
   * Watches the price crossing this drawing: a `trend_line`, `ray`, `extended`,
   * `horizontal_line`, `horizontal_ray` or an edge of a `parallel_channel` on the main pane.
   * Fires `on('alert')`. Returns the alert's id. Another drawing is refused (code 9).
   */
  setAlert(options?: AlertOptions): number;
}

/** What `on('drawing:rejected')` reports: the drawing (0 for an import whose JSON cannot be read) and why. */
export interface DrawingRejection {
  id: number;
  /** 1 to 10, as `reason` names them. For an alert command `id` is the alert's, for a signal command 0. */
  code: number;
  reason: string;
}

/** The drawings of a chart: `chart.drawings`. Mistakes are reported through `on('error')`. */
export interface Drawings {
  /** Arms a tool for the user (`'cursor'` disarms). With `stay`, it stays armed after one drawing. */
  setTool(tool: ToolName, options?: { stay?: boolean }): void;
  /** Adds a drawing by code. Missing properties take the tool's defaults. */
  add(tool: ToolName, anchors: readonly DrawingAnchor[], style?: DrawingStyle, options?: AddOptions): DrawingHandle;
  /** A handle for a drawing that exists, such as one the user made. */
  get(id: number): DrawingHandle;
  remove(id: number): void;
  /** Removes every drawing. */
  clear(): void;
  undo(): void;
  redo(): void;
  setMagnet(mode: 'off' | 'weak' | 'strong'): void;
  /**
   * Every drawing as the core's JSON document, `{ version: 1, drawings: [...] }`, untouched:
   * its style keys are the core's (`line_color`, `line_dash: 1`). `toStyle` from
   * `@nxai/tick/drawings` turns such a style into a `DrawingStyle`.
   */
  export(): Promise<{ version: number; drawings: unknown[] }>;
  /**
   * Reads a document that `export` gave. With `replace`, every drawing is removed first.
   * Ids in use are given new ones; ids handed out by `add` afterwards go on past the
   * document's. A document the core cannot read is refused whole (code 7, id 0).
   */
  import(json: object | string, options?: { replace?: boolean }): void;
  /** The style new drawings of `tool` start with. */
  setDefaults(tool: ToolName, style: DrawingStyle): void;
  /** Removes an alert by the id `setAlert` gave, or every alert. An id no alert has is refused (code 10). */
  removeAlert(id: number | 'all'): void;
  /** Adds candidates of `chart.detect` as drawings, in a style or a style for each. */
  addDetected(candidates: readonly Candidate[], style?: DrawingStyle | ((candidate: Candidate) => DrawingStyle | undefined)): DrawingHandle[];
}

/** What the drawings of a chart need from it. */
export interface DrawingHost {
  /** The chart's element: it takes the keys. */
  readonly wrapper: HTMLElement;
  /** Queues a command for the core, in order with the chart's other calls. */
  command(len: number, name: string, write: (view: DataView, offset: number) => void): void;
  /** Fires a chart event; false when no handler listens. */
  emit(name: string, value: unknown): boolean;
  /** Reports an error with no caller to throw to. */
  error(error: Error): void;
  /** A drawing id was seen: the ids `add` hands out go on past it. */
  seen(id: number): void;
}

/** The property names of the API, by key from 1. Keys 15 and 16 belong to no tool: they have none. */
const STYLE_NAMES = PROPERTY_NAMES.map((name, i) => (i === 14 || i === 15 ? '' : name.replace(/_(.)/g, (_, c: string) => c.toUpperCase())));
const DASH_NAMES = ['solid', 'dashed', 'dotted'];
const ALIGN_NAMES = ['left', 'center', 'right'];
const MAGNETS = ['off', 'weak', 'strong'];
const encoder = new TextEncoder();

/** Tool numbers by name, and names by number. */
const toolNumbers = new Map(CORE_TOOLS.map(([number, name]) => [name, number]));
const toolNames = new Map(CORE_TOOLS.map(([number, name]) => [number, name]));

/** Groups of tools, as a toolbar shows them. */
export type ToolGroup = 'cursors' | 'lines' | 'shapes' | 'annotations' | 'fibonacci' | 'pitchforks' | 'gann' | 'patterns' | 'cycles' | 'projection';

/** A tool of the core: `TOOLS`. */
export interface ToolInfo {
  /** The name `setTool` and `add` take. */
  key: ToolName;
  number: number;
  group: ToolGroup;
  /** The anchors a drawing of it has: the least, when `morePoints`. 0 for a cursor tool. */
  points: number;
  /** It takes more than `points` anchors: a double click or Enter finishes it. */
  morePoints: boolean;
  /** Its anchors are places on the plot (`{ x, y }`), not times and prices. */
  screen: boolean;
  /** The keys of `DrawingStyle` it has. */
  style: (keyof DrawingStyle)[];
}

const GROUPS: [number, ToolGroup][] = [
  [10, 'cursors'],
  [30, 'lines'],
  [50, 'shapes'],
  [70, 'annotations'],
  [80, 'fibonacci'],
  [85, 'pitchforks'],
  [90, 'gann'],
  [105, 'patterns'],
  [110, 'cycles'],
  [Infinity, 'projection'],
];

// Number, anchors (`+` more, `s` on the screen), property keys: the table of tools of docs/reference/protocol.md.
const TOOL_SPECS =
  '10 2 1.2.3.5.6.7.8.11.12.22,11 2 1.2.3.7.8,12 2 1.2.3.7.8,13 1 1.2.3.5.6.11.12.22,14 1 1.2.3.22,15 1 1.2.3.5.6.11.12,16 1 1.2.3,17 2 1.2.3.5.6,18 2 1.2.3.5.6,19 2 1.2.3,' +
  '20 3 1.2.3.4.7.8.20,21 3 1.2.3.4,22 3 1.2.3.4,23 2 1.2.3.4,30 2 1.2.3.4.5.6.7.8.11.12,31 3 1.2.3.4,32 2 1.2.3.4,33 3 1.2.3.4,34 3 1.2.3.4,35 2+ 1.2.3.4,36 2+ 1.2.3,37 3 1.2.3,' +
  '38 4 1.2.3,39 3 1.2.3.4,40 2+ 1.2.3.4,41 2+ 1.2,50 1 5.6.11.12.13.14,51 1s 5.6.11.12.13.14,52 1 1.5.6.11.12.13.14,53 1s 1.5.6.11.12.13.14,54 1 1.5.6.11.12.13.14,' +
  '55 2 1.5.6.11.12.13.14,56 1 1.5.6.11.12.13.14,57 1 1.5.6,58 2 1.2.3.5.6,59 2 4.5.6.11,60 1 4.5.6.11,61 1 4.5.6.11,62 1 4.5.6.11,63 1 4.5.6.11,64 1 4,65 1 4.6.17,' +
  '70 2 1.2.3.4.7.8.9.10.21.22,71 3 1.2.3.4.7.8.9.10.22,72 3 1.2.3.4.7.8.9.10,73 2 1.2.3.9.10,74 3 1.2.3.9.10,75 2 1.2.3.4.9.10,76 2 1.2.3.4.9.10,77 2 1.2.3.4.9.10,78 2 1.2.3,' +
  '79 3 1.2.3.4.9.10,80 3 1.2.3.4.10,81 3 1.2.3.4.10,82 3 1.2.3.4.10,83 3 1.2.3.4.10,84 3 1.2.3.4.10,85 2 1.2.3.4.9.10,86 2 1.2.3.4.9.10,87 2 1.2.3.4.9.10.25,88 2 1.2.3.4.9.10,' +
  '90 4 1.2.3.4.9,91 4 1.2.3.5.6.9,92 5 1.2.3.4.5.6.9,93 5 1.2.3.4.5.6.9,94 7 1.2.3.5.6.9,95 7 1.2.3.4.5.6.9,96 6 1.2.3.5.6.9,97 4 1.2.3.5.6.9,98 6 1.2.3.5.6.9,99 4 1.2.3.5.6.9,' +
  '100 6 1.2.3.5.6.9,105 2 1.2.3,106 2 1.2.3.4,107 2 1.2.3,110 2 1.5.6.18.19.23.24,111 2 1.5.6.18.19.23.24,112 2 1.4.5.6,113 2 1.4.5.6,114 2 1.4.5.6,115 2 1.4.5.6,' +
  '116 2 1.5.6.18.19,117 3 1.2.3.4.5.6,118 2 1.18.19,119 2+ 1.18.19,120 2 1.4.13.14';

/** Every tool of the core, cursor tools first, in number order: for toolbars. */
export const TOOLS: readonly ToolInfo[] = CORE_TOOLS.map(([number, key]) => {
  const spec = TOOL_SPECS.split(',').find((entry) => entry.startsWith(`${number} `))?.split(' ') ?? ['', '0', ''];
  return {
    key,
    number,
    group: GROUPS.find(([below]) => number < below)![1],
    points: parseInt(spec[1]),
    morePoints: spec[1].includes('+'),
    screen: spec[1].includes('s'),
    style: spec[2] ? spec[2].split('.').map((k) => (STYLE_NAMES[+k - 1] || PROPERTY_NAMES[+k - 1]) as keyof DrawingStyle) : [],
  };
});

/** The name of tool `number`, or the number for a tool this version does not name. */
export const toolName = (number: number): ToolName | number => toolNames.get(number) ?? number;

/** The number of a tool, from its name or its number. */
export function toolOf(tool: unknown): number {
  const number = typeof tool === 'number' ? tool : toolNumbers.get(tool as string);
  if (number === undefined || !Number.isInteger(number) || number < 0 || number > 0xffffffff) {
    throw new Error(`nxaiTick: there is no drawing tool ${show(tool)}; the tools are ${[...toolNumbers.keys()].join(', ')}`);
  }
  return number;
}

/** `0xRRGGBBAA` as `'#rrggbbaa'`. */
const cssColor = (rgba: number): string => '#' + rgba.toString(16).padStart(8, '0');

/** A whole number in `[low, high]`, or an error that names `what`. */
export function whole(value: unknown, low: number, high: number, what: string): number {
  if (typeof value === 'number' && Number.isInteger(value) && value >= low && value <= high) return value;
  throw new Error(`nxaiTick: ${what} ${show(value)} is not a whole number from ${low} to ${high}`);
}

/** Style by name → property list, checked as the core's decoder checks it, so that the core never refuses the buffer. */
export function propertiesOf(style: unknown): [number, PropertyValue][] {
  if (style == null) return [];
  if (typeof style !== 'object' || Array.isArray(style)) throw new Error(`nxaiTick: the style ${show(style)} is not an object such as { lineColor: '#f59e0b' }`);
  const out: [number, PropertyValue][] = [];
  for (const [name, value] of Object.entries(style)) {
    if (value === undefined) continue;
    const key = name ? STYLE_NAMES.indexOf(name) + 1 : 0;
    if (key === 0) throw new Error(`nxaiTick: there is no drawing property ${show(name)}; the properties are ${STYLE_NAMES.filter(Boolean).join(', ')}`);
    const kind = PROPERTY_KINDS[key - 1];
    let wire: PropertyValue;
    if (kind === KIND_COLOR) wire = parseColor(value, name);
    else if (kind === KIND_BOOLEAN) {
      if (typeof value !== 'boolean') throw new Error(`nxaiTick: ${name} ${show(value)} is not true or false`);
      wire = value;
    } else if (kind === KIND_STRING) {
      if (typeof value !== 'string' || encoder.encode(value).length > MAX_TEXT) throw new Error(`nxaiTick: ${name} is not a string of at most ${MAX_TEXT} bytes`);
      wire = value;
    } else if (kind === KIND_LEVELS) wire = levelsOf(value);
    else {
      const names = key === 3 ? DASH_NAMES : key === 12 ? ALIGN_NAMES : undefined;
      const index = names ? names.indexOf(value as string) : -1;
      wire = index >= 0 ? index : (value as number);
      const range = PROPERTY_RANGES[key];
      if (kind === KIND_INTEGER) whole(wire, range[0], range[1], names ? `${name} (${names.join(', ')})` : name);
      else if (typeof wire !== 'number' || !Number.isFinite(wire) || !inRange(key, wire)) {
        const top = range[1] < Infinity ? ` ${range[2] ? 'and at most' : 'to'} ${range[1]}` : '';
        throw new Error(`nxaiTick: ${name} ${show(value)} is not a number ${range[2] ? 'above' : 'from'} ${range[0]}${top}`);
      }
    }
    out.push([key, wire]);
  }
  return out;
}

function levelsOf(value: unknown): Level[] {
  if (!Array.isArray(value) || value.length > MAX_LEVELS) throw new Error(`nxaiTick: levels is not a list of at most ${MAX_LEVELS} levels`);
  return value.map((level, i) => {
    const what = `level ${i}`;
    if (level === null || typeof level !== 'object') throw new Error(`nxaiTick: ${what} is not an object such as { ratio: 0.618, color: '#f59e0b' }`);
    const { ratio, color, visible = true, label } = level as DrawingLevel;
    if (typeof ratio !== 'number' || !Number.isFinite(ratio)) throw new Error(`nxaiTick: ${what} has ratio ${show(ratio)}, not a finite number`);
    if (label !== undefined && (typeof label !== 'string' || encoder.encode(label).length > MAX_TEXT)) {
      throw new Error(`nxaiTick: ${what} has a label that is not a string of at most ${MAX_TEXT} bytes`);
    }
    return { ratio, rgba: parseColor(color, `${what} color`), visible: !!visible, ...(label === undefined ? {} : { label }) };
  });
}

/** A property list → style by name, as the events report it. */
export function styleOf(properties: readonly (readonly [number, PropertyValue])[]): DrawingStyle {
  const style: Record<string, unknown> = {};
  for (const [key, value] of properties) {
    const kind = PROPERTY_KINDS[key - 1];
    style[STYLE_NAMES[key - 1] || PROPERTY_NAMES[key - 1]] =
      kind === KIND_COLOR
        ? cssColor(value as number)
        : key === 3
          ? DASH_NAMES[value as number]
          : key === 12
            ? ALIGN_NAMES[value as number]
            : kind === KIND_LEVELS
              ? (value as Level[]).map(({ ratio, rgba, visible, label }) => ({ ratio, color: cssColor(rgba), visible, ...(label === undefined ? {} : { label }) }))
              : value;
  }
  return style as DrawingStyle;
}

/**
 * The style of a drawing of the JSON that `export` gives → a `DrawingStyle`, as `add`,
 * `update` and the events use it: `{ line_color: '#22c55eff', line_dash: 1 }` gives
 * `{ lineColor: '#22c55eff', lineDash: 'dashed' }`. Keys the core does not name are left out.
 */
export function toStyle(json: Record<string, unknown>): DrawingStyle {
  const style: Record<string, unknown> = {};
  for (const [name, value] of Object.entries(json ?? {})) {
    const key = PROPERTY_NAMES.indexOf(name) + 1;
    if (!STYLE_NAMES[key - 1]) continue;
    style[STYLE_NAMES[key - 1]] = key === 3 ? DASH_NAMES[value as number] : key === 12 ? ALIGN_NAMES[value as number] : value;
  }
  return style as DrawingStyle;
}

/** API anchors → wire anchors, for `tool`. */
export function anchorsOf(anchors: unknown, tool: number): Anchor[] {
  if (!Array.isArray(anchors) || anchors.length > MAX_ANCHORS) throw new Error(`nxaiTick: the anchors are not a list of at most ${MAX_ANCHORS} points`);
  const screen = SCREEN_TOOLS.includes(tool);
  return anchors.map((anchor, i) => {
    const { time, price, x, y } = (anchor ?? {}) as { time?: unknown; price?: unknown; x?: unknown; y?: unknown };
    if (screen) {
      const fraction = (v: unknown): v is number => typeof v === 'number' && v >= 0 && v <= 1;
      if (!fraction(x) || !fraction(y)) throw new Error(`nxaiTick: anchor ${i} is not { x, y } with fractions of the plot from 0 to 1`);
      return { time: Math.round(x * 1e6), price: y };
    }
    if (!(typeof time === 'number' && Number.isSafeInteger(Math.round(time)) && typeof price === 'number' && Number.isFinite(price))) {
      throw new Error(`nxaiTick: anchor ${i} is ${show(JSON.stringify(anchor))}, not { time, price } with a time in milliseconds and a finite price`);
    }
    return { time: Math.round(time), price };
  });
}

/** A wire record → a drawing as the events report it. */
export function drawingOf(record: DrawingRecord): Drawing {
  const screen = SCREEN_TOOLS.includes(record.tool);
  return {
    id: record.id,
    tool: toolName(record.tool),
    pane: record.pane,
    z: record.z,
    locked: !!(record.flags & DRAWING_LOCKED),
    hidden: !!(record.flags & DRAWING_HIDDEN),
    selected: !!(record.flags & DRAWING_SELECTED),
    selectable: !(record.flags & DRAWING_UNSELECTABLE),
    excludeFromExport: !!(record.flags & DRAWING_NO_EXPORT),
    excludeFromUndo: !!(record.flags & DRAWING_NO_UNDO),
    anchors: record.anchors.map(({ time, price }) => (screen ? { x: time / 1e6, y: price } : { time, price })),
    style: styleOf(record.properties),
  };
}

const paneOf = (pane: unknown): number => {
  const id = pane !== null && typeof pane === 'object' ? (pane as { pane?: unknown }).pane : pane ?? 0;
  if (typeof id === 'number' && Number.isInteger(id) && id >= 0 && id < KEEP_PANE) return id;
  throw new Error(`nxaiTick: pane ${show(pane)} is not a pane id, nor a source that is on the chart`);
};

const flagsOf = ({ locked, hidden, selectable, excludeFromExport, excludeFromUndo }: AddOptions): number =>
  (locked ? DRAWING_LOCKED : 0) |
  (hidden ? DRAWING_HIDDEN : 0) |
  (selectable === false ? DRAWING_UNSELECTABLE : 0) |
  (excludeFromExport ? DRAWING_NO_EXPORT : 0) |
  (excludeFromUndo ? DRAWING_NO_UNDO : 0);

/** A key of the keyboard → a Key of the core, or -1 for one it does not take. */
function keyOf(event: KeyboardEvent): number {
  const key = event.key;
  const command = event.ctrlKey || event.metaKey;
  const letter = key.length === 1 ? key.toLowerCase() : '';
  if (key === 'Delete' || key === 'Backspace') return 1;
  if (key === 'Escape') return 2;
  if (key === 'Enter') return 3;
  if (command && letter === 'z') return event.shiftKey ? 5 : 4;
  if (command && letter === 'd') return 6;
  // A modifier alone: the core learns the state, for a drag that shift constrains.
  return key === 'Shift' || key === 'Control' || key === 'Alt' || key === 'Meta' ? 0 : -1;
}

/**
 * The drawings of one chart. The chart calls these methods in the order the caller called
 * `chart.drawings`, once this module is loaded; they check their arguments, report mistakes
 * through `host.error` and queue commands through `host.command`.
 */
export class ChartDrawings {
  /** The tool of each drawing the chart knows of, so that `update` reads its anchors as the tool takes them. */
  private tools = new Map<number, number>();
  private exports = new Map<number, [(json: { version: number; drawings: unknown[] }) => void, (error: Error) => void]>();
  private nextRequest = 1;
  private readonly onKey = (event: KeyboardEvent): void => {
    const key = keyOf(event);
    if (key < 0 || (event.type === 'keyup' && key > 0)) return;
    if (key > 0) event.preventDefault(); // Backspace, Cmd+D and Cmd+Z mean something to the page
    const modifiers =
      (event.shiftKey ? MOD_SHIFT : 0) | (event.ctrlKey ? MOD_CONTROL : 0) | (event.altKey ? MOD_ALT : 0) | (event.metaKey ? MOD_META : 0);
    this.host.command(KEY_LEN, 'Key', (view, at) => writeKey(view, at, key, modifiers));
  };

  constructor(private readonly host: DrawingHost) {
    extraOps[DRAW_PATH] = paintPath;
    const wrapper = host.wrapper;
    // Focusable, so that it gets the keys after a click; without the ring a click would draw.
    if (!(wrapper.tabIndex >= 0)) wrapper.tabIndex = 0;
    wrapper.style.outline = 'none';
    wrapper.addEventListener('keydown', this.onKey);
    wrapper.addEventListener('keyup', this.onKey);
  }

  /**
   * A call of `chart.drawings` (`id` undefined) or of the handle of drawing `id`, by the name
   * of its method. `add` comes with the id the chart gave it.
   */
  run(method: string, id: number | undefined, args: unknown[]): void {
    if (method === 'add') this.add(id!, ...(args as [unknown, unknown, unknown, AddOptions?]));
    else if (id !== undefined) this.call(id, method, args);
    else (this as unknown as Record<string, (...a: unknown[]) => void>)[method](...args);
  }

  setTool(tool: unknown, options?: { stay?: unknown }): void {
    this.guard(() => {
      const number = toolOf(tool);
      const flags = options?.stay ? TOOL_STAYS : 0;
      this.host.command(SET_TOOL_LEN, 'SetTool', (view, at) => writeSetTool(view, at, number, flags));
    });
  }

  add(id: number, tool: unknown, anchors: unknown, style: unknown, options: AddOptions = {}): void {
    this.guard(() => {
      const number = toolOf(tool);
      whole(id, 1, 0x7fffffff, 'drawing id');
      const record: DrawingRecord = {
        id,
        tool: number,
        pane: paneOf(options.pane),
        flags: flagsOf(options),
        z: options.z === undefined ? 0 : whole(options.z, -0x80000000, 0x7fffffff, 'z'),
        anchors: anchorsOf(anchors, number),
        properties: propertiesOf(style),
      };
      this.tools.set(id, number);
      this.host.command(addDrawingLength(record), 'AddDrawing', (view, at) => writeAddDrawing(view, at, record));
    });
  }

  /** A method of the handle of drawing `id`. */
  call(id: number, method: string, args: unknown[]): void {
    this.guard(() => {
      whole(id, 1, ALL_DRAWINGS - 1, 'drawing id');
      const [a, b] = args;
      if (method === 'update') {
        // A drawing the chart has not heard of yet (one the core has not reported) is read by
        // the shape of its first anchor.
        const tool = this.tools.get(id) ?? ((a as { x?: unknown }[] | null)?.[0]?.x !== undefined ? SCREEN_TOOLS[0] : 0);
        const anchors = a == null ? [] : anchorsOf(a, tool);
        const properties = propertiesOf(b);
        this.host.command(updateDrawingLength(anchors.length, properties), 'UpdateDrawing', (view, at) =>
          writeUpdateDrawing(view, at, id, KEEP_PANE, anchors, properties),
        );
      } else if (method === 'remove') {
        this.host.command(REMOVE_DRAWING_LEN, 'RemoveDrawing', (view, at) => writeRemoveDrawing(view, at, id));
      } else if (method === 'toFront' || method === 'toBack') {
        const op = method === 'toFront' ? 0 : 1;
        this.host.command(REORDER_DRAWING_LEN, 'ReorderDrawing', (view, at) => writeReorderDrawing(view, at, id, op));
      } else {
        const mask = method === 'lock' ? DRAWING_LOCKED : method === 'hide' ? DRAWING_HIDDEN : DRAWING_SELECTED;
        const values = method === 'select' || a === undefined || a ? mask : 0;
        this.host.command(SET_DRAWING_FLAGS_LEN, 'SetDrawingFlags', (view, at) => writeSetDrawingFlags(view, at, id, mask, values));
      }
    });
  }

  remove(id: unknown): void {
    this.call(id as number, 'remove', []);
  }

  clear(): void {
    this.host.command(REMOVE_DRAWING_LEN, 'RemoveDrawing', (view, at) => writeRemoveDrawing(view, at, ALL_DRAWINGS));
  }

  undo(): void {
    this.host.command(UNDO_LEN, 'Undo', writeUndo);
  }

  redo(): void {
    this.host.command(REDO_LEN, 'Redo', writeRedo);
  }

  setMagnet(mode: unknown): void {
    this.guard(() => {
      const value = MAGNETS.indexOf(mode as string);
      if (value < 0) throw new Error(`nxaiTick: magnet ${show(mode)} is not one of ${MAGNETS.join(', ')}`);
      this.host.command(SET_MAGNET_LEN, 'SetMagnet', (view, at) => writeSetMagnet(view, at, value));
    });
  }

  /** Asks for the JSON; `resolve` gets it parsed with the events of the frame that answers. */
  export(resolve: (json: { version: number; drawings: unknown[] }) => void, reject: (error: Error) => void): void {
    const request = this.nextRequest++;
    this.exports.set(request, [resolve, reject]);
    this.host.command(EXPORT_DRAWINGS_LEN, 'ExportDrawings', (view, at) => writeExportDrawings(view, at, request));
  }

  import(json: unknown, options?: { replace?: unknown }): void {
    this.guard(() => {
      const text = typeof json === 'string' ? json : json !== null && typeof json === 'object' ? JSON.stringify(json) : undefined;
      if (text === undefined) throw new Error(`nxaiTick: import needs the document that export gave, as an object or a string, not ${show(json)}`);
      const bytes = encoder.encode(text);
      const flags = options?.replace ? IMPORT_REPLACE : 0;
      this.host.command(importDrawingsLength(bytes.length), 'ImportDrawings', (view, at) => writeImportDrawings(view, at, flags, bytes));
    });
  }

  setDefaults(tool: unknown, style: unknown): void {
    this.guard(() => {
      const number = toolOf(tool);
      const properties = propertiesOf(style);
      this.host.command(setToolDefaultsLength(properties), 'SetToolDefaults', (view, at) => writeSetToolDefaults(view, at, number, properties));
    });
  }

  /**
   * An event of the core that the chart does not know. A drawing event is read now, while
   * its bytes are there, and reported after the frame, so that a handler may call the chart.
   */
  event(tag: number, view: DataView, payload: number, payloadLen: number, at: number): void {
    const later = (name: string, value: unknown, fallback?: () => void): void =>
      queueMicrotask(() => {
        if (!this.host.emit(name, value)) fallback?.();
      });
    readDrawingEvent(tag, view, payload, payloadLen, at, {
      drawing: (record, created) => {
        this.tools.set(record.id, record.tool);
        this.host.seen(record.id);
        later(created ? 'drawing:created' : 'drawing:changed', drawingOf(record));
      },
      removed: (id) => {
        this.tools.delete(id);
        later('drawing:removed', { id });
      },
      selection: (id) => later('selection', { id: id || null }),
      tool: (tool, flags) => later('tool', { tool: toolName(tool), stay: flags === TOOL_STAYS }),
      exported: (request, json) => {
        const pending = this.exports.get(request);
        this.exports.delete(request);
        if (!pending) return;
        let document: { version: number; drawings: unknown[] };
        try {
          document = JSON.parse(json);
        } catch (error) {
          return pending[1](error as Error);
        }
        queueMicrotask(() => pending[0](document));
      },
      rejected: (id, code) => {
        const rejection: DrawingRejection = { id, code, reason: REJECT_NAMES[code] };
        later('drawing:rejected', rejection, () =>
          this.host.error(Object.assign(new Error(`nxaiTick: drawing ${id} was refused: ${rejection.reason}`), rejection)),
        );
      },
    });
  }

  /** The chart is destroyed: the keys are let go, and exports that wait are refused. */
  destroy(): void {
    this.host.wrapper.removeEventListener('keydown', this.onKey);
    this.host.wrapper.removeEventListener('keyup', this.onKey);
    for (const [, reject] of this.exports.values()) reject(new Error('nxaiTick: the chart was destroyed before the export came'));
    this.exports.clear();
  }

  /** Runs `action`, and reports what it throws instead of throwing. */
  private guard(action: () => void): void {
    try {
      action();
    } catch (error) {
      this.host.error(error instanceof Error ? error : new Error(String(error)));
    }
  }
}

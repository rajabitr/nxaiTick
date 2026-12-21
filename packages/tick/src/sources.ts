// Wire format v0: the commands of panes, price scales, sources and style (0x0011 to 0x001C).
// The specification is docs/reference/protocol.md. They live apart from protocol.ts because
// the chart loads them only when it first uses a pane, a scale mode, an indicator, a compare
// series or a style; SetChartType is in protocol.ts.
//
// Every writer writes one whole command at `offset`, every byte of it, and returns the
// number of bytes written. None of them validates: the core does, and answers "bad payload".

import {
  type Bars,
  HEADER_LEN,
  barCount,
  pad8,
  writeBarsAt,
  writeHeader,
  writeInt64,
} from './protocol.js';

export const CMD_ADD_PANE = 0x0011;
export const CMD_REMOVE_PANE = 0x0012;
export const CMD_SET_PANE_WEIGHTS = 0x0013;
export const CMD_SET_SCALE_MODE = 0x0014;
export const CMD_ADD_INDICATOR = 0x0015;
export const CMD_SET_INDICATOR_PARAMS = 0x0016;
export const CMD_REMOVE_SOURCE = 0x0017;
export const CMD_SET_PLOT_STYLE = 0x0018;
export const CMD_ADD_CUSTOM_SOURCE = 0x0019;
export const CMD_SET_PLOT_DATA = 0x001a;
export const CMD_ADD_COMPARE = 0x001b;
export const CMD_SET_STYLE = 0x001c;

/** The pane every engine has, and the `pane_id` that lets the core choose one. */
export const MAIN_PANE = 0;
export const DEFAULT_PANE = 0xffffffff;

/** `side` of a price scale. */
export const SIDE_RIGHT = 0;
export const SIDE_LEFT = 1;

/** Bit 0 of the `flags` of a SetPlotStyle: the plot is not drawn but stays in the legend. */
export const PLOT_FLAG_HIDDEN = 1;

export { CMD_SET_CHART_TYPE, DRAW_POLYGON, DRAW_POLYLINE, EVENT_SOURCE_ERROR, SET_CHART_TYPE_LEN, SET_CHART_TYPE_PARAMS_LEN, writeSetChartType } from './protocol.js';

export const ADD_PANE_LEN = HEADER_LEN + 8;
export const REMOVE_PANE_LEN = HEADER_LEN + 8;
export const SET_SCALE_MODE_LEN = HEADER_LEN + 16;
export const REMOVE_SOURCE_LEN = HEADER_LEN + 8;
export const SET_PLOT_STYLE_LEN = HEADER_LEN + 24;
export const SET_STYLE_LEN = HEADER_LEN + 8;

/** `mode` of a SetScaleMode. */
export const SCALE_NORMAL = 0;
export const SCALE_LOG = 1;
export const SCALE_PERCENT = 2;
export const SCALE_INDEXED = 3;

/** `kind` of a plot of an AddCustomSource. */
export const PLOT_LINE = 0;
export const PLOT_STEP_LINE = 1;
export const PLOT_HISTOGRAM = 2;
export const PLOT_COLUMNS = 3;
export const PLOT_DOTS = 4;
export const PLOT_LEVEL = 5;
export const PLOT_HIDDEN = 6;

/** `code` of a SourceError. */
export const SOURCE_UNKNOWN_KIND = 1;
export const SOURCE_TOO_MANY = 2;
export const SOURCE_NOT_FINITE = 3;
export const SOURCE_OUT_OF_RANGE = 4;
export const SOURCE_NOT_INTEGER = 5;
export const SOURCE_INVALID = 6;

/** The size in bytes of a SetPaneWeights command with `count` pairs. */
export const setPaneWeightsLength = (count: number): number => HEADER_LEN + 8 + 8 * count;
/** The size in bytes of an AddIndicator command with `count` parameters. */
export const addIndicatorLength = (count: number): number => HEADER_LEN + 24 + 8 * count;
/** The size in bytes of a SetIndicatorParams command with `count` parameters. */
export const setIndicatorParamsLength = (count: number): number => HEADER_LEN + 8 + 8 * count;
/** The size in bytes of an AddCustomSource with `plots` plots and a name of `nameLen` bytes. */
export const addCustomSourceLength = (plots: number, nameLen: number): number => HEADER_LEN + 24 + 8 * plots + pad8(nameLen);
/** The size in bytes of a SetPlotData command with `count` values. */
export const setPlotDataLength = (count: number): number => HEADER_LEN + 16 + 8 * count;
/** The size in bytes of an AddCompare command with `count` bars and a name of `nameLen` bytes. */
export const addCompareLength = (count: number, nameLen: number): number => HEADER_LEN + 24 + 48 * count + pad8(nameLen);

/** Writes `bytes` and zero padding up to a multiple of 8 at `offset`. */
function writeString(view: DataView, offset: number, bytes: Uint8Array): void {
  const room = new Uint8Array(view.buffer, view.byteOffset + offset, pad8(bytes.length));
  room.fill(0);
  room.set(bytes);
}

/** Writes an AddPane command: `pane_id u32, weight f32`. */
export function writeAddPane(view: DataView, offset: number, paneId: number, weight: number): number {
  writeHeader(view, offset, CMD_ADD_PANE, 8);
  view.setUint32(offset + 8, paneId, true);
  view.setFloat32(offset + 12, weight, true);
  return ADD_PANE_LEN;
}

/** Writes a RemovePane command: `pane_id u32, reserved u32`. */
export function writeRemovePane(view: DataView, offset: number, paneId: number): number {
  writeHeader(view, offset, CMD_REMOVE_PANE, 8);
  view.setUint32(offset + 8, paneId, true);
  view.setUint32(offset + 12, 0, true);
  return REMOVE_PANE_LEN;
}

/** Writes a SetPaneWeights command. `pairs` is a flat list `[pane_id, weight, …]`. */
export function writeSetPaneWeights(view: DataView, offset: number, pairs: ArrayLike<number>): number {
  const count = pairs.length >> 1;
  writeHeader(view, offset, CMD_SET_PANE_WEIGHTS, 8 + 8 * count);
  view.setUint32(offset + 8, count, true);
  view.setUint32(offset + 12, 0, true);
  for (let i = 0; i < count; i++) {
    view.setUint32(offset + 16 + 8 * i, pairs[2 * i], true);
    view.setFloat32(offset + 20 + 8 * i, pairs[2 * i + 1], true);
  }
  return setPaneWeightsLength(count);
}

/** Writes a SetScaleMode command: `pane_id u32, side u32, mode u32, reserved u32`. */
export function writeSetScaleMode(view: DataView, offset: number, paneId: number, side: number, mode: number): number {
  writeHeader(view, offset, CMD_SET_SCALE_MODE, 16);
  view.setUint32(offset + 8, paneId, true);
  view.setUint32(offset + 12, side, true);
  view.setUint32(offset + 16, mode, true);
  view.setUint32(offset + 20, 0, true);
  return SET_SCALE_MODE_LEN;
}

/**
 * Writes an AddIndicator command: `id u32, kind u32, pane_id u32, side u32, param_count u32,
 * reserved u32`, then the parameters as f64.
 */
export function writeAddIndicator(
  view: DataView,
  offset: number,
  id: number,
  kind: number,
  paneId: number,
  side: number,
  params: ArrayLike<number>,
): number {
  const count = params.length;
  writeHeader(view, offset, CMD_ADD_INDICATOR, 24 + 8 * count);
  view.setUint32(offset + 8, id, true);
  view.setUint32(offset + 12, kind, true);
  view.setUint32(offset + 16, paneId, true);
  view.setUint32(offset + 20, side, true);
  view.setUint32(offset + 24, count, true);
  view.setUint32(offset + 28, 0, true);
  for (let i = 0; i < count; i++) view.setFloat64(offset + 32 + 8 * i, params[i], true);
  return addIndicatorLength(count);
}

/** Writes a SetIndicatorParams command: `id u32, param_count u32`, then the parameters. */
export function writeSetIndicatorParams(view: DataView, offset: number, id: number, params: ArrayLike<number>): number {
  const count = params.length;
  writeHeader(view, offset, CMD_SET_INDICATOR_PARAMS, 8 + 8 * count);
  view.setUint32(offset + 8, id, true);
  view.setUint32(offset + 12, count, true);
  for (let i = 0; i < count; i++) view.setFloat64(offset + 16 + 8 * i, params[i], true);
  return setIndicatorParamsLength(count);
}

/** Writes a RemoveSource command: `id u32, reserved u32`. */
export function writeRemoveSource(view: DataView, offset: number, id: number): number {
  writeHeader(view, offset, CMD_REMOVE_SOURCE, 8);
  view.setUint32(offset + 8, id, true);
  view.setUint32(offset + 12, 0, true);
  return REMOVE_SOURCE_LEN;
}

/** Writes a SetPlotStyle command: `id u32, plot u32, rgba u32, width f32, dash u32, flags u32`. */
export function writeSetPlotStyle(
  view: DataView,
  offset: number,
  id: number,
  plot: number,
  rgba: number,
  width: number,
  dash: number,
  flags: number,
): number {
  writeHeader(view, offset, CMD_SET_PLOT_STYLE, 24);
  view.setUint32(offset + 8, id, true);
  view.setUint32(offset + 12, plot, true);
  view.setUint32(offset + 16, rgba, true);
  view.setFloat32(offset + 20, width, true);
  view.setUint32(offset + 24, dash, true);
  view.setUint32(offset + 28, flags, true);
  return SET_PLOT_STYLE_LEN;
}

/**
 * Writes an AddCustomSource command: `id u32, pane_id u32, side u32, plot_count u32,
 * name_len u32, reserved u32`, then per plot `kind u32, rgba u32`, then the name as UTF-8
 * padded to a multiple of 8. `plots` is a flat list `[kind, rgba, …]`.
 */
export function writeAddCustomSource(
  view: DataView,
  offset: number,
  id: number,
  paneId: number,
  side: number,
  plots: ArrayLike<number>,
  name: Uint8Array,
): number {
  const count = plots.length >> 1;
  writeHeader(view, offset, CMD_ADD_CUSTOM_SOURCE, 24 + 8 * count + pad8(name.length));
  view.setUint32(offset + 8, id, true);
  view.setUint32(offset + 12, paneId, true);
  view.setUint32(offset + 16, side, true);
  view.setUint32(offset + 20, count, true);
  view.setUint32(offset + 24, name.length, true);
  view.setUint32(offset + 28, 0, true);
  for (let i = 0; i < 2 * count; i++) view.setUint32(offset + 32 + 4 * i, plots[i], true);
  writeString(view, offset + 32 + 8 * count, name);
  return addCustomSourceLength(count, name.length);
}

/**
 * Writes a SetPlotData command: `id u32, plot u32, start_index i32, count u32`, then the
 * values as f64. NaN is a missing value.
 */
export function writeSetPlotData(
  view: DataView,
  offset: number,
  id: number,
  plot: number,
  start: number,
  values: ArrayLike<number>,
): number {
  const count = values.length;
  writeHeader(view, offset, CMD_SET_PLOT_DATA, 16 + 8 * count);
  view.setUint32(offset + 8, id, true);
  view.setUint32(offset + 12, plot, true);
  view.setInt32(offset + 16, start, true);
  view.setUint32(offset + 20, count, true);
  for (let i = 0; i < count; i++) view.setFloat64(offset + 24 + 8 * i, values[i], true);
  return setPlotDataLength(count);
}

/**
 * Writes an AddCompare command: `id u32, rgba u32, interval_ms i64, count u32, name_len u32`,
 * then the bars, 48 bytes each as in SetBars, then the name as UTF-8 padded to a multiple of 8.
 */
export function writeAddCompare(
  view: DataView,
  offset: number,
  id: number,
  rgba: number,
  intervalMs: number,
  bars: Bars,
  name: Uint8Array,
): number {
  const count = barCount(bars);
  writeHeader(view, offset, CMD_ADD_COMPARE, 24 + 48 * count + pad8(name.length));
  view.setUint32(offset + 8, id, true);
  view.setUint32(offset + 12, rgba, true);
  writeInt64(view, offset + 16, intervalMs);
  view.setUint32(offset + 24, count, true);
  view.setUint32(offset + 28, name.length, true);
  writeBarsAt(view, offset + 32, bars, count);
  writeString(view, offset + 32 + 48 * count, name);
  return addCompareLength(count, name.length);
}

/** Writes a SetStyle command at `offset`: `key u32, rgba u32`. Returns `SET_STYLE_LEN`. */
export function writeSetStyle(view: DataView, offset: number, key: number, rgba: number): number {
  writeHeader(view, offset, CMD_SET_STYLE, 8);
  view.setUint32(offset + 8, key, true);
  view.setUint32(offset + 12, rgba, true);
  return SET_STYLE_LEN;
}

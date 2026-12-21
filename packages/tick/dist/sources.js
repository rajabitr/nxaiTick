import { HEADER_LEN, barCount, pad8, writeBarsAt, writeHeader, writeInt64, } from './protocol.js';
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
export const MAIN_PANE = 0;
export const DEFAULT_PANE = 0xffffffff;
export const SIDE_RIGHT = 0;
export const SIDE_LEFT = 1;
export const PLOT_FLAG_HIDDEN = 1;
export { CMD_SET_CHART_TYPE, DRAW_POLYGON, DRAW_POLYLINE, EVENT_SOURCE_ERROR, SET_CHART_TYPE_LEN, SET_CHART_TYPE_PARAMS_LEN, writeSetChartType } from './protocol.js';
export const ADD_PANE_LEN = HEADER_LEN + 8;
export const REMOVE_PANE_LEN = HEADER_LEN + 8;
export const SET_SCALE_MODE_LEN = HEADER_LEN + 16;
export const REMOVE_SOURCE_LEN = HEADER_LEN + 8;
export const SET_PLOT_STYLE_LEN = HEADER_LEN + 24;
export const SET_STYLE_LEN = HEADER_LEN + 8;
export const SCALE_NORMAL = 0;
export const SCALE_LOG = 1;
export const SCALE_PERCENT = 2;
export const SCALE_INDEXED = 3;
export const PLOT_LINE = 0;
export const PLOT_STEP_LINE = 1;
export const PLOT_HISTOGRAM = 2;
export const PLOT_COLUMNS = 3;
export const PLOT_DOTS = 4;
export const PLOT_LEVEL = 5;
export const PLOT_HIDDEN = 6;
export const SOURCE_UNKNOWN_KIND = 1;
export const SOURCE_TOO_MANY = 2;
export const SOURCE_NOT_FINITE = 3;
export const SOURCE_OUT_OF_RANGE = 4;
export const SOURCE_NOT_INTEGER = 5;
export const SOURCE_INVALID = 6;
export const setPaneWeightsLength = (count) => HEADER_LEN + 8 + 8 * count;
export const addIndicatorLength = (count) => HEADER_LEN + 24 + 8 * count;
export const setIndicatorParamsLength = (count) => HEADER_LEN + 8 + 8 * count;
export const addCustomSourceLength = (plots, nameLen) => HEADER_LEN + 24 + 8 * plots + pad8(nameLen);
export const setPlotDataLength = (count) => HEADER_LEN + 16 + 8 * count;
export const addCompareLength = (count, nameLen) => HEADER_LEN + 24 + 48 * count + pad8(nameLen);
function writeString(view, offset, bytes) {
    const room = new Uint8Array(view.buffer, view.byteOffset + offset, pad8(bytes.length));
    room.fill(0);
    room.set(bytes);
}
export function writeAddPane(view, offset, paneId, weight) {
    writeHeader(view, offset, CMD_ADD_PANE, 8);
    view.setUint32(offset + 8, paneId, true);
    view.setFloat32(offset + 12, weight, true);
    return ADD_PANE_LEN;
}
export function writeRemovePane(view, offset, paneId) {
    writeHeader(view, offset, CMD_REMOVE_PANE, 8);
    view.setUint32(offset + 8, paneId, true);
    view.setUint32(offset + 12, 0, true);
    return REMOVE_PANE_LEN;
}
export function writeSetPaneWeights(view, offset, pairs) {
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
export function writeSetScaleMode(view, offset, paneId, side, mode) {
    writeHeader(view, offset, CMD_SET_SCALE_MODE, 16);
    view.setUint32(offset + 8, paneId, true);
    view.setUint32(offset + 12, side, true);
    view.setUint32(offset + 16, mode, true);
    view.setUint32(offset + 20, 0, true);
    return SET_SCALE_MODE_LEN;
}
export function writeAddIndicator(view, offset, id, kind, paneId, side, params) {
    const count = params.length;
    writeHeader(view, offset, CMD_ADD_INDICATOR, 24 + 8 * count);
    view.setUint32(offset + 8, id, true);
    view.setUint32(offset + 12, kind, true);
    view.setUint32(offset + 16, paneId, true);
    view.setUint32(offset + 20, side, true);
    view.setUint32(offset + 24, count, true);
    view.setUint32(offset + 28, 0, true);
    for (let i = 0; i < count; i++)
        view.setFloat64(offset + 32 + 8 * i, params[i], true);
    return addIndicatorLength(count);
}
export function writeSetIndicatorParams(view, offset, id, params) {
    const count = params.length;
    writeHeader(view, offset, CMD_SET_INDICATOR_PARAMS, 8 + 8 * count);
    view.setUint32(offset + 8, id, true);
    view.setUint32(offset + 12, count, true);
    for (let i = 0; i < count; i++)
        view.setFloat64(offset + 16 + 8 * i, params[i], true);
    return setIndicatorParamsLength(count);
}
export function writeRemoveSource(view, offset, id) {
    writeHeader(view, offset, CMD_REMOVE_SOURCE, 8);
    view.setUint32(offset + 8, id, true);
    view.setUint32(offset + 12, 0, true);
    return REMOVE_SOURCE_LEN;
}
export function writeSetPlotStyle(view, offset, id, plot, rgba, width, dash, flags) {
    writeHeader(view, offset, CMD_SET_PLOT_STYLE, 24);
    view.setUint32(offset + 8, id, true);
    view.setUint32(offset + 12, plot, true);
    view.setUint32(offset + 16, rgba, true);
    view.setFloat32(offset + 20, width, true);
    view.setUint32(offset + 24, dash, true);
    view.setUint32(offset + 28, flags, true);
    return SET_PLOT_STYLE_LEN;
}
export function writeAddCustomSource(view, offset, id, paneId, side, plots, name) {
    const count = plots.length >> 1;
    writeHeader(view, offset, CMD_ADD_CUSTOM_SOURCE, 24 + 8 * count + pad8(name.length));
    view.setUint32(offset + 8, id, true);
    view.setUint32(offset + 12, paneId, true);
    view.setUint32(offset + 16, side, true);
    view.setUint32(offset + 20, count, true);
    view.setUint32(offset + 24, name.length, true);
    view.setUint32(offset + 28, 0, true);
    for (let i = 0; i < 2 * count; i++)
        view.setUint32(offset + 32 + 4 * i, plots[i], true);
    writeString(view, offset + 32 + 8 * count, name);
    return addCustomSourceLength(count, name.length);
}
export function writeSetPlotData(view, offset, id, plot, start, values) {
    const count = values.length;
    writeHeader(view, offset, CMD_SET_PLOT_DATA, 16 + 8 * count);
    view.setUint32(offset + 8, id, true);
    view.setUint32(offset + 12, plot, true);
    view.setInt32(offset + 16, start, true);
    view.setUint32(offset + 20, count, true);
    for (let i = 0; i < count; i++)
        view.setFloat64(offset + 24 + 8 * i, values[i], true);
    return setPlotDataLength(count);
}
export function writeAddCompare(view, offset, id, rgba, intervalMs, bars, name) {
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
export function writeSetStyle(view, offset, key, rgba) {
    writeHeader(view, offset, CMD_SET_STYLE, 8);
    view.setUint32(offset + 8, key, true);
    view.setUint32(offset + 12, rgba, true);
    return SET_STYLE_LEN;
}

import { parseColor, show } from './color.js';
export const typeError = (message) => new TypeError(`nxaiTick: ${message}`);
export const rangeError = (message) => new RangeError(`nxaiTick: ${message}`);
export function oneOf(names, value, what) {
    const index = names.indexOf(value);
    if (index < 0)
        throw rangeError(`${what} ${show(value)} is not one of ${names.join(', ')}`);
    return index;
}
export function numberOf(value, what) {
    if (typeof value === 'number' && Number.isFinite(value))
        return value;
    throw typeError(`${what} ${show(value)} is not a finite number`);
}
export const SIDES = ['right', 'left'];
export const MODES = ['normal', 'log', 'percent', 'indexed'];
export const DASHES = ['solid', 'dashed', 'dotted'];
export const STYLE_KEYS = 'background,grid,text,border,up,down,volumeUp,volumeDown,crosshair,crosshairLabel,crosshairText,lastPriceText,title,notice,line,area,baselineUp,baselineDown,level'.split(',');
export const TRADING_KEYS = ['buy', 'sell', 'profit', 'loss'];
export function weightOf(weight) {
    if (numberOf(weight, 'pane weight') > 0)
        return weight;
    throw rangeError(`pane weight ${show(weight)} is not a number above 0`);
}
export function paneRef(ref) {
    if (!(Number.isInteger(ref) && ref >= 0) && typeof ref?.id !== 'number') {
        throw typeError(`pane ${show(ref)} is not a pane id nor an indicator`);
    }
}
export function priceRange(range) {
    if (range === null || typeof range !== 'object')
        throw typeError(`a price range is { from, to }, two different finite numbers, not ${show(range)}`);
    const { from, to } = range;
    const what = `a price range is { from, to }, two different finite numbers, not ${show(from)} and ${show(to)}`;
    if (typeof from !== 'number' || typeof to !== 'number')
        throw typeError(what);
    if (!(Number.isFinite(from) && Number.isFinite(to) && from !== to))
        throw rangeError(what);
    return [from, to];
}
export function plotStyle(values) {
    if (values === null || typeof values !== 'object')
        throw typeError(`a plot style is an object such as { color, width }, not ${show(values)}`);
    const { color, width, dash, hidden } = values;
    if (width !== undefined && !(numberOf(width, 'plot width') > 0 && width <= 16)) {
        throw rangeError(`plot width ${show(width)} is not a number above 0 and at most 16`);
    }
    return {
        rgba: color === undefined ? undefined : parseColor(color, 'plot color'),
        width: width,
        dash: dash === undefined ? undefined : oneOf(DASHES, dash, 'dash'),
        hidden: hidden === undefined ? undefined : !!hidden,
    };
}
export function stylePairs(colors) {
    if (colors === null || typeof colors !== 'object')
        throw typeError(`setStyle takes colors by name, not ${show(colors)}`);
    const pairs = [];
    for (const [name, color] of Object.entries(colors)) {
        if (color === undefined)
            continue;
        if (name === 'plots') {
            if (!Array.isArray(color))
                throw typeError(`plots ${show(color)} is not a list of colors`);
            if (color.length > 8)
                throw rangeError(`${color.length} plot colors are more than the 8 there are`);
            color.forEach((plot, k) => pairs.push(19 + k, parseColor(plot, `plot color ${k}`)));
        }
        else {
            const trading = TRADING_KEYS.indexOf(name);
            pairs.push(trading >= 0 ? 27 + trading : oneOf(STYLE_KEYS, name, 'style'), parseColor(color, name));
        }
    }
    return pairs;
}

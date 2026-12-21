import { MODES, rangeError, typeError } from './checks.js';
import { show } from './color.js';
export const LAYOUT_VERSION = 1;
const scaleOf = ({ mode, auto, from, to }) => (auto ? { mode, auto } : { mode, auto, from, to });
export function makeLayout(parts) {
    const layout = { version: LAYOUT_VERSION };
    if (parts.symbol !== undefined)
        layout.symbol = parts.symbol;
    layout.interval = parts.interval;
    layout.type = parts.type;
    if (parts.typeOptions !== undefined)
        layout.typeOptions = JSON.parse(JSON.stringify(parts.typeOptions));
    if (parts.timeZone !== undefined)
        layout.timeZone = parts.timeZone;
    Object.assign(layout, {
        theme: parts.theme,
        calendar: parts.calendar,
        priceAxis: parts.priceAxis,
        precision: parts.precision,
        panes: parts.panes.map((pane) => ({ id: pane.id, weight: pane.weight, right: scaleOf(pane.right), left: scaleOf(pane.left) })),
        indicators: parts.indicators,
        drawings: parts.drawings,
    });
    return layout;
}
export function readLayout(json) {
    let value = json;
    if (typeof json === 'string') {
        try {
            value = JSON.parse(json);
        }
        catch (error) {
            throw typeError(`the layout is not JSON: ${error.message}`);
        }
    }
    const fail = (what) => {
        throw typeError(`the layout's ${what}`);
    };
    if (value === null || typeof value !== 'object' || Array.isArray(value))
        throw typeError(`a layout is an object that saveLayout gave, not ${show(value)}`);
    const layout = value;
    if (layout.version !== LAYOUT_VERSION) {
        throw rangeError(`layout version ${show(layout.version)} is not one this chart reads; it reads version ${LAYOUT_VERSION}`);
    }
    const text = (key, optional = false) => {
        if (!(typeof layout[key] === 'string' || (optional && layout[key] === undefined)))
            fail(`${key} ${show(layout[key])} is not a string`);
    };
    const oneOf = (key, names) => {
        if (!names.includes(layout[key]))
            fail(`${key} ${show(layout[key])} is not one of ${names.join(', ')}`);
    };
    text('symbol', true);
    text('interval');
    text('type');
    text('timeZone', true);
    if (layout.typeOptions !== undefined && (layout.typeOptions === null || typeof layout.typeOptions !== 'object'))
        fail('typeOptions is not an object');
    oneOf('theme', ['dark', 'light']);
    oneOf('calendar', ['gregorian', 'jalali']);
    oneOf('priceAxis', ['right', 'left']);
    const precision = layout.precision;
    if (!(precision === 'auto' || (Number.isInteger(precision) && precision >= 0 && precision <= 12)))
        fail(`precision ${show(precision)} is not 'auto' nor a whole number from 0 to 12`);
    const panes = layout.panes;
    if (!Array.isArray(panes) || panes.length < 1 || panes[0]?.id !== 0)
        fail('panes are not a list that starts with the main pane, id 0');
    const ids = new Set();
    for (const pane of panes) {
        const where = `pane ${show(pane?.id)}`;
        if (!Number.isInteger(pane?.id) || pane.id < 0 || pane.id > 0xfffffffe || ids.has(pane.id))
            fail(`${where} has no id of its own`);
        ids.add(pane.id);
        if (!(typeof pane.weight === 'number' && pane.weight > 0 && pane.weight < Infinity))
            fail(`${where} weight ${show(pane.weight)} is not a number above 0`);
        for (const side of ['right', 'left']) {
            const scale = pane[side];
            if (!MODES.includes(scale?.mode) || typeof scale.auto !== 'boolean')
                fail(`${where} ${side} scale is not { mode, auto }`);
            if (!scale.auto && !(Number.isFinite(scale.from) && Number.isFinite(scale.to) && scale.from !== scale.to)) {
                fail(`${where} ${side} scale is manual without a range of two different finite numbers`);
            }
        }
    }
    const indicators = layout.indicators;
    if (!Array.isArray(indicators))
        fail('indicators are not a list');
    for (const source of indicators) {
        const where = `indicator ${show(source?.id)}`;
        if (!Number.isInteger(source?.id) || source.id < 1 || source.id > 0xfffffffe)
            fail(`${where} has no id from 1 up`);
        if (typeof source.name !== 'string')
            fail(`${where} has no name`);
        if (!ids.has(source.pane))
            fail(`${where} is in pane ${show(source.pane)}, which the layout does not have`);
        if (source.side !== 'right' && source.side !== 'left')
            fail(`${where} side ${show(source.side)} is not right nor left`);
        for (const key of ['params', 'styles']) {
            if (source[key] === null || typeof source[key] !== 'object')
                fail(`${where} ${key} are not an object`);
        }
        if (source.name === 'compare' && typeof source.symbol !== 'string')
            fail(`${where} is a compare series without a symbol`);
    }
    const drawings = layout.drawings;
    if (drawings === null || typeof drawings !== 'object' || !Array.isArray(drawings.drawings))
        fail('drawings are not what drawings.export() gives');
    return layout;
}

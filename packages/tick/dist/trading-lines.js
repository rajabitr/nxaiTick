import { numberOf, rangeError, typeError } from './checks.js';
import { parseColor, show } from './color.js';
export const ORDER_DRAGGABLE = 1;
export const ORDER_CANCELLABLE = 2;
export const ORDER_PRICE2 = 4;
export const ORDER_STYLED = 8;
export const ORDER_FROM_SINCE = 1;
export const POSITION_STOP = 1;
export const POSITION_TARGET = 2;
export const POSITION_STOP_DRAGGABLE = 4;
export const POSITION_TARGET_DRAGGABLE = 8;
export const POSITION_CLOSABLE = 16;
export const MAX_TEXT = 64;
export const MAX_LINES = 1024;
export const MAX_TRADES = 100_000;
export const ALWAYS = -9223372036854775808;
const SIDES = ['buy', 'sell'];
const KINDS = ['limit', 'stop', 'stop-limit', 'market', 'take-profit'];
const LINE_STYLES = ['solid', 'dashed', 'dotted'];
const encoder = new TextEncoder();
let warnedQuantity = false;
const finite = numberOf;
export const lineId = (value, what) => {
    if (Number.isInteger(value) && value >= 1 && value <= 0xfffffffe)
        return value;
    throw (Number.isInteger(value) ? rangeError : typeError)(`${what} id ${show(value)} is not a whole number from 1 to 4294967294`);
};
function text(value, what) {
    const bytes = typeof value === 'string' ? encoder.encode(value) : typeof value === 'number' && Number.isFinite(value) ? encoder.encode(String(value)) : undefined;
    if (bytes && bytes.length <= MAX_TEXT)
        return bytes;
    throw (bytes ? rangeError : typeError)(`${what} ${show(value)} is not a string of at most ${MAX_TEXT} bytes`);
}
function timeOf(value, what) {
    const ms = value instanceof Date ? value.getTime() : value;
    if (typeof ms === 'number' && Number.isSafeInteger(Math.round(ms)))
        return Math.round(ms);
    throw typeError(`${what} ${show(value)} is not a time in milliseconds or a Date`);
}
function sideOf(value, what) {
    const side = value === 'long' ? 0 : value === 'short' ? 1 : SIDES.indexOf(value);
    if (side >= 0)
        return side;
    throw rangeError(`${what} side ${show(value)} is not one of buy, sell, long, short`);
}
export function orderLineOf(order) {
    if (order === null || typeof order !== 'object')
        throw typeError('an order line is an object such as { id: 1, side: "buy", kind: "limit", price: 100 }');
    const { id, side, kind, price, price2, quantityText, qty = quantityText ?? '', label = '', draggable, cancellable = true, since } = order;
    if (quantityText !== undefined && !warnedQuantity) {
        warnedQuantity = true;
        console.warn('nxaiTick: an order line\'s quantityText is deprecated: use qty');
    }
    const { color, lineStyle, lineWidth, bodyColor, textColor, extendLeft } = order;
    const k = KINDS.indexOf(kind);
    if (k < 0)
        throw rangeError(`order kind ${show(kind)} is not one of ${KINDS.join(', ')}`);
    const colorOf = (value, what) => (value === undefined ? 0 : parseColor(value, `order ${what}`));
    const dash = lineStyle === undefined ? 3 : LINE_STYLES.indexOf(lineStyle);
    if (dash < 0)
        throw rangeError(`order lineStyle ${show(lineStyle)} is not one of ${LINE_STYLES.join(', ')}`);
    if (lineWidth !== undefined && !(finite(lineWidth, 'order lineWidth') > 0 && lineWidth <= 16)) {
        throw rangeError(`order lineWidth ${show(lineWidth)} is not a number above 0 and at most 16`);
    }
    const style = [colorOf(color, 'color'), colorOf(bodyColor, 'bodyColor'), colorOf(textColor, 'textColor'), dash, lineWidth ?? 0, extendLeft === false ? ORDER_FROM_SINCE : 0];
    const styled = style.some((value, i) => value !== (i === 3 ? 3 : 0));
    return {
        id: lineId(id, 'order line'),
        side: sideOf(side, 'order'),
        kind: k,
        flags: ((draggable ?? kind !== 'market') ? ORDER_DRAGGABLE : 0) |
            (cancellable ? ORDER_CANCELLABLE : 0) |
            (price2 !== undefined ? ORDER_PRICE2 : 0) |
            (styled ? ORDER_STYLED : 0),
        price: finite(price, 'order price'),
        price2: price2 === undefined ? 0 : finite(price2, 'order price2'),
        since: since === undefined ? ALWAYS : timeOf(since, 'order since'),
        qty: text(qty, 'order qty'),
        label: text(label, 'order label'),
        ...(styled ? { style } : {}),
    };
}
export function positionLineOf(position) {
    if (position === null || typeof position !== 'object')
        throw typeError('a position line is an object such as { id: 1, side: "long", price: 100 }');
    const { id, side, price, qty = '', pnl = '', pnlSign, stop, target, stopDraggable = true, targetDraggable = true, closable = true, since } = position;
    const sign = pnlSign ?? (typeof pnl === 'number' ? Math.sign(pnl) || 0 : 0);
    if (sign !== -1 && sign !== 0 && sign !== 1)
        throw rangeError(`position pnlSign ${show(pnlSign)} is not -1, 0 or 1`);
    const hasStop = stop !== undefined && stop !== null;
    const hasTarget = target !== undefined && target !== null;
    return {
        id: lineId(id, 'position line'),
        side: sideOf(side, 'position'),
        flags: (hasStop ? POSITION_STOP | (stopDraggable ? POSITION_STOP_DRAGGABLE : 0) : 0) |
            (hasTarget ? POSITION_TARGET | (targetDraggable ? POSITION_TARGET_DRAGGABLE : 0) : 0) |
            (closable ? POSITION_CLOSABLE : 0),
        pnlSign: sign,
        price: finite(price, 'position price'),
        stop: hasStop ? finite(stop, 'position stop') : 0,
        target: hasTarget ? finite(target, 'position target') : 0,
        since: since === undefined ? ALWAYS : timeOf(since, 'position since'),
        qty: text(qty, 'position qty'),
        pnl: text(typeof pnl === 'number' ? `${pnl > 0 ? '+' : ''}${pnl.toFixed(2)}` : pnl, 'position pnl'),
    };
}
export function tradeOf(trade, i) {
    const what = `trade ${i}`;
    if (trade === null || typeof trade !== 'object')
        throw typeError(`${what} is not an object such as { entryTime, entryPrice, side }`);
    if ('entry_time' in trade) {
        const net = Number(trade.net);
        return {
            entryTime: timeOf(trade.entry_time, `${what} entry_time`),
            entryPrice: finite(Number(trade.entry_price), `${what} entry_price`),
            exitTime: timeOf(trade.exit_time, `${what} exit_time`),
            exitPrice: finite(Number(trade.exit_price), `${what} exit_price`),
            side: sideOf(trade.side, what),
            flags: 1,
            result: Math.sign(finite(net, `${what} net`)) || 0,
            label: text(`#${trade.id}`, `${what} label`),
        };
    }
    const { entryTime, entryPrice, exitTime, exitPrice, side, result = 0, label = '' } = trade;
    const entry = timeOf(entryTime, `${what} entryTime`);
    const closed = exitTime !== undefined;
    const exit = closed ? timeOf(exitTime, `${what} exitTime`) : 0;
    if (closed && exit < entry)
        throw rangeError(`${what} exits at ${exit}, before its entry at ${entry}`);
    if (result !== -1 && result !== 0 && result !== 1)
        throw rangeError(`${what} result ${show(result)} is not -1, 0 or 1`);
    return {
        entryTime: entry,
        entryPrice: finite(entryPrice, `${what} entryPrice`),
        exitTime: exit,
        exitPrice: closed ? finite(exitPrice, `${what} exitPrice`) : 0,
        side: sideOf(side, what),
        flags: closed ? 1 : 0,
        result,
        label: text(label, `${what} label`),
    };
}
export function tradesOf(trades) {
    if (!Array.isArray(trades))
        throw typeError(`the trades are not a list of at most ${MAX_TRADES}, but ${show(trades)}`);
    if (trades.length > MAX_TRADES)
        throw rangeError(`the trades are not a list of at most ${MAX_TRADES}: there are ${trades.length}`);
    return trades.map(tradeOf);
}

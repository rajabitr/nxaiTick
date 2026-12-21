import { extraOps } from './painter.js';
import { DRAW_PATH, paintPath } from './path.js';
import { HEADER_LEN, malformed, pad8, writeHeader, writeInt64 } from './protocol.js';
import { ORDER_PRICE2, ORDER_STYLED, POSITION_STOP, POSITION_TARGET, lineId, orderLineOf, positionLineOf, tradesOf, } from './trading-lines.js';
export * from './trading-lines.js';
export const CLEAR_ORDERS = 1;
export const CLEAR_POSITIONS = 2;
export const CLEAR_TRADES = 4;
export const CMD_SET_ORDER_LINE = 0x0050;
export const CMD_REMOVE_ORDER_LINE = 0x0051;
export const CMD_SET_POSITION_LINE = 0x0052;
export const CMD_REMOVE_POSITION_LINE = 0x0053;
export const CMD_SET_TRADES = 0x0054;
export const CMD_CLEAR_TRADING = 0x0055;
export const EVENT_ORDER_LINE_DRAGGED = 0x0240;
export const EVENT_ORDER_CANCEL_CLICKED = 0x0241;
export const EVENT_POSITION_CLOSE_CLICKED = 0x0242;
export const EVENT_POSITION_LEVEL_DRAGGED = 0x0243;
export const EVENT_TRADE_CLICKED = 0x0244;
export const TRADING_8_LEN = HEADER_LEN + 8;
function writeText(view, offset, bytes) {
    const room = pad8(bytes.length);
    for (let i = 0; i < room; i++)
        view.setUint8(offset + i, i < bytes.length ? bytes[i] : 0);
    return room;
}
export const setOrderLineLength = (line) => HEADER_LEN + 48 + pad8(line.qty.length) + pad8(line.label.length) + (line.flags & ORDER_STYLED ? 32 : 0);
export function writeSetOrderLine(view, offset, line) {
    const len = setOrderLineLength(line);
    writeHeader(view, offset, CMD_SET_ORDER_LINE, len - HEADER_LEN);
    view.setUint32(offset + 8, line.id, true);
    view.setUint32(offset + 12, line.side, true);
    view.setUint32(offset + 16, line.kind, true);
    view.setUint32(offset + 20, line.flags, true);
    view.setFloat64(offset + 24, line.price, true);
    view.setFloat64(offset + 32, line.flags & ORDER_PRICE2 ? line.price2 : 0, true);
    writeInt64(view, offset + 40, line.since);
    view.setUint32(offset + 48, line.qty.length, true);
    view.setUint32(offset + 52, line.label.length, true);
    let at = offset + 56 + writeText(view, offset + 56, line.qty);
    at += writeText(view, at, line.label);
    if (line.flags & ORDER_STYLED) {
        const style = line.style ?? [0, 0, 0, 3, 0, 0];
        for (let i = 0; i < 6; i++) {
            if (i === 4)
                view.setFloat32(at + 16, style[4], true);
            else
                view.setUint32(at + 4 * i, style[i], true);
        }
        writeInt64(view, at + 24, 0);
    }
    return len;
}
export const setPositionLineLength = (line) => HEADER_LEN + 56 + pad8(line.qty.length) + pad8(line.pnl.length);
export function writeSetPositionLine(view, offset, line) {
    const len = setPositionLineLength(line);
    writeHeader(view, offset, CMD_SET_POSITION_LINE, len - HEADER_LEN);
    view.setUint32(offset + 8, line.id, true);
    view.setUint32(offset + 12, line.side, true);
    view.setUint32(offset + 16, line.flags, true);
    view.setInt32(offset + 20, line.pnlSign, true);
    view.setFloat64(offset + 24, line.price, true);
    view.setFloat64(offset + 32, line.flags & POSITION_STOP ? line.stop : 0, true);
    view.setFloat64(offset + 40, line.flags & POSITION_TARGET ? line.target : 0, true);
    writeInt64(view, offset + 48, line.since);
    view.setUint32(offset + 56, line.qty.length, true);
    view.setUint32(offset + 60, line.pnl.length, true);
    const at = offset + 64 + writeText(view, offset + 64, line.qty);
    writeText(view, at, line.pnl);
    return len;
}
export function writeTrading8(view, offset, tag, value) {
    writeHeader(view, offset, tag, 8);
    view.setUint32(offset + 8, value, true);
    view.setUint32(offset + 12, 0, true);
    return TRADING_8_LEN;
}
export const setTradesLength = (trades) => trades.reduce((sum, trade) => sum + 48 + pad8(trade.label.length), HEADER_LEN + 8);
export function writeSetTrades(view, offset, mode, trades) {
    const len = setTradesLength(trades);
    writeHeader(view, offset, CMD_SET_TRADES, len - HEADER_LEN);
    view.setUint32(offset + 8, mode, true);
    view.setUint32(offset + 12, trades.length, true);
    let at = offset + 16;
    for (const t of trades) {
        const closed = t.flags & 1;
        writeInt64(view, at, t.entryTime);
        view.setFloat64(at + 8, t.entryPrice, true);
        writeInt64(view, at + 16, closed ? t.exitTime : 0);
        view.setFloat64(at + 24, closed ? t.exitPrice : 0, true);
        view.setUint32(at + 32, t.side, true);
        view.setUint32(at + 36, t.flags, true);
        view.setInt32(at + 40, t.result, true);
        view.setUint32(at + 44, t.label.length, true);
        at += 48 + writeText(view, at + 48, t.label);
    }
    return len;
}
export function readTradingEvent(tag, view, payload, payloadLen, at, sink) {
    if (tag < EVENT_ORDER_LINE_DRAGGED || tag > EVENT_TRADE_CLICKED)
        return false;
    const bad = () => {
        throw malformed('events', at, 'bad payload');
    };
    const u32 = (o) => view.getUint32(payload + o, true);
    if (tag === EVENT_ORDER_LINE_DRAGGED || tag === EVENT_POSITION_LEVEL_DRAGGED) {
        const price = payloadLen === 24 ? view.getFloat64(payload + 8, true) : bad();
        if (u32(0) === 0 || u32(4) > 1 || !Number.isFinite(price) || u32(16) > 2 || u32(20) !== 0)
            bad();
        sink.dragged(tag === EVENT_POSITION_LEVEL_DRAGGED, u32(0), u32(4), price, u32(16));
    }
    else {
        if (payloadLen !== 8 || u32(4) !== 0 || (tag !== EVENT_TRADE_CLICKED && u32(0) === 0))
            bad();
        if (tag === EVENT_TRADE_CLICKED)
            sink.trade(u32(0));
        else
            sink.clicked(tag === EVENT_POSITION_CLOSE_CLICKED, u32(0));
    }
    return true;
}
const PHASES = ['moving', 'done', 'cancelled'];
export class ChartTrading {
    host;
    lines = new Map();
    drops = new Map();
    constructor(host) {
        this.host = host;
        extraOps[DRAW_PATH] = paintPath;
    }
    run(method, _id, args) {
        try {
            this[method](...args);
        }
        catch (error) {
            this.host.error(error instanceof Error ? error : new Error(String(error)));
        }
    }
    setOrder(order) {
        const line = orderLineOf(order);
        this.lines.set(`o${line.id}`, { ...order });
        this.drops.delete(`o${line.id}`);
        this.host.command(setOrderLineLength(line), 'SetOrderLine', (view, at) => writeSetOrderLine(view, at, line));
    }
    settle(id, kind, keep) {
        const key = `${kind === 'position' ? 'p' : 'o'}${lineId(id, `${kind === 'position' ? 'position' : 'order'} line`)}`;
        const drop = this.drops.get(key);
        const line = this.lines.get(key);
        if (!drop || !line)
            return;
        const next = keep ? { ...line, [drop.which]: drop.price } : line;
        if (key[0] === 'o')
            this.setOrder(next);
        else
            this.setPosition(next);
    }
    acceptDrag(id, kind) {
        this.settle(id, kind, true);
    }
    rejectDrag(id, kind) {
        this.settle(id, kind, false);
    }
    removeOrder(id) {
        const value = lineId(id, 'order line');
        this.lines.delete(`o${value}`);
        this.drops.delete(`o${value}`);
        this.host.command(TRADING_8_LEN, 'RemoveOrderLine', (view, at) => writeTrading8(view, at, CMD_REMOVE_ORDER_LINE, value));
    }
    setPosition(position) {
        const line = positionLineOf(position);
        this.lines.set(`p${line.id}`, { ...position });
        this.drops.delete(`p${line.id}`);
        this.host.command(setPositionLineLength(line), 'SetPositionLine', (view, at) => writeSetPositionLine(view, at, line));
    }
    removePosition(id) {
        const value = lineId(id, 'position line');
        this.lines.delete(`p${value}`);
        this.drops.delete(`p${value}`);
        this.host.command(TRADING_8_LEN, 'RemovePositionLine', (view, at) => writeTrading8(view, at, CMD_REMOVE_POSITION_LINE, value));
    }
    setTrades(trades, options) {
        const wire = tradesOf(trades);
        const mode = options?.append ? 1 : 0;
        this.host.command(setTradesLength(wire), 'SetTrades', (view, at) => writeSetTrades(view, at, mode, wire));
    }
    clear(options) {
        const { orders, positions, trades } = options ?? {};
        const none = orders === undefined && positions === undefined && trades === undefined;
        const scope = none ? CLEAR_ORDERS | CLEAR_POSITIONS | CLEAR_TRADES : (orders ? CLEAR_ORDERS : 0) | (positions ? CLEAR_POSITIONS : 0) | (trades ? CLEAR_TRADES : 0);
        for (const map of [this.lines, this.drops]) {
            for (const key of [...map.keys()])
                if (scope & (key[0] === 'o' ? CLEAR_ORDERS : CLEAR_POSITIONS))
                    map.delete(key);
        }
        if (scope)
            this.host.command(TRADING_8_LEN, 'ClearTrading', (view, at) => writeTrading8(view, at, CMD_CLEAR_TRADING, scope));
    }
    event(tag, view, payload, payloadLen, at) {
        const later = (name, value) => queueMicrotask(() => this.host.emit(name, value));
        readTradingEvent(tag, view, payload, payloadLen, at, {
            dragged: (position, id, which, price, phase) => {
                const drag = { id, which: position ? (which ? 'target' : 'stop') : which ? 'price2' : 'price', price, phase: PHASES[phase] };
                const key = `${position ? 'p' : 'o'}${id}`;
                if (phase === 1 && this.lines.get(key)?.confirmDrag)
                    this.drops.set(key, drag);
                later(`${position ? 'position' : 'order'}:${phase === 0 ? 'moving' : 'drag'}`, drag);
            },
            clicked: (position, id) => later(position ? 'position:close' : 'order:cancel', { id }),
            trade: (index) => later('trade:click', { index }),
        });
    }
}

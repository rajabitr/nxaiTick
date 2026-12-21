// The trading overlay of one chart (M7): `chart.trading`, its commands and its events. The
// chart draws order lines, position lines and trades that the host sends, and reports what the
// user does with them; it never changes an order itself. The chart loads this module the first
// time `chart.trading` is used. The wire format is "Trading overlay" in docs/reference/protocol.md.

import { extraOps } from './painter.js';
import { DRAW_PATH, paintPath } from './path.js';
import { HEADER_LEN, malformed, pad8, writeHeader, writeInt64 } from './protocol.js';
import {
  type DragPhase,
  type LevelDrag,
  ORDER_PRICE2,
  ORDER_STYLED,
  type OrderLine,
  POSITION_STOP,
  POSITION_TARGET,
  type PositionLine,
  type WireOrderLine,
  type WirePositionLine,
  type WireTrade,
  lineId,
  orderLineOf,
  positionLineOf,
  tradesOf,
} from './trading-lines.js';

export * from './trading-lines.js';

/** Bits of a ClearTrading's `scope`. */
export const CLEAR_ORDERS = 1;
export const CLEAR_POSITIONS = 2;
export const CLEAR_TRADES = 4;

// ---- The wire ----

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

/** RemoveOrderLine, RemovePositionLine and ClearTrading. */
export const TRADING_8_LEN = HEADER_LEN + 8;

/** Writes `bytes` at `offset`, then zeros up to a multiple of 8. Returns the bytes taken. */
function writeText(view: DataView, offset: number, bytes: Uint8Array): number {
  const room = pad8(bytes.length);
  for (let i = 0; i < room; i++) view.setUint8(offset + i, i < bytes.length ? bytes[i] : 0);
  return room;
}

export const setOrderLineLength = (line: WireOrderLine): number =>
  HEADER_LEN + 48 + pad8(line.qty.length) + pad8(line.label.length) + (line.flags & ORDER_STYLED ? 32 : 0);

/** Writes a SetOrderLine. */
export function writeSetOrderLine(view: DataView, offset: number, line: WireOrderLine): number {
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
      if (i === 4) view.setFloat32(at + 16, style[4], true);
      else view.setUint32(at + 4 * i, style[i], true);
    }
    writeInt64(view, at + 24, 0);
  }
  return len;
}

export const setPositionLineLength = (line: WirePositionLine): number => HEADER_LEN + 56 + pad8(line.qty.length) + pad8(line.pnl.length);

/** Writes a SetPositionLine. */
export function writeSetPositionLine(view: DataView, offset: number, line: WirePositionLine): number {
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

/** Writes a RemoveOrderLine (`CMD_REMOVE_ORDER_LINE`), RemovePositionLine or ClearTrading: one u32 and a reserved one. */
export function writeTrading8(view: DataView, offset: number, tag: number, value: number): number {
  writeHeader(view, offset, tag, 8);
  view.setUint32(offset + 8, value, true);
  view.setUint32(offset + 12, 0, true);
  return TRADING_8_LEN;
}

export const setTradesLength = (trades: readonly WireTrade[]): number =>
  trades.reduce((sum, trade) => sum + 48 + pad8(trade.label.length), HEADER_LEN + 8);

/** Writes a SetTrades: `mode` 0 replaces, 1 appends. */
export function writeSetTrades(view: DataView, offset: number, mode: number, trades: readonly WireTrade[]): number {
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

/** What `readTradingEvent` reports. */
export interface TradingEventSink {
  /** An order line's level (`which` 0 the price, 1 the second price), or a position's (0 the stop-loss, 1 the take-profit), was dragged. */
  dragged(position: boolean, id: number, which: number, price: number, phase: number): void;
  /** A cancel button (`position` false) or a close button (`position` true) was pressed. */
  clicked(position: boolean, id: number): void;
  trade(index: number): void;
}

/**
 * Reads one trading event, given as `EventSink.other` gives it, and reports it to `sink`.
 * Returns false for another tag. Throws, with offset `at`, for one that breaks a rule.
 */
export function readTradingEvent(tag: number, view: DataView, payload: number, payloadLen: number, at: number, sink: TradingEventSink): boolean {
  if (tag < EVENT_ORDER_LINE_DRAGGED || tag > EVENT_TRADE_CLICKED) return false;
  const bad = (): never => {
    throw malformed('events', at, 'bad payload');
  };
  const u32 = (o: number): number => view.getUint32(payload + o, true);
  if (tag === EVENT_ORDER_LINE_DRAGGED || tag === EVENT_POSITION_LEVEL_DRAGGED) {
    const price = payloadLen === 24 ? view.getFloat64(payload + 8, true) : bad();
    if (u32(0) === 0 || u32(4) > 1 || !Number.isFinite(price) || u32(16) > 2 || u32(20) !== 0) bad();
    sink.dragged(tag === EVENT_POSITION_LEVEL_DRAGGED, u32(0), u32(4), price, u32(16));
  } else {
    if (payloadLen !== 8 || u32(4) !== 0 || (tag !== EVENT_TRADE_CLICKED && u32(0) === 0)) bad();
    if (tag === EVENT_TRADE_CLICKED) sink.trade(u32(0));
    else sink.clicked(tag === EVENT_POSITION_CLOSE_CLICKED, u32(0));
  }
  return true;
}

// ---- The API ----

const PHASES: readonly DragPhase[] = ['moving', 'done', 'cancelled'];

/** What the trading overlay needs from the chart. */
export interface TradingHost {
  command(len: number, name: string, write: (view: DataView, offset: number) => void): void;
  emit(name: string, value: unknown): boolean;
  error(error: Error): void;
}

/**
 * The trading overlay of one chart. The chart calls `run` in the order of the calls, once
 * this module is loaded; mistakes are reported through `host.error`.
 */
export class ChartTrading {
  /**
   * The lines as last set, by `o` or `p` and the id (an order line and a position line may
   * share an id), and the drops of lines with `confirmDrag` that wait for `acceptDrag` or `rejectDrag`.
   */
  private readonly lines = new Map<string, OrderLine | PositionLine>();
  private readonly drops = new Map<string, LevelDrag>();

  constructor(private readonly host: TradingHost) {
    // The trades' triangles and dashed lines are Paths, which the painter knows only from a module.
    extraOps[DRAW_PATH] = paintPath;
  }

  /** A call by the name of its method. */
  run(method: string, _id: undefined, args: unknown[]): void {
    try {
      (this as unknown as Record<string, (...a: unknown[]) => void>)[method](...args);
    } catch (error) {
      this.host.error(error instanceof Error ? error : new Error(String(error)));
    }
  }

  setOrder(order: OrderLine): void {
    const line = orderLineOf(order);
    this.lines.set(`o${line.id}`, { ...order });
    this.drops.delete(`o${line.id}`);
    this.host.command(setOrderLineLength(line), 'SetOrderLine', (view, at) => writeSetOrderLine(view, at, line));
  }

  /** Sets the line a drop was of again: at the price it was dropped at (`keep`), or as it was. */
  private settle(id: unknown, kind: unknown, keep: boolean): void {
    const key = `${kind === 'position' ? 'p' : 'o'}${lineId(id, `${kind === 'position' ? 'position' : 'order'} line`)}`;
    const drop = this.drops.get(key);
    const line = this.lines.get(key);
    if (!drop || !line) return;
    const next = keep ? { ...line, [drop.which]: drop.price } : line;
    if (key[0] === 'o') this.setOrder(next as OrderLine);
    else this.setPosition(next as PositionLine);
  }

  acceptDrag(id: unknown, kind?: unknown): void {
    this.settle(id, kind, true);
  }

  rejectDrag(id: unknown, kind?: unknown): void {
    this.settle(id, kind, false);
  }

  removeOrder(id: unknown): void {
    const value = lineId(id, 'order line');
    this.lines.delete(`o${value}`);
    this.drops.delete(`o${value}`);
    this.host.command(TRADING_8_LEN, 'RemoveOrderLine', (view, at) => writeTrading8(view, at, CMD_REMOVE_ORDER_LINE, value));
  }

  setPosition(position: PositionLine): void {
    const line = positionLineOf(position);
    this.lines.set(`p${line.id}`, { ...position });
    this.drops.delete(`p${line.id}`);
    this.host.command(setPositionLineLength(line), 'SetPositionLine', (view, at) => writeSetPositionLine(view, at, line));
  }

  removePosition(id: unknown): void {
    const value = lineId(id, 'position line');
    this.lines.delete(`p${value}`);
    this.drops.delete(`p${value}`);
    this.host.command(TRADING_8_LEN, 'RemovePositionLine', (view, at) => writeTrading8(view, at, CMD_REMOVE_POSITION_LINE, value));
  }

  setTrades(trades: unknown, options?: { append?: unknown }): void {
    const wire = tradesOf(trades);
    const mode = options?.append ? 1 : 0;
    this.host.command(setTradesLength(wire), 'SetTrades', (view, at) => writeSetTrades(view, at, mode, wire));
  }

  clear(options?: { orders?: unknown; positions?: unknown; trades?: unknown }): void {
    const { orders, positions, trades } = options ?? {};
    const none = orders === undefined && positions === undefined && trades === undefined;
    const scope = none ? CLEAR_ORDERS | CLEAR_POSITIONS | CLEAR_TRADES : (orders ? CLEAR_ORDERS : 0) | (positions ? CLEAR_POSITIONS : 0) | (trades ? CLEAR_TRADES : 0);
    for (const map of [this.lines, this.drops] as Map<string, unknown>[]) {
      for (const key of [...map.keys()]) if (scope & (key[0] === 'o' ? CLEAR_ORDERS : CLEAR_POSITIONS)) map.delete(key);
    }
    if (scope) this.host.command(TRADING_8_LEN, 'ClearTrading', (view, at) => writeTrading8(view, at, CMD_CLEAR_TRADING, scope));
  }

  /** An event of the core: read now, while its bytes are there, and reported after the frame. */
  event(tag: number, view: DataView, payload: number, payloadLen: number, at: number): void {
    const later = (name: string, value: unknown): void => queueMicrotask(() => this.host.emit(name, value));
    readTradingEvent(tag, view, payload, payloadLen, at, {
      dragged: (position, id, which, price, phase) => {
        const drag: LevelDrag = { id, which: position ? (which ? 'target' : 'stop') : which ? 'price2' : 'price', price, phase: PHASES[phase] };
        const key = `${position ? 'p' : 'o'}${id}`;
        if (phase === 1 && this.lines.get(key)?.confirmDrag) this.drops.set(key, drag);
        // `*:moving` while the level is dragged; `*:drag` once, when it is dropped or the drag is cancelled.
        later(`${position ? 'position' : 'order'}:${phase === 0 ? 'moving' : 'drag'}`, drag);
      },
      clicked: (position, id) => later(position ? 'position:close' : 'order:cancel', { id }),
      trade: (index) => later('trade:click', { index }),
    });
  }
}

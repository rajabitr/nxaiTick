// The lines and trades of the trading overlay as the API takes them, and their checks: the
// chart checks a line when it is called, so this module is part of the chart's own code. The
// rest of the overlay (trading.ts) is loaded the first time `chart.trading` is used.

import { numberOf, rangeError, typeError } from './checks.js';
import { parseColor, show } from './color.js';

/** Bits of an order line's `flags`. */
export const ORDER_DRAGGABLE = 1;
export const ORDER_CANCELLABLE = 2;
export const ORDER_PRICE2 = 4;
/** A style block ends the payload. */
export const ORDER_STYLED = 8;
/** Bit of a style block's `flags`: the line starts at `since_ms`. */
export const ORDER_FROM_SINCE = 1;
/** Bits of a position line's `flags`. */
export const POSITION_STOP = 1;
export const POSITION_TARGET = 2;
export const POSITION_STOP_DRAGGABLE = 4;
export const POSITION_TARGET_DRAGGABLE = 8;
export const POSITION_CLOSABLE = 16;
/** The most bytes of a text, the most lines of each kind and the most trades. */
export const MAX_TEXT = 64;
export const MAX_LINES = 1024;
export const MAX_TRADES = 100_000;
/** `since_ms` of a line that is always shown: −2⁶³, which `writeInt64` writes exactly. */
export const ALWAYS = -9223372036854775808;

/** An order line as the wire has it: texts as UTF-8. */
export interface WireOrderLine {
  id: number;
  side: number;
  kind: number;
  flags: number;
  price: number;
  price2: number;
  since: number;
  qty: Uint8Array;
  label: Uint8Array;
  /** With `ORDER_STYLED`: `[line_rgba, body_rgba, text_rgba, dash, line_width, flags]`. */
  style?: number[];
}

/** A position line as the wire has it. */
export interface WirePositionLine {
  id: number;
  side: number;
  flags: number;
  pnlSign: number;
  price: number;
  stop: number;
  target: number;
  since: number;
  qty: Uint8Array;
  pnl: Uint8Array;
}

/** A trade as the wire has it. */
export interface WireTrade {
  entryTime: number;
  entryPrice: number;
  /** 0 for an open trade. */
  exitTime: number;
  exitPrice: number;
  side: number;
  /** Bit 0: closed. */
  flags: number;
  result: number;
  label: Uint8Array;
}

export type OrderSide = 'buy' | 'sell';
export type OrderLineKind = 'limit' | 'stop' | 'stop-limit' | 'market' | 'take-profit';
export type DragPhase = 'moving' | 'done' | 'cancelled';

/** An order line: `chart.trading.setOrder`. */
export interface OrderLine {
  /** 1 to 4294967294. A line replaces the one with its id. */
  id: number;
  side: OrderSide;
  kind: OrderLineKind;
  price: number;
  /** A second price, such as the trigger of a stop-limit: a dotted level without a label box. */
  price2?: number;
  /** The quantity as shown, in its own box: at most 64 bytes of UTF-8. */
  qty?: string | number;
  /** @deprecated Use `qty`. Still taken, with a warning on the console the first time. */
  quantityText?: string | number;
  /** The text of the label box, apart from the quantity: at most 64 bytes of UTF-8. */
  label?: string;
  /** The line, the label's border and the axis tag. Default the color of the side; a take-profit the profit color. */
  color?: string | number;
  /** Default by kind: dashed for limit, stop-limit and take-profit, dotted for stop, solid for market. */
  lineStyle?: 'solid' | 'dashed' | 'dotted';
  /** CSS pixels, above 0 and at most 16. Default one device pixel. */
  lineWidth?: number;
  /** The fill of the label box. Default the background. */
  bodyColor?: string | number;
  /** The label's texts. Default the line's color. */
  textColor?: string | number;
  /** The line runs from the left edge of the plot (default true); false starts it at `since`. */
  extendLeft?: boolean;
  /**
   * A drag of the line waits for the host: `on('order:drag')` reports the drop with phase `'done'`,
   * and `chart.trading.acceptDrag(id)` keeps the new price or `rejectDrag(id)` puts the line back.
   */
  confirmDrag?: boolean;
  /** The levels can be dragged. Default true, except for a market order. */
  draggable?: boolean;
  /** The label has a cancel button `×`. Default true. */
  cancellable?: boolean;
  /** When the order was placed (milliseconds or a Date): a replay before it hides the line. Default always shown. */
  since?: number | Date;
}

/** A position line: `chart.trading.setPosition`. */
export interface PositionLine {
  id: number;
  side: 'long' | 'short' | OrderSide;
  /** The average entry price. */
  price: number;
  qty?: string | number;
  /** The result as shown. A number is shown with two decimals and a sign. */
  pnl?: string | number;
  /** The color of the result: −1 loss, 0 none, 1 profit. Default the sign of a numeric `pnl`, else 0. */
  pnlSign?: -1 | 0 | 1;
  /** The stop-loss price. */
  stop?: number;
  /** The take-profit price. */
  target?: number;
  /** Default true. */
  stopDraggable?: boolean;
  /** Default true. */
  targetDraggable?: boolean;
  /** The label has a close button `×`. Default true. */
  closable?: boolean;
  /**
   * A drag of the stop-loss or take-profit waits for the host: `on('position:drag')` reports the
   * drop with phase `'done'`, and `acceptDrag(id, 'position')` keeps it or `rejectDrag(id, 'position')` puts it back.
   */
  confirmDrag?: boolean;
  since?: number | Date;
}

/**
 * A trade to mark. A trade of a backtest report (`report.trades[i]`, with `entry_time`,
 * `entry_price`, `exit_time`, `exit_price`, `side` and `net`) is taken as it is.
 */
export interface TradeMark {
  entryTime: number | Date;
  entryPrice: number;
  /** Left out for an open trade. */
  exitTime?: number | Date;
  exitPrice?: number;
  side: 'long' | 'short' | OrderSide;
  /** −1 loss, 0 even, 1 profit. Default 0. */
  result?: -1 | 0 | 1;
  label?: string;
}

/** A trade of a backtest report, as `sim.backtest` gives it. */
export interface ReportTrade {
  id: number;
  side: string;
  entry_time: number;
  entry_price: string | number;
  exit_time: number;
  exit_price: string | number;
  net: string | number;
}

/** `chart.trading`: the trading overlay. A line or trade that is wrong throws a TypeError or a RangeError, and nothing is sent. */
export interface Trading {
  setOrder(order: OrderLine): void;
  /** Keeps the price a line with `confirmDrag` was dropped at: an order line, or with `'position'` a position line. */
  acceptDrag(id: number, line?: 'order' | 'position'): void;
  /** Puts a line with `confirmDrag` back where it was before the drag. */
  rejectDrag(id: number, line?: 'order' | 'position'): void;
  removeOrder(id: number): void;
  setPosition(position: PositionLine): void;
  removePosition(id: number): void;
  /** Replaces the trades, or with `append` adds to them. At most 100,000. */
  setTrades(trades: readonly (TradeMark | ReportTrade)[], options?: { append?: boolean }): void;
  /** Removes the order lines, the position lines and the trades, or those asked for. */
  clear(options?: { orders?: boolean; positions?: boolean; trades?: boolean }): void;
}

/** What `on('order:moving')`, `on('order:drag')`, `on('position:moving')` and `on('position:drag')` report. */
export interface LevelDrag {
  id: number;
  /** `'price'` or `'price2'` for an order line, `'stop'` or `'target'` for a position line. */
  which: 'price' | 'price2' | 'stop' | 'target';
  /** Where the level is; for `'cancelled'`, where it was before the drag. */
  price: number;
  /** `'moving'` in the `*:moving` events; `'done'` or `'cancelled'` in `*:drag`. */
  phase: DragPhase;
}

const SIDES = ['buy', 'sell'];
const KINDS: readonly OrderLineKind[] = ['limit', 'stop', 'stop-limit', 'market', 'take-profit'];
const LINE_STYLES = ['solid', 'dashed', 'dotted'];
const encoder = new TextEncoder();
let warnedQuantity = false;

const finite = numberOf;

export const lineId = (value: unknown, what: string): number => {
  if (Number.isInteger(value) && (value as number) >= 1 && (value as number) <= 0xfffffffe) return value as number;
  throw (Number.isInteger(value) ? rangeError : typeError)(`${what} id ${show(value)} is not a whole number from 1 to 4294967294`);
};

/** A text of at most 64 bytes: a string, or a number as JavaScript writes it. */
function text(value: unknown, what: string): Uint8Array {
  const bytes = typeof value === 'string' ? encoder.encode(value) : typeof value === 'number' && Number.isFinite(value) ? encoder.encode(String(value)) : undefined;
  if (bytes && bytes.length <= MAX_TEXT) return bytes;
  throw (bytes ? rangeError : typeError)(`${what} ${show(value)} is not a string of at most ${MAX_TEXT} bytes`);
}

/** A time in milliseconds or a Date. */
function timeOf(value: unknown, what: string): number {
  const ms = value instanceof Date ? value.getTime() : value;
  if (typeof ms === 'number' && Number.isSafeInteger(Math.round(ms))) return Math.round(ms);
  throw typeError(`${what} ${show(value)} is not a time in milliseconds or a Date`);
}

/** `'buy'`/`'long'` → 0, `'sell'`/`'short'` → 1. */
function sideOf(value: unknown, what: string): number {
  const side = value === 'long' ? 0 : value === 'short' ? 1 : SIDES.indexOf(value as string);
  if (side >= 0) return side;
  throw rangeError(`${what} side ${show(value)} is not one of buy, sell, long, short`);
}

/** The API's order line → the wire's. */
export function orderLineOf(order: OrderLine): WireOrderLine {
  if (order === null || typeof order !== 'object') throw typeError('an order line is an object such as { id: 1, side: "buy", kind: "limit", price: 100 }');
  const { id, side, kind, price, price2, quantityText, qty = quantityText ?? '', label = '', draggable, cancellable = true, since } = order;
  if (quantityText !== undefined && !warnedQuantity) {
    warnedQuantity = true;
    console.warn('nxaiTick: an order line\'s quantityText is deprecated: use qty');
  }
  const { color, lineStyle, lineWidth, bodyColor, textColor, extendLeft } = order;
  const k = KINDS.indexOf(kind);
  if (k < 0) throw rangeError(`order kind ${show(kind)} is not one of ${KINDS.join(', ')}`);
  const colorOf = (value: unknown, what: string): number => (value === undefined ? 0 : parseColor(value, `order ${what}`));
  const dash = lineStyle === undefined ? 3 : LINE_STYLES.indexOf(lineStyle);
  if (dash < 0) throw rangeError(`order lineStyle ${show(lineStyle)} is not one of ${LINE_STYLES.join(', ')}`);
  if (lineWidth !== undefined && !(finite(lineWidth, 'order lineWidth') > 0 && lineWidth <= 16)) {
    throw rangeError(`order lineWidth ${show(lineWidth)} is not a number above 0 and at most 16`);
  }
  const style = [colorOf(color, 'color'), colorOf(bodyColor, 'bodyColor'), colorOf(textColor, 'textColor'), dash, lineWidth ?? 0, extendLeft === false ? ORDER_FROM_SINCE : 0];
  const styled = style.some((value, i) => value !== (i === 3 ? 3 : 0));
  return {
    id: lineId(id, 'order line'),
    side: sideOf(side, 'order'),
    kind: k,
    flags:
      ((draggable ?? kind !== 'market') ? ORDER_DRAGGABLE : 0) |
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

/** The API's position line → the wire's. */
export function positionLineOf(position: PositionLine): WirePositionLine {
  if (position === null || typeof position !== 'object') throw typeError('a position line is an object such as { id: 1, side: "long", price: 100 }');
  const { id, side, price, qty = '', pnl = '', pnlSign, stop, target, stopDraggable = true, targetDraggable = true, closable = true, since } = position;
  const sign = pnlSign ?? (typeof pnl === 'number' ? Math.sign(pnl) || 0 : 0);
  if (sign !== -1 && sign !== 0 && sign !== 1) throw rangeError(`position pnlSign ${show(pnlSign)} is not -1, 0 or 1`);
  const hasStop = stop !== undefined && stop !== null;
  const hasTarget = target !== undefined && target !== null;
  return {
    id: lineId(id, 'position line'),
    side: sideOf(side, 'position'),
    flags:
      (hasStop ? POSITION_STOP | (stopDraggable ? POSITION_STOP_DRAGGABLE : 0) : 0) |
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

/** A trade of the API, or of a backtest report → the wire's. */
export function tradeOf(trade: TradeMark | ReportTrade, i: number): WireTrade {
  const what = `trade ${i}`;
  if (trade === null || typeof trade !== 'object') throw typeError(`${what} is not an object such as { entryTime, entryPrice, side }`);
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
  if (closed && exit < entry) throw rangeError(`${what} exits at ${exit}, before its entry at ${entry}`);
  if (result !== -1 && result !== 0 && result !== 1) throw rangeError(`${what} result ${show(result)} is not -1, 0 or 1`);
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

/** The trades of `setTrades` → the wire's. */
export function tradesOf(trades: unknown): WireTrade[] {
  if (!Array.isArray(trades)) throw typeError(`the trades are not a list of at most ${MAX_TRADES}, but ${show(trades)}`);
  if (trades.length > MAX_TRADES) throw rangeError(`the trades are not a list of at most ${MAX_TRADES}: there are ${trades.length}`);
  return trades.map(tradeOf);
}

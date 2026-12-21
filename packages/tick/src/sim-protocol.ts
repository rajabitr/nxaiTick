// Wire format v0 of the simulator, `nxt-sim.wasm`: commands 0x0060 to 0x0068, events 0x0260 to
// 0x0267. The specification is docs/reference/sim-protocol.md. Money, prices and quantities are
// i64 fixed point with 8 decimals, carried here as bigint "units" (the value times 10⁸).
//
// Every writer returns one whole command as bytes, without validating: the simulator does.
// `readSimEvents` checks what the specification says a host must check.

import { type Bar, type BarColumns, type Bars, HEADER_LEN, barCount, framing, malformed, pad8, readInt64, stringAt, writeHeader, writeInt64 } from './protocol.js';

export const CMD_SIM_CONFIGURE = 0x0060;
export const CMD_SIM_BARS = 0x0061;
export const CMD_SIM_TICK = 0x0062;
export const CMD_ORDER_PLACE = 0x0063;
export const CMD_ORDER_MODIFY = 0x0064;
export const CMD_ORDER_CANCEL = 0x0065;
export const CMD_POSITION_CLOSE = 0x0066;
export const CMD_BACKTEST_RUN = 0x0067;
export const CMD_STRATEGY_REPLY = 0x0068;
export const EVENT_ORDER_UPDATE = 0x0260;
export const EVENT_FILL = 0x0261;
export const EVENT_POSITION_UPDATE = 0x0262;
export const EVENT_ACCOUNT_UPDATE = 0x0263;
export const EVENT_BACKTEST_PROGRESS = 0x0264;
export const EVENT_BACKTEST_RESULT = 0x0265;
export const EVENT_STRATEGY_CALL = 0x0266;
export const EVENT_SIM_REJECTED = 0x0267;

/** 10⁸: one in fixed-point units. */
export const SCALE = 100_000_000n;
/** An order id that is none: a refused order, a liquidation's fill, no stop-loss. */
export const NO_ORDER = 0xffff_ffff_ffff_ffffn;
const I64_MIN = -(2n ** 63n);
const I64_MAX = 2n ** 63n - 1n;

const DECIMAL = /^(-?)(\d+)(?:\.(\d{1,8}))?$/;

/**
 * A number or a decimal string as fixed-point units. A string is exact (at most 8 decimals); a
 * number is rounded to 8 decimals. Throws, naming `what`, for anything else.
 */
export function units(value: unknown, what: string): bigint {
  let result: bigint | undefined;
  if (typeof value === 'number' && Number.isFinite(value)) {
    const scaled = Math.round(value * 1e8);
    result = Number.isSafeInteger(scaled) ? BigInt(scaled) : units(value.toFixed(8), what);
  } else if (typeof value === 'string') {
    const match = value.match(DECIMAL);
    if (match) {
      const whole = BigInt(match[2]) * SCALE + BigInt((match[3] ?? '').padEnd(8, '0'));
      result = match[1] ? -whole : whole;
    }
  }
  if (result !== undefined && result >= I64_MIN && result <= I64_MAX) return result;
  throw new Error(`nxaiTick: ${what} ${typeof value === 'string' ? JSON.stringify(value) : String(value)} is not a number with at most 8 decimals`);
}

/** Fixed-point units as an exact decimal string, without trailing zeros. */
export function decimal(value: bigint): string {
  const sign = value < 0n ? '-' : '';
  const abs = value < 0n ? -value : value;
  const fraction = (abs % SCALE).toString().padStart(8, '0').replace(/0+$/, '');
  return `${sign}${abs / SCALE}${fraction ? `.${fraction}` : ''}`;
}

/** Fixed-point units as the nearest number. */
export const toNumber = (value: bigint): number => Number(decimal(value));

/** A little-endian writer of one message; the buffer starts zeroed. */
class Out {
  readonly bytes: Uint8Array;
  readonly view: DataView;
  at = HEADER_LEN;

  constructor(tag: number, payloadLen: number) {
    this.bytes = new Uint8Array(HEADER_LEN + payloadLen);
    this.view = new DataView(this.bytes.buffer);
    writeHeader(this.view, 0, tag, payloadLen);
  }

  u32(value: number): this {
    this.view.setUint32(this.at, value, true);
    this.at += 4;
    return this;
  }

  i64(value: bigint): this {
    this.view.setBigInt64(this.at, value, true);
    this.at += 8;
    return this;
  }

  u64(value: bigint): this {
    this.view.setBigUint64(this.at, value, true);
    this.at += 8;
    return this;
  }

  /** Bytes, then zeros up to a multiple of 8. */
  text(bytes: Uint8Array): this {
    this.bytes.set(bytes, this.at);
    this.at += pad8(bytes.length);
    return this;
  }
}

/** The settings of a SimConfigure, in units. */
export interface WireConfig {
  balance: bigint;
  leverage: bigint;
  maintenance: bigint;
  makerFee: bigint;
  takerFee: bigint;
  fixedFee: bigint;
  spread: bigint;
  tickSize: bigint;
  qtyStep: bigint;
  /** 0 none, 1 ticks, 2 a multiple of the ATR. */
  slippageKind: number;
  slippageN: number;
  atrMult: bigint;
  positionMode: number;
  policy: Uint8Array;
  currency: Uint8Array;
}

export function writeSimConfigure(c: WireConfig): Uint8Array {
  const out = new Out(CMD_SIM_CONFIGURE, 104 + pad8(c.policy.length) + pad8(c.currency.length));
  for (const value of [c.balance, c.leverage, c.maintenance, c.makerFee, c.takerFee, c.fixedFee, c.spread, c.tickSize, c.qtyStep]) out.i64(value);
  out.u32(c.slippageKind).u32(c.slippageN).i64(c.atrMult).u32(c.positionMode);
  return out.u32(c.policy.length).u32(c.currency.length).u32(0).text(c.policy).text(c.currency).bytes;
}

/** Writes a number of the API in units, through a safe integer where it can (no BigInt per bar). */
function writeUnits(view: DataView, at: number, value: number, what: string): void {
  const scaled = Math.round(value * 1e8);
  if (Number.isSafeInteger(scaled)) writeInt64(view, at, scaled);
  else view.setBigInt64(at, units(value, what), true);
}

/** SimBars: `mode` 0 replaces the history, 1 trades the bars through the paper broker. */
export function writeSimBars(mode: number, bars: Bars): Uint8Array {
  const count = barCount(bars);
  const out = new Out(CMD_SIM_BARS, 8 + 48 * count);
  out.u32(mode).u32(count);
  const rows = Array.isArray(bars) ? (bars as readonly Bar[]) : undefined;
  const columns = bars as BarColumns;
  for (let i = 0; i < count; i++) {
    const at = 16 + 48 * i;
    const bar = rows?.[i];
    const time = bar ? bar.time : columns.time[i];
    if (!Number.isSafeInteger(time)) throw new Error(`nxaiTick: bar ${i} has time ${time}, not a whole number of milliseconds`);
    writeInt64(out.view, at, time);
    const fields = bar
      ? [bar.open, bar.high, bar.low, bar.close, bar.volume ?? 0]
      : [columns.open[i], columns.high[i], columns.low[i], columns.close[i], columns.volume?.[i] ?? 0];
    for (let k = 0; k < 5; k++) writeUnits(out.view, at + 8 + 8 * k, fields[k], `bar ${i}`);
  }
  return out.bytes;
}

export function writeSimTick(time: number, price: bigint, size: bigint): Uint8Array {
  const out = new Out(CMD_SIM_TICK, 24);
  writeInt64(out.view, out.at, time);
  out.at += 8;
  return out.i64(price).i64(size).bytes;
}

/** An order specification, in units. */
export interface WireOrder {
  side: number;
  /** 0 market, 1 limit, 2 stop, 3 stop-limit. */
  type: number;
  /** Bit 0 reduce-only, bit 1 stop-loss, bit 2 take-profit, bit 3 OCO. */
  flags: number;
  oco: number;
  qty: bigint;
  price: bigint;
  trigger: bigint;
  stopLoss: bigint;
  takeProfit: bigint;
  tag: number;
  clientId: number;
}

const writeOrder = (out: Out, o: WireOrder): Out =>
  out.u32(o.side).u32(o.type).u32(o.flags).u32(o.oco).i64(o.qty).i64(o.price).i64(o.trigger).i64(o.stopLoss).i64(o.takeProfit).u32(o.tag).u32(o.clientId);

export const writeOrderPlace = (order: WireOrder): Uint8Array => writeOrder(new Out(CMD_ORDER_PLACE, 64), order).bytes;

/** OrderModify. `flags`: bit 0 price, 1 trigger, 2 qty, 3 set stop-loss, 4 set take-profit, 5 remove stop-loss, 6 remove take-profit. */
export function writeOrderModify(orderId: bigint, flags: number, price: bigint, trigger: bigint, qty: bigint, stopLoss: bigint, takeProfit: bigint): Uint8Array {
  return new Out(CMD_ORDER_MODIFY, 56).u64(orderId).u32(flags).u32(0).i64(price).i64(trigger).i64(qty).i64(stopLoss).i64(takeProfit).bytes;
}

/** OrderCancel; `NO_ORDER` cancels every working order. */
export const writeOrderCancel = (orderId: bigint): Uint8Array => new Out(CMD_ORDER_CANCEL, 8).u64(orderId).bytes;

export const writePositionClose = (qty: bigint, clientId: number): Uint8Array => new Out(CMD_POSITION_CLOSE, 16).i64(qty).u32(clientId).u32(0).bytes;

/** BacktestRun over the bars with times from `from` to `to` (i64, given as bigint). */
export function writeBacktestRun(requestId: number, closeAtEnd: boolean, from: bigint, to: bigint, periodsPerYear: bigint, name: Uint8Array, params: Uint8Array): Uint8Array {
  const out = new Out(CMD_BACKTEST_RUN, 40 + pad8(name.length) + pad8(params.length));
  out.u32(requestId).u32(closeAtEnd ? 1 : 0).i64(from).i64(to).u64(periodsPerYear);
  return out.u32(name.length).u32(params.length).text(name).text(params).bytes;
}

/** One action of a StrategyReply: 1 place, 2 cancel, 3 cancel all, 4 close (only `order.qty`). */
export interface WireAction {
  kind: number;
  orderId: bigint;
  order?: WireOrder;
}

const EMPTY_ORDER: WireOrder = { side: 0, type: 0, flags: 0, oco: 0, qty: 0n, price: 0n, trigger: 0n, stopLoss: 0n, takeProfit: 0n, tag: 0, clientId: 0 };

export function writeStrategyReply(requestId: number, barIndex: number, actions: readonly WireAction[]): Uint8Array {
  const out = new Out(CMD_STRATEGY_REPLY, 16 + 80 * actions.length);
  out.u32(requestId).u32(actions.length).u32(barIndex).u32(0);
  for (const action of actions) writeOrder(out.u32(action.kind).u32(0).u64(action.orderId), action.order ?? EMPTY_ORDER);
  return out.bytes;
}

// ---- Events ----

export interface WireOrderUpdate {
  orderId: bigint;
  clientId: number;
  /** 0 working, 1 filled, 2 cancelled, 3 rejected. */
  status: number;
  /** 0 none, 1 by the host, 2 OCO, 3 the position went flat, 4 margin. */
  cancelReason: number;
  /** 0 entry, 1 stop-loss, 2 take-profit, 3 liquidation, 4 end of data. */
  role: number;
  side: number;
  type: number;
  qty: bigint;
  price: bigint;
  trigger: bigint;
  stopLoss: bigint;
  takeProfit: bigint;
  /** Bit 0 reduce-only, bit 1 triggered. */
  flags: number;
  tag: number;
}

export interface WireFill {
  orderId: bigint;
  time: number;
  side: number;
  role: number;
  /** 0 maker, 1 taker. */
  liquidity: number;
  tag: number;
  qty: bigint;
  price: bigint;
  fee: bigint;
  realized: bigint;
}

export interface WirePosition {
  qty: bigint;
  avgPrice: bigint;
  unrealized: bigint;
  mark: bigint;
  stopLossOrder: bigint;
  stopLoss: bigint;
  takeProfitOrder: bigint;
  takeProfit: bigint;
}

export interface WireAccount {
  balance: bigint;
  equity: bigint;
  realized: bigint;
  fees: bigint;
  initialMargin: bigint;
  freeMargin: bigint;
  available: bigint;
  currency: string;
}

export interface WireCallOrder {
  orderId: bigint;
  clientId: number;
  side: number;
  type: number;
  role: number;
  qty: bigint;
  price: bigint;
}

export interface WireCall {
  requestId: number;
  barIndex: number;
  time: number;
  open: bigint;
  high: bigint;
  low: bigint;
  close: bigint;
  volume: bigint;
  positionQty: bigint;
  avgPrice: bigint;
  balance: bigint;
  equity: bigint;
  orders: WireCallOrder[];
}

export interface WireRejected {
  tag: number;
  code: number;
  ref: number;
  message: string;
}

/** What `readSimEvents` reports. Every member is optional: an event with none is skipped. */
export interface SimEventSink {
  order?(update: WireOrderUpdate): void;
  fill?(fill: WireFill): void;
  position?(position: WirePosition): void;
  account?(account: WireAccount): void;
  progress?(requestId: number, done: bigint, total: bigint): void;
  /** `status` 0 done (`text` the report), 1 error, 2 cancelled (`text` a message). */
  result?(requestId: number, status: number, text: string): void;
  call?(call: WireCall): void;
  rejected?(rejected: WireRejected): void;
}

/** Reads an events buffer of the simulator and reports each event in order. Throws at the first one that breaks a rule. */
export function readSimEvents(bytes: Uint8Array, sink: SimEventSink): void {
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  for (let at = 0; at < bytes.length; ) {
    const len = framing(view, at, bytes.length, 'events');
    const tag = view.getUint16(at, true);
    const p = at + HEADER_LEN;
    const bad = (): never => {
      throw malformed('events', at, 'bad payload');
    };
    const need = (n: number): void => {
      if (len !== n) bad();
    };
    const u32 = (o: number): number => view.getUint32(p + o, true);
    const i64 = (o: number): bigint => view.getBigInt64(p + o, true);
    const u64 = (o: number): bigint => view.getBigUint64(p + o, true);
    const text = (fixed: number, byteLen: number): string => stringAt(view, p, len, fixed, byteLen) ?? bad();
    if (tag === EVENT_ORDER_UPDATE) {
      need(80);
      sink.order?.({
        orderId: u64(0),
        clientId: u32(8),
        status: u32(12),
        cancelReason: u32(16),
        role: u32(20),
        side: u32(24),
        type: u32(28),
        qty: i64(32),
        price: i64(40),
        trigger: i64(48),
        stopLoss: i64(56),
        takeProfit: i64(64),
        flags: u32(72),
        tag: u32(76),
      });
    } else if (tag === EVENT_FILL) {
      need(64);
      sink.fill?.({
        orderId: u64(0),
        time: readInt64(view, p + 8),
        side: u32(16),
        role: u32(20),
        liquidity: u32(24),
        tag: u32(28),
        qty: i64(32),
        price: i64(40),
        fee: i64(48),
        realized: i64(56),
      });
    } else if (tag === EVENT_POSITION_UPDATE) {
      need(64);
      sink.position?.({ qty: i64(0), avgPrice: i64(8), unrealized: i64(16), mark: i64(24), stopLossOrder: u64(32), stopLoss: i64(40), takeProfitOrder: u64(48), takeProfit: i64(56) });
    } else if (tag === EVENT_ACCOUNT_UPDATE) {
      if (len < 64 || u32(60) !== 0) bad();
      // Read before the call: an optional call would skip reading, and with it the checks.
      const currency = text(64, u32(56));
      sink.account?.({
        balance: i64(0),
        equity: i64(8),
        realized: i64(16),
        fees: i64(24),
        initialMargin: i64(32),
        freeMargin: i64(40),
        available: i64(48),
        currency,
      });
    } else if (tag === EVENT_BACKTEST_PROGRESS) {
      need(24);
      if (u32(4) !== 0) bad();
      sink.progress?.(u32(0), u64(8), u64(16));
    } else if (tag === EVENT_BACKTEST_RESULT) {
      if (len < 16 || u32(12) !== 0 || u32(4) > 2) bad();
      const message = text(16, u32(8));
      sink.result?.(u32(0), u32(4), message);
    } else if (tag === EVENT_STRATEGY_CALL) {
      if (len < 96 || u32(92) !== 0) bad();
      const count = u32(88);
      need(96 + 40 * count);
      const orders: WireCallOrder[] = [];
      for (let k = 0; k < count; k++) {
        const o = 96 + 40 * k;
        orders.push({ orderId: u64(o), clientId: u32(o + 8), side: u32(o + 12), type: u32(o + 16), role: u32(o + 20), qty: i64(o + 24), price: i64(o + 32) });
      }
      sink.call?.({
        requestId: u32(0),
        barIndex: u32(4),
        time: readInt64(view, p + 8),
        open: i64(16),
        high: i64(24),
        low: i64(32),
        close: i64(40),
        volume: i64(48),
        positionQty: i64(56),
        avgPrice: i64(64),
        balance: i64(72),
        equity: i64(80),
        orders,
      });
    } else if (tag === EVENT_SIM_REJECTED) {
      if (len < 16) bad();
      const message = text(16, u32(12));
      sink.rejected?.({ tag: u32(0), code: u32(4), ref: u32(8), message });
    }
    // An unknown tag is skipped.
    at = p + len;
  }
}

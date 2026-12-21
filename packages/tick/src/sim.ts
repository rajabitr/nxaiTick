// The simulator: `import { createSim, connectSim } from '@nxai/tick/sim'`. A paper broker that
// trades the bars and ticks the page sends, backtests of the built-in strategies and of
// strategies written in JavaScript, and parameter sweeps. It runs `nxt-sim.wasm` in Web Workers
// (in the page when there are none, as under Node); `connectSim` shows its orders and position
// on a chart's trading overlay. The wire format is sim-protocol.ts.

import type { Chart } from './index.js';
import type { Bars } from './protocol.js';
import {
  NO_ORDER,
  type WireAction,
  type WireCall,
  type WireConfig,
  type WireOrder,
  type WireOrderUpdate,
  type WirePosition,
  type WireRejected,
  decimal,
  readSimEvents,
  toNumber as unitsToNumber,
  units,
  writeBacktestRun,
  writeOrderCancel,
  writeOrderModify,
  writeOrderPlace,
  writePositionClose,
  writeSimBars,
  writeSimConfigure,
  writeSimTick,
  writeStrategyReply,
} from './sim-protocol.js';
import { type ModuleSource, SimCore, compileSide, loadSide } from './wasm-module.js';

export type { ReportTrade } from './trading.js';

/** An amount, a price or a quantity: a number, or a decimal string with at most 8 decimals (exact). */
export type Fixed = number | string;

/** Account, costs and fill rules. The defaults are those of the `nxt` command line. */
export interface SimConfig {
  /** Starting cash. Default 10000. */
  balance?: Fixed;
  /** Default 1. */
  leverage?: Fixed;
  /** Maintenance margin rate. Default 0. */
  maintenance?: Fixed;
  /** Fee rate of fills that take liquidity. Default 0.0004. */
  takerFee?: Fixed;
  /** Fee rate of fills that rest on the book. Default `takerFee`. */
  makerFee?: Fixed;
  /** Fee per fill. Default 0. */
  fixedFee?: Fixed;
  /** Full bid-ask spread in price units. Default 0. */
  spread?: Fixed;
  /** Price step; 0 for none. */
  tickSize?: Fixed;
  /** Quantity step; 0 for none. */
  qtyStep?: Fixed;
  /** `'none'`, `'ticks:N'` or `'atr:MULT:LEN'`, as the command line takes it, or `{ ticks }`, `{ atr, length }`. Default none. */
  slippage?: string | { ticks: number } | { atr: Fixed; length: number };
  /** A fill policy: `conservative` (default), `optimistic`, `path`, `next-open`, `signal-close`, `strict-trade-through`. */
  policy?: string;
  /** A label for the account currency, echoed in `account` events. */
  currency?: string;
}

/** The settings of a backtest besides the broker's. */
export interface BacktestConfig extends SimConfig {
  /** Close an open position at the last close. Default false. */
  closeAtEnd?: boolean;
  /** For annualized metrics. Default from the spacing of the first two bars. */
  periodsPerYear?: number;
}

export type OrderSide = 'buy' | 'sell';
export type OrderType = 'market' | 'limit' | 'stop' | 'stop-limit';

/** An order to place. */
export interface OrderRequest {
  side: OrderSide;
  /** Default `'market'`. */
  type?: OrderType;
  qty: Fixed;
  /** The limit price of a limit or stop-limit; the trigger of a stop. */
  price?: Fixed;
  /** The trigger of a stop-limit. */
  trigger?: Fixed;
  /** Exits to attach when it fills: a stop and a limit on the other side, in one OCO group. */
  stopLoss?: Fixed;
  takeProfit?: Fixed;
  reduceOnly?: boolean;
  /** An OCO group, 1 or more. */
  oco?: number;
  /** A label copied into fills and the report. */
  tag?: number;
}

/** Changes to a working order. `null` removes an entry's stop-loss or take-profit. */
export interface OrderChanges {
  price?: Fixed;
  trigger?: Fixed;
  qty?: Fixed;
  stopLoss?: Fixed | null;
  takeProfit?: Fixed | null;
}

export type OrderStatus = 'working' | 'filled' | 'cancelled' | 'rejected';
export type OrderRole = 'entry' | 'stop-loss' | 'take-profit' | 'liquidation' | 'end-of-data';

/** An order of the paper broker, as its last update said. */
export interface SimOrder {
  /** The broker's number; null for a refused order. */
  id: number | null;
  /** The number the page gave it; 0 for the broker's own orders (exits, liquidations). */
  clientId: number;
  status: OrderStatus;
  cancelReason: 'none' | 'host' | 'oco' | 'flat' | 'margin';
  role: OrderRole;
  side: OrderSide;
  type: OrderType;
  qty: number;
  /** 0 for a market order. */
  price: number;
  /** The trigger of a stop-limit, else null. */
  trigger: number | null;
  stopLoss: number | null;
  takeProfit: number | null;
  reduceOnly: boolean;
  /** A stop-limit whose trigger was reached. */
  triggered: boolean;
  tag: number;
}

export interface SimFill {
  /** Null for a liquidation. */
  orderId: number | null;
  time: number;
  side: OrderSide;
  role: OrderRole;
  liquidity: 'maker' | 'taker';
  tag: number;
  qty: number;
  /** After spread and slippage. */
  price: number;
  fee: number;
  /** The result this fill closed, before the fee. */
  realized: number;
}

/** The position. Version 0 nets every fill into one position, whose id is 1. */
export interface SimPosition {
  id: 1;
  /** Signed: negative is short, 0 flat. */
  qty: number;
  /** 0 when flat. */
  avgPrice: number;
  unrealized: number;
  /** The last close or tick price. */
  mark: number;
  /** The working stop-loss order and its trigger, or nulls. */
  stopLossOrder: number | null;
  stopLoss: number | null;
  takeProfitOrder: number | null;
  takeProfit: number | null;
}

export interface SimAccount {
  balance: number;
  equity: number;
  realized: number;
  fees: number;
  initialMargin: number;
  freeMargin: number;
  available: number;
  currency: string;
}

/** A command the simulator would not carry out. */
export interface SimRejection {
  /** The command's tag, such as 0x0063 for OrderPlace. */
  tag: number;
  /** 1 bad settings, 2 bad order, 3 bad bar, 4 unknown order, 5 overflow, 6 unexpected reply, 7 unknown strategy, 8 bad parameters, 9 not supported. */
  code: number;
  /** The command's client id or request id, else 0. */
  ref: number;
  message: string;
}

export interface BacktestProgress {
  requestId: number;
  done: number;
  total: number;
}

/** What `sim.on` reports. */
export interface SimEvents {
  order: SimOrder;
  fill: SimFill;
  position: SimPosition;
  account: SimAccount;
  rejected: SimRejection;
  progress: BacktestProgress;
  error: Error;
}

/** A bar of a JavaScript strategy, with the broker's state after the fills of the bar. */
export interface StrategyContext {
  /** The bar's index in the run, from 0. */
  index: number;
  time: number;
  open: number;
  high: number;
  low: number;
  close: number;
  volume: number;
  position: { qty: number; avgPrice: number };
  balance: number;
  equity: number;
  /** The working orders. */
  orders: { id: number; clientId: number; side: OrderSide; type: OrderType; role: OrderRole; qty: number; price: number }[];
  /** The parameters of the run, as strings. */
  params: Record<string, string>;
  /** An object of the run's own, empty at its first bar: where a strategy keeps its indicators. */
  state: Record<string, unknown>;
}

/** What a JavaScript strategy does on a bar; applied in order. */
export type StrategyAction =
  | ({ action: 'place'; clientId?: number } & OrderRequest)
  | { action: 'cancel'; id: number }
  | { action: 'cancelAll' }
  | { action: 'close'; qty?: Fixed };

export type HostStrategy = (ctx: StrategyContext) => readonly StrategyAction[] | void;

/** What `sim.backtest` runs. */
export interface BacktestOptions {
  /** A built-in strategy (`'sma-cross'`, `'rsi-reversion'`, `'donchian'`) or a function called on every bar. */
  strategy: string | HostStrategy;
  /** Parameters: numbers for a built-in strategy; any value for a function, written into the report as strings. */
  params?: Record<string, Fixed>;
  /** The report's strategy name for a function. Default `'host'`. */
  name?: string;
  bars: Bars;
  /** Only the bars with times in this range (milliseconds, both ends included). */
  range?: { from?: number; to?: number };
  config?: BacktestConfig;
  onProgress?: (progress: BacktestProgress) => void;
}

/** A trade of a report: decimals are exact strings. */
export interface ReportTradeRow {
  id: number;
  side: 'long' | 'short';
  qty: string;
  entry_bar: number;
  entry_time: number;
  entry_price: string;
  exit_bar: number;
  exit_time: number;
  exit_price: string;
  bars_held: number;
  gross: string;
  fees: string;
  net: string;
  exit_reason: string;
  initial_stop: string | null;
  r_multiple: string | null;
}

/** A backtest report: the canonical JSON `nxaitick-backtest/1` parsed, with the exact text in `raw`. */
export interface Report {
  format: string;
  strategy: { name: string; params: Record<string, string> };
  config: Record<string, string | number>;
  data: { bars: number; first_time: number; last_time: number; interval_ms: number };
  metrics: Record<string, string | number>;
  summary: Record<string, string | number>;
  trades: ReportTradeRow[];
  open_trade: unknown;
  /** Equity after each bar. */
  equity: string[];
  /** The JSON, byte for byte what `nxt backtest --json` writes. Not enumerable. */
  readonly raw: string;
}

/** One point of a sweep. */
export interface SweepRow {
  /** The point's number: the last axis changes fastest. */
  index: number;
  params: Record<string, Fixed>;
  metrics: Report['metrics'];
  report: Report;
}

export interface SimOptions {
  /** `nxt-sim.wasm`: bytes, a Response, a compiled module or a URL. Default `new URL('./nxt-sim.wasm', import.meta.url)`. */
  wasm?: ModuleSource | Promise<ModuleSource>;
  /** The most workers a sweep uses; 0 runs everything in the page. Default up to 4, one less than the cores. */
  workers?: number;
}

/** A simulator. Mistakes reject the promise of the call; `on('error')` reports the rest. */
export interface Sim {
  /** Sets the account, costs and fill rules; resets the paper broker's orders, position and account. */
  configure(config?: SimConfig): Promise<void>;
  /** Trades these bars through the paper broker, in order. */
  bars(bars: Bars): Promise<void>;
  /** One trade for the paper broker. */
  tick(tick: { time: number | Date; price: Fixed; size?: Fixed }): Promise<void>;
  /** Places an order; resolves with its first update (working, or filled at once), rejects when refused. */
  place(order: OrderRequest): Promise<SimOrder>;
  modify(id: number, changes: OrderChanges): Promise<SimOrder>;
  /** Cancels a working order, or `'all'` of them. */
  cancel(id: number | 'all'): Promise<void>;
  /** Closes the position, or `qty` of it, at market. Version 0 has one position, id 1. */
  close(positionId?: number, qty?: Fixed): Promise<void>;
  /** The working orders, by id. */
  readonly orders: ReadonlyMap<number, SimOrder>;
  /** The time of the last bar or tick the paper broker was given; null before the first. */
  readonly time: number | null;
  readonly position: SimPosition;
  readonly account: SimAccount | null;
  /** Runs a backtest on an engine of its own: the paper broker is not touched. */
  backtest(options: BacktestOptions): Promise<Report>;
  /** Runs a backtest per point of `grid` (axis name → values) across the workers; the rows come in grid order. */
  sweep(grid: Record<string, readonly Fixed[]>, options: BacktestOptions & { workers?: number }): Promise<SweepRow[]>;
  on<K extends keyof SimEvents>(name: K, handler: (value: SimEvents[K]) => void): () => void;
  /** Stops the workers and frees the engines. */
  destroy(): void;
}

// ---- Engines: in a worker, or in the page ----

interface Backend {
  open(): Promise<number>;
  run(engine: number, bytes: Uint8Array, maxBars: number): Promise<Uint8Array>;
  close(engine: number): void;
  terminate(): void;
}

class PageBackend implements Backend {
  constructor(private readonly core: Promise<SimCore>) {}
  open = async (): Promise<number> => (await this.core).open();
  run = async (engine: number, bytes: Uint8Array, maxBars: number): Promise<Uint8Array> => (await this.core).run(engine, bytes, maxBars);
  close(engine: number): void {
    void this.core.then((core) => core.close(engine), () => {});
  }
  terminate(): void {}
}

class WorkerBackend implements Backend {
  private readonly worker: Worker;
  private readonly waiting = new Map<number, [(value: never) => void, (error: Error) => void]>();
  private next = 1;

  constructor(module: WebAssembly.Module) {
    this.worker = new Worker(new URL('./sim-worker.js', import.meta.url), { type: 'module' });
    this.worker.onmessage = ({ data }: MessageEvent<{ id: number; value?: never; error?: string }>) => {
      const pending = this.waiting.get(data.id);
      this.waiting.delete(data.id);
      if (data.error !== undefined) pending?.[1](new Error(data.error));
      else pending?.[0](data.value!);
    };
    this.worker.onerror = (event) => this.fail(new Error(`nxaiTick: the simulator's worker failed (${event.message})`));
    this.worker.postMessage({ op: 'init', module });
  }

  private ask<T>(message: Record<string, unknown>, transfer: Transferable[] = []): Promise<T> {
    const id = this.next++;
    return new Promise<T>((resolve, reject) => {
      this.waiting.set(id, [resolve as (value: never) => void, reject]);
      this.worker.postMessage({ ...message, id }, transfer);
    });
  }

  open = (): Promise<number> => this.ask({ op: 'open' });
  run = (engine: number, bytes: Uint8Array, maxBars: number): Promise<Uint8Array> => {
    const copy = bytes.slice();
    return this.ask({ op: 'run', engine, bytes: copy, step: maxBars }, [copy.buffer]);
  };
  close(engine: number): void {
    this.worker.postMessage({ op: 'close', engine });
  }
  private fail(error: Error): void {
    for (const [, reject] of this.waiting.values()) reject(error);
    this.waiting.clear();
  }
  terminate(): void {
    this.worker.terminate();
    this.fail(new Error('nxaiTick: the simulator was destroyed'));
  }
}

// ---- Conversions ----

const SIDES: readonly OrderSide[] = ['buy', 'sell'];
const TYPES: readonly OrderType[] = ['market', 'limit', 'stop', 'stop-limit'];
const STATUSES: readonly OrderStatus[] = ['working', 'filled', 'cancelled', 'rejected'];
const ROLES: readonly OrderRole[] = ['entry', 'stop-loss', 'take-profit', 'liquidation', 'end-of-data'];
const REASONS = ['none', 'host', 'oco', 'flat', 'margin'] as const;
const encoder = new TextEncoder();
const LIMIT = 2n ** 53n;
const I64_MIN = -(2n ** 63n);
const I64_MAX = 2n ** 63n - 1n;

/** Units as a number: exact division where the units are a safe integer, as the simulator's own conversion. */
const num = (value: bigint): number => (value < LIMIT && value > -LIMIT ? Number(value) / 1e8 : unitsToNumber(value));
const orNull = (value: bigint): number | null => (value === 0n ? null : num(value));
const idOf = (id: bigint): number | null => (id === NO_ORDER ? null : Number(id));

const choice = <T>(list: readonly T[], value: unknown, what: string): number => {
  const index = list.indexOf(value as T);
  if (index < 0) throw new Error(`nxaiTick: ${what} ${JSON.stringify(value)} is not one of ${list.join(', ')}`);
  return index;
};

const label = (value: unknown, what: string): Uint8Array => {
  const bytes = encoder.encode(typeof value === 'string' ? value : '');
  if ((value !== undefined && typeof value !== 'string') || bytes.length > 64) throw new Error(`nxaiTick: ${what} is not a string of at most 64 bytes`);
  return bytes;
};

/** The command line's defaults, then `config`. */
export function wireConfig(config: SimConfig = {}): WireConfig {
  const fx = (key: keyof SimConfig, fallback: Fixed): bigint => units(config[key] ?? fallback, key);
  const taker = fx('takerFee', '0.0004');
  let slippageKind = 0;
  let slippageN = 0;
  let atrMult = 0n;
  const slip = config.slippage ?? 'none';
  const parts = typeof slip === 'string' ? slip.split(':') : undefined;
  if (parts ? parts[0] === 'ticks' && parts.length === 2 : 'ticks' in (slip as object)) {
    slippageKind = 1;
    slippageN = parts ? Number(parts[1]) : (slip as { ticks: number }).ticks;
  } else if (parts ? parts[0] === 'atr' && parts.length === 3 : 'atr' in (slip as object)) {
    slippageKind = 2;
    atrMult = units(parts ? parts[1] : (slip as { atr: Fixed }).atr, 'slippage ATR multiple');
    slippageN = parts ? Number(parts[2]) : (slip as { length: number }).length;
  } else if (slip !== 'none') throw new Error(`nxaiTick: slippage ${JSON.stringify(slip)} is not 'none', 'ticks:N' or 'atr:MULT:LEN'`);
  if (!Number.isInteger(slippageN) || slippageN < 0 || slippageN > 0xffffffff) throw new Error(`nxaiTick: slippage ${JSON.stringify(slip)} has no whole number of ticks or bars`);
  return {
    balance: fx('balance', 10000),
    leverage: fx('leverage', 1),
    maintenance: fx('maintenance', 0),
    makerFee: config.makerFee === undefined ? taker : fx('makerFee', 0),
    takerFee: taker,
    fixedFee: fx('fixedFee', 0),
    spread: fx('spread', 0),
    tickSize: fx('tickSize', 0),
    qtyStep: fx('qtyStep', 0),
    slippageKind,
    slippageN,
    atrMult,
    positionMode: 0,
    policy: label(config.policy, 'policy'),
    currency: label(config.currency, 'currency'),
  };
}

/** An order of the API as an order specification. */
export function wireOrder(order: OrderRequest, clientId: number): WireOrder {
  if (order === null || typeof order !== 'object') throw new Error('nxaiTick: an order is an object such as { side: "buy", qty: 1 }');
  const type = choice(TYPES, order.type ?? 'market', 'order type');
  const has = (value: unknown): boolean => value !== undefined && value !== null;
  const oco = order.oco ?? 0;
  if (!Number.isInteger(oco) || oco < 0 || oco > 0xffffffff) throw new Error(`nxaiTick: OCO group ${oco} is not a whole number`);
  return {
    side: choice(SIDES, order.side, 'order side'),
    type,
    flags: (order.reduceOnly ? 1 : 0) | (has(order.stopLoss) ? 2 : 0) | (has(order.takeProfit) ? 4 : 0) | (oco ? 8 : 0),
    oco,
    qty: units(order.qty, 'order qty'),
    price: type === 0 ? 0n : units(order.price, 'order price'),
    trigger: type === 3 ? units(order.trigger, 'order trigger') : 0n,
    stopLoss: has(order.stopLoss) ? units(order.stopLoss, 'stop-loss') : 0n,
    takeProfit: has(order.takeProfit) ? units(order.takeProfit, 'take-profit') : 0n,
    tag: order.tag ?? 0,
    clientId,
  };
}

const orderOf = (u: WireOrderUpdate): SimOrder => ({
  id: idOf(u.orderId),
  clientId: u.clientId,
  status: STATUSES[u.status] ?? 'rejected',
  cancelReason: REASONS[u.cancelReason] ?? 'none',
  role: ROLES[u.role] ?? 'entry',
  side: SIDES[u.side] ?? 'buy',
  type: TYPES[u.type] ?? 'market',
  qty: num(u.qty),
  price: num(u.price),
  trigger: orNull(u.trigger),
  stopLoss: orNull(u.stopLoss),
  takeProfit: orNull(u.takeProfit),
  reduceOnly: (u.flags & 1) !== 0,
  triggered: (u.flags & 2) !== 0,
  tag: u.tag,
});

const positionOf = (p: WirePosition): SimPosition => ({
  id: 1,
  qty: num(p.qty),
  avgPrice: num(p.avgPrice),
  unrealized: num(p.unrealized),
  mark: num(p.mark),
  stopLossOrder: idOf(p.stopLossOrder),
  stopLoss: orNull(p.stopLoss),
  takeProfitOrder: idOf(p.takeProfitOrder),
  takeProfit: orNull(p.takeProfit),
});

const FLAT: SimPosition = Object.freeze({ id: 1, qty: 0, avgPrice: 0, unrealized: 0, mark: 0, stopLossOrder: null, stopLoss: null, takeProfitOrder: null, takeProfit: null });

/** A parameter value as a JSON number token: exact for a decimal string. */
function jsonNumber(value: Fixed, key: string): string {
  if (typeof value === 'number' && Number.isFinite(value)) return JSON.stringify(value);
  if (typeof value === 'string' && /^-?\d+(\.\d+)?$/.test(value)) return value;
  throw new Error(`nxaiTick: parameter ${key} ${JSON.stringify(value)} is not a number`);
}

/** The report text parsed, with the text itself in `raw`. */
function reportOf(text: string): Report {
  const report = JSON.parse(text) as Report;
  Object.defineProperty(report, 'raw', { value: text });
  return report;
}

const join = (parts: Uint8Array[]): Uint8Array => {
  const out = new Uint8Array(parts.reduce((n, p) => n + p.length, 0));
  let at = 0;
  for (const part of parts) {
    out.set(part, at);
    at += part.length;
  }
  return out;
};

/** Bars per step of a built-in strategy: a progress event each. */
const STEP_BARS = 4096;
/** A JavaScript strategy runs in the page: it yields to it this often, in milliseconds. */
const YIELD_MS = 24;

const now = (): number => globalThis.performance?.now() ?? Date.now();

/** The actions of a JavaScript strategy as a StrategyReply. */
function actionsOf(actions: readonly StrategyAction[] | void, index: number): WireAction[] {
  if (actions === undefined || actions === null) return [];
  if (!Array.isArray(actions)) throw new Error(`nxaiTick: the strategy returned ${String(actions)} on bar ${index}, not a list of actions`);
  return actions.map((a: StrategyAction) => {
    if (a?.action === 'place') return { kind: 1, orderId: 0n, order: wireOrder(a, a.clientId ?? 0) };
    if (a?.action === 'cancel') return { kind: 2, orderId: BigInt(a.id) };
    if (a?.action === 'cancelAll') return { kind: 3, orderId: 0n };
    if (a?.action === 'close') return { kind: 4, orderId: 0n, order: { ...wireOrder({ side: 'buy', qty: 0 }, 0), qty: a.qty === undefined ? 0n : units(a.qty, 'close qty') } };
    throw new Error(`nxaiTick: the strategy returned ${JSON.stringify(a)} on bar ${index}: an action is place, cancel, cancelAll or close`);
  });
}

function contextOf(call: WireCall, params: Record<string, string>, state: Record<string, unknown>): StrategyContext {
  return {
    index: call.barIndex,
    time: call.time,
    open: num(call.open),
    high: num(call.high),
    low: num(call.low),
    close: num(call.close),
    volume: num(call.volume),
    position: { qty: num(call.positionQty), avgPrice: num(call.avgPrice) },
    balance: num(call.balance),
    equity: num(call.equity),
    orders: call.orders.map((o) => ({ id: Number(o.orderId), clientId: o.clientId, side: SIDES[o.side], type: TYPES[o.type], role: ROLES[o.role], qty: num(o.qty), price: num(o.price) })),
    params,
    state,
  };
}

// ---- The simulator ----

class Simulator implements Sim {
  orders = new Map<number, SimOrder>();
  position: SimPosition = FLAT;
  account: SimAccount | null = null;
  time: number | null = null;
  private readonly module: Promise<WebAssembly.Module>;
  private readonly useWorkers: boolean;
  private readonly maxWorkers: number;
  private readonly workers: Backend[] = [];
  private page: Backend | undefined;
  private paper: Promise<[Backend, number]> | undefined;
  private chain: Promise<unknown> = Promise.resolve();
  private readonly handlers = new Map<string, Set<(value: never) => void>>();
  private nextClient = 1;
  private nextRequest = 1;
  private destroyed = false;

  constructor(options: SimOptions) {
    this.module = compileSide(options.wasm ?? new URL('./nxt-sim.wasm', import.meta.url), 'nxt-sim.wasm');
    // Unhandled until a call needs it; the call then rejects with it.
    this.module.catch(() => {});
    const cores = globalThis.navigator?.hardwareConcurrency ?? 2;
    this.maxWorkers = Math.max(0, Math.floor(options.workers ?? Math.min(4, Math.max(1, cores - 1))));
    this.useWorkers = typeof Worker === 'function' && this.maxWorkers > 0;
  }

  on<K extends keyof SimEvents>(name: K, handler: (value: SimEvents[K]) => void): () => void {
    let set = this.handlers.get(name);
    if (!set) this.handlers.set(name, (set = new Set()));
    set.add(handler as (value: never) => void);
    return () => set.delete(handler as (value: never) => void);
  }

  private emit<K extends keyof SimEvents>(name: K, value: SimEvents[K]): void {
    for (const handler of this.handlers.get(name) ?? []) {
      try {
        handler(value as never);
      } catch (error) {
        if (name !== 'error') this.emit('error', error instanceof Error ? error : new Error(String(error)));
      }
    }
  }

  /** The engines in the page, for JavaScript strategies and when there are no workers. */
  private pageBackend(): Backend {
    return (this.page ??= new PageBackend(loadSide(this.module, 'nxs', 'nxt-sim.wasm').then((side) => new SimCore(side))));
  }

  /** Up to `count` backends: workers when there are any. */
  private async pool(count: number): Promise<Backend[]> {
    if (!this.useWorkers) return [this.pageBackend()];
    const module = await this.module;
    while (this.workers.length < Math.max(1, Math.min(count, this.maxWorkers))) this.workers.push(new WorkerBackend(module));
    return this.workers.slice(0, Math.max(1, Math.min(count, this.maxWorkers)));
  }

  private alive(): void {
    if (this.destroyed) throw new Error('nxaiTick: the simulator was destroyed');
  }

  // ---- The paper broker ----

  /** Runs `bytes` on the paper engine, in the order of the calls, and reports its events. */
  private send(bytes: Uint8Array): Promise<{ orders: WireOrderUpdate[]; rejected: WireRejected[] }> {
    const run = this.chain.then(async () => {
      this.alive();
      this.paper ??= this.pool(1).then(async ([backend]) => [backend, await backend.open()]);
      const [backend, engine] = await this.paper;
      const events = await backend.run(engine, bytes, 0);
      const orders: WireOrderUpdate[] = [];
      const rejected: WireRejected[] = [];
      const later: (() => void)[] = [];
      readSimEvents(events, {
        order: (u) => {
          orders.push(u);
          const order = orderOf(u);
          if (order.id !== null) {
            if (order.status === 'working') this.orders.set(order.id, order);
            else this.orders.delete(order.id);
          }
          later.push(() => this.emit('order', order));
        },
        fill: (f) => {
          const fill: SimFill = {
            orderId: idOf(f.orderId),
            time: f.time,
            side: SIDES[f.side],
            role: ROLES[f.role],
            liquidity: f.liquidity ? 'taker' : 'maker',
            tag: f.tag,
            qty: num(f.qty),
            price: num(f.price),
            fee: num(f.fee),
            realized: num(f.realized),
          };
          later.push(() => this.emit('fill', fill));
        },
        position: (p) => {
          const position = (this.position = positionOf(p));
          later.push(() => this.emit('position', position));
        },
        account: (a) => {
          const account: SimAccount = (this.account = {
            balance: num(a.balance),
            equity: num(a.equity),
            realized: num(a.realized),
            fees: num(a.fees),
            initialMargin: num(a.initialMargin),
            freeMargin: num(a.freeMargin),
            available: num(a.available),
            currency: a.currency,
          });
          later.push(() => this.emit('account', account));
        },
        rejected: (r) => {
          rejected.push(r);
          later.push(() => this.emit('rejected', { ...r }));
        },
      });
      for (const report of later) report();
      return { orders, rejected };
    });
    this.chain = run.catch(() => {});
    return run;
  }

  /** Sends a command and rejects with the message of a SimRejected for its tag. */
  private async command(bytes: Uint8Array, tag: number): Promise<WireOrderUpdate[]> {
    const { orders, rejected } = await this.send(bytes);
    const refused = rejected.find((r) => r.tag === tag);
    if (refused) throw new Error(`nxaiTick: ${refused.message}`);
    return orders;
  }

  async configure(config?: SimConfig): Promise<void> {
    await this.command(writeSimConfigure(wireConfig(config)), 0x60);
  }

  async bars(bars: Bars): Promise<void> {
    const times = Array.isArray(bars) ? bars.map((bar) => bar.time) : (bars as { time: ArrayLike<number> }).time;
    const bytes = writeSimBars(1, bars);
    if (times.length) this.time = times[times.length - 1];
    await this.command(bytes, 0x61);
  }

  async tick(tick: { time: number | Date; price: Fixed; size?: Fixed }): Promise<void> {
    const time = tick?.time instanceof Date ? tick.time.getTime() : tick?.time;
    if (!Number.isSafeInteger(time)) throw new Error(`nxaiTick: tick time ${String(time)} is not a time in milliseconds`);
    const bytes = writeSimTick(time as number, units(tick.price, 'tick price'), units(tick.size ?? 0, 'tick size'));
    this.time = time as number;
    await this.command(bytes, 0x62);
  }

  async place(order: OrderRequest): Promise<SimOrder> {
    const clientId = this.nextClient++;
    if (this.nextClient > 0xffffffff) this.nextClient = 1;
    const { orders, rejected } = await this.send(writeOrderPlace(wireOrder(order, clientId)));
    const update = orders.find((u) => u.clientId === clientId);
    if (!update || update.status === 3) {
      throw new Error(`nxaiTick: ${rejected.find((r) => r.tag === 0x63)?.message ?? 'the order was refused'}`);
    }
    return orderOf(update);
  }

  async modify(id: number, changes: OrderChanges): Promise<SimOrder> {
    const c = changes ?? {};
    const has = (value: unknown): boolean => value !== undefined;
    const flags =
      (has(c.price) ? 1 : 0) |
      (has(c.trigger) ? 2 : 0) |
      (has(c.qty) ? 4 : 0) |
      (has(c.stopLoss) && c.stopLoss !== null ? 8 : 0) |
      (has(c.takeProfit) && c.takeProfit !== null ? 16 : 0) |
      (c.stopLoss === null ? 32 : 0) |
      (c.takeProfit === null ? 64 : 0);
    const fx = (value: Fixed | null | undefined, what: string): bigint => (value === undefined || value === null ? 0n : units(value, what));
    const orders = await this.command(
      writeOrderModify(BigInt(id), flags, fx(c.price, 'price'), fx(c.trigger, 'trigger'), fx(c.qty, 'qty'), fx(c.stopLoss, 'stop-loss'), fx(c.takeProfit, 'take-profit')),
      0x64,
    );
    const update = orders.find((u) => u.orderId === BigInt(id));
    return update ? orderOf(update) : this.orders.get(id)!;
  }

  async cancel(id: number | 'all'): Promise<void> {
    await this.command(writeOrderCancel(id === 'all' ? NO_ORDER : BigInt(id)), 0x65);
  }

  async close(_positionId = 1, qty?: Fixed): Promise<void> {
    const clientId = this.nextClient++;
    await this.command(writePositionClose(qty === undefined ? 0n : units(qty, 'close qty'), clientId), 0x66);
  }

  // ---- Backtests ----

  backtest(options: BacktestOptions): Promise<Report> {
    return (async () => {
      this.alive();
      const [backend] = typeof options?.strategy === 'function' ? [this.pageBackend()] : await this.pool(1);
      return this.run(backend, options);
    })();
  }

  private async run(backend: Backend, options: BacktestOptions): Promise<Report> {
    if (options === null || typeof options !== 'object') throw new Error('nxaiTick: a backtest needs { strategy, bars }');
    const { strategy, params = {}, config = {}, range = {} } = options;
    const host = typeof strategy === 'function' ? strategy : undefined;
    let name: string;
    let json: string;
    const strings: Record<string, string> = {};
    if (host) {
      for (const [key, value] of Object.entries(params)) strings[key] = String(value);
      name = 'host';
      json = JSON.stringify({ name: options.name ?? 'host', params: strings });
    } else if (typeof strategy === 'string') {
      name = strategy;
      json = `{${Object.entries(params)
        .map(([key, value]) => `${JSON.stringify(key)}:${jsonNumber(value, key)}`)
        .join(',')}}`;
    } else throw new Error(`nxaiTick: strategy ${String(strategy)} is not a name nor a function`);
    const bound = (value: number | undefined, fallback: bigint, what: string): bigint => {
      if (value === undefined) return fallback;
      if (!Number.isSafeInteger(value)) throw new Error(`nxaiTick: range ${what} ${value} is not a time in milliseconds`);
      return BigInt(value);
    };
    const ppy = config.periodsPerYear ?? 0;
    if (!Number.isSafeInteger(ppy) || ppy < 0) throw new Error(`nxaiTick: periodsPerYear ${ppy} is not a whole number`);
    const requestId = this.nextRequest++;
    let input = join([
      writeSimConfigure(wireConfig(config)),
      writeSimBars(0, options.bars),
      writeBacktestRun(requestId, !!config.closeAtEnd, bound(range.from, I64_MIN, 'from'), bound(range.to, I64_MAX, 'to'), BigInt(ppy), encoder.encode(name), encoder.encode(json)),
    ]);
    const engine = await backend.open();
    const state: Record<string, unknown> = {};
    let rested = now();
    try {
      for (;;) {
        const events = await backend.run(engine, input, host ? 0 : STEP_BARS);
        let result: [number, string] | undefined;
        let call: WireCall | undefined;
        let refused: WireRejected | undefined;
        readSimEvents(events, {
          progress: (request, done, total) => {
            const progress = { requestId: request, done: Number(done), total: Number(total) };
            options.onProgress?.(progress);
            this.emit('progress', progress);
          },
          result: (_request, status, text) => (result = [status, text]),
          call: (c) => (call = c),
          rejected: (r) => {
            if (r.tag === 0x60 || r.tag === 0x61) refused ??= r;
            else this.emit('rejected', { ...r });
          },
        });
        if (refused) throw new Error(`nxaiTick: ${refused.message}`);
        if (result) {
          if (result[0] !== 0) throw new Error(`nxaiTick: the backtest ${result[0] === 2 ? 'was cancelled' : 'failed'}: ${result[1]}`);
          return reportOf(result[1]);
        }
        input = new Uint8Array(0);
        if (call && host) {
          const c: WireCall = call;
          input = writeStrategyReply(c.requestId, c.barIndex, actionsOf(host(contextOf(c, strings, state)), c.barIndex));
          if (now() - rested > YIELD_MS) {
            await new Promise((resolve) => setTimeout(resolve, 0));
            rested = now();
          }
        }
        this.alive();
      }
    } finally {
      backend.close(engine);
    }
  }

  async sweep(grid: Record<string, readonly Fixed[]>, options: BacktestOptions & { workers?: number }): Promise<SweepRow[]> {
    this.alive();
    if (grid === null || typeof grid !== 'object') throw new Error('nxaiTick: a grid is an object of axes such as { fast: [5, 10], slow: [20, 30] }');
    const axes = Object.entries(grid);
    for (const [key, values] of axes) if (!Array.isArray(values)) throw new Error(`nxaiTick: grid axis ${key} is not a list of values`);
    const count = axes.reduce((n, [, values]) => n * values.length, 1);
    const point = (index: number): Record<string, Fixed> => {
      const values: Record<string, Fixed> = {};
      for (let k = axes.length - 1; k >= 0; k--) {
        const list = axes[k][1];
        values[axes[k][0]] = list[index % list.length];
        index = Math.floor(index / list.length);
      }
      // In axis order, as the command line writes them.
      return Object.fromEntries(axes.map(([key]) => [key, values[key]]));
    };
    const backends = typeof options?.strategy === 'function' ? [this.pageBackend()] : await this.pool(options?.workers ?? this.maxWorkers);
    const rows: SweepRow[] = new Array(count);
    let next = 0;
    await Promise.all(
      backends.map(async (backend) => {
        while (next < count) {
          const index = next++;
          const params = point(index);
          const report = await this.run(backend, { ...options, params: { ...options.params, ...params } });
          rows[index] = { index, params, metrics: report.metrics, report };
        }
      }),
    );
    return rows;
  }

  destroy(): void {
    if (this.destroyed) return;
    this.destroyed = true;
    for (const worker of this.workers) worker.terminate();
    this.workers.length = 0;
    this.handlers.clear();
  }
}

/** Makes a simulator. It loads `nxt-sim.wasm` in the background; calls wait for it. */
export function createSim(options: SimOptions = {}): Sim {
  return new Simulator(options);
}

// ---- Paper trading on a chart ----

const LINE_KINDS = { market: 'market', limit: 'limit', stop: 'stop', 'stop-limit': 'stop-limit' } as const;
/** The largest order line id is 0xFFFFFFFE, so the largest order id drawn is one less. */
const LAST_LINE = 0xffff_fffe;
const SHORT = { market: 'MKT', limit: 'LMT', stop: 'STP', 'stop-limit': 'STP LMT' } as const;

/** A quantity as shown: the units' exact decimal. */
const qtyText = (qty: number): string => decimal(units(Math.abs(qty), 'qty'));

/**
 * Paper trading on a chart: the simulator's working orders become order lines, its stop-loss
 * and take-profit exits too (`SL` a stop line, `TP` a take-profit line), and its position a
 * position line. Each line has `since` the time the paper broker had when it first saw the
 * order, so a replay before it hides it. Dragging an order line modifies the order or the
 * exit, its × cancels it, and the position's × closes it. Returns a function that disconnects them and removes
 * the lines. Show a finished backtest with `chart.trading.setTrades(report.trades)`.
 *
 * The simulator numbers orders from 0 and an order line's id is not 0, so the line of order
 * `n` has id `n + 1`.
 */
export function connectSim(chart: Chart, sim: Sim): () => void {
  const lines = new Set<number>();
  /** When each line's order was first seen, in the paper broker's time. */
  const since = new Map<number, number | undefined>();
  const show = (order: SimOrder): void => {
    // Liquidations and end-of-data closes are not drawn, nor an id past what a line id holds.
    const exit = order.role === 'stop-loss' || order.role === 'take-profit';
    if (order.id === null || (order.role !== 'entry' && !exit) || order.id >= LAST_LINE) return;
    const line = order.id + 1;
    if (order.status !== 'working') {
      since.delete(line);
      if (lines.delete(line)) chart.trading.removeOrder(line);
      return;
    }
    lines.add(line);
    if (!since.has(line)) since.set(line, sim.time ?? undefined);
    const stopLimit = order.type === 'stop-limit';
    chart.trading.setOrder({
      id: line,
      side: order.side,
      kind: order.role === 'take-profit' ? 'take-profit' : LINE_KINDS[order.type],
      price: order.price,
      price2: stopLimit && order.trigger !== null ? order.trigger : undefined,
      qty: qtyText(order.qty),
      label: exit ? (order.role === 'stop-loss' ? 'SL' : 'TP') : SHORT[order.type],
      draggable: order.type !== 'market',
      since: since.get(line),
    });
  };
  const showPosition = (p: SimPosition): void => {
    if (p.qty === 0) return chart.trading.removePosition(1);
    chart.trading.setPosition({
      id: 1,
      side: p.qty > 0 ? 'long' : 'short',
      price: p.avgPrice,
      qty: qtyText(p.qty),
      pnl: p.unrealized,
    });
  };
  const report = (error: unknown): void => console.warn(error instanceof Error ? error.message : error);
  const off = [
    sim.on('order', show),
    sim.on('position', showPosition),
    // A change the broker refused leaves the order as it was: draw it there again.
    sim.on('rejected', (r) => {
      if (r.tag === 0x64) for (const order of sim.orders.values()) show(order);
      if (r.tag === 0x64) showPosition(sim.position);
    }),
    chart.on('order:drag', ({ id, which, price, phase }) => {
      if (phase === 'done' && lines.has(id)) sim.modify(id - 1, which === 'price2' ? { trigger: price } : { price }).catch(report);
    }),
    chart.on('order:cancel', ({ id }) => lines.has(id) && sim.cancel(id - 1).catch(report)),
    chart.on('position:close', () => sim.close(1).catch(report)),
  ];
  for (const order of sim.orders.values()) show(order);
  showPosition(sim.position);
  return () => {
    for (const stop of off) stop();
    for (const id of lines) chart.trading.removeOrder(id);
    lines.clear();
    since.clear();
    chart.trading.removePosition(1);
  };
}

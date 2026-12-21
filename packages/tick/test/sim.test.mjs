// The simulator (M7) on the host side: the writers and the reader of sim-protocol.ts against
// every byte example of docs/reference/sim-protocol.md, the paper broker through `createSim`,
// backtests that equal the `nxt` command line byte for byte, a JavaScript SMA cross that
// equals the built-in one, sweeps, and `connectSim` on a chart's trading overlay.
//
// Determinism: the reports of `sim.backtest` are compared with reports the `nxt` command line
// wrote for the same bars and settings, committed in test/fixtures (the command lines are in
// CLI below). When target/debug/nxt or target/release/nxt exists, the test also runs it and
// compares with its output of the moment.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { existsSync, mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import * as sp from '../dist/sim-protocol.js';
import { connectSim, createSim, wireConfig, wireOrder } from '../dist/sim.js';

const ROOT = new URL('../../../', import.meta.url);
const wasm = readFileSync(new URL('packages/tick/dist/nxt-sim.wasm', ROOT));
const SPEC = readFileSync(new URL('docs/reference/sim-protocol.md', ROOT), 'utf8');
const CSV = new URL('crates/nxt-backtest/tests/fixtures/btcusdt-1h.csv', ROOT);
const BTC = readFileSync(CSV, 'utf8')
  .trim()
  .split('\n')
  .slice(1)
  .map((line) => {
    const [time, open, high, low, close, volume] = line.split(',').map(Number);
    return { time, open, high, low, close, volume };
  });

/** The byte example of the specification under `heading`. */
function example(heading) {
  let current = '';
  let bytes;
  let other = false;
  for (const line of SPEC.split('\n')) {
    if (bytes) {
      if (line === '```') {
        if (current === heading) return Uint8Array.from(bytes);
        bytes = undefined;
      } else for (const token of line.split('   ')[0].split(/\s+/).filter(Boolean)) bytes.push(parseInt(token, 16));
    } else if (other) {
      if (line === '```') other = false;
    } else if (line === '```') bytes = [];
    else if (line.startsWith('```')) other = true;
    else if (line.startsWith('#')) current = line.replace(/^#+/, '').trim();
  }
  assert.fail(`the specification has an example under ${heading}`);
}

const T0 = 1_767_225_600_000;
const u = (text) => sp.units(text, 'test');
const utf8 = (text) => new TextEncoder().encode(text);

// ---- The wire ----

test('fixed point: exact decimal strings, numbers rounded to 8 decimals, and refusals', () => {
  assert.equal(u('10000'), 1_000_000_000_000n);
  assert.equal(u('0.0004'), 40_000n);
  assert.equal(u('-1.5'), -150_000_000n);
  assert.equal(sp.units(0.1 + 0.2, 'x'), 30_000_000n);
  assert.equal(sp.units(87654.32, 'x'), 8_765_432_000_000n);
  // 0.29 * 1e8 and 4.35 * 1e8 fall just short of the whole numbers they stand for.
  assert.equal(sp.units(0.29, 'x'), 29_000_000n);
  assert.equal(sp.units(4.35, 'x'), 435_000_000n);
  assert.equal(sp.units(-0.57, 'x'), -57_000_000n);
  assert.equal(sp.decimal(-150_000_000n), '-1.5');
  assert.equal(sp.decimal(1n), '0.00000001');
  assert.equal(sp.decimal(1_000_000_000_000n), '10000');
  for (const bad of ['1.123456789', '1e3', '', ' 1', NaN, Infinity, null, '92233720368.54775808']) {
    assert.throws(() => sp.units(bad, 'price'), /^Error: nxaiTick: price .* is not a number with at most 8 decimals$/);
  }
});

test('the writers write every command example of the specification', () => {
  const config = wireConfig({ balance: 10000, takerFee: '0.0004', makerFee: '0.0002', tickSize: '0.01', qtyStep: '0.001', slippage: 'ticks:2', policy: 'conservative', currency: 'USDT' });
  assert.deepEqual(sp.writeSimConfigure(config), example('`0x0060` SimConfigure'));
  assert.deepEqual(wireConfig({ balance: 10000, takerFee: '0.0004', makerFee: '0.0002', tickSize: '0.01', qtyStep: '0.001', slippage: { ticks: 2 }, policy: 'conservative', currency: 'USDT' }), config);
  assert.deepEqual(sp.writeSimBars(1, [{ time: T0, open: 100, high: 110.5, low: 99.5, close: 105.25, volume: 1200 }]), example('`0x0061` SimBars'));
  assert.deepEqual(sp.writeSimBars(1, { time: [T0], open: [100], high: [110.5], low: [99.5], close: [105.25], volume: [1200] }), example('`0x0061` SimBars'));
  assert.deepEqual(sp.writeSimTick(T0 + 30_000, u('105.5'), u('0.25')), example('`0x0062` SimTick'));
  assert.deepEqual(sp.writeOrderPlace(wireOrder({ side: 'buy', type: 'limit', qty: 0.5, price: 100, stopLoss: 95 }, 17)), example('`0x0063` OrderPlace'));
  assert.deepEqual(sp.writeOrderModify(3n, 1, u('97.5'), 0n, 0n, 0n, 0n), example('`0x0064` OrderModify'));
  assert.deepEqual(sp.writeOrderCancel(sp.NO_ORDER), example('`0x0065` OrderCancel'));
  assert.deepEqual(sp.writePositionClose(u('0.2'), 18), example('`0x0066` PositionClose'));
  assert.deepEqual(sp.writeBacktestRun(5, true, -(2n ** 63n), 2n ** 63n - 1n, 0n, utf8('sma-cross'), utf8('{"fast":10}')), example('`0x0067` BacktestRun'));
  assert.deepEqual(
    sp.writeStrategyReply(5, 30, [{ kind: 1, orderId: 0n, order: wireOrder({ side: 'sell', qty: 1 }, 30) }]),
    example('`0x0068` StrategyReply'),
  );
});

test('the reader reads every event example of the specification', () => {
  const seen = [];
  const sink = Object.fromEntries(['order', 'fill', 'position', 'account', 'progress', 'result', 'call', 'rejected'].map((name) => [name, (...args) => seen.push([name, ...args])]));
  const heading = ['`0x0260` OrderUpdate', '`0x0261` Fill', '`0x0262` PositionUpdate', '`0x0263` AccountUpdate', '`0x0264` BacktestProgress', '`0x0265` BacktestResult', '`0x0266` StrategyCall', '`0x0267` SimRejected'];
  const all = heading.map(example);
  const joined = new Uint8Array(all.reduce((n, b) => n + b.length, 0));
  all.reduce((at, b) => (joined.set(b, at), at + b.length), 0);
  sp.readSimEvents(joined, sink);
  assert.deepEqual(seen, [
    ['order', { orderId: 3n, clientId: 17, status: 0, cancelReason: 0, role: 0, side: 0, type: 1, qty: u('0.5'), price: u('100'), trigger: 0n, stopLoss: u('95'), takeProfit: 0n, flags: 0, tag: 0 }],
    ['fill', { orderId: 3n, time: T0 + 60_000, side: 0, role: 0, liquidity: 0, tag: 0, qty: u('0.5'), price: u('100'), fee: u('0.01'), realized: 0n }],
    ['position', { qty: u('0.5'), avgPrice: u('100'), unrealized: u('0.75'), mark: u('101.5'), stopLossOrder: 4n, stopLoss: u('95'), takeProfitOrder: sp.NO_ORDER, takeProfit: 0n }],
    ['account', { balance: u('9999.99'), equity: u('10000.74'), realized: 0n, fees: u('0.01'), initialMargin: u('50'), freeMargin: u('10000.69'), available: u('9950.74'), currency: 'USDT' }],
    ['progress', 5, 4096n, 100000n],
    ['result', 5, 2, 'cancelled by a later BacktestRun'],
    [
      'call',
      {
        requestId: 5, barIndex: 30, time: T0 + 30 * 60_000, open: u('100'), high: u('101'), low: u('99'), close: u('100.5'), volume: u('12'),
        positionQty: u('1'), avgPrice: u('98'), balance: u('10000'), equity: u('10002.5'),
        orders: [{ orderId: 7n, clientId: 0, side: 1, type: 2, role: 1, qty: u('1'), price: u('95') }],
      },
    ],
    ['rejected', { tag: 0x65, code: 4, ref: 0, message: 'order 9 is not working' }],
  ]);
  // An unknown tag is skipped; a broken event is refused with its offset.
  assert.doesNotThrow(() => sp.readSimEvents(Uint8Array.of(0x99, 0x02, 0, 0, 0, 0, 0, 0), {}));
  const short = example('`0x0261` Fill').slice(0, 64);
  short[4] = 56;
  assert.throws(() => sp.readSimEvents(short, {}), /malformed events at offset 0 \(bad payload\)/);
  const padding = example('`0x0267` SimRejected');
  padding[47] = 1;
  assert.throws(() => sp.readSimEvents(padding, {}), /bad payload/);
});

// ---- The paper broker ----

const sim = (t, options) => {
  const s = createSim({ wasm, workers: 0, ...options });
  t.after(() => s.destroy());
  return s;
};

const bar = (k, open, high, low, close) => ({ time: T0 + k * 60_000, open, high, low, close, volume: 1 });

test('paper trading: place, fill, position, account, modify, cancel, close, and the events in order', async (t) => {
  const s = sim(t);
  const seen = [];
  for (const name of ['order', 'fill', 'position', 'account', 'rejected']) s.on(name, (value) => seen.push([name, value]));
  await s.configure({ balance: 10000, takerFee: 0, makerFee: 0, currency: 'USDT' });
  assert.deepEqual(s.account, { balance: 10000, equity: 10000, realized: 0, fees: 0, initialMargin: 0, freeMargin: 10000, available: 10000, currency: 'USDT' });
  await s.bars([bar(0, 100, 101, 99, 100)]);
  const limit = await s.place({ side: 'buy', type: 'limit', qty: 1, price: 98, stopLoss: 95, takeProfit: 110 });
  assert.deepEqual([limit.status, limit.type, limit.price, limit.stopLoss, limit.takeProfit, limit.clientId > 0], ['working', 'limit', 98, 95, 110, true]);
  assert.deepEqual([...s.orders.keys()], [limit.id]);
  const moved = await s.modify(limit.id, { price: 99 });
  assert.equal(moved.price, 99);
  seen.length = 0;
  await s.bars([bar(1, 100, 100.5, 98.5, 100)]);
  const fills = seen.filter(([name]) => name === 'fill').map(([, f]) => [f.side, f.role, f.qty, f.price]);
  assert.deepEqual(fills, [['buy', 'entry', 1, 99]]);
  assert.deepEqual([s.position.qty, s.position.avgPrice, s.position.stopLoss, s.position.takeProfit], [1, 99, 95, 110]);
  assert.ok(s.position.stopLossOrder > 0 && s.position.takeProfitOrder > 0);
  assert.deepEqual([...s.orders.values()].map((o) => o.role).sort(), ['stop-loss', 'take-profit']);
  // The stop moves with a modify of its order, as a dragged stop line does.
  await s.modify(s.position.stopLossOrder, { price: 96 });
  assert.equal(s.position.stopLoss, 96);
  await s.tick({ time: T0 + 2 * 60_000 + 1, price: 101, size: 0.1 });
  assert.equal(s.position.unrealized, 2);
  await s.close(1);
  await s.bars([bar(3, 101, 101, 101, 101)]);
  assert.equal(s.position.qty, 0);
  assert.equal(s.orders.size, 0, 'the exits went with the position');
  assert.equal(s.account.balance, 10002);
  // Refusals reject the call, and are reported.
  await assert.rejects(s.cancel(999), /order 999 is not working/);
  await assert.rejects(s.place({ side: 'buy', type: 'limit', qty: 1, price: -5 }), /nxaiTick: .*/);
  await assert.rejects(s.close(), /nxaiTick: .*/);
  await assert.rejects(s.bars([bar(0, 1, 1, 1, 1)]), /nxaiTick: .*/, 'a bar before the last one');
  await assert.rejects(s.configure({ leverage: 0 }), /nxaiTick: .*/);
  assert.deepEqual(seen.filter(([name]) => name === 'rejected').map(([, r]) => [r.tag, r.code]), [[0x65, 4], [0x63, 2], [0x66, 2], [0x61, 3], [0x60, 1]]);
  // Mistakes the host sees are refused before anything is sent.
  await assert.rejects(s.place({ side: 'up', qty: 1 }), /order side "up" is not one of buy, sell/);
  await assert.rejects(s.place({ side: 'buy', qty: '1.123456789' }), /order qty "1.123456789" is not a number with at most 8 decimals/);
  await s.cancel('all');
});

// ---- Backtests ----

const CLI = [
  ['backtest-btcusdt-1h-sma-cross.json', ['--strategy', 'sma-cross', '--param', 'fast=10', '--param', 'slow=30', '--param', 'qty=0.5', '--balance', '100000', '--fee', '0.0004', '--maker-fee', '0.0002', '--spread', '0.01', '--slippage', 'atr:0.05:14', '--tick-size', '0.01', '--qty-step', '0.00001', '--close-at-end']],
  ['backtest-btcusdt-1h-donchian.json', ['--strategy', 'donchian']],
];
const SMA_CONFIG = { balance: 100000, takerFee: 0.0004, makerFee: 0.0002, spread: 0.01, slippage: 'atr:0.05:14', tickSize: 0.01, qtyStep: '0.00001', closeAtEnd: true };
const committed = (name) => readFileSync(new URL(`fixtures/${name}`, import.meta.url), 'utf8');

test('a backtest gives byte for byte the report of the nxt command line', async (t) => {
  const s = sim(t);
  const progress = [];
  const sma = await s.backtest({ strategy: 'sma-cross', params: { fast: 10, slow: 30, qty: '0.5' }, bars: BTC, config: SMA_CONFIG, onProgress: (p) => progress.push(p) });
  assert.equal(sma.raw, committed(CLI[0][0]));
  assert.deepEqual(Object.keys(sma), ['format', 'strategy', 'config', 'data', 'metrics', 'summary', 'trades', 'open_trade', 'equity'], 'raw is not enumerable');
  assert.equal(sma.trades.length, 33);
  assert.equal(sma.metrics.final_equity, '109669.268006');
  assert.ok(progress.length >= 1 && progress.every((p) => p.done <= p.total && p.total === 999));
  const donchian = await s.backtest({ strategy: 'donchian', bars: BTC });
  assert.equal(donchian.raw, committed(CLI[1][0]));
  // The command line of the moment, when it is built.
  const nxt = ['release', 'debug'].map((p) => new URL(`target/${p}/nxt`, ROOT)).find((url) => existsSync(url));
  if (nxt) {
    const dir = mkdtempSync(path.join(tmpdir(), 'nxt-sim-'));
    try {
      for (const [name, args] of CLI) {
        const out = path.join(dir, name);
        execFileSync(nxt.pathname.replace(/%28/g, '(').replace(/%29/g, ')'), ['backtest', '--bars', decodeURIComponent(CSV.pathname), ...args, '--json', out], { stdio: 'ignore' });
        assert.equal(readFileSync(out, 'utf8'), committed(name), `${name} is what nxt writes now`);
      }
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  } else t.diagnostic('target/*/nxt is not built: compared with the committed reports only');
});

/** An exact running sum, as the moving sums of nxt-indicators. */
class Sum {
  sum = 0;
  comp = 0;
  add(x) {
    const t = this.sum + x;
    this.comp += Math.abs(this.sum) >= Math.abs(x) ? this.sum - t + x : x - t + this.sum;
    this.sum = t;
  }
}
const sma = (n) => {
  const ring = [];
  const sum = new Sum();
  return (x) => {
    ring.push(x);
    if (ring.length > n) sum.add(-ring.shift());
    sum.add(x);
    return ring.length === n ? (sum.sum + sum.comp) / n : NaN;
  };
};

/** The SMA cross of nxt-backtest, in JavaScript: reverse on a cross, `qty` plus what is held. */
function smaCross(ctx) {
  const st = ctx.state;
  st.fast ??= sma(Number(ctx.params.fast));
  st.slow ??= sma(Number(ctx.params.slow));
  const fast = st.fast(ctx.close);
  const slow = st.slow(ctx.close);
  const prev = st.prev;
  st.prev = [fast, slow];
  if (!prev || [fast, slow, ...prev].some(Number.isNaN)) return [];
  const pos = ctx.position.qty;
  const qty = (Number(ctx.params.qty) + Math.abs(pos)).toFixed(8);
  if (prev[0] <= prev[1] && fast > slow && pos <= 0) return [{ action: 'place', side: 'buy', qty }];
  if (prev[0] >= prev[1] && fast < slow && pos >= 0) return [{ action: 'place', side: 'sell', qty }];
  return [];
}

test('a JavaScript strategy answering the calls equals the built-in SMA cross', async (t) => {
  const s = sim(t);
  const host = await s.backtest({ strategy: smaCross, name: 'sma_cross', params: { fast: 10, slow: 30, qty: '0.5' }, bars: BTC, config: SMA_CONFIG });
  assert.equal(host.raw, committed(CLI[0][0]), 'the whole report, name and parameters included');
  const other = await s.backtest({ strategy: smaCross, params: { fast: 5, slow: 20, qty: 0.05 }, bars: BTC });
  const builtIn = await s.backtest({ strategy: 'sma-cross', params: { fast: 5, slow: 20, qty: 0.05 }, bars: BTC });
  assert.deepEqual(other.strategy, { name: 'host', params: { fast: '5', slow: '20', qty: '0.05' } });
  assert.deepEqual({ ...other, strategy: null }, { ...builtIn, strategy: null }, 'the same but for the name and parameters');
  assert.ok(builtIn.trades.length > 0);
});

test('a range, periods per year, and the errors of a backtest', async (t) => {
  const s = sim(t);
  const part = await s.backtest({ strategy: 'sma-cross', bars: BTC, range: { from: BTC[100].time, to: BTC[599].time }, config: { periodsPerYear: 365 } });
  assert.deepEqual([part.data.bars, part.data.first_time, part.data.last_time, part.config.periods_per_year], [500, BTC[100].time, BTC[599].time, 365]);
  await assert.rejects(s.backtest({ strategy: 'martingale', bars: BTC }), /nxaiTick: the backtest failed: .*martingale/);
  await assert.rejects(s.backtest({ strategy: 'sma-cross', params: { fast: 40, slow: 30 }, bars: BTC }), /the backtest failed/);
  await assert.rejects(s.backtest({ strategy: 'sma-cross', bars: BTC, config: { leverage: 0 } }), /nxaiTick: /);
  await assert.rejects(s.backtest({ strategy: 'sma-cross', bars: [bar(0, 10, 9, 11, 10)] }), /refused the commands \(bad payload\)/);
  await assert.rejects(s.backtest({ strategy: 'sma-cross', params: { fast: 'ten' }, bars: BTC }), /parameter fast "ten" is not a number/);
  await assert.rejects(s.backtest({ strategy: () => 'buy', bars: BTC }), /the strategy returned buy on bar 0, not a list of actions/);
  await assert.rejects(s.backtest({ strategy: () => [{ action: 'hold' }], bars: BTC }), /an action is place, cancel, cancelAll or close/);
  // The paper broker is not touched by backtests.
  assert.equal(s.position.qty, 0);
});

test('a sweep runs every point of the grid, in grid order, the last axis fastest', async (t) => {
  const s = sim(t);
  const rows = await s.sweep({ fast: [5, 10], slow: [20, 30, 40] }, { strategy: 'sma-cross', params: { qty: 1 }, bars: BTC });
  assert.deepEqual(rows.map((r) => [r.index, r.params]), [
    [0, { fast: 5, slow: 20 }],
    [1, { fast: 5, slow: 30 }],
    [2, { fast: 5, slow: 40 }],
    [3, { fast: 10, slow: 20 }],
    [4, { fast: 10, slow: 30 }],
    [5, { fast: 10, slow: 40 }],
  ]);
  const one = await s.backtest({ strategy: 'sma-cross', params: { qty: 1, fast: 10, slow: 30 }, bars: BTC });
  assert.equal(rows[4].report.raw, one.raw);
  assert.equal(rows[4].metrics, rows[4].report.metrics);
  assert.deepEqual(await s.sweep({ fast: [] }, { strategy: 'sma-cross', bars: BTC }), []);
  const host = await s.sweep({ fast: [10] }, { strategy: smaCross, name: 'sma_cross', params: { fast: 0, slow: 30, qty: '0.5' }, bars: BTC, config: SMA_CONFIG });
  assert.equal(host[0].report.raw, committed(CLI[0][0]));
});

test('a simulator whose module does not load rejects its calls; a destroyed one refuses them', async (t) => {
  const broken = sim(t, { wasm: new Uint8Array([0, 1, 2]) });
  await assert.rejects(broken.configure(), /nxt-sim.wasm is not a WebAssembly module/);
  await assert.rejects(broken.backtest({ strategy: 'sma-cross', bars: BTC }), /nxt-sim.wasm is not a WebAssembly module/);
  const s = sim(t);
  s.destroy();
  await assert.rejects(s.place({ side: 'buy', qty: 1 }), /the simulator was destroyed/);
  await assert.rejects(s.backtest({ strategy: 'sma-cross', bars: BTC }), /the simulator was destroyed/);
});

// ---- connectSim ----

/** A chart with only what connectSim uses: the trading calls are logged, the events can be fired. */
function fakeChart() {
  const log = [];
  const handlers = {};
  const trading = Object.fromEntries(['setOrder', 'removeOrder', 'setPosition', 'removePosition', 'setTrades', 'clear'].map((m) => [m, (arg) => log.push([m, arg])]));
  return {
    log,
    fire: (name, value) => handlers[name]?.(value),
    chart: {
      trading,
      on(name, handler) {
        handlers[name] = handler;
        return () => delete handlers[name];
      },
    },
  };
}

const settle = () => new Promise((resolve) => setTimeout(resolve, 5));

test('connectSim draws the orders, their exits and the position, and sends what the user does with them', async (t) => {
  const s = sim(t);
  const { chart, log, fire } = fakeChart();
  await s.configure({ takerFee: 0, makerFee: 0 });
  assert.equal(s.time, null, 'no bar yet');
  await s.bars([bar(0, 100, 101, 99, 100)]);
  assert.equal(s.time, bar(0).time);
  const disconnect = connectSim(chart, s);
  assert.deepEqual(log.splice(0), [['removePosition', 1]]);
  const order = await s.place({ side: 'buy', type: 'limit', qty: '0.5', price: 98, stopLoss: 95 });
  assert.equal(order.id, 0, 'the simulator numbers orders from 0');
  const since = bar(0).time;
  assert.deepEqual(log.splice(0), [['setOrder', { id: order.id + 1, side: 'buy', kind: 'limit', price: 98, price2: undefined, qty: '0.5', label: 'LMT', draggable: true, since }]]);
  // A drag that ends sends a modify; the update draws the line again, still from when it was placed.
  fire('order:drag', { id: order.id + 1, which: 'price', price: 97, phase: 'moving' });
  fire('order:drag', { id: order.id + 1, which: 'price', price: 99, phase: 'done' });
  await settle();
  assert.deepEqual(log.splice(0).map(([m, a]) => [m, a.price, a.since]), [['setOrder', 99, since]]);
  // Filled: the order line goes, the stop-loss exit gets an SL line from the bar it came on, and the position line comes.
  await s.bars([bar(1, 100, 100, 98, 99.5)]);
  const drawn = log.splice(0);
  const stop = drawn.find(([m, a]) => m === 'setOrder' && a.label === 'SL')[1];
  assert.deepEqual(stop, { id: stop.id, side: 'sell', kind: 'stop', price: 95, price2: undefined, qty: '0.5', label: 'SL', draggable: true, since: bar(1).time });
  assert.equal(stop.id, s.position.stopLossOrder + 1);
  assert.deepEqual(drawn.filter(([m]) => m === 'removeOrder'), [['removeOrder', order.id + 1]]);
  assert.deepEqual(drawn.at(-1), ['setPosition', { id: 1, side: 'long', price: 99, qty: '0.5', pnl: 0.25 }]);
  // Dragging the SL line modifies the stop-loss order.
  fire('order:drag', { id: stop.id, which: 'price', price: 96.5, phase: 'done' });
  await settle();
  assert.equal(s.position.stopLoss, 96.5);
  assert.deepEqual(log.splice(0).filter(([m]) => m === 'setOrder').map(([, a]) => [a.id, a.price, a.since]), [[stop.id, 96.5, bar(1).time]]);
  // A refused change draws the line where the broker has it.
  const sell = await s.place({ side: 'sell', type: 'stop', qty: 1, price: 90 });
  log.splice(0);
  fire('order:drag', { id: sell.id + 1, which: 'price', price: -1, phase: 'done' });
  await settle();
  assert.deepEqual(log.splice(0).filter(([m]) => m === 'setOrder').map(([, a]) => [a.id, a.price]).filter(([id]) => id === sell.id + 1), [[sell.id + 1, 90]]);
  // An id that is not a line of the simulator's is left alone.
  fire('order:cancel', { id: 77 });
  // × cancels; the position's × closes.
  fire('order:cancel', { id: sell.id + 1 });
  await settle();
  assert.deepEqual(log.splice(0), [['removeOrder', sell.id + 1]]);
  assert.ok(!s.orders.has(sell.id));
  fire('position:close', { id: 1 });
  await settle();
  await s.bars([bar(2, 100, 100, 100, 100)]);
  assert.equal(s.position.qty, 0);
  assert.deepEqual(log.splice(0).at(-1), ['removePosition', 1]);
  disconnect();
  await s.place({ side: 'buy', type: 'limit', qty: 1, price: 50 });
  assert.deepEqual(log.splice(0), [['removePosition', 1]], 'disconnected: nothing more is drawn');
});

// The trading overlay (M7) on the host side: the writers of the commands 0x0050 to 0x0055 and
// the reader of the events 0x0240 to 0x0244 against the byte examples of the specification,
// `chart.trading` and its events on a scripted core, the style keys 27 to 30, and the real core
// in dist/ taking every command.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { readFileSync } from 'node:fs';
import { Engine, createChart } from '../dist/index.js';
import * as tp from '../dist/trading.js';
import { decodeCommands, fakeBrowser, interceptLoad, join, recordSubmits, scriptCore, stubCore } from './helpers.mjs';
import { fixture, flush } from './fakes.mjs';

const wasm = await readFile(new URL('../dist/nxt.wasm', import.meta.url));
const SPEC = readFileSync(new URL('../../../docs/reference/protocol.md', import.meta.url), 'utf8');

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

/** What a writer writes into a buffer filled with 0xEE, so that a byte it misses shows. */
function written(len, write) {
  const bytes = new Uint8Array(len + 8).fill(0xee);
  assert.equal(write(new DataView(bytes.buffer), 0), len, 'the writer returns what it wrote');
  assert.ok(bytes.subarray(len).every((b) => b === 0xee), 'nothing after');
  return bytes.subarray(0, len);
}

const T0 = 1_767_225_600_000;
const T1 = 1_767_229_200_000;
const contains = (bytes, wanted) => bytes.some((_, i) => wanted.every((b, k) => bytes[i + k] === b));

const ORDER = { id: 1, side: 'buy', kind: 'limit', price: 100.5, qty: '0.5', label: 'Buy' };
const POSITION = { id: 1, side: 'short', price: 100, qty: 2, pnl: '-1.50', pnlSign: -1, stop: 102, target: 95, since: T0 };
const TRADE = { entryTime: T0, entryPrice: 100, exitTime: T1, exitPrice: 104.5, side: 'buy', result: 1, label: '#1' };

test('the writers write the examples of the specification', () => {
  const order = tp.orderLineOf(ORDER);
  assert.deepEqual(written(tp.setOrderLineLength(order), (v, o) => tp.writeSetOrderLine(v, o, order)), example('`0x0050` SetOrderLine'));
  assert.deepEqual(written(tp.TRADING_8_LEN, (v, o) => tp.writeTrading8(v, o, tp.CMD_REMOVE_ORDER_LINE, 1)), example('`0x0051` RemoveOrderLine'));
  const position = tp.positionLineOf(POSITION);
  assert.deepEqual(written(tp.setPositionLineLength(position), (v, o) => tp.writeSetPositionLine(v, o, position)), example('`0x0052` SetPositionLine'));
  assert.deepEqual(written(tp.TRADING_8_LEN, (v, o) => tp.writeTrading8(v, o, tp.CMD_REMOVE_POSITION_LINE, 1)), example('`0x0053` RemovePositionLine'));
  const trades = [tp.tradeOf(TRADE, 0)];
  assert.deepEqual(written(tp.setTradesLength(trades), (v, o) => tp.writeSetTrades(v, o, 0, trades)), example('`0x0054` SetTrades'));
  assert.deepEqual(written(tp.TRADING_8_LEN, (v, o) => tp.writeTrading8(v, o, tp.CMD_CLEAR_TRADING, 7)), example('`0x0055` ClearTrading'));
});

test('the API maps to the wire: defaults, a second price, an open trade, a trade of a backtest report', () => {
  assert.deepEqual(tp.orderLineOf({ id: 2, side: 'sell', kind: 'market', price: 1 }), {
    id: 2, side: 1, kind: 3, flags: tp.ORDER_CANCELLABLE, price: 1, price2: 0, since: tp.ALWAYS, qty: new Uint8Array(), label: new Uint8Array(),
  });
  const stopLimit = tp.orderLineOf({ id: 3, side: 'buy', kind: 'stop-limit', price: 99, price2: 100, qty: 1.5, draggable: false, cancellable: false, since: new Date(T0) });
  assert.deepEqual([stopLimit.kind, stopLimit.flags, stopLimit.price2, stopLimit.since, new TextDecoder().decode(stopLimit.qty)], [2, tp.ORDER_PRICE2, 100, T0, '1.5']);
  const long = tp.positionLineOf({ id: 4, side: 'long', price: 10, pnl: 12.345, stop: 9, stopDraggable: false, closable: false });
  assert.deepEqual([long.side, long.flags, long.pnlSign, new TextDecoder().decode(long.pnl), long.target], [0, tp.POSITION_STOP, 1, '+12.35', 0]);
  assert.equal(tp.positionLineOf({ id: 4, side: 'sell', price: 10, pnl: -3 }).pnlSign, -1);
  const open = tp.tradeOf({ entryTime: T0, entryPrice: 5, side: 'short' }, 0);
  assert.deepEqual([open.flags, open.exitTime, open.exitPrice, open.side, open.result], [0, 0, 0, 1, 0]);
  const fromReport = tp.tradeOf({ id: 7, side: 'short', qty: '0.5', entry_time: T0, entry_price: '100.25', exit_time: T1, exit_price: '101', net: '-0.875' }, 0);
  assert.deepEqual({ ...fromReport, label: new TextDecoder().decode(fromReport.label) }, {
    entryTime: T0, entryPrice: 100.25, exitTime: T1, exitPrice: 101, side: 1, flags: 1, result: -1, label: '#7',
  });
});

test('the API refuses what the wire cannot carry', () => {
  for (const [call, pattern] of [
    [() => tp.orderLineOf({ ...ORDER, id: 0 }), /order line id 0 is not a whole number from 1 to 4294967294/],
    [() => tp.orderLineOf({ ...ORDER, id: 0xffffffff }), /order line id/],
    [() => tp.orderLineOf({ ...ORDER, kind: 'iceberg' }), /order kind "iceberg" is not one of limit, stop, stop-limit, market, take-profit/],
    [() => tp.orderLineOf({ ...ORDER, side: 'up' }), /side "up" is not one of buy, sell, long, short/],
    [() => tp.orderLineOf({ ...ORDER, price: NaN }), /order price NaN is not a finite number/],
    [() => tp.orderLineOf({ ...ORDER, label: 'x'.repeat(65) }), /order label .* is not a string of at most 64 bytes/],
    [() => tp.positionLineOf({ ...POSITION, pnlSign: 2 }), /pnlSign 2 is not -1, 0 or 1/],
    [() => tp.positionLineOf({ ...POSITION, stop: Infinity }), /position stop Infinity/],
    [() => tp.tradeOf({ ...TRADE, exitTime: T0 - 1 }, 3), /trade 3 exits at .* before its entry/],
    [() => tp.tradeOf({ ...TRADE, result: 5 }, 0), /trade 0 result 5 is not -1, 0 or 1/],
    [() => tp.orderLineOf(null), /an order line is an object/],
  ]) {
    assert.throws(call, pattern);
  }
});

test('the reader reads the examples of the events, and refuses what breaks a rule', () => {
  const read = (bytes) => {
    const seen = [];
    const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
    const known = tp.readTradingEvent(view.getUint16(0, true), view, 8, view.getUint32(4, true), 0, {
      dragged: (...args) => seen.push(['dragged', ...args]),
      clicked: (...args) => seen.push(['clicked', ...args]),
      trade: (...args) => seen.push(['trade', ...args]),
    });
    return known ? seen : 'other';
  };
  assert.deepEqual(read(example('`0x0240` OrderLineDragged')), [['dragged', false, 1, 0, 101.25, 1]]);
  assert.deepEqual(read(example('`0x0241` OrderCancelClicked')), [['clicked', false, 1]]);
  assert.deepEqual(read(example('`0x0242` PositionCloseClicked')), [['clicked', true, 1]]);
  assert.deepEqual(read(example('`0x0243` PositionLevelDragged')), [['dragged', true, 1, 0, 102.5, 0]]);
  assert.deepEqual(read(example('`0x0244` TradeClicked')), [['trade', 0]]);
  assert.equal(read(example('`0x0055` ClearTrading').map((b, i) => (i === 1 ? 0x02 : b))), 'other', 'tag 0x0255 is not a trading event');
  const broken = (heading, at, value) => example(heading).map((b, i) => (i === at ? value : b));
  for (const bytes of [
    broken('`0x0240` OrderLineDragged', 8, 0), // id 0
    broken('`0x0240` OrderLineDragged', 12, 2), // which 2
    broken('`0x0240` OrderLineDragged', 24, 3), // phase 3
    broken('`0x0240` OrderLineDragged', 28, 1), // reserved
    broken('`0x0240` OrderLineDragged', 23, 0x7f).map((b, i) => (i === 22 ? 0xf0 : b)), // price +Infinity
    broken('`0x0241` OrderCancelClicked', 8, 0),
    broken('`0x0244` TradeClicked', 12, 1),
    broken('`0x0244` TradeClicked', 4, 16), // payload_len 16
  ]) {
    assert.throws(() => read(bytes.length === 16 && bytes[4] === 16 ? join(bytes, new Uint8Array(8)) : bytes), /malformed events at offset 0 \(bad payload\)/);
  }
});

/** Lets dynamic imports and promise callbacks run. */
const settle = async () => {
  for (let i = 0; i < 4; i++) await new Promise((resolve) => setTimeout(resolve, 1));
  for (let i = 0; i < 4; i++) await flush();
};

async function scripted(t) {
  const fake = fakeBrowser();
  let core;
  interceptLoad(t, Engine, (engine) => {
    core = scriptCore(engine);
  });
  const chart = createChart(fake.container, { wasm: stubCore() });
  t.after(() => {
    chart.destroy();
    fake.restore();
  });
  const errors = [];
  chart.on('error', (error) => errors.push(error));
  await chart.ready;
  core.submits.splice(0);
  // What was sent, without the Invalidates of the redraws.
  const bytes = async () => {
    await settle();
    chart.redraw();
    const all = join(...core.submits.splice(0));
    const view = new DataView(all.buffer);
    const kept = [];
    for (let at = 0; at < all.length; at += 8 + view.getUint32(at + 4, true)) {
      if (view.getUint16(at, true) !== 9) kept.push(all.subarray(at, at + 8 + view.getUint32(at + 4, true)));
    }
    return join(...kept);
  };
  return { fake, core, chart, errors, bytes };
}

test('chart.trading sends the examples of the specification, in the order of the calls', async (t) => {
  const { chart, bytes, errors } = await scripted(t);
  chart.trading.setOrder(ORDER);
  chart.trading.removeOrder(1);
  chart.trading.setPosition(POSITION);
  chart.trading.removePosition(1);
  chart.trading.setTrades([TRADE]);
  chart.trading.clear();
  const sent = await bytes();
  const wanted = ['`0x0050` SetOrderLine', '`0x0051` RemoveOrderLine', '`0x0052` SetPositionLine', '`0x0053` RemovePositionLine', '`0x0054` SetTrades', '`0x0055` ClearTrading'].map(example);
  assert.deepEqual(sent, join(...wanted));
  assert.deepEqual(errors, []);
});

test('chart.trading: append, a partial clear, nothing for an empty clear, and mistakes thrown at once', async (t) => {
  const { chart, bytes, errors } = await scripted(t);
  chart.trading.setTrades([TRADE], { append: true });
  chart.trading.clear({ orders: true, trades: true });
  chart.trading.clear({ orders: false });
  assert.throws(() => chart.trading.setOrder({ ...ORDER, kind: 'oco' }), {
    name: 'RangeError',
    message: 'nxaiTick: order kind "oco" is not one of limit, stop, stop-limit, market, take-profit',
  });
  assert.throws(() => chart.trading.setTrades('none'), { name: 'TypeError', message: 'nxaiTick: the trades are not a list of at most 100000, but "none"' });
  assert.throws(() => chart.trading.removePosition(-1), { name: 'RangeError', message: 'nxaiTick: position line id -1 is not a whole number from 1 to 4294967294' });
  assert.throws(() => chart.trading.acceptDrag(1, 'trade'), { name: 'RangeError', message: 'nxaiTick: line "trade" is not one of order, position' });
  chart.trading.setOrder(ORDER);
  const sent = await bytes();
  const append = example('`0x0054` SetTrades').slice();
  append[8] = 1;
  const clear = example('`0x0055` ClearTrading').slice();
  clear[8] = 5;
  assert.deepEqual(sent, join(append, clear, example('`0x0050` SetOrderLine')));
  assert.deepEqual(errors, []);
});

test('the trading events reach chart.on after the frame', async (t) => {
  const { chart, core, errors } = await scripted(t);
  const seen = [];
  for (const name of ['order:drag', 'order:moving', 'order:cancel', 'position:close', 'position:drag', 'position:moving', 'trade:click']) chart.on(name, (value) => seen.push([name, value]));
  chart.trading.clear(); // loads the module
  await settle();
  const second = example('`0x0240` OrderLineDragged').slice();
  second[12] = 1; // which: the second price
  second[24] = 2; // cancelled
  core.frames.push({
    events: join(
      example('`0x0240` OrderLineDragged'),
      second,
      example('`0x0241` OrderCancelClicked'),
      example('`0x0242` PositionCloseClicked'),
      example('`0x0243` PositionLevelDragged'),
      example('`0x0244` TradeClicked'),
    ),
  });
  chart.redraw();
  await settle();
  assert.deepEqual(seen, [
    ['order:drag', { id: 1, which: 'price', price: 101.25, phase: 'done' }],
    ['order:drag', { id: 1, which: 'price2', price: 101.25, phase: 'cancelled' }],
    ['order:cancel', { id: 1 }],
    ['position:close', { id: 1 }],
    ['position:moving', { id: 1, which: 'stop', price: 102.5, phase: 'moving' }],
    ['trade:click', { index: 0 }],
  ]);
  assert.deepEqual(errors, []);
});

test('setStyle takes buy, sell, profit and loss as keys 27 to 30', async (t) => {
  const { chart, bytes, errors } = await scripted(t);
  chart.setStyle({ buy: '#22c55e', sell: '#ef4444', profit: '#16a34a', loss: '#dc2626', up: '#000' });
  const commands = decodeCommands(await bytes()).filter((c) => c.name !== 'Invalidate');
  assert.deepEqual(commands.map(({ key, rgba }) => [key, rgba]), [[27, 0x22c55eff], [28, 0xef4444ff], [29, 0x16a34aff], [30, 0xdc2626ff], [4, 0x000000ff]]);
  assert.deepEqual(errors, []);
});

test('on the real core, every trading command is taken, and a report’s trades draw', async (t) => {
  const fake = fakeBrowser({ width: 800, height: 400 });
  let submits;
  interceptLoad(t, Engine, (e) => {
    submits = recordSubmits(e);
  });
  const chart = createChart(fake.container, { wasm });
  t.after(() => {
    chart.destroy();
    fake.restore();
  });
  const errors = [];
  chart.on('error', (error) => errors.push(error));
  const BTC = fixture('binance-spot-klines-1h-btcusdt-500.json').map(([time, o, h, l, c, v]) => ({ time, open: +o, high: +h, low: +l, close: +c, volume: +v }));
  chart.setData(BTC, { interval: '1h' });
  await chart.ready;
  const last = BTC.at(-1).close;
  chart.setStyle({ buy: '#22c55e', sell: '#ef4444', profit: '#16a34a', loss: '#dc2626' });
  chart.trading.setOrder({ id: 1, side: 'buy', kind: 'limit', price: last * 0.99, qty: '0.5', label: 'LMT' });
  chart.trading.setOrder({ id: 2, side: 'sell', kind: 'stop-limit', price: last * 0.97, price2: last * 0.975, qty: 1 });
  chart.trading.setPosition({ id: 1, side: 'long', price: last * 0.995, qty: '0.5', pnl: 12.5, stop: last * 0.98, target: last * 1.02, since: BTC[400].time });
  chart.trading.setTrades([
    { id: 1, side: 'long', entry_time: BTC[100].time, entry_price: String(BTC[100].close), exit_time: BTC[120].time, exit_price: String(BTC[120].close), net: '3.5' },
    { entryTime: BTC[480].time, entryPrice: BTC[480].close, side: 'sell' },
  ]);
  chart.trading.removeOrder(2);
  for (let i = 0; i < 3; i++) {
    await settle();
    fake.refresh();
  }
  assert.deepEqual(errors, []);
  const tags = submits.flatMap((bytes) => {
    const view = new DataView(bytes.buffer);
    const out = [];
    for (let at = 0; at < bytes.length; at += 8 + view.getUint32(at + 4, true)) out.push(view.getUint16(at, true));
    return out;
  });
  for (const tag of [0x50, 0x51, 0x52, 0x54]) assert.ok(tags.includes(tag), `0x${tag.toString(16)} was sent and taken`);
});

test('on the real core, a trade is painted without the drawings module: its triangles and its dashed line', async (t) => {
  const fake = fakeBrowser({ width: 800, height: 400 });
  const chart = createChart(fake.container, { wasm });
  t.after(() => {
    chart.destroy();
    fake.restore();
  });
  const H = 3_600_000;
  chart.setData(Array.from({ length: 100 }, (_, i) => ({ time: T0 + i * H, open: 100 + i, high: 102 + i, low: 99 + i, close: 101 + i, volume: 1 })), { interval: '1h' });
  await chart.ready;
  chart.setStyle({ buy: '#22c55e', profit: '#16a34a' });
  chart.trading.setTrades([{ entryTime: T0 + 90 * H, entryPrice: 191, exitTime: T0 + 95 * H, exitPrice: 196, side: 'buy', result: 1, label: '#1' }]);
  for (let i = 0; i < 6; i++) {
    await settle();
    if (fake.waiting) fake.refresh();
  }
  const fills = fake.log.filter((e) => e.op === 'fill').map((e) => e.fill);
  assert.ok(fills.includes('#22c55eff'), `the entry triangle in the buy color: ${JSON.stringify(fills)}`);
  assert.ok(fills.includes('#16a34aff'), 'the exit triangle in the profit color');
});

// ---- Styles, take-profit lines and confirmed drags ----

/** Every byte example of the specification under `heading`, in order. */
function examples(heading) {
  const found = [];
  let current = '';
  let bytes;
  let other = false;
  for (const line of SPEC.split('\n')) {
    if (bytes) {
      if (line === '```') {
        if (current === heading) found.push(Uint8Array.from(bytes));
        bytes = undefined;
      } else for (const token of line.split('   ')[0].split(/\s+/).filter(Boolean)) bytes.push(parseInt(token, 16));
    } else if (other) {
      if (line === '```') other = false;
    } else if (line === '```') bytes = [];
    else if (line.startsWith('```')) other = true;
    else if (line.startsWith('#')) current = line.replace(/^#+/, '').trim();
  }
  return found;
}

const TAKE_PROFIT = {
  id: 2, side: 'sell', kind: 'take-profit', price: 105, qty: '0.5', label: 'TP', since: T0,
  color: 0x26a69aff, bodyColor: '#1e222d', textColor: '#ffffff', lineStyle: 'dotted', lineWidth: 2, extendLeft: false,
};

test('a styled take-profit line writes the second example of SetOrderLine; an unstyled line has no style block', () => {
  const line = tp.orderLineOf(TAKE_PROFIT);
  assert.equal(line.kind, 4);
  assert.equal(line.flags, tp.ORDER_DRAGGABLE | tp.ORDER_CANCELLABLE | tp.ORDER_STYLED);
  assert.deepEqual(written(tp.setOrderLineLength(line), (v, o) => tp.writeSetOrderLine(v, o, line)), examples('`0x0050` SetOrderLine')[1]);
  // The defaults of every style field make no style block.
  const plain = tp.orderLineOf({ ...ORDER, lineStyle: undefined, extendLeft: true });
  assert.equal(plain.flags & tp.ORDER_STYLED, 0);
  assert.deepEqual(written(tp.setOrderLineLength(plain), (v, o) => tp.writeSetOrderLine(v, o, plain)), example('`0x0050` SetOrderLine'));
  assert.deepEqual(tp.orderLineOf({ ...ORDER, lineStyle: 'solid' }).style, [0, 0, 0, 0, 0, 0]);
  for (const [order, pattern] of [
    [{ ...ORDER, lineStyle: 'wavy' }, /order lineStyle "wavy" is not one of solid, dashed, dotted/],
    [{ ...ORDER, lineWidth: 0 }, /order lineWidth 0 is not a number above 0 and at most 16/],
    [{ ...ORDER, color: 'teal-ish' }, /order color/],
  ]) {
    assert.throws(() => tp.orderLineOf(order), pattern);
  }
});

test('confirmDrag: the drop waits for acceptDrag or rejectDrag; order:moving reports the drag as it goes', async (t) => {
  const { chart, core, bytes, errors } = await scripted(t);
  const seen = [];
  for (const name of ['order:drag', 'order:moving']) chart.on(name, (value) => seen.push([name, value.phase, value.price]));
  chart.trading.setOrder({ ...ORDER, confirmDrag: true });
  await bytes();
  const moving = example('`0x0240` OrderLineDragged').slice();
  moving[24] = 0; // phase moving
  core.frames.push({ events: join(moving, example('`0x0240` OrderLineDragged')) });
  chart.redraw();
  await settle();
  // The drag as it goes is order:moving only; order:drag comes once, with the drop.
  assert.deepEqual(seen, [['order:moving', 'moving', 101.25], ['order:drag', 'done', 101.25]]);
  // Rejected: the order as it was is sent again, which puts the line back.
  chart.trading.rejectDrag(1);
  assert.deepEqual(await bytes(), example('`0x0050` SetOrderLine'));
  // A second answer to the same drop does nothing.
  chart.trading.acceptDrag(1);
  assert.deepEqual(await bytes(), new Uint8Array(0));
  // Accepted: the order is sent again at the price it was dropped at.
  core.frames.push({ events: example('`0x0240` OrderLineDragged') });
  chart.redraw();
  await settle();
  chart.trading.acceptDrag(1);
  const kept = tp.orderLineOf({ ...ORDER, price: 101.25 });
  assert.deepEqual(await bytes(), written(tp.setOrderLineLength(kept), (v, o) => tp.writeSetOrderLine(v, o, kept)));
  // A line without confirmDrag keeps no drop: there is nothing to accept.
  chart.trading.setOrder(ORDER);
  await bytes();
  core.frames.push({ events: example('`0x0240` OrderLineDragged') });
  chart.redraw();
  await settle();
  chart.trading.rejectDrag(1);
  assert.deepEqual(await bytes(), new Uint8Array(0));
  assert.deepEqual(errors, []);
});

test('confirmDrag on a position line: a dropped stop-loss waits for acceptDrag or rejectDrag with "position"', async (t) => {
  const { chart, core, bytes, errors } = await scripted(t);
  const seen = [];
  for (const name of ['position:drag', 'position:moving']) chart.on(name, (value) => seen.push([name, value.which, value.phase]));
  chart.trading.setPosition({ ...POSITION, confirmDrag: true });
  // An order line with the same id has no drop to answer.
  chart.trading.setOrder({ ...ORDER, confirmDrag: true });
  await bytes();
  const done = example('`0x0243` PositionLevelDragged').slice();
  done[24] = 1; // phase done
  core.frames.push({ events: join(example('`0x0243` PositionLevelDragged'), done) });
  chart.redraw();
  await settle();
  assert.deepEqual(seen, [['position:moving', 'stop', 'moving'], ['position:drag', 'stop', 'done']]);
  chart.trading.rejectDrag(1);
  assert.deepEqual(await bytes(), new Uint8Array(0), 'the order line was not dragged');
  chart.trading.rejectDrag(1, 'position');
  assert.deepEqual(await bytes(), example('`0x0052` SetPositionLine'), 'put back as it was');
  core.frames.push({ events: done });
  chart.redraw();
  await settle();
  chart.trading.acceptDrag(1, 'position');
  const kept = tp.positionLineOf({ ...POSITION, stop: 102.5 });
  assert.deepEqual(await bytes(), written(tp.setPositionLineLength(kept), (v, o) => tp.writeSetPositionLine(v, o, kept)));
  assert.deepEqual(errors, []);
});

test('quantityText still works as qty, and warns once that it is deprecated', async (t) => {
  const warned = [];
  t.mock.method(console, 'warn', (message) => warned.push(message));
  assert.deepEqual(tp.orderLineOf({ ...ORDER, qty: undefined, quantityText: '0.5' }), tp.orderLineOf(ORDER));
  tp.orderLineOf({ ...ORDER, qty: undefined, quantityText: '0.5' });
  assert.deepEqual(warned, ["nxaiTick: an order line's quantityText is deprecated: use qty"]);
});

test('on the real core, a styled take-profit line that starts at its since is taken', async (t) => {
  const fake = fakeBrowser({ width: 800, height: 400 });
  let submits;
  interceptLoad(t, Engine, (e) => {
    submits = recordSubmits(e);
  });
  const chart = createChart(fake.container, { wasm });
  t.after(() => {
    chart.destroy();
    fake.restore();
  });
  const errors = [];
  chart.on('error', (error) => errors.push(error));
  const H = 3_600_000;
  chart.setData(Array.from({ length: 100 }, (_, i) => ({ time: T0 + i * H, open: 100 + i, high: 102 + i, low: 99 + i, close: 101 + i, volume: 1 })), { interval: '1h' });
  await chart.ready;
  chart.trading.setOrder({ ...TAKE_PROFIT, price: 190, since: T0 + 60 * H, color: '#ff00ff' });
  for (let i = 0; i < 4; i++) {
    await settle();
    if (fake.waiting) fake.refresh();
  }
  assert.deepEqual(errors, []);
  assert.ok(submits.some((b) => b[0] === 0x50 && b[1] === 0), 'the SetOrderLine was sent and taken');
  const strokes = fake.log.filter((e) => e.op === 'stroke' || e.op === 'fill').map((e) => e.stroke ?? e.fill);
  assert.ok(strokes.includes('#ff00ffff'), `the line in its own color: ${JSON.stringify([...new Set(strokes)])}`);
});

// The error model of `@nxai/tick` (docs/guides/00-start/errors.md): what the host can check
// when it is called throws a TypeError (not the kind of value asked for) or a RangeError (the
// right kind, but a value that is not allowed), with a message that starts `nxaiTick:`, and
// changes nothing; a method that returns a promise rejects with the same errors instead of
// throwing; only what is known later (the core's refusals, a pane that is gone, a feed that
// fails) goes to `on('error')`.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { Engine, createChart } from '../dist/index.js';
import { fakeBrowser, interceptLoad, join, scriptCore, stubCore } from './helpers.mjs';
import { flush } from './fakes.mjs';

const T0 = 1_767_225_600_000;
const ORDER = { id: 1, side: 'buy', kind: 'limit', price: 100.5, qty: '0.5', label: 'Buy' };
const POSITION = { id: 1, side: 'short', price: 100, stop: 102 };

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
  chart.on('error', (error) => errors.push(error.message));
  await chart.ready;
  /** The commands sent since the last call, without the Invalidates of the redraws. */
  const sent = async () => {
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
  await sent();
  return { chart, errors, sent };
}

/** `call` throws an error of `type` whose message starts `nxaiTick:` and matches `pattern`. */
function throwsKind(call, type, pattern) {
  assert.throws(call, (error) => {
    assert.equal(error.constructor, type, `${error.constructor.name}: ${error.message}`);
    assert.match(error.message, /^nxaiTick: /);
    if (pattern) assert.match(error.message, pattern);
    return true;
  });
}

test('the chart throws a TypeError or a RangeError for what it can check at once, and sends nothing', async (t) => {
  const { chart, errors, sent } = await scripted(t);
  const rsi = chart.addIndicator('rsi');
  await sent();
  for (const [call, type, pattern] of [
    [() => chart.setVisibleRange({ from: T0 + 1, to: T0 }), RangeError, /visible range/],
    [() => chart.setVisibleRange(null), TypeError, /visible range/],
    [() => chart.setPrecision(13), RangeError, /precision 13/],
    [() => chart.setPrecision('2'), TypeError, /precision "2"/],
    [() => chart.setCalendar('hijri'), RangeError, /calendar "hijri"/],
    [() => chart.setPriceAxisSide('top'), RangeError, /price axis side "top"/],
    [() => chart.setTheme('blue'), RangeError, /theme "blue"/],
    [() => chart.setType('ohlc'), RangeError, /chart type "ohlc"/],
    [() => chart.setType('renko', { box: -1 }), RangeError, /renko box -1/],
    [() => chart.setType('renko', { size: 1 }), RangeError, /renko option "size"/],
    [() => chart.setCrosshair({ time: 'now' }), TypeError, /crosshair/],
    [() => chart.setCrosshairMode('sticky'), RangeError, /crosshair mode "sticky" is not one of normal, magnet, hidden/],
    [() => chart.scale('top'), RangeError, /side "top"/],
    [() => chart.scale('right', 'main'), TypeError, /pane "main"/],
    [() => chart.scale().setMode('linear'), RangeError, /scale mode "linear"/],
    [() => chart.scale().setRange({ from: 1, to: 1 }), RangeError, /a price range is \{ from, to \}, two different finite numbers, not 1 and 1/],
    [() => chart.scale().setRange(null), TypeError, /a price range/],
    [() => chart.scale().setAuto(false), TypeError, /use setRange/],
    [() => chart.addPane(0), RangeError, /pane weight 0/],
    [() => chart.removePane(0), RangeError, /the main pane cannot be removed/],
    [() => chart.setPaneWeights({ 0: -1 }), RangeError, /pane weight -1/],
    [() => chart.setPaneWeights(null), TypeError, /pane weights/],
    [() => chart.setStyle({ up: 'green' }), TypeError, /up "green" is not a color/],
    [() => chart.setStyle({ wick: '#fff' }), RangeError, /style "wick"/],
    [() => chart.setStyle({ plots: new Array(9).fill('#fff') }), RangeError, /9 plot colors/],
    [() => rsi.style(0, { width: 20 }), RangeError, /plot width 20/],
    [() => rsi.style(0, { dash: 'long' }), RangeError, /dash "long"/],
    [() => rsi.style(0, { color: 'nope' }), TypeError, /plot color "nope"/],
    [() => rsi.style(null, {}), TypeError, /plot null/],
    [() => chart.addIndicator(null), TypeError, /indicator null/],
    [() => chart.addCompare(5), TypeError, /addCompare takes a symbol or bars/],
    [() => chart.trading.setOrder({ ...ORDER, kind: 'oco' }), RangeError, /order kind "oco"/],
    [() => chart.trading.setOrder(null), TypeError, /an order line is an object/],
    [() => chart.trading.setOrder({ ...ORDER, price: NaN }), TypeError, /order price NaN/],
    [() => chart.trading.setOrder({ ...ORDER, id: 0 }), RangeError, /order line id 0/],
    [() => chart.trading.setOrder({ ...ORDER, color: 'blue' }), TypeError, /order color "blue"/],
    [() => chart.trading.setPosition({ ...POSITION, pnlSign: 2 }), RangeError, /pnlSign 2/],
    [() => chart.trading.setTrades('none'), TypeError, /the trades are not a list/],
    [() => chart.trading.removePosition(-1), RangeError, /position line id -1/],
    [() => chart.trading.removeOrder('1'), TypeError, /order line id "1"/],
    [() => chart.trading.acceptDrag(0), RangeError, /order line id 0/],
    [() => chart.on('click', () => {}), RangeError, /there is no event "click"/],
    [() => chart.on('range', 5), TypeError, /handler/],
    [() => chart.setData('bars'), TypeError, /setData needs/],
    [() => chart.setData([{ time: T0, open: 1, high: 1, low: 1, close: NaN }]), TypeError, /bar 0 has close NaN/],
    [() => chart.setData([{ time: T0, open: 1, high: 1, low: 1, close: 1 }, { time: T0, open: 1, high: 1, low: 1, close: 1 }]), RangeError, /bar 1 has time/],
    [() => chart.setTimeZone('Mars/Olympus'), RangeError, /time zone "Mars\/Olympus"/],
  ]) {
    throwsKind(call, type, pattern);
  }
  assert.deepEqual(await sent(), new Uint8Array(0), 'nothing was sent');
  assert.deepEqual(errors, []);
});

test('createChart throws a TypeError or a RangeError for options that are wrong', () => {
  const fake = fakeBrowser();
  try {
    throwsKind(() => createChart(null), TypeError, /container/);
    throwsKind(() => createChart(fake.container, { theme: 'blue' }), RangeError, /theme "blue"/);
    throwsKind(() => createChart(fake.container, { initialBars: 0 }), RangeError, /initialBars 0/);
    throwsKind(() => createChart(fake.container, { onFrame: 5 }), TypeError, /onFrame 5/);
    throwsKind(() => createChart(fake.container, { feed: {} }), TypeError, /not a DataFeed/);
    throwsKind(() => createChart(fake.container, { calendar: 'lunar' }), RangeError, /calendar "lunar"/);
  } finally {
    fake.restore();
  }
});

test('a method that returns a promise rejects with the same errors, and changes nothing', async (t) => {
  const { chart, errors, sent } = await scripted(t);
  const rejectsKind = (promise, type, pattern) =>
    assert.rejects(promise, (error) => {
      assert.equal(error.constructor, type, `${error.constructor.name}: ${error.message}`);
      assert.match(error.message, /^nxaiTick: /);
      assert.match(error.message, pattern);
      return true;
    });
  await rejectsKind(chart.screenshot({ type: 'image/bmp' }), RangeError, /screenshot type "image\/bmp" is not one of image\/png, image\/jpeg, image\/webp/);
  await rejectsKind(chart.screenshot({ type: 5 }), TypeError, /screenshot type 5/);
  await rejectsKind(chart.screenshot({ scale: 0 }), RangeError, /screenshot scale 0/);
  await rejectsKind(chart.loadLayout('{'), TypeError, /the layout is not JSON/);
  await rejectsKind(chart.loadLayout(5), TypeError, /a layout is an object/);
  await rejectsKind(chart.loadLayout({ version: 2 }), RangeError, /layout version 2/);
  await rejectsKind(chart.setInterval('5x'), RangeError, /interval "5x"/);
  await rejectsKind(chart.setSymbol('BTCUSDT'), TypeError, /setSymbol needs a feed/);
  await rejectsKind(chart.setFeed({}, { symbol: 'X' }), TypeError, /not a DataFeed/);
  assert.deepEqual(await sent(), new Uint8Array(0));
  assert.deepEqual(errors, []);
});

test('what is known only later goes to on("error"): a pane that is not there', async (t) => {
  const { chart, errors, sent } = await scripted(t);
  chart.scale('right', 9).setAuto();
  chart.removePane(7);
  await sent();
  assert.deepEqual(errors, ['nxaiTick: there is no pane 9', 'nxaiTick: there is no pane 7']);
});

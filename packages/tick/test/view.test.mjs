// The view commands 0x0080 to 0x0085 and the PanesChanged event on the host side: the writers
// and the reader against the byte examples of the specification, the chart's methods and
// getters, the events `pane:changed`, `layout`, `indicator:added` and `indicator:removed`, and
// on the real core in dist/: visible ranges, the Jalali calendar, the left axis, the crosshair,
// and layouts saved and loaded again to the same text.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { readFileSync } from 'node:fs';
import * as api from '../dist/index.js';
import { TOOLS } from '../dist/drawings.js';
import { decodeCommands, fakeBrowser, interceptLoad, join, scriptCore, stubCore } from './helpers.mjs';
import { fixture, flush } from './fakes.mjs';

const { Engine, createChart } = api;
const wasm = await readFile(new URL('../dist/nxt.wasm', import.meta.url));
const SPEC = readFileSync(new URL('../../../docs/reference/protocol.md', import.meta.url), 'utf8');
const THEME_RS = readFileSync(new URL('../../../crates/nxt-scene/src/theme.rs', import.meta.url), 'utf8');

/** The first byte example of the specification under `heading`. */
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

const VIEW = ['`0x0080` SetVisibleRange', '`0x0081` SetPriceRange', '`0x0082` SetPricePrecision', '`0x0083` SetCalendar', '`0x0084` SetPriceAxisSide', '`0x0085` SetCrosshair'];
const T0 = 1_767_225_600_000;
const DAY = 86_400_000;

/** What `writeView` writes into a buffer filled with 0xEE, so that a byte it misses shows. */
function written(tag, values) {
  const len = api.viewLength(tag);
  const bytes = new Uint8Array(len + 8).fill(0xee);
  assert.equal(api.writeView(new DataView(bytes.buffer), 0, tag, values), len);
  assert.ok(bytes.subarray(len).every((b) => b === 0xee), 'nothing after');
  return bytes.subarray(0, len);
}

const settle = async () => {
  for (let i = 0; i < 4; i++) await new Promise((resolve) => setTimeout(resolve, 1));
  for (let i = 0; i < 4; i++) await flush();
};

test('the writers write the examples of the specification, and the reader reads PanesChanged', () => {
  assert.deepEqual(written(api.CMD_SET_VISIBLE_RANGE, [T0, T0 + DAY]), example(VIEW[0]));
  assert.deepEqual(written(api.CMD_SET_PRICE_RANGE, [0, 0, 95, 110]), example(VIEW[1]));
  assert.deepEqual(written(api.CMD_SET_PRICE_PRECISION, [4]), example(VIEW[2]));
  assert.deepEqual(written(api.CMD_SET_CALENDAR, [1]), example(VIEW[3]));
  assert.deepEqual(written(api.CMD_SET_PRICE_AXIS_SIDE, [1]), example(VIEW[4]));
  assert.deepEqual(written(api.CMD_SET_CROSSHAIR, [T0, 100.5]), example(VIEW[5]));
  assert.deepEqual(written(api.CMD_SET_CROSSHAIR_MODE, [1]), example('`0x0086` SetCrosshairMode'));
  // Automatic, and removed: the flag alone, the rest 0.
  const auto = written(api.CMD_SET_PRICE_RANGE, [3, 1]);
  assert.deepEqual([...auto.subarray(8, 20)], [3, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0]);
  assert.ok(auto.subarray(20).every((b) => b === 0));
  assert.ok(written(api.CMD_SET_CROSSHAIR, []).subarray(8).every((b) => b === 0));

  const bytes = example('`0x0250` PanesChanged');
  const view = new DataView(bytes.buffer);
  const auto0 = { mode: 'normal', auto: true, from: 0, to: 0 };
  assert.deepEqual(api.readPanes(view, 8, view.getUint32(4, true), 0), [
    { id: 0, weight: 3, right: auto0, left: auto0 },
    { id: 1, weight: 1, right: { mode: 'normal', auto: false, from: 20, to: 80 }, left: auto0 },
  ]);
  const broken = (change) => {
    const copy = new DataView(bytes.slice().buffer);
    change(copy);
    return copy;
  };
  for (const bad of [
    broken((v) => v.setUint32(8, 3, true)), // count 3
    broken((v) => v.setUint32(12, 1, true)), // reserved
    broken((v) => v.setUint32(24, 4, true)), // mode 4
    broken((v) => v.setUint32(28, 2, true)), // flags 2
    broken((v) => v.setFloat64(32, 1, true)), // automatic with a range
    broken((v) => v.setFloat32(20, 0, true)), // weight 0
    broken((v) => v.setFloat64(88, Infinity, true)), // a manual range that is not finite
  ]) {
    assert.throws(() => api.readPanes(bad, 8, 120, 0), /malformed events at offset 0 \(bad payload\)/);
  }
});

async function scripted(t, options = {}) {
  const fake = fakeBrowser();
  let core;
  interceptLoad(t, Engine, (engine) => {
    core = scriptCore(engine);
  });
  const chart = createChart(fake.container, { wasm: stubCore(), ...options });
  t.after(() => {
    chart.destroy();
    fake.restore();
  });
  const errors = [];
  chart.on('error', (error) => errors.push(error.message));
  await chart.ready;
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
  return { fake, core, chart, errors, sent };
}

test('the chart sends the view commands of the specification, in the order of the calls', async (t) => {
  const { chart, core, sent, errors } = await scripted(t);
  core.submits.splice(0);
  chart.setVisibleRange({ from: new Date(T0), to: T0 + DAY });
  chart.scale('right', 0).setRange({ from: 95, to: 110 });
  chart.setPrecision(4);
  chart.setCalendar('jalali');
  chart.setPriceAxisSide('left');
  chart.setCrosshair({ time: T0, price: 100.5 });
  assert.deepEqual(await sent(), join(...VIEW.map(example)));
  chart.scale('left', 0).setAuto(true);
  chart.setPrecision('auto');
  chart.setPrecision(undefined);
  chart.setCrosshair(null);
  const names = decodeCommands(await sent()).map((c) => c.name);
  assert.deepEqual(names, ['tag 129', 'tag 130', 'tag 130', 'tag 133']);
  assert.deepEqual(errors, []);
  assert.deepEqual([chart.interval(), chart.symbol(), chart.type()], ['1m', undefined, 'candles']);
});

test('setCrosshairMode sends the example of the specification, and crosshairMode() reads it back', async (t) => {
  const { chart, core, sent, errors } = await scripted(t);
  assert.equal(chart.crosshairMode(), 'normal');
  core.submits.splice(0);
  chart.setCrosshairMode('magnet');
  assert.deepEqual(await sent(), example('`0x0086` SetCrosshairMode'));
  assert.equal(chart.crosshairMode(), 'magnet');
  chart.setCrosshairMode('hidden');
  assert.deepEqual([...(await sent()).subarray(8, 16)], [2, 0, 0, 0, 0, 0, 0, 0]);
  assert.throws(() => chart.setCrosshairMode('off'), { name: 'RangeError', message: 'nxaiTick: crosshair mode "off" is not one of normal, magnet, hidden' });
  assert.equal(chart.crosshairMode(), 'hidden', 'a mistake changes nothing');
  assert.deepEqual(errors, []);
});

test('on the real core: the hidden crosshair draws no time label; normal draws it again', async (t) => {
  const { fake, chart, errors, pump, texts } = await real(t, undefined, { crosshairMode: 'hidden' });
  chart.setVisibleRange({ from: BTC[100].time, to: BTC[199].time });
  const shown = async (time) => {
    fake.log.length = 0;
    chart.setCrosshair(time);
    await pump();
    return { label: texts().map((e) => e.text).filter((text) => /\d\d:\d\d/.test(text) && /\d{4}|[A-Z][a-z]{2}/.test(text)) };
  };
  assert.deepEqual((await shown(BTC[150].time)).label, [], 'no crosshair time label');
  chart.setCrosshairMode('normal');
  assert.equal((await shown(BTC[151].time)).label.length, 1, 'the time label is back');
  assert.deepEqual(errors, []);
});

test('the view methods refuse what the wire cannot carry', async (t) => {
  const { chart, sent, errors } = await scripted(t);
  for (const [call, pattern] of [
    [() => chart.setVisibleRange({ from: T0 + 1, to: T0 }), /a visible range is \{ from, to \}, times in milliseconds or Dates with from at most to/],
    [() => chart.setVisibleRange(null), /a visible range/],
    [() => chart.setPrecision(13), /precision 13 is not 'auto' nor a whole number from 0 to 12/],
    [() => chart.setPrecision('2'), /precision "2"/],
    [() => chart.setCalendar('hijri'), /calendar "hijri" is not one of gregorian, jalali/],
    [() => chart.setPriceAxisSide('top'), /price axis side "top" is not one of right, left/],
    [() => chart.setCrosshair({ time: 'now' }), /the crosshair goes to \{ time, price \}/],
    [() => chart.setCrosshair({ time: T0, price: Infinity }), /the crosshair goes to/],
  ]) {
    assert.throws(call, pattern);
  }
  assert.throws(() => chart.scale().setRange({ from: 1, to: 1 }), { name: 'RangeError', message: 'nxaiTick: a price range is { from, to }, two different finite numbers, not 1 and 1' });
  assert.throws(() => chart.scale().setAuto(false), { name: 'TypeError', message: 'nxaiTick: setAuto takes true, not false; a price scale stops being automatic when it is given a range: use setRange' });
  chart.scale('right', 9).setAuto();
  await sent();
  assert.deepEqual(errors, ['nxaiTick: there is no pane 9']);
  assert.throws(() => createChart(fakeBrowser().container, { calendar: 'lunar' }), /calendar "lunar"/);
});

test('the palettes of theme() are the core’s, and setStyle and setTheme change them', async (t) => {
  const palette = (name) => {
    const block = THEME_RS.slice(THEME_RS.indexOf(`pub const ${name}: Palette`));
    return block.slice(0, block.indexOf('};')).match(/0x[0-9A-F_]+/g).map((v) => `#${v.slice(2).replaceAll('_', '').toLowerCase()}`);
  };
  const { chart, sent } = await scripted(t);
  const flat = ({ colors }) => [
    ...'background,grid,text,border,up,down,volumeUp,volumeDown,crosshair,crosshairLabel,crosshairText,lastPriceText,title,notice,line,area,baselineUp,baselineDown,level'.split(',').map((k) => colors[k]),
    ...colors.plots,
    colors.buy,
    colors.sell,
    colors.profit,
    colors.loss,
  ];
  assert.equal(chart.theme().name, 'dark');
  assert.deepEqual(flat(chart.theme()), palette('DARK'));
  chart.setStyle({ background: '#000', plots: ['#ff0000'] });
  await sent();
  assert.equal(chart.theme().colors.background, '#000000ff');
  assert.equal(chart.theme().colors.plots[0], '#ff0000ff');
  chart.setTheme('light');
  await sent();
  assert.deepEqual(chart.theme(), { name: 'light', colors: chart.theme().colors });
  assert.deepEqual(flat(chart.theme()), palette('LIGHT'));
});

test('PanesChanged fires pane:changed and one layout event per frame; chart.panes() has it', async (t) => {
  const { chart, core, sent } = await scripted(t);
  const seen = [];
  for (const name of ['pane:changed', 'layout']) chart.on(name, (value) => seen.push([name, value]));
  assert.deepEqual(chart.panes().map((p) => [p.id, p.weight]), [[0, 3]]);
  const panes = example('`0x0250` PanesChanged');
  core.frames.push({ events: join(panes, panes) });
  chart.redraw();
  await settle();
  assert.deepEqual(seen.map(([name]) => name), ['pane:changed', 'pane:changed', 'layout']);
  assert.deepEqual(seen[0][1].map((p) => [p.id, p.weight, p.right.auto, p.right.from, p.right.to]), [[0, 3, true, 0, 0], [1, 1, false, 20, 80]]);
  assert.deepEqual(chart.panes(), seen[0][1]);
  // Changes made by code: the type, the theme, the calendar. One layout event for the frame.
  seen.length = 0;
  chart.setType('line');
  chart.setTheme('light');
  chart.setCalendar('jalali');
  await sent();
  await settle();
  assert.deepEqual(seen, [['layout', undefined]]);
  assert.equal(chart.type(), 'line');
});

// ---- On the real core ----

const BTC = fixture('binance-spot-klines-1h-btcusdt-500.json').map(([time, o, h, l, c, v]) => ({ time, open: +o, high: +h, low: +l, close: +c, volume: +v }));

/** A chart on the real core with the BTC bars. A second chart in the same test shares the first one's browser. */
async function real(t, shared, options) {
  const fake = shared ?? fakeBrowser({ width: 800, height: 400 });
  const chart = createChart(fake.container, { wasm, ...options });
  t.after(() => {
    chart.destroy();
    if (!shared) fake.restore();
  });
  const errors = [];
  chart.on('error', (error) => errors.push(error.message));
  chart.setData(BTC, { interval: '1h' });
  await chart.ready;
  /** Lets frames happen until `promise` settles, or a few times without one. */
  const pump = async (promise) => {
    let done = !promise;
    promise?.then(() => (done = true), () => (done = true));
    for (let i = 0; i < 40 && (!done || i < 4); i++) {
      await settle();
      if (fake.waiting) fake.refresh();
    }
    return promise;
  };
  await pump();
  const texts = () => fake.log.filter((e) => e.op === 'fillText');
  return { fake, chart, errors, pump, texts };
}

test('on the real core: a visible range, the Jalali calendar, the left axis, the crosshair', async (t) => {
  const { fake, chart, errors, pump, texts } = await real(t);
  const ranges = [];
  chart.on('range', (range) => ranges.push(range));
  chart.setVisibleRange({ from: BTC[100].time, to: BTC[199].time });
  await pump();
  assert.deepEqual(chart.visibleRange(), { from: BTC[100].time, to: BTC[199].time, firstIndex: 100, lastIndex: 199 });
  assert.deepEqual(ranges.at(-1), chart.visibleRange());
  // A new width shows the same bars.
  fake.env.width = 600;
  fake.observers[0].notify();
  await pump();
  assert.equal(chart.visibleRange().firstIndex, 100);

  // The crosshair's time label at 5 December 2026, 22:00 UTC: 14 Azar 1405 in the Jalali calendar.
  const dated = async () => {
    fake.log.length = 0;
    chart.setCrosshair(BTC[150].time);
    await pump();
    return texts().map((e) => e.text).filter((text) => /\d\d:\d\d/.test(text) && /\d{4}|[A-Z][a-z]{2}/.test(text));
  };
  const gregorian = await dated();
  chart.setCalendar('jalali');
  const jalali = await dated();
  assert.ok(gregorian.some((text) => /2026|Dec/.test(text)) && !gregorian.some((text) => /1405|Aza/.test(text)), `Gregorian: ${gregorian}`);
  assert.ok(jalali.some((text) => /1405|Aza/.test(text)) && !jalali.some((text) => /2026|Dec/.test(text)), `Jalali: ${jalali}`);
  chart.setCrosshair(null);

  // The last price tag moves from the right edge to the left one.
  const priceX = () => {
    const last = String(BTC.at(-1).close.toFixed(2));
    return texts().filter((e) => e.text === last).map((e) => e.x);
  };
  fake.log.length = 0;
  chart.redraw();
  const right = priceX();
  fake.log.length = 0;
  chart.setPriceAxisSide('left');
  await pump();
  chart.redraw();
  const left = priceX();
  assert.ok(right.some((x) => x > 500) && !right.some((x) => x < 100), `the last price tag at ${right}`);
  assert.ok(left.some((x) => x < 100) && !left.some((x) => x > 500), `then at ${left}`);

  const crosshairs = [];
  chart.on('crosshair', (bar) => crosshairs.push(bar));
  chart.setCrosshair(BTC[150].time + 1000);
  await pump();
  assert.deepEqual(crosshairs.at(-1), { time: BTC[150].time, index: 150, pane: 0 });
  chart.setCrosshair(null);
  await pump();
  assert.deepEqual(crosshairs.at(-1), { time: null, index: -1, pane: null });
  assert.deepEqual(errors, []);
});

test('on the real core: indicator events, plots() and a manual price range', async (t) => {
  const { chart, errors, pump } = await real(t);
  const seen = [];
  for (const name of ['indicator:added', 'indicator:removed', 'pane:changed']) chart.on(name, (value) => seen.push([name, value]));
  const rsi = chart.addIndicator('rsi', { length: 10 });
  const sma = chart.addIndicator('sma', { length: 20 });
  rsi.style('rsi', { color: '#112233', width: 2 });
  await pump();
  assert.deepEqual(seen.filter(([name]) => name !== 'pane:changed'), [
    ['indicator:added', { id: rsi.id, name: 'rsi', pane: rsi.id }],
    ['indicator:added', { id: sma.id, name: 'sma', pane: 0 }],
  ]);
  assert.deepEqual(chart.panes().map((p) => p.id), [0, rsi.id]);
  const plots = rsi.plots();
  assert.deepEqual(plots[0], { name: 'rsi', role: 'output', column: 0, color: '#112233ff', width: 2, dash: 'solid', hidden: false });
  assert.equal(sma.plots()[0].color, chart.theme().colors.plots[1], 'the second source takes the second plot color');
  chart.scale('right', rsi).setRange({ from: 20, to: 80 });
  await pump();
  assert.deepEqual(chart.panes()[1].right, { mode: 'normal', auto: false, from: 20, to: 80 });
  seen.length = 0;
  rsi.remove();
  await pump();
  assert.deepEqual(seen.map(([name, value]) => [name, name === 'pane:changed' ? value.map((p) => p.id) : value]), [
    ['indicator:removed', { id: rsi.id }],
    ['pane:changed', [0]],
  ]);
  assert.deepEqual(rsi.plots(), []);
  assert.deepEqual(errors, []);
});

test('on the real core: plots() says which plots are columns of values(), and is there as soon as the call is applied', async (t) => {
  const { chart, errors, pump } = await real(t);
  chart.addIndicator('sma');
  await pump();
  // The chart is ready and the studies module is loaded: the call is applied at once.
  const rsi = chart.addIndicator('rsi', { ma: 'sma' });
  const ichimoku = chart.addIndicator('ichimoku');
  const brief = (handle) => handle.plots().map(({ name, role, column }) => [name, role, column]);
  assert.deepEqual(brief(rsi), [['rsi', 'output', 0], ['overbought', 'level', undefined], ['oversold', 'level', undefined], ['ma', 'output', 1]]);
  assert.deepEqual(brief(ichimoku), [
    ['conversion', 'output', 0], ['base', 'output', 1], ['span_a', 'output', 2], ['span_b', 'output', 3], ['lagging', 'output', 4],
    ['cloud_up', 'fill', undefined], ['cloud_down', 'fill', undefined],
  ]);
  for (const handle of [rsi, ichimoku]) {
    const values = await pump(handle.values({ from: 400, count: 3 }));
    assert.equal(values.length, handle.plots().filter((plot) => plot.column !== undefined).length, 'one column per output');
  }
  const [rsiValues] = await pump(rsi.values({ from: 400, count: 1 }));
  assert.ok(rsiValues[0] > 0 && rsiValues[0] < 100, 'column 0 is the RSI');
  assert.deepEqual(errors, []);
});

/** A chart with everything a layout holds. */
async function furnished(chart, pump) {
  chart.setType('line');
  chart.setTheme('light');
  chart.setTimeZone('America/New_York');
  chart.setCalendar('jalali');
  chart.setPriceAxisSide('left');
  chart.setPrecision(3);
  const rsi = chart.addIndicator('rsi', { length: 10 });
  chart.addIndicator('sma', [30]);
  const pane = chart.addPane(0.5);
  chart.addIndicator('macd', {}, { pane, side: 'left' }).style(0, { color: '#00ff00', dash: 'dotted', hidden: true });
  rsi.style('rsi', { width: 3 });
  await pump();
  chart.setPaneWeights({ 0: 4, [rsi.id]: 1.5, [pane]: 0.75 });
  chart.scale('right', rsi).setRange({ from: 20, to: 80 });
  chart.scale('left', 0).setMode('percent');
  chart.drawings.add('trend_line', [{ time: BTC[300].time, price: 60000 }, { time: BTC[350].time, price: 62000 }], { lineColor: '#ff8800' });
  chart.drawings.add('horizontal_line', [{ time: BTC[300].time, price: 61000 }], { text: 'level' });
  await pump();
}

test('on the real core: a layout saved, loaded into another chart and into the same one, and saved again, is the same text', async (t) => {
  const first = await real(t);
  await furnished(first.chart, first.pump);
  const layout = await first.pump(first.chart.saveLayout());
  const text = JSON.stringify(layout);
  assert.equal(layout.version, 1);
  assert.deepEqual([layout.interval, layout.type, layout.theme, layout.timeZone, layout.calendar, layout.priceAxis, layout.precision], ['1h', 'line', 'light', 'America/New_York', 'jalali', 'left', 3]);
  assert.equal(layout.symbol, undefined);
  assert.deepEqual(layout.panes.map((p) => [p.id, p.weight]), [[0, 4], [1, 1.5], [3, 0.75]]);
  assert.deepEqual(layout.panes[1].right, { mode: 'normal', auto: false, from: 20, to: 80 });
  assert.deepEqual(layout.panes[0].left, { mode: 'percent', auto: true });
  assert.deepEqual(layout.indicators.map((s) => [s.id, s.name, s.pane, s.side]), [[1, 'rsi', 1, 'right'], [2, 'sma', 0, 'right'], [4, 'macd', 3, 'left']]);
  assert.deepEqual(layout.indicators[0].params.length, 10);
  assert.deepEqual(layout.indicators[2].styles, { macd: { color: '#00ff00ff', dash: 'dotted', hidden: true } });
  assert.equal(layout.drawings.drawings.length, 2);

  const second = await real(t, first.fake);
  const layouts = [];
  second.chart.on('layout', () => layouts.push(1));
  await second.pump(second.chart.loadLayout(text));
  await second.pump();
  assert.equal(layouts.length, 1, 'loading fires layout once');
  const again = await second.pump(second.chart.saveLayout());
  assert.equal(JSON.stringify(again), text);
  assert.deepEqual([second.chart.type(), second.chart.theme().name, second.chart.interval()], ['line', 'light', '1h']);

  // Into the chart it came from: everything is replaced by the same.
  await first.pump(first.chart.loadLayout(layout));
  const third = await first.pump(first.chart.saveLayout());
  assert.equal(JSON.stringify(third), text);
  assert.deepEqual(first.errors, []);
  assert.deepEqual(second.errors, []);
});

test('on the real core: a layout loaded over the same indicators draws them in the same colors', async (t) => {
  const { fake, chart, errors, pump } = await real(t);
  const ema = chart.addIndicator('ema', { length: 50 });
  const rsi = chart.addIndicator('rsi', { ma: 'sma' });
  await pump();
  const colors = [...ema.plots(), ...rsi.plots()].map((plot) => plot.color);
  const strokes = () => {
    fake.log.length = 0;
    chart.redraw();
    return [...new Set(fake.log.filter((e) => e.op === 'stroke').map((e) => e.stroke))].sort();
  };
  const before = strokes();
  const layout = await pump(chart.saveLayout());
  // As a page that furnishes its chart, then loads the layout it saved.
  await pump(chart.loadLayout(layout));
  await pump();
  assert.deepEqual(strokes(), before);
  assert.deepEqual(colors.slice(0, 2), [chart.theme().colors.plots[0], chart.theme().colors.plots[1]]);
  // The host's colors follow the core's: removed all, the next indicator has the first color.
  const sma = chart.addIndicator('sma');
  await pump();
  assert.equal(sma.plots()[0].color, chart.theme().colors.plots[2]);
  const { indicators } = await pump(chart.saveLayout());
  sma.remove();
  chart.removePane(indicators.find((s) => s.name === 'rsi').pane);
  await pump();
  // Ema is left; remove it by loading a layout without indicators.
  await pump(chart.loadLayout({ ...layout, indicators: [], panes: [layout.panes[0]] }));
  const next = chart.addIndicator('wma');
  await pump();
  assert.deepEqual([next.plots()[0].color, fake.log.length > 0], [chart.theme().colors.plots[0], true]);
  assert.deepEqual(strokes().filter((c) => c === chart.theme().colors.plots[0]).length, 1);
  // So does removing the pane of the last ones.
  next.remove();
  const pane = chart.addPane();
  chart.addIndicator('rsi', {}, { pane });
  await pump();
  chart.removePane(pane);
  const last = chart.addIndicator('ema');
  await pump();
  assert.equal(last.plots()[0].color, chart.theme().colors.plots[0]);
  assert.deepEqual(strokes().filter((c) => c === chart.theme().colors.plots[0]).length, 1);
  assert.deepEqual(errors, []);
});

test('loadLayout refuses another version, text that is not JSON and a broken layout, and changes nothing', async (t) => {
  const { chart, errors, pump } = await real(t);
  chart.addIndicator('rsi');
  await pump();
  const layout = await pump(chart.saveLayout());
  const text = JSON.stringify(layout);
  await assert.rejects(chart.loadLayout({ ...layout, version: 2 }), { message: 'nxaiTick: layout version 2 is not one this chart reads; it reads version 1' });
  await assert.rejects(chart.loadLayout('{"version":'), /nxaiTick: the layout is not JSON/);
  await assert.rejects(chart.loadLayout([]), /nxaiTick: a layout is an object that saveLayout gave/);
  await assert.rejects(chart.loadLayout({ ...layout, panes: [] }), /the layout's panes are not a list that starts with the main pane, id 0/);
  await assert.rejects(chart.loadLayout({ ...layout, indicators: [{ ...layout.indicators[0], pane: 42 }] }), /indicator 1 is in pane 42, which the layout does not have/);
  await assert.rejects(chart.loadLayout({ ...layout, precision: 20 }), /precision 20 is not 'auto' nor a whole number from 0 to 12/);
  await pump();
  assert.equal(JSON.stringify(await pump(chart.saveLayout())), text);
  assert.deepEqual(errors, []);
});

test('TOOLS is the table of tools of the specification, with groups and DrawingStyle keys', () => {
  const start = SPEC.indexOf('| Number | Name | Anchors | Kind | Properties |');
  const rows = SPEC.slice(start).split('\n').slice(2);
  const table = rows.slice(0, rows.findIndex((line) => !line.startsWith('|'))).map((line) => line.split('|').slice(1, -1).map((cell) => cell.trim()));
  assert.equal(TOOLS.length, table.length);
  const names = 'line_color,line_width,line_dash,fill_color,text_color,font_size,extend_left,extend_right,show_labels,levels,text,text_align,background_color,border_color,arrow_start,arrow_end,icon,target_color,stop_color,show_middle,reverse,show_price,show_stats,stop_ratio,scale_ratio'.split(',');
  table.forEach(([number, name, anchors, kind, properties], i) => {
    const tool = TOOLS[i];
    assert.equal(tool.number, +number);
    assert.equal(tool.key, name.replaceAll('`', ''));
    assert.equal(tool.points, kind.startsWith('cursor') ? 0 : parseInt(anchors), name);
    assert.equal(tool.morePoints, / or more/.test(anchors), name);
    assert.equal(tool.screen, kind === 'screen', name);
    const keys = properties === '–' ? [] : properties.split(',').map((k) => names[+k.trim() - 1].replace(/_(.)/g, (_, c) => c.toUpperCase()));
    assert.deepEqual(tool.style, keys, name);
  });
  const group = (key) => TOOLS.find((tool) => tool.key === key).group;
  assert.deepEqual(['cursor', 'trend_line', 'rectangle', 'text', 'fib_retracement', 'pitchfork', 'gannbox', 'xabcd_pattern', 'sine_line', 'long_position'].map(group), [
    'cursors', 'lines', 'shapes', 'annotations', 'fibonacci', 'pitchforks', 'gann', 'patterns', 'cycles', 'projection',
  ]);
});

// Chart types, styles, panes, scales, indicators, custom indicators and compare series: the
// commands the chart sends for each call, on a scripted core, and what the real core in
// dist/ paints for them with recorded Binance data.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { Engine, createChart, registerIndicator } from '../dist/index.js';
import { decodeCommands, fakeBrowser, interceptLoad, msg, recordSubmits, commandNames, scriptCore, stubCore } from './helpers.mjs';
import { bars, deferred, fixture, flush as tick, recordingSink } from './fakes.mjs';
import { mirrorSink } from '../dist/controller.js';

const wasm = await readFile(new URL('../dist/nxt.wasm', import.meta.url));
const recorded = (name) => fixture(name).map(([time, o, h, l, c, v]) => ({ time, open: +o, high: +h, low: +l, close: +c, volume: +v }));
const BTC = recorded('binance-spot-klines-1h-btcusdt-500.json');
const ETH = recorded('binance-spot-klines-1h-ethusdt-500.json');

const MIN = 60_000;
const HOUR = 60 * MIN;
const T = 1_797_760_020_000;
const DEFAULT_PANE = 0xffffffff;

/** Lets the sources module load and promise callbacks run. */
const settle = async () => {
  for (let i = 0; i < 4; i++) await new Promise((resolve) => setTimeout(resolve, 1));
  for (let i = 0; i < 4; i++) await tick();
};

let names = 0;
/** A name no other test registered. */
const unique = (base) => `${base}-${++names}`;

/** A fake browser for one test. Charts given to `fake.track` are destroyed before it is removed. */
function browser(t, options) {
  const fake = fakeBrowser(options);
  const charts = [];
  fake.track = (chart) => charts.push(chart);
  t.after(() => {
    for (const chart of charts) chart.destroy();
    fake.restore();
  });
  return fake;
}

/** A chart on a scripted core with 30 one-minute bars. `sent()` decodes what was submitted since the last call. */
async function scripted(t, chartOptions = {}, data = bars(T, 30)) {
  const fake = browser(t);
  let core;
  interceptLoad(t, Engine, (engine) => {
    core = scriptCore(engine);
  });
  const chart = createChart(fake.container, { wasm: stubCore(), ...chartOptions });
  const errors = [];
  chart.on('error', (error) => errors.push(error));
  if (data) chart.setData(data);
  await chart.ready;
  fake.track(chart);
  const sent = () => core.submits.splice(0).flatMap(decodeCommands);
  sent();
  /** Lets everything settle, paints a frame, and returns what was sent. */
  const frame = async () => {
    await settle();
    fake.refresh();
    return sent();
  };
  return { fake, core, chart, errors, sent, frame };
}

/** A SourceError event. */
function sourceErrorEvent(id, code, text) {
  const bytes = new TextEncoder().encode(text);
  const payload = new Uint8Array(16 + Math.ceil(bytes.length / 8) * 8);
  const view = new DataView(payload.buffer);
  view.setUint32(0, id, true);
  view.setUint32(4, code, true);
  view.setUint32(8, bytes.length, true);
  payload.set(bytes, 16);
  return msg(0x0205, payload);
}

const without = (commands, ...names) => commands.filter((command) => !names.includes(command.name));

// ---- Chart types and styles ----

test('setType sends SetChartType with the number of the type, and refuses other names at once', async (t) => {
  const { chart, frame } = await scripted(t);
  const types = ['candles', 'hollow-candles', 'bars', 'line', 'step-line', 'area', 'baseline', 'high-low', 'columns', 'heikin-ashi'];
  for (const type of types) chart.setType(type);
  assert.deepEqual((await frame()).map((command) => command.type), types.map((_, i) => i));
  assert.throws(() => chart.setType('spline'), /^(Type|Range)Error: nxaiTick: chart type "spline" is not one of candles, hollow-candles, .*, heikin-ashi, renko, kagi, line-break, point-figure$/);
  assert.deepEqual(await frame(), []);
});

test('setStyle sends one SetStyle per color, plot colors as keys 19 to 26', async (t) => {
  const { chart, frame, errors } = await scripted(t);
  chart.setStyle({ background: '#000', up: '#22c55e', down: 'rgba(239, 68, 68, 1)', level: 0x11223344, plots: ['#f00', '#0f0'], grid: undefined });
  assert.deepEqual(
    (await frame()).map(({ key, rgba }) => [key, rgba]),
    [[0, 0x000000ff], [4, 0x22c55eff], [5, 0xef4444ff], [18, 0x11223344], [19, 0xff0000ff], [20, 0x00ff00ff]],
  );
  assert.throws(() => chart.setStyle({ up: 'green' }), { name: 'TypeError', message: `nxaiTick: up "green" is not a color such as '#f59e0b', '#f59e0b80' or 'rgba(245, 158, 11, 0.5)'` });
  assert.throws(() => chart.setStyle({ glow: '#fff' }), {
    name: 'RangeError',
    message: 'nxaiTick: style "glow" is not one of background, grid, text, border, up, down, volumeUp, volumeDown, crosshair, crosshairLabel, crosshairText, lastPriceText, title, notice, line, area, baselineUp, baselineDown, level',
  });
  assert.throws(() => chart.setStyle({ plots: Array(9).fill('#fff') }), { name: 'RangeError', message: 'nxaiTick: 9 plot colors are more than the 8 there are' });
  assert.deepEqual(await frame(), []);
  assert.deepEqual(errors, []);
});

test('plot colors replaced by setStyle are the default colors of new custom indicators, until setTheme', async (t) => {
  const { chart, frame } = await scripted(t);
  const name = unique('plain');
  registerIndicator({ name, plots: [{}, {}], overlay: true, compute: (b) => [b.map((x) => x.close), b.map((x) => x.open)] });
  chart.setStyle({ plots: ['#010203'] });
  chart.addIndicator(name);
  const first = (await frame()).find((command) => command.name === 'AddCustomSource');
  assert.deepEqual(first.plots, [[0, 0x010203ff], [0, 0x4c8df6ff]], 'the second takes the dark palette');
  chart.setTheme('light');
  chart.addIndicator(name);
  const second = (await frame()).find((command) => command.name === 'AddCustomSource');
  assert.deepEqual(second.plots, [[0, 0x7c3aedff], [0, 0x0891b2ff]], 'places 2 and 3 of the light palette');
});

// ---- Panes and scales ----

test('panes: addPane returns its id, removePane and setPaneWeights name it; scales name their pane and side', async (t) => {
  const { chart, frame, errors } = await scripted(t);
  const pane = chart.addPane(2);
  chart.setPaneWeights({ 0: 3, [pane]: 1 });
  chart.scale('left', pane).setMode('log');
  chart.scale().setMode('percent');
  chart.removePane(pane);
  assert.deepEqual(without(await frame(), 'Resize'), [
    { name: 'AddPane', pane, weight: 2, len: 16 },
    { name: 'SetPaneWeights', weights: [[0, 3], [pane, 1]], reserved: 0, len: 32 },
    { name: 'SetScaleMode', pane, side: 1, mode: 1, reserved: 0, len: 24 },
    { name: 'SetScaleMode', pane: 0, side: 0, mode: 2, reserved: 0, len: 24 },
    { name: 'RemovePane', pane, reserved: 0, len: 16 },
  ]);
  chart.scale('right', pane).setMode('log');
  assert.throws(() => chart.removePane(0), { name: 'RangeError', message: 'nxaiTick: the main pane cannot be removed' });
  assert.throws(() => chart.addPane(0), { name: 'RangeError', message: 'nxaiTick: pane weight 0 is not a number above 0' });
  assert.throws(() => chart.scale('top').setMode('log'), { name: 'RangeError', message: 'nxaiTick: side "top" is not one of right, left' });
  assert.throws(() => chart.scale().setMode('linear'), { name: 'RangeError', message: 'nxaiTick: scale mode "linear" is not one of normal, log, percent, indexed' });
  assert.deepEqual(await frame(), []);
  // The pane was removed by a call before: known only when the calls are applied.
  assert.deepEqual(errors.map((error) => error.message), [`nxaiTick: there is no pane ${pane}`]);
});

test('a chart has at most 32 panes', async (t) => {
  const { chart, frame, errors } = await scripted(t);
  for (let i = 0; i < 32; i++) chart.addPane();
  const commands = await frame();
  assert.equal(commands.filter((command) => command.name === 'AddPane').length, 31);
  assert.deepEqual(errors.map((error) => error.message), ['nxaiTick: a chart has at most 32 panes']);
});

// ---- Indicators ----

test('addIndicator maps named parameters and choices to positions, with the defaults for the rest', async (t) => {
  const { chart, frame } = await scripted(t);
  const rsi = chart.addIndicator('rsi', { smoothing: 'ema', length: 21 });
  const sma = chart.addIndicator(1, [50, 'hlc3'], { side: 'left' });
  const bb = chart.addIndicator('bb', { deviation: 1 }, { pane: 0 });
  const commands = without(await frame(), 'Resize');
  assert.deepEqual(commands, [
    { name: 'AddIndicator', id: rsi.id, kind: 14, pane: DEFAULT_PANE, side: 0, params: [21, 0, 2, 0, 14], reserved: 0, len: 72 },
    { name: 'AddIndicator', id: sma.id, kind: 1, pane: DEFAULT_PANE, side: 1, params: [50, 5], reserved: 0, len: 48 },
    { name: 'AddIndicator', id: bb.id, kind: 5, pane: 0, side: 0, params: [20, 2, 0, 1], reserved: 0, len: 64 },
  ]);
  assert.equal(rsi.pane, rsi.id, 'an oscillator gets a pane of its own, named by its id');
  assert.equal(sma.pane, 0);
});

test('a handle changes parameters, styles plots by name or index, and removes the indicator', async (t) => {
  const { chart, frame } = await scripted(t);
  const rsi = chart.addIndicator('rsi');
  await frame();
  rsi.set({ length: 9 });
  rsi.style('rsi', { color: '#f00', width: 2, dash: 'dashed' });
  rsi.style(1, { hidden: true });
  rsi.style('rsi', { width: 3 });
  rsi.style('ma', { color: '#0f0' });
  rsi.remove();
  rsi.set({ length: 10 });
  assert.deepEqual(await frame(), [
    { name: 'SetIndicatorParams', id: rsi.id, params: [9, 0, 0, 0, 14], len: 56 },
    { name: 'SetPlotStyle', id: rsi.id, plot: 0, rgba: 0xff0000ff, width: 2, dash: 1, flags: 0, len: 32 },
    { name: 'SetPlotStyle', id: rsi.id, plot: 1, rgba: 0x9ba6b799, width: 1, dash: 1, flags: 1, len: 32 },
    { name: 'SetPlotStyle', id: rsi.id, plot: 0, rgba: 0xff0000ff, width: 3, dash: 1, flags: 0, len: 32 },
    // The average is plot 3, after the two levels, and takes the second palette color.
    { name: 'SetPlotStyle', id: rsi.id, plot: 3, rgba: 0x00ff00ff, width: 1.5, dash: 0, flags: 0, len: 32 },
    { name: 'RemoveSource', id: rsi.id, reserved: 0, len: 16 },
  ]);
  assert.equal(rsi.pane, undefined);
});

test('a band takes the color of its line, more transparent, unless the caller set one', async (t) => {
  const { chart, frame } = await scripted(t);
  const bb = chart.addIndicator('bb');
  await frame();
  bb.style('fill', { hidden: false });
  bb.style('upper', { color: '#102030' });
  bb.style('fill', {});
  const commands = await frame();
  assert.equal(commands[0].rgba, 0x4c8df61f, 'the second palette color: upper is the second output');
  assert.equal(commands[2].rgba, 0x1020301f);
});

test('mistakes in a name or a parameter fire on("error") with the source and code, and nothing is sent', async (t) => {
  const { chart, frame, errors } = await scripted(t);
  const handles = [
    chart.addIndicator('nope'),
    chart.addIndicator('rsi', { lenght: 14 }),
    chart.addIndicator('rsi', [14, 0, 0, 0, 14, 1]),
    chart.addIndicator('rsi', { length: Number.NaN }),
    chart.addIndicator('rsi', { length: 0 }),
    chart.addIndicator('rsi', { length: 14.5 }),
    chart.addIndicator('rsi', { smoothing: 'hull' }),
  ];
  assert.throws(() => chart.addIndicator('rsi', 14), { name: 'TypeError', message: 'nxaiTick: the parameters 14 are not an object such as { length: 14 } nor a list' });
  assert.deepEqual(without(await frame(), 'Resize'), []);
  assert.deepEqual(
    errors.map((error) => [error.source, error.code]),
    handles.map((handle, i) => [handle.id, [1, 2, 2, 3, 4, 5, undefined][i]]),
  );
  assert.match(errors[0].message, /^nxaiTick: "nope" \(source \d+\): there is no such indicator; the built-in ones are sma, ema/);
  assert.match(errors[1].message, /there is no parameter "lenght"; its parameters are length, source, smoothing, ma, ma_length$/);
  assert.match(errors[4].message, /parameter 0 \(length\) is 0, but it must be between 1 and 10000$/);
  assert.match(errors[6].message, /parameter smoothing is "hull", which is not a number nor one of wilder, sma, ema$/);
  handles[0].set({ length: 1 });
  handles[0].remove();
  assert.deepEqual(await frame(), [], 'a handle that was never added does nothing');
});

test('an indicator the core refuses is gone: its handle sends nothing more, and refused parameters are taken back', async (t) => {
  const { chart, core, frame, errors } = await scripted(t);
  const macd = chart.addIndicator('macd', { fast: 30, slow: 10 });
  const sma = chart.addIndicator('sma');
  await settle();
  core.frames.push({ events: sourceErrorEvent(macd.id, 6, 'macd: fast must be less than slow') });
  sma.set({ length: 9 }); // in the same buffer as the add: allowed
  await frame();
  assert.deepEqual(errors.map((error) => [error.message, error.source, error.code]), [
    [`nxaiTick: macd (source ${macd.id}): macd: fast must be less than slow`, macd.id, 6],
  ]);
  assert.equal(macd.pane, undefined);
  macd.set({ fast: 5 });
  macd.style(0, { color: '#fff' });
  macd.remove();
  assert.deepEqual(await frame(), []);
  // New parameters refused later keep the old ones for the next change.
  sma.set({ length: 0.5 });
  sma.set({ source: 'open' });
  const commands = await frame();
  assert.deepEqual(commands.map((command) => command.params), [[9, 1]]);
});

test('parameters the core refuses after the indicator is added are taken back', async (t) => {
  const { chart, core, frame, errors } = await scripted(t);
  const stoch = chart.addIndicator('stoch');
  await frame();
  stoch.set({ k_length: 2 });
  core.frames.push({ events: sourceErrorEvent(stoch.id, 6, 'stoch: invalid') });
  await frame();
  assert.equal(errors[0].code, 6);
  assert.equal(stoch.pane, stoch.id, 'still on the chart');
  stoch.set({ d_length: 5 });
  assert.deepEqual((await frame()).map((command) => command.params), [[14, 1, 5]]);
});

test('calls made while the sources module loads keep their order with every other call', async (t) => {
  const { chart, frame } = await scripted(t);
  chart.addIndicator('sma');
  chart.fit();
  chart.setType('line');
  chart.setData(bars(T, 5));
  assert.deepEqual(without(await frame(), 'Resize').map((command) => command.name), ['AddIndicator', 'Fit', 'SetChartType', 'SetBars']);
});

test('ids of panes and sources come from one counter, so an own pane never takes the id of a pane', async (t) => {
  const { chart, frame } = await scripted(t);
  const pane = chart.addPane();
  const rsi = chart.addIndicator('rsi');
  const atr = chart.addIndicator('atr', {}, { pane: rsi });
  await frame();
  assert.notEqual(rsi.id, pane);
  assert.equal(atr.pane, rsi.pane, 'pane: a handle means its pane');
});

// ---- Custom indicators ----

test('a custom indicator is sent with AddCustomSource and its values with SetPlotData', async (t) => {
  const { chart, frame } = await scripted(t, {}, bars(T, 4));
  const name = unique('spread');
  const calls = [];
  registerIndicator({
    name,
    title: 'Spread',
    plots: [{ kind: 'histogram', color: '#ff000080', name: 'spread' }, { kind: 'level' }],
    params: { scale: 1 },
    compute(input, params) {
      calls.push({ count: input.length, params });
      return [input.map((bar) => (bar.high - bar.low) * params.scale), [Infinity, 1, null, 'x']];
    },
  });
  const spread = chart.addIndicator(name, { scale: 2 }, { side: 'left' });
  const commands = without(await frame(), 'Resize');
  assert.deepEqual(commands[0], {
    name: 'AddCustomSource',
    id: spread.id,
    pane: DEFAULT_PANE,
    side: 1,
    plots: [[2, 0xff000080], [5, 0x4c8df6ff]],
    title: 'Spread',
    reserved: 0,
    len: 56,
  });
  assert.deepEqual(commands.slice(1).map(({ name: n, plot, start, values }) => [n, plot, start, values]), [
    ['SetPlotData', 0, 0, [4, 4, 4, 4]],
    ['SetPlotData', 1, 0, [Number.NaN, 1, Number.NaN, Number.NaN]],
  ]);
  assert.deepEqual(calls, [{ count: 4, params: { scale: 2 } }]);
  spread.set({ scale: 3 });
  assert.deepEqual((await frame()).map((command) => command.values), [[6, 6, 6, 6], [Number.NaN, 1, Number.NaN, Number.NaN]]);
  spread.style('spread', { width: 4 });
  assert.deepEqual((await frame())[0], { name: 'SetPlotStyle', id: spread.id, plot: 0, rgba: 0xff000080, width: 4, dash: 0, flags: 0, len: 32 });
  chart.setData(bars(T, 2));
  assert.deepEqual((await frame()).map((command) => command.name), ['SetBars', 'SetPlotData', 'SetPlotData'], 'new bars: all values again');
});

test('custom indicators are checked when they are added; registerIndicator refuses a taken name', async (t) => {
  const { chart, frame, errors } = await scripted(t);
  assert.throws(() => registerIndicator({ name: 'x' }), /indicator "x" is taken, or is not a name with a compute function/);
  const taken = unique('taken');
  registerIndicator({ name: taken, plots: [{}], compute: () => [] });
  assert.throws(() => registerIndicator({ name: taken, plots: [{}], compute: () => [] }), /is taken/);
  const definitions = [
    { name: 'rsi', plots: [{}] },
    { name: unique('no-plots'), plots: [] },
    { name: unique('bad-kind'), plots: [{ kind: 'area' }] },
    { name: unique('bad-color'), plots: [{ color: 'blue' }] },
    { name: unique('bad-default'), plots: [{}], params: { n: '3' } },
  ];
  // 'rsi' is the built-in one: a custom one by that name is never used.
  for (const definition of definitions.slice(1)) registerIndicator({ ...definition, compute: () => [] });
  for (const definition of definitions.slice(1)) chart.addIndicator(definition.name);
  const ok = chart.addIndicator(taken, { m: 1 });
  const throwing = unique('throws');
  registerIndicator({ name: throwing, plots: [{}], compute: () => {
    throw new Error('boom');
  } });
  const thrower = chart.addIndicator(throwing);
  const commands = without(await frame(), 'Resize');
  assert.deepEqual(commands.map((command) => command.name), ['AddCustomSource'], 'only the one that computes is added');
  assert.deepEqual(errors.map((error) => error.message.replace(/ \(source \d+\)/, '')), [
    `nxaiTick: ${definitions[1].name}: it needs 1 to 64 plots`,
    'nxaiTick: plot 0 kind "area" is not one of line, step-line, histogram, columns, dots, level, hidden',
    `nxaiTick: plot 0 color "blue" is not a color such as '#f59e0b', '#f59e0b80' or 'rgba(245, 158, 11, 0.5)'`,
    `nxaiTick: ${definitions[4].name}: parameter n has default "3", not a finite number`,
    `nxaiTick: ${taken}: there is no parameter "m"; its parameters are none`,
    `nxaiTick: ${throwing}: compute failed: boom`,
  ]);
  assert.equal(commands[0].id, thrower.id);
  assert.equal(ok.pane, undefined);
});

test('with a feed, a custom indicator recomputes only from the first changed bar, less its lookback', async (t) => {
  const fake = browser(t);
  let core;
  interceptLoad(t, Engine, (engine) => {
    core = scriptCore(engine);
  });
  const history = bars(T - 9 * MIN, 10);
  const subs = [];
  const feed = {
    resolveSymbol: async (symbol) => ({ name: symbol, baseIntervals: ['1m'] }),
    getBars: async () => ({ bars: history, noMore: true }),
    subscribe(request, onData) {
      subs.push(onData);
      return () => undefined;
    },
  };
  const chart = createChart(fake.container, { wasm: stubCore(), feed, symbol: 'BTC', interval: '1m' });
  fake.track(chart);
  await chart.ready;
  const name = unique('lookback');
  const seen = [];
  registerIndicator({
    name,
    plots: [{}],
    lookback: 2,
    compute(input) {
      seen.push(input.map((bar) => bar.time));
      return [input.map((bar) => bar.close)];
    },
  });
  chart.addIndicator(name);
  await settle();
  fake.refresh();
  const sent = () => core.submits.splice(0).flatMap(decodeCommands).filter((command) => command.name === 'SetPlotData');
  assert.deepEqual(sent().map((command) => [command.start, command.values.length]), [[0, 10]]);
  // The forming bar changes: bars 7 and 8 are its lookback.
  subs[0]({ ...history[9], close: 500 });
  await settle();
  fake.refresh();
  assert.deepEqual(seen.at(-1), history.slice(7).map((bar) => bar.time));
  assert.deepEqual(sent().map((command) => [command.start, command.values]), [[9, [500]]]);
  // A new bar.
  subs[0]({ ...history[9], time: T + MIN, close: 600 });
  await settle();
  fake.refresh();
  assert.deepEqual(sent().map((command) => [command.start, command.values]), [[10, [600]]]);
  // A trade folds into the newest bar, as the core folds it.
  subs[0]({ time: T + MIN + 5000, price: 700, size: 1 });
  await settle();
  fake.refresh();
  assert.deepEqual(sent().map((command) => [command.start, command.values]), [[10, [700]]]);
});

test('custom indicators compute over the displayed bars, combined from the base bars as the core combines them', async (t) => {
  const { chart, frame } = await scripted(t, {}, bars(T - (T % (5 * MIN)), 12));
  const name = unique('shown');
  let input;
  registerIndicator({ name, plots: [{}], compute: (b) => ((input = b), [b.map((bar) => bar.close)]) });
  chart.addIndicator(name);
  await chart.setInterval('5m');
  await frame();
  assert.deepEqual(input.map((bar) => [bar.open, bar.high, bar.low, bar.close, bar.volume]), [
    [100, 105, 99, 104.5, 60],
    [105, 110, 104, 109.5, 85],
    [110, 112, 109, 111.5, 41],
  ]);
});

// ---- Compare series ----

test('a compare series from bars is sent with AddCompare, and again when the main bars change', async (t) => {
  const { chart, frame, errors } = await scripted(t);
  const eth = chart.addCompare(bars(T, 3, MIN, 2000), { color: '#a855f7', name: 'ETH' });
  const commands = without(await frame(), 'Resize');
  assert.deepEqual(commands.map(({ name, id, rgba, interval, title }) => ({ name, id, rgba, interval, title })), [
    { name: 'AddCompare', id: eth.id, rgba: 0xa855f7ff, interval: MIN, title: 'ETH' },
  ]);
  assert.equal(commands[0].bars.length, 3);
  assert.equal(eth.pane, 0);
  chart.setData(bars(T, 40));
  assert.deepEqual((await frame()).map((command) => command.name), ['SetBars', 'AddCompare']);
  eth.style(0, { width: 3 });
  assert.equal((await frame())[0].width, 3);
  eth.remove();
  assert.deepEqual((await frame()).map((command) => command.name), ['RemoveSource']);
  assert.throws(() => chart.addCompare([{ time: 1, open: 1, high: 1, low: 1, close: Number.NaN }]), { name: 'TypeError', message: 'nxaiTick: bar 0 has close NaN, which is not a finite number' });
  assert.throws(() => chart.addCompare(42), { name: 'TypeError', message: 'nxaiTick: addCompare takes a symbol or bars, not 42' });
  assert.deepEqual(await frame(), []);
  assert.deepEqual(errors, []);
});

test('a compare symbol is loaded through the feed, followed live, and needs a feed', async (t) => {
  const fake = browser(t);
  let core;
  interceptLoad(t, Engine, (engine) => {
    core = scriptCore(engine);
  });
  const requests = [];
  const subs = [];
  const feed = {
    resolveSymbol: async (symbol) => ({ name: symbol, baseIntervals: ['1m', '1h'] }),
    getBars(request) {
      const answer = deferred();
      requests.push({ request, ...answer });
      return answer.promise;
    },
    subscribe(request, onData) {
      const sub = { request, onData, stopped: false };
      subs.push(sub);
      return () => {
        sub.stopped = true;
      };
    },
  };
  const chart = createChart(fake.container, { wasm: stubCore(), feed, symbol: 'BTC', interval: '1h' });
  fake.track(chart);
  const errors = [];
  chart.on('error', (error) => errors.push(error));
  await chart.ready;
  await settle();
  requests[0].resolve({ bars: bars(T - 9 * HOUR, 10, HOUR), noMore: true });
  await settle();
  const eth = chart.addCompare('ETH', { style: 'ignored' });
  eth.style(0, { width: 2 }); // before it is in the core: kept, sent after its AddCompare
  await settle();
  assert.deepEqual(requests[1].request, { symbol: 'ETH', interval: '1h', limit: 1000 });
  assert.deepEqual(subs[1].request, { symbol: 'ETH', interval: '1h' });
  requests[1].resolve({ bars: bars(T - 4 * HOUR, 5, HOUR, 2000), noMore: false });
  await settle();
  // Older ETH bars are asked for until they reach the oldest BTC bar.
  assert.equal(requests[2].request.before, T - 4 * HOUR);
  requests[2].resolve({ bars: bars(T - 9 * HOUR, 5, HOUR, 1990), noMore: true });
  await settle();
  core.submits.length = 0;
  fake.refresh();
  let commands = core.submits.splice(0).flatMap(decodeCommands);
  assert.deepEqual(commands.map((command) => command.name), ['AddCompare', 'SetPlotStyle']);
  assert.equal(commands[0].bars.length, 10);
  assert.equal(commands[0].title, 'ETH');
  subs[1].onData({ ...bars(T, 1, HOUR, 2000)[0], close: 2100 });
  await settle();
  fake.refresh();
  commands = core.submits.splice(0).flatMap(decodeCommands);
  assert.equal(commands[0].bars.at(-1)[4], 2100);
  eth.remove();
  assert.equal(subs[1].stopped, true);
  chart.setData(bars(T, 3));
  chart.addCompare('SOL');
  await settle();
  assert.match(errors.at(-1).message, /addCompare\("SOL"\) needs a feed/);
});

test('the mirror of feed bars follows every command, and never changes the arrays it was given', () => {
  const { sink, log } = recordingSink();
  const mirror = { bars: [], ms: MIN, zone: [], session: 0, version: 0, from: Infinity, loads: 0 };
  const mirrored = mirrorSink(sink, mirror);
  const first = bars(T, 3);
  mirrored.setBars(first, MIN, 2);
  // The core may take `first` later (it loads in the background): it must still hold 3 bars.
  mirrored.updateBars([{ ...first[2], close: 1 }, bars(T + 3 * MIN, 1)[0]]);
  assert.equal(first.length, 3);
  assert.equal(first[2].close, 102.5);
  assert.deepEqual(mirror.bars.map((bar) => bar.close), [100.5, 101.5, 1, 100.5]);
  mirrored.tick(T + 3 * MIN + 10, 7, 2); // folds into the newest bar
  mirrored.tick(T + 4 * MIN + 10, 8, 1); // opens a bar
  mirrored.tick(T, 9, 1); // older than the newest bar: ignored, as the core ignores it
  mirrored.tick(T + 4 * MIN + 20, Number.NaN, 1);
  assert.deepEqual(mirror.bars.slice(-2).map(({ time, close, volume }) => [time, close, volume]), [
    [T + 3 * MIN, 7, 12],
    [T + 4 * MIN, 8, 1],
  ]);
  mirrored.prependBars(bars(T - 2 * MIN, 2), false);
  assert.equal(mirror.bars.length, 7);
  assert.equal(mirror.loads, 1);
  assert.deepEqual(log.map((entry) => entry[0]), ['SetBars', 'UpdateBars', 'Tick', 'Tick', 'Tick', 'Tick', 'PrependBars'], 'every command reaches the core');
});

// ---- The real core ----

/** A chart on the real core with the recorded BTCUSDT hours, and what it painted last. */
async function real(t, options = {}) {
  const fake = browser(t, { width: 1000, height: 600 });
  let submits = [];
  interceptLoad(t, Engine, (engine) => {
    submits = recordSubmits(engine);
  });
  const chart = createChart(fake.container, { wasm, ...options });
  fake.track(chart);
  const errors = [];
  chart.on('error', (error) => errors.push(error));
  chart.setData(BTC);
  await chart.ready;
  /** Settles, paints every layer again, and returns the texts painted. */
  const texts = async () => {
    await settle();
    fake.refresh();
    fake.log.length = 0;
    chart.redraw();
    return fake.log.filter((entry) => entry.op === 'fillText').map((entry) => entry.text);
  };
  return { fake, chart, errors, texts, sent: () => submits.splice(0).flatMap(commandNames) };
}

/** The texts the legend shows after `title`: the values, up to the next title. */
const legendAfter = (texts, title) => {
  const at = texts.indexOf(title);
  return at < 0 ? undefined : texts.slice(at + 1, at + 4);
};

const NUMBER = /^[−-]?\d[\d,]*(\.\d+)?$/;

test('each of the 23 indicators paints on the real core, and its legend shows numbers', async (t) => {
  const titles = {
    sma: 'SMA 20', ema: 'EMA 20', wma: 'WMA 20', vwap: 'VWAP', bb: 'BB 20 2', ichimoku: 'ICHIMOKU 9 26 52 26',
    supertrend: 'SUPERTREND 10 3', psar: 'PSAR 0.02 0.02 0.2', donchian: 'DONCHIAN 20', keltner: 'KELTNER 20 2 10',
    pivots: 'PIVOTS', vp: 'VP 24 70', volume: 'VOLUME 20', rsi: 'RSI 14', macd: 'MACD 12 26 9', stoch: 'STOCH 14 1 3',
    atr: 'ATR 14', adx: 'ADX 14 14', cci: 'CCI 20 0.015', obv: 'OBV', mfi: 'MFI 14', willr: 'WILLR 14', stochrsi: 'STOCHRSI 3 3 14 14',
  };
  const { chart, errors, texts, fake } = await real(t);
  for (const [name, title] of Object.entries(titles)) {
    const handle = chart.addIndicator(name);
    const painted = await texts();
    const values = legendAfter(painted, title);
    assert.ok(values, `${name}: the legend shows ${title}`);
    assert.match(values[0], NUMBER, `${name}: a number follows the title (${values.join(' | ')})`);
    assert.ok(fake.log.some((entry) => entry.op === 'stroke' || entry.op === 'fill'), `${name}: lines or areas are painted`);
    assert.equal(handle.pane === 0, ['sma', 'ema', 'wma', 'vwap', 'bb', 'ichimoku', 'supertrend', 'psar', 'donchian', 'keltner', 'pivots', 'vp'].includes(name));
    handle.remove();
  }
  assert.deepEqual(errors, []);
});

test('on the real core an RSI draws its average only while ma is not none, and the legend follows', async (t) => {
  const { chart, errors, texts } = await real(t);
  const rsi = chart.addIndicator('rsi');
  const off = legendAfter(await texts(), 'RSI 14');
  assert.equal(off.length, 1, `one value while the average is off (${off.join(' | ')})`);
  rsi.set({ ma: 'sma', ma_length: 9 });
  const on = legendAfter(await texts(), 'RSI 14 9');
  assert.equal(on.length, 2, `two values while it is on (${(on ?? []).join(' | ')})`);
  assert.match(on[1], NUMBER);
  rsi.set({ ma: 'none' });
  assert.equal(legendAfter(await texts(), 'RSI 14').length, 1);
  assert.deepEqual(errors, []);
});

test('all 23 indicators at once, with panes, scales and chart types, paint on the real core without an error', async (t) => {
  const { chart, errors, texts } = await real(t);
  for (let kind = 1; kind <= 23; kind++) chart.addIndicator(kind);
  for (const type of ['candles', 'hollow-candles', 'bars', 'line', 'step-line', 'area', 'baseline', 'high-low', 'columns', 'heikin-ashi']) {
    chart.setType(type);
    await texts();
  }
  for (const mode of ['log', 'percent', 'indexed', 'normal']) {
    chart.scale().setMode(mode);
    await texts();
  }
  chart.setStyle({ background: '#101010', up: '#22c55e', plots: ['#ff0000'] });
  chart.setTheme('light');
  await texts();
  assert.deepEqual(errors, []);
});

test('the real core refuses parameters that do not go together: on("error") with code 6, and the handle is inert', async (t) => {
  const { chart, errors, texts, sent } = await real(t);
  const macd = chart.addIndicator('macd', { fast: 30, slow: 10 });
  await texts();
  assert.equal(errors.length, 1);
  assert.equal(errors[0].source, macd.id);
  assert.equal(errors[0].code, 6);
  assert.match(errors[0].message, /^nxaiTick: macd \(source \d+\): .*fast/);
  sent();
  macd.set({ fast: 5 });
  macd.remove();
  await texts();
  assert.equal(errors.length, 1, 'no command names it, so the core rejects nothing');
});

test('a custom indicator and a compare series show their values in the legend of the real core', async (t) => {
  const { chart, errors, texts } = await real(t);
  const name = unique('typical');
  registerIndicator({
    name,
    title: 'Typical',
    overlay: true,
    plots: [{ color: '#22c55e' }],
    compute: (input) => [input.map((bar) => (bar.high + bar.low + bar.close) / 3)],
  });
  chart.addIndicator(name);
  chart.addCompare(ETH, { name: 'ETHUSDT', color: '#a855f7' });
  const painted = await texts();
  const last = BTC.at(-1);
  assert.deepEqual(legendAfter(painted, 'Typical')[0], ((last.high + last.low + last.close) / 3).toFixed(2));
  assert.match(legendAfter(painted, 'ETHUSDT')[0], NUMBER);
  assert.deepEqual(errors, []);
});

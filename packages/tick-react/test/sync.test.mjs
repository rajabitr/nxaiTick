import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createOptions, createSync, disposeSync, sync } from '../dist/sync.js';
import { bars, fakeChart } from './fake-chart.mjs';

const feed = { resolveSymbol() {}, getBars() {}, subscribe() {} };
const otherFeed = { resolveSymbol() {}, getBars() {}, subscribe() {} };
const tick = () => new Promise((resolve) => setTimeout(resolve, 0));

/** A fake chart with `props` applied as the hook applies them, and its calls so far. */
function start(props) {
  const chart = fakeChart();
  const state = createSync(chart, props);
  sync(state, props);
  return { chart, state, first: chart.take() };
}

test('createOptions passes the feed, symbol and interval only with a feed', () => {
  assert.deepEqual(createOptions({ symbol: 'X', interval: '1h', theme: 'light', options: { initialBars: 50 } }), {
    initialBars: 50,
    theme: 'light',
  });
  assert.deepEqual(createOptions({ feed, symbol: 'X', interval: '1h', timeZone: 'UTC' }), {
    theme: 'dark',
    timeZone: 'UTC',
    feed,
    symbol: 'X',
    interval: '1h',
  });
});

test('the first sync sends what createChart did not, and the same props again send nothing', () => {
  const data = bars(10);
  const props = {
    data,
    interval: '5m',
    type: 'line',
    colors: { up: '#0f0' },
    indicators: [{ id: 'ema', name: 'ema', params: { length: 20 }, styles: { 0: { color: '#f00' } } }],
    signalMap: { breakout: [{ preset: 'levels' }] },
    signals: [{ id: 1, type: 'breakout', points: [], entry: 1 }],
    trading: { orders: [{ id: 7, side: 'buy', kind: 'limit', price: 99 }], trades: [{ entryTime: 1, entryPrice: 2, side: 'long' }] },
  };
  const { chart, state, first } = start(props);
  assert.deepEqual(
    first.map(([path]) => path),
    [
      'setData',
      'setInterval',
      'setStyle',
      'setType',
      'addIndicator',
      'handle 1.style',
      'signals.setMap',
      'signals.set',
      'trading.setOrder',
      'trading.setTrades',
    ],
  );
  assert.equal(first[0][1], data);
  assert.deepEqual(first[5], ['handle 1.style', 0, { color: '#f00' }]);
  sync(state, { ...props, indicators: [...props.indicators], signals: [...props.signals] });
  assert.deepEqual(chart.take(), []);
});

test('a chart made with a feed sends nothing more for the feed, symbol or interval', () => {
  const { first } = start({ feed, symbol: 'BTCUSDT', interval: '1h' });
  assert.deepEqual(first, []);
});

test('symbol and interval changes take one call each, and both together one setFeed', () => {
  const { chart, state } = start({ feed, symbol: 'A', interval: '1h' });
  sync(state, { feed, symbol: 'B', interval: '1h' });
  assert.deepEqual(chart.take(), [['setSymbol', 'B']]);
  sync(state, { feed, symbol: 'B', interval: '4h' });
  assert.deepEqual(chart.take(), [['setInterval', '4h']]);
  sync(state, { feed, symbol: 'C', interval: '1d' });
  assert.deepEqual(chart.take(), [['setFeed', feed, { symbol: 'C', interval: '1d' }]]);
  sync(state, { feed: otherFeed, symbol: 'C', interval: '1d' });
  assert.deepEqual(chart.take(), [['setFeed', otherFeed, { symbol: 'C', interval: '1d' }]]);
});

test('a feed without a symbol waits for one; dropping the feed for data calls setData', () => {
  const { chart, state, first } = start({ feed });
  assert.deepEqual(first, []);
  sync(state, { feed, symbol: 'A' });
  assert.deepEqual(chart.take(), [['setFeed', feed, { symbol: 'A' }]]);
  const data = bars(3);
  sync(state, { data });
  assert.deepEqual(chart.take(), [['setData', data, undefined]]);
  sync(state, { feed, symbol: 'A' });
  assert.deepEqual(chart.take(), [['setFeed', feed, { symbol: 'A' }]]);
  sync(state, {});
  assert.deepEqual(chart.take(), [['setData', [], undefined]]);
});

test('static data: a new array is sent again with the interval; an interval change alone is one setInterval', () => {
  const data = bars(30);
  const { chart, state } = start({ data, interval: '5m' });
  sync(state, { data, interval: '15m' });
  assert.deepEqual(chart.take(), [['setInterval', '15m']]);
  const more = bars(31);
  sync(state, { data: more, interval: '15m' });
  assert.deepEqual(chart.take(), [
    ['setData', more, undefined],
    ['setInterval', '15m'],
  ]);
  sync(state, { data: more, interval: '15m', dataOptions: { pricePrecision: 2 } });
  assert.deepEqual(chart.take(), [
    ['setData', more, { pricePrecision: 2 }],
    ['setInterval', '15m'],
  ]);
});

test('theme, colors, time zone and type are sent when they change', () => {
  const { chart, state } = start({ theme: 'dark', colors: { up: '#0f0' } });
  sync(state, { theme: 'light', colors: { up: '#0f0' } });
  assert.deepEqual(chart.take(), [
    ['setTheme', 'light'],
    ['setStyle', { up: '#0f0' }],
  ]);
  sync(state, { theme: 'light', colors: { up: '#00f' } });
  assert.deepEqual(chart.take(), [['setStyle', { up: '#00f' }]]);
  sync(state, { theme: 'light' });
  assert.deepEqual(chart.take(), [
    ['setTheme', 'dark'],
    ['setTheme', 'light'],
  ]);
  sync(state, { theme: 'light', timeZone: 'Europe/Berlin', type: 'area' });
  assert.deepEqual(chart.take(), [
    ['setTimeZone', 'Europe/Berlin'],
    ['setType', 'area'],
  ]);
  sync(state, { theme: 'light', timeZone: 'Europe/Berlin' });
  assert.deepEqual(chart.take(), [['setType', 'candles']]);
});

test('type takes { type, options } for the types with parameters; new options are sent, the same ones are not', () => {
  const { chart, state } = start({});
  sync(state, { type: { type: 'renko', options: { box: 50 } } });
  assert.deepEqual(chart.take(), [['setType', 'renko', { box: 50 }]]);
  sync(state, { type: { type: 'renko', options: { box: 50 } } });
  assert.deepEqual(chart.take(), [], 'an equal object is the same type');
  sync(state, { type: { type: 'renko', options: { box: { atr: 14 } } } });
  assert.deepEqual(chart.take(), [['setType', 'renko', { box: { atr: 14 } }]]);
  sync(state, { type: 'renko' });
  assert.deepEqual(chart.take(), [['setType', 'renko']]);
  sync(state, { type: { type: 'line' } });
  assert.deepEqual(chart.take(), [['setType', 'line']]);
  sync(state, { type: 'line' });
  assert.deepEqual(chart.take(), []);
});

test('crosshairMode is an option of createChart, and sent when it changes', () => {
  assert.equal(createOptions({ crosshairMode: 'magnet' }).crosshairMode, 'magnet');
  const { chart, state } = start({ crosshairMode: 'magnet' });
  sync(state, { crosshairMode: 'magnet' });
  assert.deepEqual(chart.take(), []);
  sync(state, { crosshairMode: 'hidden' });
  assert.deepEqual(chart.take(), [['setCrosshairMode', 'hidden']]);
  sync(state, {});
  assert.deepEqual(chart.take(), [['setCrosshairMode', 'normal']]);
});

test('indicators are diffed by id: added, removed, set, styled and re-made', () => {
  const ema = { id: 'ema', name: 'ema', params: { length: 20 } };
  const rsi = { id: 'rsi', name: 'rsi', params: { length: 14 } };
  const ma = { id: 'ma', name: 'sma', params: { length: 50 }, pane: 'rsi' };
  const { chart, state, first } = start({ indicators: [ema, rsi, ma] });
  assert.deepEqual(first, [
    ['addIndicator', 'ema', { length: 20 }, undefined],
    ['addIndicator', 'rsi', { length: 14 }, undefined],
    ['addIndicator', 'sma', { length: 50 }, { pane: 'handle 2', side: undefined }],
  ]);
  // A parameter changes: one set.
  sync(state, { indicators: [{ ...ema, params: { length: 30 } }, rsi, ma] });
  assert.deepEqual(chart.take(), [['handle 1.set', { length: 30 }]]);
  // A style is added, then changed.
  sync(state, { indicators: [{ ...ema, params: { length: 30 }, styles: { line: { width: 2 } } }, rsi, ma] });
  assert.deepEqual(chart.take(), [['handle 1.style', 'line', { width: 2 }]]);
  sync(state, { indicators: [{ ...ema, params: { length: 30 }, styles: { line: { width: 3 } } }, rsi, ma] });
  assert.deepEqual(chart.take(), [['handle 1.style', 'line', { width: 3 }]]);
  // A parameter dropped cannot be undone by set: the indicator is made again.
  sync(state, { indicators: [{ id: 'ema', name: 'ema', styles: { line: { width: 3 } } }, rsi, ma] });
  assert.deepEqual(chart.take(), [
    ['handle 1.remove'],
    ['addIndicator', 'ema', undefined, undefined],
    ['handle 4.style', 'line', { width: 3 }],
  ]);
  // rsi moves to the left scale: it is made again, and so is the indicator in its pane.
  sync(state, { indicators: [{ id: 'ema', name: 'ema', styles: { line: { width: 3 } } }, { ...rsi, side: 'left' }, ma] });
  assert.deepEqual(chart.take(), [
    ['handle 2.remove'],
    ['addIndicator', 'rsi', { length: 14 }, { pane: undefined, side: 'left' }],
    ['handle 3.remove'],
    ['addIndicator', 'sma', { length: 50 }, { pane: 'handle 5', side: undefined }],
  ]);
  sync(state, { indicators: [] });
  assert.deepEqual(chart.take(), [['handle 4.remove'], ['handle 5.remove'], ['handle 6.remove']]);
});

test('a pane named by an id that is not before it is reported, and the indicator still added', () => {
  const errors = [];
  start({ onError: (e) => errors.push(e.message), indicators: [{ id: 'a', name: 'sma', pane: 'nope' }] });
  assert.match(errors[0], /names pane nope/);
});

test('signals are diffed by id; a new mapping table sends them all again', () => {
  const s1 = { id: 1, type: 't', points: [{ time: 1, price: 1 }] };
  const s2 = { id: 2, type: 't', points: [{ time: 2, price: 2 }] };
  const s3 = { id: 3, type: 't', points: [{ time: 3, price: 3 }] };
  const map = { t: [{ preset: 'levels' }] };
  const { chart, state } = start({ signalMap: map, signals: [s1, s2, s3] });
  sync(state, { signalMap: map, signals: [s1, { ...s2, entry: 5 }, s3] });
  assert.deepEqual(chart.take(), [['signals.set', [{ ...s2, entry: 5 }], { merge: true }]]);
  sync(state, { signalMap: map, signals: [s1, { ...s2, entry: 5 }] });
  assert.deepEqual(chart.take(), [['signals.clear', { id: 3 }]]);
  // A copy of the same signals sends nothing.
  sync(state, { signalMap: { ...map }, signals: [{ ...s1 }, { ...s2, entry: 5 }] });
  assert.deepEqual(chart.take(), []);
  sync(state, { signalMap: { t: [{ preset: 'levels', style: { lineWidth: 2 } }] }, signals: [s1] });
  assert.deepEqual(chart.take(), [
    ['signals.setMap', { t: [{ preset: 'levels', style: { lineWidth: 2 } }] }],
    ['signals.set', [s1]],
  ]);
  sync(state, { signalMap: { t: [{ preset: 'levels', style: { lineWidth: 2 } }] }, signals: [] });
  assert.deepEqual(chart.take(), [['signals.set', []]]);
});

test('order and position lines are diffed by id; trades by identity', () => {
  const order = { id: 1, side: 'buy', kind: 'limit', price: 10 };
  const position = { id: 2, side: 'long', price: 9, stop: 8 };
  const trades = [{ entryTime: 1, entryPrice: 2, side: 'long' }];
  const { chart, state } = start({ trading: { orders: [order], positions: [position], trades } });
  sync(state, { trading: { orders: [{ ...order, price: 11 }], positions: [position], trades } });
  assert.deepEqual(chart.take(), [['trading.setOrder', { ...order, price: 11 }]]);
  sync(state, { trading: { orders: [], positions: [{ ...position }], trades } });
  assert.deepEqual(chart.take(), [['trading.removeOrder', 1]]);
  sync(state, { trading: { positions: [] } });
  assert.deepEqual(chart.take(), [['trading.removePosition', 2], ['trading.clear', { trades: true }]]);
});

test('events are subscribed only for handlers given; a new handler function costs no call', () => {
  const chart = fakeChart();
  const seen = [];
  const state = createSync(chart, {});
  sync(state, { onRange: (v) => seen.push(['a', v]) });
  assert.deepEqual(chart.calls.splice(0), [['on', 'range']]);
  sync(state, { onRange: (v) => seen.push(['b', v]) });
  assert.deepEqual(chart.calls.splice(0), []);
  chart.emit('range', 1);
  assert.deepEqual(seen, [['b', 1]]);
  sync(state, { onCrosshair: () => {} });
  assert.deepEqual(chart.calls.splice(0), [['off', 'range'], ['on', 'crosshair']]);
  disposeSync(state);
  assert.deepEqual(chart.calls.splice(0), [['off', 'crosshair']]);
  assert.equal(chart.handlers.get('range').size + chart.handlers.get('crosshair').size, 0);
});

test('onReady gets the chart once it is ready, not after dispose', async () => {
  const chart = fakeChart();
  const ready = [];
  createSync(chart, { onReady: (c) => ready.push(c) });
  chart.resolveReady();
  await tick();
  assert.deepEqual(ready, [chart]);
  const late = fakeChart();
  const state = createSync(late, { onReady: (c) => ready.push(c) });
  disposeSync(state);
  late.resolveReady();
  await tick();
  assert.equal(ready.length, 1);
});

test('initial drawings are imported once; onDrawingsChange exports once per burst of changes', async () => {
  const json = { version: 1, drawings: [] };
  const seen = [];
  const chart = fakeChart();
  const props = { drawings: json, onDrawingsChange: (j) => seen.push(j) };
  const state = createSync(chart, props);
  sync(state, props);
  assert.deepEqual(chart.take(), [['drawings.import', json]]);
  sync(state, { ...props, drawings: { version: 1, drawings: [{}] } });
  assert.deepEqual(chart.take(), []);
  for (let i = 0; i < 5; i++) chart.emit('drawing:created', { id: i });
  await tick();
  assert.equal(chart.exports, 1);
  assert.deepEqual(seen, [{ version: 1, drawings: [1] }]);
  chart.emit('drawing:removed', { id: 1 });
  chart.emit('drawing:changed', { id: 2 });
  await tick();
  assert.equal(chart.exports, 2);
});

test('a refused call goes to onError, and to the console without one', async () => {
  const chart = fakeChart({ rejectWith: { setInterval: new Error('cannot build 7m') } });
  const errors = [];
  const data = bars(5);
  const state = createSync(chart, { data, interval: '7m', onError: (e) => errors.push(e.message) });
  sync(state, { data, interval: '7m', onError: (e) => errors.push(e.message) });
  await tick();
  assert.deepEqual(errors, ['cannot build 7m']);
});

test('createOptions passes calendar, priceAxis and precision; later changes are one call each', () => {
  assert.deepEqual(createOptions({ calendar: 'jalali', priceAxis: 'left', precision: 2 }), {
    theme: 'dark',
    calendar: 'jalali',
    priceAxis: 'left',
    precision: 2,
  });
  const props = { calendar: 'jalali', priceAxis: 'left', precision: 2 };
  const { chart, state, first } = start(props);
  assert.deepEqual(first, []);
  sync(state, { ...props, precision: 4 });
  sync(state, { ...props, precision: 4, calendar: undefined, priceAxis: 'right' });
  sync(state, { precision: undefined });
  assert.deepEqual(chart.take(), [
    ['setPrecision', 4],
    ['setCalendar', 'gregorian'],
    ['setPriceAxisSide', 'right'],
    ['setPrecision', 'auto'],
  ]);
});

test('visibleRange is sent when from or to changes, after the data of the same render', () => {
  const data = bars(50);
  const range = { from: data[10].time, to: data[30].time };
  const { chart, state, first } = start({ data, visibleRange: range });
  assert.deepEqual(first.map(([path]) => path), ['setData', 'setVisibleRange']);
  sync(state, { data, visibleRange: { from: new Date(range.from), to: range.to } });
  assert.deepEqual(chart.take(), []);
  sync(state, { data, visibleRange: { ...range, to: data[40].time } });
  sync(state, { data });
  assert.deepEqual(chart.take(), [['setVisibleRange', { from: range.from, to: data[40].time }]]);
});

test('an initial layout is loaded once; onLayout saves once per burst of layout events', async () => {
  const layout = '{"version":1}';
  const seen = [];
  const chart = fakeChart();
  const props = { layout, onLayout: (l) => seen.push(l) };
  const state = createSync(chart, props);
  sync(state, props);
  assert.deepEqual(chart.take(), [['loadLayout', layout]]);
  sync(state, { ...props, layout: '{"version":1,"type":"line"}' });
  assert.deepEqual(chart.take(), []);
  for (let i = 0; i < 3; i++) chart.emit('layout', undefined);
  await tick();
  assert.equal(chart.saves, 1);
  assert.deepEqual(seen, [{ version: 1, saved: 1 }]);
  sync(state, { layout });
  chart.emit('layout', undefined);
  await tick();
  assert.equal(chart.saves, 1, 'no handler, no save');
});

test('the new events have handler props', () => {
  const chart = fakeChart();
  const seen = [];
  const state = createSync(chart, {});
  const props = {
    onOrderMoving: (v) => seen.push(['moving', v]),
    onIndicatorAdded: (v) => seen.push(['added', v]),
    onIndicatorRemoved: (v) => seen.push(['removed', v]),
    onPaneChanged: (v) => seen.push(['panes', v]),
  };
  sync(state, props);
  for (const name of ['order:moving', 'indicator:added', 'indicator:removed', 'pane:changed']) chart.emit(name, name);
  assert.deepEqual(seen.map(([, v]) => v), ['order:moving', 'indicator:added', 'indicator:removed', 'pane:changed']);
});

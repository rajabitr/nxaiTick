// The dialogs, the drawing properties, the object tree, linked layouts and the terminal,
// against spy charts in linkedom.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { $, $$, click, document, key, settle, type } from './dom.mjs';
import { drawing, spyChart } from './spy-chart.mjs';
import { INDICATORS } from '../../tick/dist/studies.js';
import { Session, mountLayout, mountTerminal, openIndicatorDialog, openSettingsDialog, setLocale } from '../dist/index.js';

const fresh = (extra) => {
  const chart = spyChart({ extra });
  const session = new Session(chart);
  return { chart, session };
};

test('the indicator dialog lists every indicator of the catalog by category, adds one and edits it from its parameters', async () => {
  const { chart, session } = fresh();
  const dialog = await openIndicatorDialog(session);
  await settle();
  assert.equal(dialog.parentNode, document.body);
  assert.equal($(dialog, '[role=dialog]').getAttribute('aria-modal'), 'true');
  assert.equal($(dialog, '#ttl').textContent, 'Indicators');
  assert.equal($$(dialog, '[data-name]').length, INDICATORS.length);
  click($(dialog, '[data-k="c:oscillators"]'));
  assert.deepEqual(
    $$(dialog, '[data-name]').map((b) => b.dataset.name),
    INDICATORS.map((i) => i.name).filter((n) => ['rsi', 'macd', 'stoch', 'stochrsi', 'cci', 'mfi', 'willr'].includes(n)),
  );
  type($(dialog, '[data-k=search]'), 'bollinger');
  assert.deepEqual(
    $$(dialog, '[data-name]').map((b) => b.dataset.name),
    ['bb'],
    'a search looks in every category',
  );
  type($(dialog, '[data-k=search]'), '');
  click($(dialog, '[data-k="a:rsi"]'));
  assert.deepEqual(chart.take(), [['addIndicator', 'rsi', {}, undefined]]);
  assert.match($(dialog, '.status').textContent, /RSI added/);
  assert.equal($(dialog, '[data-k="a:rsi"] .badge').textContent, '1');

  // The settings of the indicator: inputs from its parameter table.
  click($(dialog, '[data-k="c:chart"]'));
  click($(dialog, '[data-k^="e:"]'));
  assert.match($(dialog, '#ttl').textContent, /RSI/);
  const length = $(dialog, '[name=length]');
  assert.equal(length.getAttribute('min'), '1');
  assert.equal(length.getAttribute('step'), '1');
  assert.deepEqual($$(dialog, '[name=source] option').map((o) => o.value), ['close', 'open', 'high', 'low', 'hl2', 'hlc3', 'ohlc4', 'hlcc4']);
  assert.deepEqual($$(dialog, '[data-plot]').map((r) => r.dataset.plot), INDICATORS.find((i) => i.name === 'rsi').plots);
  type(length, '21');
  type($(dialog, '[name=source]'), 'hlc3');
  const row = $(dialog, '[data-plot=rsi]');
  type(row.querySelector('[name=color]'), '#ff8800');
  type(row.querySelector('[name=width]'), '2');
  type(row.querySelector('[name=dash]'), 'dashed');
  const level = $(dialog, '[data-plot=overbought]');
  level.querySelector('[name=visible]').checked = false;
  level.querySelector('[name=visible]').dispatchEvent(new Event('change'));
  click($(dialog, '[data-k=apply]'));
  assert.deepEqual(chart.take(), [
    ['source 1.set', { length: 21, source: 'hlc3' }],
    ['source 1.style', 'rsi', { color: '#ff8800', width: 2, dash: 'dashed' }],
    ['source 1.style', 'overbought', { hidden: true }],
  ]);
  // A new pane: the indicator is added again where it is asked to go, with its settings.
  type($(dialog, '[name=pane]'), 'overlay');
  click($(dialog, '[data-k=ok]'));
  const calls = chart.take();
  assert.deepEqual(calls[0], ['source 1.remove']);
  assert.deepEqual(calls[1], ['addIndicator', 'rsi', { length: 21, source: 'hlc3' }, { pane: 0 }]);
  assert.ok(calls.slice(2).length >= 2 && calls.slice(2).every((c) => c[0] === 'source 2.style'), 'the styles again');
  // Back in the list; Escape closes the dialog.
  assert.equal($$(dialog, '[data-name]').length, 0, 'the "on the chart" list');
  key($(dialog, '.dlg'), { key: 'Escape' });
  assert.equal(dialog.isConnected, false);
});

test('a dialog keeps the focus inside: Tab from the last control goes to the first', async () => {
  const { session } = fresh();
  const dialog = await openSettingsDialog(session);
  await settle();
  const focusable = $$(dialog, 'button,input,select').filter((el) => !el.disabled);
  focusable.at(-1).focus();
  const tab = key(focusable.at(-1), { key: 'Tab' });
  assert.ok(tab.defaultPrevented);
  assert.equal(dialog.shadowRoot.activeElement, focusable[0]);
  key(focusable[0], { key: 'Tab', shiftKey: true });
  assert.equal(dialog.shadowRoot.activeElement, focusable.at(-1));
  click($(dialog, '[data-k=close]'));
  assert.equal(dialog.isConnected, false);
});

test('the settings dialog applies theme, colours and time zone to every chart, and offers newer options where the chart has them', async () => {
  const a = spyChart();
  const b = spyChart({ extra: ['setCalendar', 'setPriceAxisSide', 'setPrecision', 'setCrosshairMode'] });
  const session = new Session([b, a]);
  const dialog = await openSettingsDialog(session);
  await settle();
  // The active chart (b) has the newer methods: their controls are enabled.
  for (const id of ['calendar', 'side', 'precision', 'crosshair']) assert.equal($(dialog, `#${id}`).disabled, false, id);
  const light = $(dialog, '[data-k="theme:light"]');
  light.checked = true;
  light.dispatchEvent(new Event('change'));
  assert.deepEqual(a.take(), [['setTheme', 'light']]);
  assert.deepEqual(b.take(), [['setTheme', 'light']]);
  type($(dialog, '[data-k="color:up"]'), '#00ff00');
  assert.deepEqual(a.take(), [['setStyle', { up: '#00ff00' }]]);
  type($(dialog, '#tz'), 'Asia/Tehran');
  type($(dialog, '#calendar'), 'jalali');
  type($(dialog, '#side'), 'left');
  type($(dialog, '#precision'), '2');
  type($(dialog, '#crosshair'), 'magnet');
  assert.deepEqual(b.take(), [
    ['setStyle', { up: '#00ff00' }],
    ['setTimeZone', 'Asia/Tehran'],
    ['setCalendar', 'jalali'],
    ['setPriceAxisSide', 'left'],
    ['setPrecision', 2],
    ['setCrosshairMode', 'magnet'],
  ]);
  assert.deepEqual(a.take(), [['setTimeZone', 'Asia/Tehran']], 'the older chart is only sent what it has');
  dialog.close();
  // Older charts only: the controls are disabled and say so.
  const old = new Session(spyChart());
  const dialog2 = await openSettingsDialog(old);
  await settle();
  assert.equal($(dialog2, '#calendar').disabled, true);
  assert.match($(dialog2, 'label[for=calendar]').textContent, /does not offer/);
  dialog2.close();
});

test('the drawing properties show the selected drawing\'s own properties and change it', async () => {
  await import('../dist/drawing-props.js');
  const { chart, session } = fresh();
  const props = document.createElement('nxt-drawing-props');
  props.session = session;
  document.body.append(props);
  assert.equal(props.hidden, true);
  const fib = drawing(5, 'fib_retracement', {
    lineColor: '#2962ffff',
    lineWidth: 1,
    lineDash: 'solid',
    extendRight: false,
    showLabels: true,
    levels: [
      { ratio: 0, color: '#787b86ff' },
      { ratio: 0.618, color: '#f59e0bff' },
    ],
  });
  chart.emit('drawing:created', fib);
  chart.emit('selection', { id: 5 });
  assert.equal(props.hidden, false);
  assert.ok($(props, '[data-k=lineColor]'));
  assert.ok($(props, '[data-k=levels]'));
  assert.equal($$(props, '[data-k=text]').length, 0, 'no text field for a tool without text');
  assert.equal($$(props, '[data-k=fillColor]').length, 0);
  type($(props, '[data-k=lineWidth]'), '3');
  type($(props, '[data-k=lineDash]'), 'dotted');
  type($(props, '[data-k=lineColor]'), '#ff0000');
  click($(props, '[data-k=extendRight]'));
  click($(props, '[data-k=levels]'));
  const ratio = $$(props, '.lv input[type=number]')[1];
  type(ratio, '0.5');
  click($(props, '[data-k=lock]'));
  click($(props, '[data-k=clone]'));
  click($(props, '[data-k=delete]'));
  assert.deepEqual(chart.take(), [
    ['drawing 5.update', null, { lineWidth: 3 }],
    ['drawing 5.update', null, { lineDash: 'dotted' }],
    ['drawing 5.update', null, { lineColor: '#ff0000ff' }],
    ['drawing 5.update', null, { extendRight: true }],
    ['drawing 5.update', null, { levels: [{ ratio: 0, color: '#787b86ff' }, { ratio: 0.5, color: '#f59e0bff' }] }],
    ['drawing 5.lock', true],
    ['drawings.add', 'fib_retracement', fib.anchors, fib.style, { pane: 0, z: 0 }],
    ['drawing 100.select'],
    ['drawings.remove', 5],
  ]);
  chart.emit('selection', { id: null });
  assert.equal(props.hidden, true);
  props.remove();
});

test('the object tree lists drawings and indicators with show, lock and remove', async () => {
  await import('../dist/object-tree.js');
  const { chart, session } = fresh();
  const tree = document.createElement('nxt-object-tree');
  tree.session = session;
  document.body.append(tree);
  assert.match($(tree, '.empty').textContent, /Nothing/);
  chart.emit('drawing:created', drawing(1));
  chart.emit('drawing:created', drawing(2, 'rectangle'));
  const rsi = session.addIndicator('rsi', { length: 14 });
  chart.take();
  assert.deepEqual($$(tree, '.go span').map((s) => s.textContent), ['RSI 14', 'Rectangle', 'Trend line']);
  click($(tree, '[data-k="d:1"]'));
  click($(tree, '[data-k="dv:1"]'));
  click($(tree, '[data-k="dl:2"]'));
  click($(tree, '[data-k="dr:2"]'));
  click($(tree, `[data-k="iv:${rsi.key}"]`));
  assert.deepEqual(chart.take(), [
    ['drawing 1.select'],
    ['drawing 1.hide', true],
    ['drawing 2.lock', true],
    ['drawings.remove', 2],
    ...INDICATORS.find((i) => i.name === 'rsi').plots.map((plot) => ['source 1.style', plot, { hidden: true }]),
  ]);
  click($(tree, `[data-k="ir:${rsi.key}"]`));
  assert.deepEqual(chart.take(), [['source 1.remove']]);
  await setLocale('fa');
  assert.equal(tree.getAttribute('dir'), 'rtl');
  assert.ok($$(tree, '.go span').some((s) => s.textContent === 'مستطیل'));
  await setLocale('en');
  tree.remove();
});

/** A layout of spy charts; `charts` are made in order. */
const layoutOf = (options) => {
  const charts = [];
  const container = document.createElement('div');
  document.body.append(container);
  const layout = mountLayout(container, {
    feed: { resolveSymbol: async () => ({}) },
    symbol: 'BTCUSDT',
    interval: '1h',
    createChart: (el, o) => {
      const chart = spyChart({ extra: ['setVisibleRange', 'setCrosshair'], name: `c${charts.length}` });
      chart.created = o;
      charts.push(chart);
      el.append(document.createElement('div'));
      return chart;
    },
    ...options,
  });
  const point = (i) => layout.element.children[i].querySelector('.nxt-chart').firstElementChild.dispatchEvent(new PointerEvent('pointermove', { bubbles: true, clientX: 10, clientY: 10 }));
  return { charts, layout, point, container };
};

test('a layout of four charts links symbol, interval, crosshair and visible time', async () => {
  const { charts, layout, point } = layoutOf({ layout: '4' });
  assert.equal(charts.length, 4);
  assert.equal(layout.element.dataset.layout, '4');
  assert.deepEqual(charts.map((c) => [c.created.symbol, c.created.interval]), Array(4).fill(['BTCUSDT', '1h']));
  const session = layout.session;
  for (const c of charts) c.take();
  await session.setSymbol('ETHUSDT');
  await session.setInterval('4h');
  for (const c of charts) assert.deepEqual(c.take(), [['setSymbol', 'ETHUSDT'], ['setInterval', '4h']]);

  // The chart under the pointer leads: its crosshair and its visible range go to the others.
  point(2);
  charts[2].emit('crosshair', { time: 5000, index: 3, pane: 0 });
  charts[2].emit('range', { from: 1000, to: 9000, firstIndex: 0, lastIndex: 8 });
  for (const [i, c] of charts.entries()) assert.deepEqual(c.take(), i === 2 ? [] : [['setCrosshair', 5000], ['setVisibleRange', { from: 1000, to: 9000 }]], `chart ${i}`);
  // A chart that loads after takes the leader's times.
  charts[1].emit('range', { from: 5000, to: 6000, firstIndex: 0, lastIndex: 1 });
  assert.deepEqual(charts[1].take(), [['setVisibleRange', { from: 1000, to: 9000 }]]);
  // The others' own events (the echo) are not sent on.
  charts[0].emit('range', { from: 1000, to: 9000, firstIndex: 0, lastIndex: 8 });
  charts[0].emit('crosshair', { time: 5000, index: 3, pane: 0 });
  for (const c of charts) assert.deepEqual(c.take(), []);
  layout.element.dispatchEvent(new PointerEvent('pointerleave'));
  for (const [i, c] of charts.entries()) assert.deepEqual(c.take(), i === 2 ? [] : [['setCrosshair', null]]);

  // Unlinked, a symbol goes to the active chart only; a press makes a chart active.
  layout.setLink({ symbol: false, crosshair: false, time: false });
  layout.element.children[1].dispatchEvent(new PointerEvent('pointerdown', { bubbles: true }));
  assert.equal(session.active, charts[1]);
  assert.ok(layout.element.children[1].classList.contains('active'));
  await session.setSymbol('SOLUSDT');
  assert.deepEqual(charts.map((c) => c.take()), [[], [['setSymbol', 'SOLUSDT']], [], []]);
  point(0);
  charts[0].emit('crosshair', { time: 7000, index: 5, pane: 0 });
  for (const c of charts) assert.deepEqual(c.take(), []);

  // Fewer charts: the last ones are destroyed; more: new ones show the active chart's symbol.
  layout.setLayout('2h');
  assert.equal(layout.charts.length, 2);
  assert.deepEqual(charts[3].calls.at(-1), ['destroy']);
  assert.deepEqual(charts[2].calls.at(-1), ['destroy']);
  layout.setLayout('3');
  assert.equal(charts.length, 5);
  assert.equal(charts[4].created.symbol, 'SOLUSDT');
  assert.throws(() => layout.setLayout('5'), /no layout "5"/);
  layout.destroy();
  assert.equal(layout.element.isConnected, false);
});

test('without setVisibleRange or setCrosshair a layout still works: the crosshair moves by a pointer event', () => {
  const charts = [];
  const container = document.createElement('div');
  document.body.append(container);
  const moves = [];
  const layout = mountLayout(container, {
    layout: '2h',
    createChart: (el) => {
      const chart = spyChart();
      charts.push(chart);
      const wrapper = document.createElement('div');
      wrapper.getBoundingClientRect = () => ({ left: 0, top: 0, width: 464, height: 300 });
      wrapper.addEventListener('pointermove', (e) => moves.push([charts.indexOf(chart), Math.round(e.clientX)]));
      el.append(wrapper);
      return chart;
    },
  });
  const wrapper0 = layout.element.children[0].querySelector('.nxt-chart').firstElementChild;
  wrapper0.dispatchEvent(new PointerEvent('pointermove', { bubbles: true, clientX: 100, clientY: 50 }));
  moves.length = 0;
  charts[1].emit('range', { from: 0, to: 400, firstIndex: 0, lastIndex: 399 });
  charts[0].emit('crosshair', { time: 200, index: 200, pane: 0 });
  // Plot 400 px wide (464 less the axis), 400 bars: time 200 is at x ≈ 200.
  assert.deepEqual(moves, [[1, 200]]);
  layout.destroy();
});

test('mountTerminal builds top bar, toolbar and charts; Persian lays out every part right to left', async () => {
  const charts = [];
  const container = document.createElement('div');
  document.body.append(container);
  const terminal = mountTerminal(container, {
    layout: '2v',
    feed: { resolveSymbol: async () => ({}), searchSymbols: async () => [] },
    symbol: 'BTCUSDT',
    interval: '1h',
    createChart: (el) => {
      const chart = spyChart();
      charts.push(chart);
      return chart;
    },
  });
  assert.equal(charts.length, 2);
  assert.ok(terminal.element.querySelector('nxt-top-bar'));
  assert.ok(terminal.element.querySelector('nxt-toolbar'));
  assert.equal(typeof terminal.topBar.search, 'function', 'the feed\'s search');
  assert.equal(terminal.element.getAttribute('dir'), 'ltr');
  // The toolbar arms the tool on the active chart.
  click($(terminal.toolbar, '[data-group=lines]'));
  assert.deepEqual(charts[0].calls.filter(([m]) => m.startsWith('drawings.')), [['drawings.setTool', 'trend_line', { stay: false }]]);
  // Alt+T anywhere in the terminal.
  key(terminal.element, { code: 'KeyR', altKey: true });
  assert.deepEqual(charts[0].calls.at(-1), ['drawings.setTool', 'rectangle', { stay: false }]);
  // The layout menu of the top bar changes the grid.
  terminal.topBar.action('layout', '4');
  assert.equal(terminal.charts.length, 4);
  // The object tree opens from the top bar.
  terminal.topBar.action('objects');
  await settle();
  const tree = terminal.element.querySelector('nxt-object-tree');
  assert.equal(tree.hidden, false);
  // A selection loads the drawing properties.
  charts[0].emit('drawing:created', drawing(9));
  charts[0].emit('selection', { id: 9 });
  await settle();
  assert.ok(terminal.element.querySelector('nxt-drawing-props'));
  // Persian: every part right to left.
  await terminal.setLocale('fa', { digits: 'native' });
  assert.equal(terminal.element.getAttribute('dir'), 'rtl');
  for (const el of [terminal.topBar, terminal.toolbar, tree]) assert.equal(el.getAttribute('dir'), 'rtl');
  assert.equal($(terminal.topBar, '[data-k=interval]').textContent, '۱ ساعت');
  assert.equal($(terminal.topBar, '[data-k=indicators]').textContent, 'اندیکاتورها');
  await terminal.setLocale('en');
  // Light theme: the terminal and its elements follow the session.
  terminal.session.setTheme('light');
  assert.equal(terminal.element.getAttribute('theme'), 'light');
  assert.equal(terminal.toolbar.getAttribute('theme'), 'light');
  assert.ok(charts.slice(0, 4).every((c) => c.calls.some(([m, v]) => m === 'setTheme' && v === 'light')));
  terminal.destroy();
  assert.equal(container.children.length, 0);
});

test('a bare top bar toggles an object tree of the same session on the page; without one the button only fires its event', async () => {
  const { session } = fresh();
  const bar = document.createElement('nxt-top-bar');
  bar.session = session;
  document.body.append(bar);
  await import('../dist/object-tree.js');
  const tree = document.createElement('nxt-object-tree');
  tree.session = session;
  tree.hidden = true;
  document.body.append(tree);
  const other = document.createElement('nxt-object-tree');
  other.session = new Session();
  other.hidden = true;
  document.body.append(other);
  bar.action('objects');
  assert.equal(tree.hidden, false, 'opened');
  assert.equal(other.hidden, true, 'the tree of another session is left alone');
  assert.ok(bar.hasAttribute('objects-open'));
  bar.action('objects');
  assert.equal(tree.hidden, true, 'closed');
  assert.ok(!bar.hasAttribute('objects-open'));
  tree.remove();
  other.remove();
  bar.action('objects');
  assert.ok(!bar.hasAttribute('objects-open'), 'nothing to toggle');
  bar.remove();
});

test('mountTerminal persianChart: the Jalali calendar and the price axis on the left, unless the options say otherwise', async () => {
  const made = [];
  const start = (options) => {
    const container = document.createElement('div');
    document.body.append(container);
    return mountTerminal(container, {
      createChart: (el, chartOptions) => {
        made.push(chartOptions);
        return spyChart();
      },
      ...options,
    });
  };
  const persian = start({ locale: 'fa', persianChart: true });
  assert.equal(made.at(-1).calendar, 'jalali');
  assert.equal(made.at(-1).priceAxis, 'left');
  assert.equal(persian.session.settings.calendar, 'jalali', 'the settings dialog shows it');
  assert.equal(persian.session.settings.axisSide, 'left');
  persian.destroy();
  const right = start({ persianChart: true, priceAxis: 'right' });
  assert.equal(made.at(-1).calendar, 'jalali');
  assert.equal(made.at(-1).priceAxis, 'right');
  right.destroy();
  const plain = start({ locale: 'fa' });
  assert.equal(made.at(-1).calendar, undefined, 'only when asked');
  plain.destroy();
  await setLocale('en');
});

test('mountLayout gives its session the layout menu: the top bar changes the grid without more code', () => {
  const { charts, layout } = layoutOf({ layout: '1' });
  assert.equal(charts.length, 1);
  layout.session.relayout('2h');
  assert.equal(layout.charts.length, 2);
  assert.equal(layout.element.dataset.layout, '2h');
  const relayout = layout.session.relayout;
  layout.destroy();
  assert.notEqual(layout.session.relayout, relayout, 'forgotten with the layout');
});

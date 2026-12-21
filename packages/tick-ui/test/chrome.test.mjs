// The toolbar, the top bar, the keyboard shortcuts, the catalogs and right-to-left, against a
// spy chart in linkedom.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { $, $$, click, document, key, settle, type } from './dom.mjs';
import { drawing, spyChart } from './spy-chart.mjs';
import { TOOLS } from '../../tick/dist/drawing-protocol.js';
import { ICONS, Session, TOOL_GROUPS, en, getLocale, installShortcuts, intervalLabel, isRtl, setLocale, t } from '../dist/index.js';
import { fa } from '../dist/locales/fa.js';

const mount = (tag, session) => {
  const el = document.createElement(tag);
  el.session = session;
  document.body.append(el);
  return el;
};
const setup = (tag) => {
  const chart = spyChart();
  const session = new Session(chart);
  const el = mount(tag, session);
  return { chart, session, el, done: () => el.remove() };
};

test('the toolbar groups are exactly the 91 tools of the core, each with an icon and a Persian name', () => {
  const tools = TOOL_GROUPS.flatMap((g) => g.tools);
  assert.equal(tools.length, 91);
  assert.deepEqual([...tools].sort(), TOOLS.map(([, name]) => name).sort());
  assert.equal(new Set(tools).size, 91, 'no tool twice');
  for (const tool of tools) {
    assert.ok(ICONS.includes(tool), `an icon for ${tool}`);
    assert.ok(fa[`tool.${tool}`], `a Persian name for ${tool}`);
  }
  assert.deepEqual(
    TOOL_GROUPS.map((g) => g.id),
    ['cursors', 'lines', 'channels', 'pitchforks', 'gannfib', 'patterns', 'elliott', 'shapes', 'text', 'measure'],
  );
});

test('every English message has a Persian one, and fa is right to left with its own digits', async () => {
  // The lazy modules add their English messages when they load.
  await import('../dist/indicator-dialog.js');
  await import('../dist/settings-dialog.js');
  await import('../dist/drawing-props.js');
  await import('../dist/object-tree.js');
  await import('../dist/type-options.js');
  const missing = Object.keys(en).filter((k) => !(k in fa) && !k.startsWith('param.') && k !== 'ui.ivShort');
  assert.deepEqual(missing, []);
  assert.equal(t('tool.trend_line'), 'Trend line', 'a name made from the key');
  await setLocale('fa', { digits: 'native' });
  assert.equal(getLocale(), 'fa');
  assert.ok(isRtl());
  assert.equal(t('tool.trend_line'), 'خط روند');
  assert.equal(intervalLabel('15m'), '۱۵ دقیقه');
  await setLocale('fa', { digits: 'latin' });
  assert.equal(intervalLabel('15m'), '15 دقیقه');
  await setLocale('en');
  assert.equal(intervalLabel('15m'), '15m');
  assert.equal(intervalLabel('1d'), '1D');
  await assert.rejects(setLocale('xx'), /no locale "xx"/);
});

test('the toolbar renders every group with a label, arms tools and follows the chart', async () => {
  const { chart, session, el, done } = setup('nxt-toolbar');
  const groups = $$(el, '[data-group]');
  assert.equal(groups.length, 10);
  for (const b of $$(el, 'button')) assert.ok(b.getAttribute('aria-label'), `a label on ${b.outerHTML.slice(0, 60)}`);
  assert.equal($(el, '[role=toolbar]').getAttribute('aria-orientation'), 'vertical');

  click($(el, '[data-group=lines]'));
  assert.deepEqual(chart.take(), [['drawings.setTool', 'trend_line', { stay: false }]]);
  chart.emit('tool', { tool: 'trend_line', stay: false });
  assert.equal($(el, '[data-group=lines]').getAttribute('aria-pressed'), 'true');
  assert.equal($(el, '[data-group=cursors]').getAttribute('aria-pressed'), 'false');
  // A second press disarms.
  click($(el, '[data-group=lines]'));
  assert.deepEqual(chart.take(), [['drawings.setTool', 'cursor', { stay: false }]]);
  chart.emit('tool', { tool: 'cursor', stay: false });

  // The group's menu lists its tools; choosing one arms it and the group shows it.
  click($(el, '[data-k="m:gannfib"]'));
  const items = $$(el, '.menu .mi[role=menuitemradio]');
  assert.equal(items.length, 14);
  assert.ok(items.some((b) => b.textContent.includes('Fib retracement') && b.textContent.includes('Alt+F')));
  click(items.find((b) => b.dataset.k === 't:fib_spiral'));
  assert.deepEqual(chart.take(), [['drawings.setTool', 'fib_spiral', { stay: false }]]);
  assert.equal($$(el, '.menu').length, 0, 'the menu closed');
  assert.equal($(el, '[data-group=gannfib]').dataset.tool, 'fib_spiral');

  // Favourites: a star in the menu adds a button.
  click($(el, '[data-k="m:shapes"]'));
  const star = $$(el, '.menu .star')[0];
  click(star);
  assert.equal(star.getAttribute('aria-pressed'), 'true');
  assert.deepEqual(session.favourites, ['rectangle']);
  click($(el, '[data-k="f:rectangle"]'));
  assert.deepEqual(chart.take().at(-1), ['drawings.setTool', 'rectangle', { stay: false }]);
  session.toggleFavourite('rectangle');

  // Magnet, keep tool, lock, hide and remove-all.
  click($(el, '[data-k=magnet]'));
  click($$(el, '.menu .mi').find((b) => b.textContent === 'Strong magnet'));
  chart.emit('drawing:created', drawing(7));
  click($(el, '[data-k=lock]'));
  click($(el, '[data-k=hide]'));
  click($(el, '[data-k=keep]'));
  click($(el, '[data-k=clear]'));
  assert.deepEqual(chart.take(), [
    ['drawings.setMagnet', 'strong'],
    ['drawing 7.lock', true],
    ['drawing 7.hide', true],
    ['drawings.clear'],
  ]);
  assert.equal($(el, '[data-k=magnet]').getAttribute('aria-pressed'), 'true');
  assert.equal($(el, '[data-k=lock]').getAttribute('aria-pressed'), 'true');
  assert.ok(session.keepTool);
  click($(el, '[data-group=channels]'));
  assert.deepEqual(chart.take(), [['drawings.setTool', 'parallel_channel', { stay: true }]]);
  // While locked, a new drawing is locked as it is made.
  chart.emit('drawing:created', drawing(8));
  assert.deepEqual(chart.take(), [['drawing 8.lock', true], ['drawing 8.hide', true]]);
  done();
});

test('the toolbar is a roving tab stop: arrows move the focus, ArrowRight opens a group', () => {
  const { el, done } = setup('nxt-toolbar');
  const stops = $$(el, '[data-rove]').filter((b) => b.getAttribute('tabindex') === '0');
  assert.equal(stops.length, 1, 'one control in the tab order');
  const first = $(el, '[data-group=cursors]');
  first.focus();
  key(first, { key: 'ArrowDown' });
  assert.equal(el.shadowRoot.activeElement, $(el, '[data-group=lines]'));
  key($(el, '[data-group=lines]'), { key: 'ArrowRight' });
  assert.equal($$(el, '.menu').length, 1);
  const menu = $(el, '.menu');
  assert.equal(el.shadowRoot.activeElement?.closest('.menu'), menu, 'the focus is in the menu');
  key(el.shadowRoot.activeElement, { key: 'Escape' });
  assert.equal($$(el, '.menu').length, 0);
  done();
});

test('switching to Persian relabels the toolbar and lays it out right to left', async () => {
  const { el, done } = setup('nxt-toolbar');
  assert.equal(el.getAttribute('dir'), 'ltr');
  assert.equal($(el, '[data-group=lines]').getAttribute('aria-label'), 'Trend line (Alt+T)');
  await setLocale('fa');
  assert.equal(el.getAttribute('dir'), 'rtl');
  assert.equal(el.getAttribute('lang'), 'fa');
  assert.equal($(el, '[data-group=lines]').getAttribute('aria-label'), 'خط روند (Alt+T)');
  assert.equal($(el, '[role=toolbar]').getAttribute('aria-label'), 'ابزارهای ترسیم');
  // Mirrored: the group arrow opens with ArrowLeft right to left.
  key($(el, '[data-group=lines]'), { key: 'ArrowLeft' });
  assert.equal($$(el, '.menu').length, 1);
  key(el.shadowRoot.activeElement, { key: 'Escape' });
  await setLocale('en');
  assert.equal(el.getAttribute('dir'), 'ltr');
  done();
});

test('the top bar sets interval, custom interval, chart type with options, symbol, undo and redo', async () => {
  const { chart, session, el, done } = setup('nxt-top-bar');
  session.state().interval = '1h';
  session.state().symbol = 'BTCUSDT';
  el.refresh();
  assert.equal($(el, '[data-k=interval]').textContent, '1h');
  assert.equal($(el, '[data-k=symbol]').value, 'BTCUSDT');
  for (const b of $$(el, 'button')) assert.ok(b.getAttribute('aria-label'), 'every button has a label');

  click($(el, '[data-k=interval]'));
  const options = $$(el, '.menu .mi');
  assert.ok(options.find((b) => b.getAttribute('aria-checked') === 'true').textContent.includes('1 hour'));
  click(options.find((b) => b.textContent === '15 minutes'));
  await settle();
  assert.deepEqual(chart.take(), [['setInterval', '15m']]);
  assert.equal($(el, '[data-k=interval]').textContent, '15m');

  click($(el, '[data-k=interval]'));
  const custom = $(el, '.cust input');
  custom.value = 'abc';
  click($(el, '.cust button'));
  assert.equal(custom.getAttribute('aria-invalid'), 'true');
  custom.value = '7m';
  click($(el, '.cust button'));
  await settle();
  assert.deepEqual(chart.take(), [['setInterval', '7m']]);
  click($(el, '[data-k=interval]'));
  assert.ok($$(el, '.menu .mi').some((b) => b.textContent === '7 minutes'), 'the custom interval is offered after');
  key($(el, '.menu .mi'), { key: 'Escape' });

  click($(el, '[data-k=type]'));
  assert.equal($$(el, '.menu .mi').length, 14);
  click($$(el, '.menu .mi').find((b) => b.textContent === 'Heikin Ashi'));
  assert.deepEqual(chart.take(), [['setType', 'heikin-ashi', undefined]]);
  // A derived type opens its options; a refusal shows the chart's message.
  click($(el, '[data-k=type]'));
  click($$(el, '.menu .mi').find((b) => b.textContent === 'Line break…'));
  await settle();
  const form = $(el, 'form');
  form.querySelector('[name=lines]').value = '11';
  form.dispatchEvent(new Event('submit', { cancelable: true }));
  assert.match($(el, 'form .err').textContent, /lines 11/);
  form.querySelector('[name=lines]').value = '4';
  form.dispatchEvent(new Event('submit', { cancelable: true }));
  assert.equal($$(el, 'form').length, 0, 'closed after it was accepted');
  click($(el, '[data-k=type]'));
  click($$(el, '.menu .mi').find((b) => b.textContent === 'Renko…'));
  await settle();
  $(el, 'form').dispatchEvent(new Event('submit', { cancelable: true }));
  assert.deepEqual(chart.take().slice(-2), [
    ['setType', 'line-break', { lines: 4 }],
    ['setType', 'renko', { box: { atr: 14 }, wicks: false }],
  ]);
  assert.equal(session.state().type, 'renko');

  // The symbol field searches with the host's function and takes the choice.
  const queries = [];
  el.search = async (q) => (queries.push(q), [{ name: 'ETHUSDT', description: 'Ether' }, { name: 'ETHBTC' }]);
  const field = $(el, '[data-k=symbol]');
  field.focus();
  type(field, 'eth');
  await new Promise((r) => setTimeout(r, 200));
  await settle();
  assert.deepEqual(queries, ['eth']);
  assert.equal($$(el, '[role=option]').length, 2);
  key(field, { key: 'ArrowDown' });
  key(field, { key: 'Enter' });
  await settle();
  assert.deepEqual(chart.take(), [['setSymbol', 'ETHBTC']]);
  assert.equal(session.state().symbol, 'ETHBTC');

  click($(el, '[data-k=undo]'));
  click($(el, '[data-k=redo]'));
  assert.deepEqual(chart.take(), [['drawings.undo'], ['drawings.redo']]);

  // The layout menu asks the session's layout to change.
  let layout;
  session.relayout = (name) => (layout = name);
  click($(el, '[data-k=layout]'));
  click($$(el, '.menu .mi').find((b) => b.textContent === 'Four'));
  assert.equal(layout, '4');

  // Actions go out as cancelable events first.
  const seen = [];
  el.addEventListener('nxt-action', (e) => (seen.push(e.detail.action), e.preventDefault()));
  for (const k of ['indicators', 'settings', 'screenshot', 'objects', 'fullscreen']) click($(el, `[data-k=${k}]`));
  assert.deepEqual(seen, ['indicators', 'settings', 'screenshot', 'objects', 'fullscreen']);
  done();
});

test('the keyboard shortcuts arm tools, undo, redo, delete and disarm, but not while typing', () => {
  const chart = spyChart();
  const session = new Session(chart);
  const root = document.createElement('div');
  const input = document.createElement('input');
  root.append(input);
  document.body.append(root);
  const off = installShortcuts(root, session);
  key(root, { code: 'KeyT', key: '†', altKey: true });
  key(root, { code: 'KeyH', key: '˙', altKey: true });
  key(root, { code: 'KeyF', key: 'ƒ', altKey: true });
  key(root, { code: 'KeyZ', key: 'z', ctrlKey: true });
  key(root, { code: 'KeyZ', key: 'z', metaKey: true, shiftKey: true });
  key(root, { code: 'KeyY', key: 'y', ctrlKey: true });
  assert.deepEqual(chart.take(), [
    ['drawings.setTool', 'trend_line', { stay: false }],
    ['drawings.setTool', 'horizontal_line', { stay: false }],
    ['drawings.setTool', 'fib_retracement', { stay: false }],
    ['drawings.undo'],
    ['drawings.redo'],
    ['drawings.redo'],
  ]);
  // Escape disarms an armed tool; with nothing armed it is left to others.
  chart.emit('tool', { tool: 'trend_line', stay: false });
  assert.ok(key(root, { key: 'Escape' }).defaultPrevented);
  assert.deepEqual(chart.take(), [['drawings.setTool', 'cursor', { stay: false }]]);
  chart.emit('tool', { tool: 'cursor', stay: false });
  assert.ok(!key(root, { key: 'Escape' }).defaultPrevented);
  // Delete removes the selected drawing, unless it is locked.
  chart.emit('drawing:created', drawing(3));
  chart.emit('selection', { id: 3 });
  key(root, { key: 'Delete' });
  chart.emit('drawing:changed', drawing(3, 'trend_line', {}, { locked: true }));
  key(root, { key: 'Backspace' });
  assert.deepEqual(chart.take(), [['drawings.remove', 3]]);
  // Typing in a field, or a key the chart already took, does nothing.
  key(input, { code: 'KeyT', altKey: true });
  const taken = new KeyboardEvent('keydown', { bubbles: true, cancelable: true, code: 'KeyZ', ctrlKey: true });
  taken.preventDefault();
  root.dispatchEvent(taken);
  assert.deepEqual(chart.take(), []);
  off();
  key(root, { code: 'KeyT', altKey: true });
  assert.deepEqual(chart.take(), []);
  root.remove();
});

test('a session knows the symbol and interval of a chart: from the chart itself, from the options, or from add', () => {
  const told = spyChart();
  told.symbol = () => 'BTCUSDT';
  told.interval = () => '1h';
  told.type = () => 'line';
  const session = new Session(told);
  assert.equal(session.state(told).symbol, 'BTCUSDT');
  assert.equal(session.state(told).interval, '1h');
  assert.equal(session.state(told).type, 'line');
  const plain = spyChart();
  const given = new Session(plain, { symbol: 'ETHUSDT', interval: '15m' });
  assert.equal(given.state(plain).symbol, 'ETHUSDT');
  assert.equal(given.state(plain).interval, '15m');
  // What add is given wins over what the chart says.
  const other = new Session();
  other.add(told, { symbol: 'SOLUSDT' });
  assert.equal(other.state(told).symbol, 'SOLUSDT');
  assert.equal(other.state(told).interval, '1h');
});

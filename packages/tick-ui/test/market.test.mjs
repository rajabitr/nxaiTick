// The depth-of-market ladder and the watchlist, in linkedom. They are fed by the host, so no chart.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { $, $$, click, document, key, settle, type } from './dom.mjs';
import { NxtDom, ladder, quantity, decimalsOf } from '../dist/depth.js';
import { NxtWatchlist } from '../dist/watchlist.js';
import { setLocale } from '../dist/i18n.js';

const mount = (tag, attrs = {}) => {
  const el = document.createElement(tag);
  for (const [k, v] of Object.entries(attrs)) el.setAttribute(k, v);
  document.body.append(el);
  return el;
};
const texts = (el, selector) => $$(el, selector).map((n) => n.textContent);

test('ladder groups bids down and asks up into steps of ticks, best first, with running totals', () => {
  const bids = new Map([[100.0, 1], [99.99, 2], [99.95, 3], [99.9, 4]]);
  const asks = new Map([[100.01, 1], [100.04, 2], [100.1, 4]]);
  assert.deepEqual(ladder(bids, true, 0.01, 1, 3), [[10000, 1, 1], [9999, 2, 3], [9995, 3, 6]]);
  assert.deepEqual(ladder(bids, true, 0.01, 5, 9), [[10000, 1, 1], [9995, 5, 6], [9990, 4, 10]], 'a bid goes to the group at or below it');
  assert.deepEqual(ladder(asks, false, 0.01, 5, 9), [[10005, 3, 3], [10010, 4, 7]], 'an ask goes to the group at or above it');
  assert.equal(decimalsOf(0.01), 2);
  assert.equal(decimalsOf(0.5), 1);
  assert.equal(decimalsOf(25), 0);
  assert.deepEqual([0.123456, 3.21, 12.5, 1234.5, 54321, 2_500_000].map(quantity), ['0.12346', '3.2100', '12.500', '1234.5', '54.3K', '2.50M']);
});

test('<nxt-dom> shows asks above the mid and bids below it, the spread, totals and bars, and the best levels', () => {
  const dom = mount('nxt-dom', { rows: '3' });
  assert.ok(dom instanceof NxtDom);
  assert.equal($(dom, '.mid').textContent, 'No orders');
  dom.setBook({ bids: [['100.00', '1'], ['99.99', '2'], ['99.98', '0.5'], ['99.97', '9']], asks: [['100.02', '1.5'], ['100.03', '3']] });
  assert.equal(dom.tick, 0.01, 'the tick is the finest step of the prices');
  assert.deepEqual(texts(dom, '.r .p'), ['', '100.03', '100.02', '100.00', '99.99', '99.98']);
  assert.deepEqual(texts(dom, '.r .c'), ['', '4.5000', '1.5000', '1.0000', '3.0000', '3.5000']);
  assert.equal($(dom, '.mid b').textContent, '100.010');
  assert.match($(dom, '.mid span').textContent, /^Spread 0\.02 \(0\.020%\)$/);
  assert.deepEqual($$(dom, '.best').map((el) => el.querySelector('.p').textContent), ['100.02', '100.00']);
  assert.equal($$(dom, '.r')[0].disabled, true, 'a row with no level is disabled');
  assert.equal($$(dom, '.r .cb')[1].style.inlineSize, '100%', 'the largest total fills the row');
  assert.equal($$(dom, '.r')[3].getAttribute('aria-label'), 'Bid 100.00, size 1.0000, total 1.0000');
  assert.equal($(dom, '[role=group]').getAttribute('aria-label'), 'Depth of market');
  dom.remove();
});

test('<nxt-dom> takes incremental updates, removes levels of size 0, and groups by the chosen step', () => {
  const dom = mount('nxt-dom', { rows: '2', tick: '0.5' });
  dom.setBook({ bids: [[100, 1], [99.5, 2], [99, 3]], asks: [[100.5, 1], [101, 2]] });
  dom.updateBook({ bids: [[100, 0], [99.5, 5]], asks: [[100.5, 4]] });
  assert.deepEqual(texts(dom, '.r .p'), ['101.0', '100.5', '99.5', '99.0']);
  assert.deepEqual(texts(dom, '.r .s'), ['2.0000', '4.0000', '5.0000', '3.0000']);
  const select = $(dom, 'select[data-k=group]');
  assert.deepEqual($$(select, 'option').slice(0, 3).map((o) => o.textContent), ['0.5', '1', '2.5'], 'the steps are written as prices');
  type(select, '2');
  assert.equal(dom.group, 2);
  assert.deepEqual(texts(dom, '.r .p'), ['', '101', '99', ''], 'a step of 1: asks 100.5 and 101 go to 101, bids 99.5 and 99 to 99');
  assert.deepEqual(texts(dom, '.r .s'), ['', '6.0000', '8.0000', '']);
  dom.remove();
});

test('<nxt-dom> fires nxt-level with the price, side, size and total of the level pressed; arrow keys move between levels', () => {
  const dom = mount('nxt-dom', { rows: '2' });
  dom.setBook({ bids: [[50.1, 2], [50, 1]], asks: [[50.2, 3]] });
  const got = [];
  dom.addEventListener('nxt-level', (e) => got.push(e.detail));
  click($$(dom, '.r .p')[3]);
  click($$(dom, '.r')[1]);
  click($$(dom, '.r')[0]);
  assert.deepEqual(got, [
    { price: 50, side: 'bid', size: 1, total: 3 },
    { price: 50.2, side: 'ask', size: 3, total: 3 },
  ], 'a press on an empty row fires nothing');
  const rows = $$(dom, '.r');
  assert.equal(rows[1].getAttribute('tabindex'), '0', 'the best ask is in the tab order');
  rows[1].focus();
  key(rows[1], { key: 'ArrowDown' });
  assert.equal(rows[2].getAttribute('tabindex'), '0');
  dom.remove();
});

test('<nxt-dom> paints once per animation frame however many updates come', async () => {
  let frames = [];
  globalThis.requestAnimationFrame = (f) => frames.push(f);
  try {
    const dom = mount('nxt-dom', { rows: '2', tick: '0.01' });
    for (let i = 0; i < 50; i++) dom.updateBook({ bids: [[10 + i / 100, 1]], asks: [[11, 1]] });
    assert.equal(frames.length, 1, 'one frame is asked for');
    assert.equal($$(dom, '.r .p')[2].textContent, '', 'nothing is painted before it');
    frames.shift()();
    assert.equal($$(dom, '.r .p')[2].textContent, '10.49');
    dom.remove();
  } finally {
    delete globalThis.requestAnimationFrame;
  }
});

test('<nxt-dom> and <nxt-watchlist> speak Persian, right to left', async () => {
  await setLocale('fa', { digits: 'native' });
  try {
    const dom = mount('nxt-dom', { rows: '1' });
    dom.setBook({ bids: [[1.5, 2]], asks: [[1.6, 1]] });
    assert.equal(dom.getAttribute('dir'), 'rtl');
    assert.equal($(dom, '.hd b').textContent, 'عمق بازار');
    assert.equal($$(dom, '.r .p')[1].textContent, '۱.۵');
    const wl = mount('nxt-watchlist');
    wl.setQuotes([{ symbol: 'BTCUSDT', last: 100, open: 80 }]);
    assert.equal(wl.getAttribute('dir'), 'rtl');
    assert.equal($(wl, '.hd b').textContent, 'دیده‌بان');
    assert.equal($(wl, 'td.pct').textContent, '\u2066+۲۵.۰۰%\u2069', 'a signed number keeps its sign in front, right to left');
    dom.remove();
    wl.remove();
  } finally {
    await setLocale('en');
  }
});

test('<nxt-watchlist> shows quotes with change and change % worked out from the open, and adds unknown symbols', () => {
  const wl = mount('nxt-watchlist', { theme: 'light' });
  assert.ok(wl instanceof NxtWatchlist);
  assert.equal($(wl, '.empty').textContent, 'No symbols yet');
  wl.symbols = ['ETHUSDT', 'BTCUSDT'];
  wl.setQuotes([
    { symbol: 'BTCUSDT', last: 87000.5, open: 85000 },
    { symbol: 'ETHUSDT', last: 3000, change: -60 },
    { symbol: 'SOLUSDT', last: 150.25, change: 0, changePercent: 0 },
  ]);
  assert.deepEqual(texts(wl, 'td.sym'), ['ETHUSDT', 'BTCUSDT', 'SOLUSDT']);
  assert.deepEqual(texts(wl, 'td.last'), ['3000.00', '87000.50', '150.2500']);
  assert.deepEqual(texts(wl, 'td.chg'), ['-60.00', '+2000.50', '0.0000']);
  assert.deepEqual(texts(wl, 'td.pct'), ['-1.96%', '+2.35%', '0.00%']);
  assert.deepEqual($$(wl, 'td.pct').map((td) => td.className), ['pct down', 'pct up', 'pct']);
  assert.equal($(wl, '.hd span').textContent, '3');
  assert.equal($$(wl, 'tbody tr')[1].getAttribute('aria-label'), 'BTCUSDT, last 87000.50, change +2.35%');
  wl.remove();
});

test('<nxt-watchlist> sorts on a press of a column header: largest first, then smallest, then the list order', () => {
  const wl = mount('nxt-watchlist');
  wl.setQuotes([
    { symbol: 'B', last: 2, changePercent: 5, change: 0.1 },
    { symbol: 'A', last: 3, changePercent: -1, change: -0.03 },
    { symbol: 'C', last: 1, changePercent: 2, change: 0.02 },
  ]);
  const press = (k) => click($(wl, `[data-k="sort:${k}"]`));
  press('pct');
  assert.deepEqual(texts(wl, 'td.sym'), ['B', 'C', 'A']);
  assert.equal($(wl, '[data-k="sort:pct"]').parentElement.getAttribute('aria-sort'), 'descending');
  press('pct');
  assert.deepEqual(texts(wl, 'td.sym'), ['A', 'C', 'B']);
  press('pct');
  assert.deepEqual(texts(wl, 'td.sym'), ['B', 'A', 'C']);
  assert.equal($(wl, '[data-k="sort:pct"]').parentElement.getAttribute('aria-sort'), 'none');
  press('symbol');
  assert.deepEqual(texts(wl, 'td.sym'), ['A', 'B', 'C'], 'text sorts A to Z first');
  wl.setQuotes([{ symbol: 'A', last: 3 }]);
  press('last');
  assert.deepEqual(texts(wl, 'td.sym'), ['A', 'B', 'C']);
  wl.remove();
});

test('<nxt-watchlist> selects a symbol on a press or Enter, adds and removes symbols, and flashes a changed price', () => {
  const wl = mount('nxt-watchlist');
  const events = [];
  for (const name of ['nxt-symbol', 'nxt-add', 'nxt-remove']) wl.addEventListener(name, (e) => events.push([name, e.detail.symbol]));
  wl.setQuotes([{ symbol: 'BTCUSDT', last: 10 }, { symbol: 'ETHUSDT', last: 5 }]);
  click($$(wl, 'tbody tr')[1]);
  assert.equal(wl.selected, 'ETHUSDT');
  assert.equal($$(wl, 'tbody tr')[1].getAttribute('aria-selected'), 'true');
  key($$(wl, 'tbody tr')[0], { key: 'Enter' });
  assert.equal(wl.selected, 'BTCUSDT');
  const input = $(wl, 'input[data-k=add]');
  type(input, ' solusdt ');
  $(wl, 'form').dispatchEvent(new Event('submit', { cancelable: true }));
  assert.deepEqual(wl.symbols, ['BTCUSDT', 'ETHUSDT', 'SOLUSDT']);
  assert.equal(input.value, '');
  assert.equal($$(wl, 'td.last')[2].textContent, '—', 'no quote yet');
  click($$(wl, 'tbody tr')[0].querySelector('.x button'));
  assert.deepEqual(wl.symbols, ['ETHUSDT', 'SOLUSDT']);
  assert.equal(wl.selected, null, 'removing the selected symbol clears the selection');
  wl.setQuotes([{ symbol: 'BTCUSDT', last: 11 }]);
  assert.deepEqual(wl.symbols, ['ETHUSDT', 'SOLUSDT'], 'quotes for a removed symbol are ignored');
  assert.deepEqual(events, [['nxt-symbol', 'ETHUSDT'], ['nxt-symbol', 'BTCUSDT'], ['nxt-add', 'SOLUSDT'], ['nxt-remove', 'BTCUSDT']]);
  wl.setQuotes([{ symbol: 'ETHUSDT', last: 4 }]);
  assert.ok($$(wl, 'td.last')[0].classList.contains('fd'), 'a fall flashes red');
  wl.setQuotes([{ symbol: 'ETHUSDT', last: 6 }]);
  assert.ok($$(wl, 'td.last')[0].classList.contains('fu'), 'a rise flashes green');
  assert.ok(!$$(wl, 'td.last')[0].classList.contains('fd'));
  wl.remove();
});

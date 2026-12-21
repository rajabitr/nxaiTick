// Both ends together: the page side on the real web host and core (in a fake browser), driven
// by the React Native side's RemoteChart through JSON strings.

import { test } from 'node:test';
import assert from 'node:assert/strict';
import { bars, connect, messages, settled, until } from './harness.mjs';

test('hello, create, ready: the chart is made on the page and paints', async (t) => {
  const { fake, page, remote, toPage, toReactNative } = connect(t, { create: { theme: 'light' } });
  remote.setData(bars(100));
  await settled(fake, remote.ready);
  assert.ok(page.chart, 'the page has a chart');
  assert.equal(fake.container.children.length, 1);
  assert.deepEqual(messages(toReactNative).slice(0, 1), [{ t: 'hello', version: 1 }]);
  assert.deepEqual(messages(toPage).map((m) => m.t).slice(0, 2), ['create', 'call']);
  assert.equal(toPage.length, 1, 'create and setData left in one batch');
  const [, , , close] = await settled(fake, remote.values());
  assert.equal(close.length, 100);
});

test('values with gaps come back as NaN', async (t) => {
  const { fake, remote } = connect(t);
  remote.setData(bars(40));
  const ema = remote.addIndicator('ema', { length: 10 });
  await settled(fake, remote.ready);
  const [line] = await settled(fake, ema.values());
  assert.equal(line.length, 40);
  assert.ok(Number.isNaN(line[0]), 'no EMA before its length');
  assert.ok(Number.isFinite(line[39]));
  assert.equal(typeof ema.id, 'number', 'the page told the source id');
});

test('events cross only while subscribed; crosshair moves of one batch come as one', async (t) => {
  const { fake, page, remote, toReactNative } = connect(t);
  remote.setData(bars(50));
  const ranges = [];
  const off = remote.on('range', (range) => ranges.push(range));
  await settled(fake, remote.ready);
  await until(fake, () => ranges.length > 0);
  assert.equal(typeof ranges.at(-1).from, 'number');
  const crosshairs = [];
  remote.on('crosshair', (value) => crosshairs.push(value));
  await until(fake, () => true);
  await new Promise((resolve) => setTimeout(resolve, 5));
  // Three moves in one turn on the page: one event message.
  const before = messages(toReactNative, 'event').filter((m) => m.event === 'crosshair').length;
  const wrapper = fake.wrapper;
  for (const x of [100, 200, 300]) wrapper.dispatch('pointermove', { clientX: x, clientY: 100, pointerId: 1, pointerType: 'mouse' });
  await until(fake, () => crosshairs.length > 0);
  const after = messages(toReactNative, 'event').filter((m) => m.event === 'crosshair').length;
  assert.ok(after - before <= 2, `crosshair events were coalesced (${after - before})`);
  off();
  const count = ranges.length;
  page.chart.fit();
  await until(fake, () => true, 5).catch(() => {});
  await new Promise((resolve) => setTimeout(resolve, 10));
  assert.equal(ranges.length, count, 'no range events after off');
});

test('drawings: add answers with the id, export and import round-trip', async (t) => {
  const { fake, remote } = connect(t);
  const data = bars(60);
  remote.setData(data);
  await settled(fake, remote.ready);
  const id = await settled(
    fake,
    remote.drawings.add('trend_line', [
      { time: data[10].time, price: 100 },
      { time: data[40].time, price: 104 },
    ]),
  );
  assert.equal(typeof id, 'number');
  const json = await settled(fake, remote.drawings.export());
  assert.equal(json.drawings.length, 1);
  remote.drawings.clear();
  remote.drawings.import(json);
  const again = await settled(fake, remote.drawings.export());
  assert.equal(again.drawings.length, 1);
});

test('a feed on the React Native side: bars, live data and unsubscribe go through the bridge', async (t) => {
  const history = bars(300, 60_000);
  const requests = [];
  const live = { onData: undefined, stopped: 0 };
  const feed = {
    async resolveSymbol(symbol) {
      return { name: symbol, baseIntervals: ['1m'], pricePrecision: 2 };
    },
    async getBars(request) {
      requests.push(request);
      assert.ok(request.signal, 'the React Native side gives getBars an abort signal');
      const older = request.before === undefined ? history : history.filter((bar) => bar.time < request.before);
      return { bars: older.slice(-request.limit), noMore: true };
    },
    subscribe(request, onData) {
      live.request = request;
      live.onData = onData;
      return () => live.stopped++;
    },
  };
  const { fake, remote, toReactNative } = connect(t, { create: { feed, symbol: 'TEST', interval: '1m' } });
  await settled(fake, remote.ready);
  await until(fake, () => live.onData !== undefined);
  assert.deepEqual(live.request, { symbol: 'TEST', interval: '1m' });
  assert.equal(requests[0].symbol, 'TEST');
  assert.ok(messages(toReactNative, 'feedCall').some((m) => m.method === 'getBars'));
  await until(fake, async () => (await settled(fake, remote.values()))[3].length === 300);
  // A new bar arrives live.
  const last = history.at(-1);
  live.onData({ ...last, time: last.time + 60_000, open: 101, high: 102, low: 100, close: 101.5, volume: 1 });
  await until(fake, async () => (await settled(fake, remote.values()))[3].length === 301);
  // Another symbol: the old subscription stops.
  await settled(fake, remote.setSymbol('OTHER'));
  assert.equal(live.stopped, 1);
  assert.deepEqual(live.request, { symbol: 'OTHER', interval: '1m' });
});

test('mistakes are answered: a method that is not allowed, a refused interval', async (t) => {
  const { fake, remote } = connect(t);
  remote.setData(bars(10));
  await settled(fake, remote.ready);
  await assert.rejects(settled(fake, remote.ask('destroyEverything', [])), /there is no method destroyEverything/);
  await assert.rejects(settled(fake, remote.setInterval('90s')), /90s/);
});

test('the page refuses a batch of another version and says so', async (t) => {
  const { fake, page, remote, errors } = connect(t);
  await settled(fake, remote.ready.then(() => {}, () => {})).catch(() => {});
  page.receive(JSON.stringify({ nxt: 2, m: [{ t: 'call', path: 'fit', args: [] }] }));
  await until(fake, () => errors.length > 0);
  assert.match(errors[0].message, /protocol 2/);
});

test('destroy removes the chart from the page', async (t) => {
  const { fake, page, remote } = connect(t);
  remote.setData(bars(10));
  await settled(fake, remote.ready);
  assert.equal(fake.container.children.length, 1);
  remote.destroy();
  await until(fake, () => fake.container.children.length === 0);
  page.receive(JSON.stringify({ nxt: 1, m: [{ t: 'call', path: 'fit', args: [] }] }));
  await assert.rejects(remote.values(), /destroyed/);
});

test('the view calls and the layout cross the bridge', async (t) => {
  const { fake, page, remote } = connect(t, { create: { calendar: 'jalali', priceAxis: 'left', precision: 3 } });
  const data = bars(80);
  remote.setData(data);
  await settled(fake, remote.ready);
  remote.setVisibleRange({ from: new Date(data[20].time), to: data[60].time });
  remote.addIndicator('rsi');
  remote.setScaleRange({ from: 20, to: 80 }, 'right', 1);
  const layout = await settled(fake, remote.saveLayout());
  assert.deepEqual([layout.calendar, layout.priceAxis, layout.precision], ['jalali', 'left', 3]);
  assert.deepEqual(layout.panes[1].right, { mode: 'normal', auto: false, from: 20, to: 80 });
  assert.equal(page.chart.visibleRange().firstIndex, 20);
  remote.setCalendar('gregorian');
  remote.setPriceAxisSide('right');
  remote.setPrecision(undefined);
  remote.setScaleAuto('right', 1);
  const after = await settled(fake, remote.saveLayout());
  assert.deepEqual([after.calendar, after.priceAxis, after.precision, after.panes[1].right.auto], ['gregorian', 'right', 'auto', true]);
  await settled(fake, remote.loadLayout(layout));
  assert.deepEqual(await settled(fake, remote.saveLayout()), layout);
});

import test from 'node:test';
import assert from 'node:assert/strict';

import { FeedController, cleanBars, staleThreshold } from '../dist/controller.js';
import { bars, deferred, fakeTimers, flush, recordingSink } from './fakes.mjs';

const MIN = 60_000;
const HOUR = 3_600_000;
/** A minute boundary; the clock starts half a minute after it. */
const T = 1_797_760_020_000;
const HISTORY = bars(T - 99 * MIN, 100);

/**
 * A feed the test drives: every getBars waits until the test answers it, and every
 * subscription keeps its callbacks so the test can send live data and states.
 */
function scriptedFeed({ info = {}, onSubscribe } = {}) {
  const requests = [];
  const subs = [];
  const feed = {
    async resolveSymbol(symbol) {
      if (symbol === 'MISSING') throw new Error('no such symbol');
      return { name: symbol, baseIntervals: ['1m', '1h', '1d'], pricePrecision: 2, ...info };
    },
    getBars(request) {
      const answer = deferred();
      requests.push({ request, ...answer });
      return answer.promise;
    },
    subscribe(request, onData, onState) {
      const sub = { request, onData, onState, stopped: false };
      subs.push(sub);
      onSubscribe?.(sub);
      return () => {
        sub.stopped = true;
      };
    },
  };
  return { feed, requests, subs };
}

function setup(options = {}) {
  const { feed, requests, subs } = scriptedFeed(options);
  const timers = fakeTimers(T + 30_000);
  const record = recordingSink();
  const states = [];
  const errors = [];
  const controller = new FeedController({
    feed,
    sink: record.sink,
    timers,
    random: () => 0.5,
    onState: (state) => states.push(state),
    onError: (error) => errors.push(error.message),
    ...options.controller,
  });
  return { controller, feed, requests, subs, timers, record, states, errors };
}

/** Loads `symbol` at `interval` and answers the first page with `history`. */
async function loaded(options = {}, { symbol = 'BTC', interval = '1m', history = HISTORY, noMore = false } = {}) {
  const context = setup(options);
  const loading = context.controller.load(symbol, interval);
  await flush();
  context.requests.at(-1).resolve({ bars: history, noMore });
  await loading;
  return context;
}

const names = (log) => log.map(([name]) => name);

// ---- First load ----

test('a load sends SetSymbol, SetTimeZone, SetBars and SetInterval, then reports live', async () => {
  const { controller, requests, subs, record, states } = setup();
  const loading = controller.load('BTC', '1m');
  await flush();
  assert.equal(requests.length, 1);
  const { request } = requests[0];
  assert.deepEqual({ ...request, signal: undefined }, { symbol: 'BTC', interval: '1m', limit: 1000, signal: undefined });
  assert.ok(request.signal instanceof AbortSignal);
  assert.deepEqual(subs[0].request, { symbol: 'BTC', interval: '1m' }, 'live data starts before the history is in');
  assert.deepEqual(record.log, [], 'nothing is sent before the history is in');
  requests[0].resolve({ bars: HISTORY, noMore: false });
  await loading;
  assert.deepEqual(record.take(), [
    ['SetSymbol', 2, 0, 'BTC', ''],
    ['SetTimeZone', []],
    ['SetBars', HISTORY, MIN, 2],
    ['SetInterval', 2, 1],
    ['SetFeedState', 0],
  ]);
  assert.deepEqual(states, ['live']);
  assert.equal(controller.state, 'live');
  assert.deepEqual(controller.range, [HISTORY[0].time, HISTORY.at(-1).time]);
});

test('the base interval is the shown one when listed, else the largest listed one that divides it', async () => {
  const { record, requests } = await loaded({}, { interval: '4h', history: bars(T - 10 * HOUR, 10, HOUR) });
  assert.equal(requests[0].request.interval, '1h');
  const log = record.take();
  assert.deepEqual(log[2].slice(2), [HOUR, 2]);
  assert.deepEqual(log[3], ['SetInterval', 3, 4]);

  const daily = await loaded({}, { interval: '1d', history: bars(T - 10 * 86_400_000, 10, 86_400_000) });
  assert.equal(daily.requests[0].request.interval, '1d');
  const weekly = await loaded({}, { interval: '1w', history: bars(T - 10 * 86_400_000, 10, 86_400_000) });
  assert.equal(weekly.requests[0].request.interval, '1d');
});

test('the base interval keeps the name the feed lists', async () => {
  const { requests, subs } = await loaded({ info: { baseIntervals: ['1D', '60m'] } }, { interval: '1w', history: [] });
  assert.equal(requests[0].request.interval, '1D');
  assert.equal(subs[0].request.interval, '1D');
});

test('an interval that no listed one can build rejects the load', async () => {
  const { controller, subs } = setup({ info: { baseIntervals: ['1h', '1d'] } });
  await assert.rejects(controller.load('BTC', '15m'), {
    message: 'nxaiTick: BTC has no interval that 15m can be built from (the feed lists 1h, 1d)',
  });
  assert.equal(subs.length, 0);
  await assert.rejects(controller.load('BTC', '15x'), /interval "15x" is not a count and a unit/);
});

test('a symbol the feed cannot resolve rejects the load and sends nothing', async () => {
  const { controller, record } = setup();
  await assert.rejects(controller.load('MISSING', '1m'), { message: 'no such symbol' });
  assert.deepEqual(record.log, []);
});

test('a symbol with no history loads, and the core is told at once that there is no more', async () => {
  const { record, states } = await loaded({}, { history: [] });
  assert.deepEqual(names(record.take()), ['SetSymbol', 'SetTimeZone', 'SetBars', 'SetInterval', 'PrependBars', 'SetFeedState']);
  assert.deepEqual(states, ['live']);
});

test('a history that fails after its tries rejects the load and stops live data', async () => {
  const { controller, requests, subs, timers, record } = setup();
  const loading = controller.load('BTC', '1m');
  const outcome = loading.then(
    () => 'resolved',
    (error) => error.message,
  );
  await flush();
  requests[0].reject(new Error('HTTP 503'));
  await flush();
  assert.deepEqual(timers.delays, [1000], 'tried again after 1 s');
  await timers.advance(1000);
  requests[1].reject(new Error('HTTP 503'));
  await flush();
  assert.deepEqual(timers.delays, [2000]);
  await timers.advance(2000);
  requests[2].reject(new Error('HTTP 503'));
  assert.equal(await outcome, 'HTTP 503');
  assert.equal(requests.length, 3);
  assert.equal(subs[0].stopped, true);
  assert.equal(timers.pending, 0);
  assert.deepEqual(record.log, []);
});

test('bars from a feed are cleaned: sorted, one per time, finite, whole milliseconds', () => {
  const clean = cleanBars([
    { time: 3000.7, open: 3, high: 3, low: 3, close: 3 },
    null,
    { time: 1000, open: 1, high: 1, low: 1, close: 1, volume: 5 },
    { time: 3000, open: 4, high: 4, low: 4, close: 4, volume: 2 },
    { time: 2000, open: Number.NaN, high: 1, low: 1, close: 1 },
    { time: '4000', open: 1, high: 1, low: 1, close: 1 },
  ]);
  assert.deepEqual(clean, [
    { time: 1000, open: 1, high: 1, low: 1, close: 1, volume: 5 },
    { time: 3000, open: 4, high: 4, low: 4, close: 4, volume: 2 },
  ]);
  const sorted = HISTORY.slice(0, 3);
  assert.deepEqual(cleanBars(sorted), sorted);
});

// ---- Late answers ----

test('a late answer for an old symbol is dropped, and its request was aborted', async () => {
  const { controller, requests, subs, record, states } = setup();
  const first = controller.load('BTC', '1m');
  await flush();
  const second = controller.load('ETH', '1m');
  await flush();
  assert.equal(requests[0].request.signal.aborted, true);
  assert.equal(subs[0].stopped, true);
  assert.equal(subs[1].stopped, false);

  requests[0].resolve({ bars: HISTORY, noMore: false });
  await first; // resolves: being replaced is no error
  subs[0].onData({ ...HISTORY.at(-1), close: 1 });
  subs[0].onState('reconnecting');
  assert.deepEqual(record.log, [], 'nothing of BTC reaches the core');

  const eth = bars(T - 9 * MIN, 10, MIN, 2000);
  requests[1].resolve({ bars: eth, noMore: false });
  await second;
  assert.deepEqual(record.take().slice(0, 3), [
    ['SetSymbol', 2, 0, 'ETH', ''],
    ['SetTimeZone', []],
    ['SetBars', eth, MIN, 2],
  ]);
  assert.deepEqual(states, ['live']);
});

test('a late answer for an old interval is dropped', async () => {
  const { controller, requests, record } = setup();
  const minutes = controller.load('BTC', '1m');
  await flush();
  const hours = controller.load('BTC', '1h');
  await flush();
  requests[1].resolve({ bars: bars(T - 9 * HOUR, 10, HOUR), noMore: false });
  await hours;
  requests[0].resolve({ bars: HISTORY, noMore: false });
  await minutes;
  const sent = record.take().filter(([name]) => name === 'SetBars');
  assert.equal(sent.length, 1);
  assert.equal(sent[0][2], HOUR);
});

test('a late page for an old symbol is dropped', async () => {
  const { controller, requests, record } = await loaded();
  void controller.needHistory(HISTORY[0].time, 100);
  await flush();
  const switching = controller.load('ETH', '1m');
  await flush();
  requests[1].resolve({ bars: bars(T - 300 * MIN, 100), noMore: false });
  await flush();
  requests[2].resolve({ bars: [], noMore: true });
  await switching;
  assert.ok(!record.log.some(([name, list]) => name === 'PrependBars' && list.length > 0));
});

// ---- Live data ----

test('live data that comes before the history is applied after it, without what history covers', async () => {
  const { controller, requests, subs, record } = setup();
  const loading = controller.load('BTC', '1m');
  await flush();
  const last = HISTORY.at(-1);
  const older = { ...HISTORY.at(-2), close: 1 };
  const update = { ...last, close: 999 };
  const next = { ...last, time: last.time + MIN, open: 999, close: 1000 };
  subs[0].onData(older);
  subs[0].onData(update);
  subs[0].onData({ time: next.time + 1500, price: 1001, size: 0.5 });
  subs[0].onData(next);
  subs[0].onData({ time: last.time + 10, price: 5 });
  assert.deepEqual(record.log, []);
  requests[0].resolve({ bars: HISTORY, noMore: false });
  await loading;
  assert.deepEqual(record.take().slice(3), [
    ['SetInterval', 2, 1],
    ['UpdateBars', [update]],
    ['Tick', next.time + 1500, 1001, 0.5],
    ['UpdateBars', [next]],
    ['SetFeedState', 0],
  ]);
  assert.equal(controller.stats.dropped, 2, 'the bar before the last and the late tick');
});

test('a bar updates the last one or appends; an older one is dropped; a tick goes on as a tick', async () => {
  const { controller, subs, record } = await loaded();
  record.take();
  const last = HISTORY.at(-1);
  subs[0].onData({ ...last, close: 7 });
  subs[0].onData({ ...last, time: last.time + MIN });
  subs[0].onData({ ...last, time: last.time - MIN });
  subs[0].onData({ time: last.time + MIN + 5, price: 3 });
  subs[0].onData({ time: last.time + 5, price: 3 });
  subs[0].onData({ time: Number.NaN, price: 3 });
  subs[0].onData({ ...last, time: last.time + 2 * MIN, close: Infinity });
  subs[0].onData(null);
  assert.deepEqual(record.take(), [
    ['UpdateBars', [{ ...last, close: 7 }]],
    ['UpdateBars', [{ ...last, time: last.time + MIN }]],
    ['Tick', last.time + MIN + 5, 3, 0],
  ]);
  assert.equal(controller.stats.dropped, 2);
});

// ---- Paging ----

test('NeedHistory is answered once per request with older bars', async () => {
  const { controller, requests, record } = await loaded();
  record.take();
  void controller.needHistory(HISTORY[0].time - 5 * MIN, 300);
  void controller.needHistory(HISTORY[0].time - 5 * MIN, 300);
  await flush();
  assert.equal(requests.length, 2, 'one request while one is on its way');
  assert.equal(requests[1].request.before, HISTORY[0].time, 'from the oldest base bar');
  assert.equal(requests[1].request.limit, 300);
  const older = bars(HISTORY[0].time - 300 * MIN, 300);
  requests[1].resolve({ bars: [...older, HISTORY[0]], noMore: false });
  await flush();
  assert.deepEqual(record.take(), [['PrependBars', older, false]], 'a bar the core has already is left out');
  assert.equal(controller.range[0], older[0].time);
});

test('the page size counts base bars per shown bar, up to the page limit', async () => {
  const { controller, requests } = await loaded({ controller: { pageBars: 500 } }, { interval: '4h', history: bars(T - 10 * HOUR, 10, HOUR) });
  void controller.needHistory(0, 50);
  await flush();
  assert.equal(requests[1].request.limit, 200);
  requests[1].resolve({ bars: bars(T - 210 * HOUR, 200, HOUR), noMore: false });
  await flush();
  void controller.needHistory(0, 400);
  await flush();
  assert.equal(requests[2].request.limit, 500);
});

test('"no more" is answered with the last page, and later requests get an empty "no more" at once', async () => {
  const { controller, requests, record } = await loaded();
  record.take();
  void controller.needHistory(0, 100);
  await flush();
  const oldest = bars(HISTORY[0].time - 20 * MIN, 20);
  requests[1].resolve({ bars: oldest, noMore: true });
  await flush();
  assert.deepEqual(record.take(), [['PrependBars', oldest, true]]);
  await controller.needHistory(0, 100);
  await controller.needHistory(0, 100);
  assert.deepEqual(record.take(), [
    ['PrependBars', [], true],
    ['PrependBars', [], true],
  ]);
  assert.equal(requests.length, 2, 'no request is made');
});

test('an empty page is "no more" even if the feed does not say so', async () => {
  const { controller, requests, record } = await loaded();
  record.take();
  void controller.needHistory(0, 100);
  await flush();
  requests[1].resolve({ bars: [], noMore: false });
  await flush();
  assert.deepEqual(record.take(), [['PrependBars', [], true]]);
});

test('a page that fails is tried again with backoff, and the core is answered even when every try fails', async () => {
  const { controller, requests, record, timers, errors } = await loaded();
  record.take();
  void controller.needHistory(0, 100);
  await flush();
  requests[1].reject(new Error('HTTP 500'));
  await flush();
  assert.deepEqual(record.log, [], 'not answered while it is tried again');
  await timers.advance(1000);
  requests[2].reject(new Error('HTTP 500'));
  await flush();
  await timers.advance(2000);
  requests[3].reject(new Error('HTTP 500'));
  await flush();
  assert.deepEqual(record.take(), [['PrependBars', [], false]], 'an empty answer without "no more": the core may ask again');
  assert.deepEqual(errors, ['HTTP 500']);

  // The next request waits before it asks, then succeeds.
  void controller.needHistory(0, 100);
  await flush();
  assert.equal(requests.length, 4, 'it waits first');
  await timers.advance(1000);
  assert.equal(requests.length, 5);
  const older = bars(HISTORY[0].time - 100 * MIN, 100);
  requests[4].resolve({ bars: older, noMore: false });
  await flush();
  assert.deepEqual(record.take(), [['PrependBars', older, false]]);
  assert.equal(timers.pending, 1, 'only the stale check is left');
});

test('a page that fails once and then succeeds gives one answer', async () => {
  const { controller, requests, record, timers } = await loaded();
  record.take();
  void controller.needHistory(0, 100);
  await flush();
  requests[1].reject(new Error('timeout'));
  await flush();
  await timers.advance(1000);
  const older = bars(HISTORY[0].time - 100 * MIN, 100);
  requests[2].resolve({ bars: older, noMore: false });
  await flush();
  assert.deepEqual(record.take(), [['PrependBars', older, false]]);
});

test('NeedHistory before the history is in is not answered by this load', async () => {
  const { controller, requests, record } = setup();
  const loading = controller.load('BTC', '1m');
  await flush();
  await controller.needHistory(0, 100);
  assert.equal(requests.length, 1);
  requests[0].resolve({ bars: HISTORY, noMore: false });
  await loading;
  assert.ok(!names(record.log).includes('PrependBars'));
});

// ---- Reconnect and gap fill ----

test('after a reconnect the gap is filled before live data resumes, with no bar lost or doubled', async () => {
  const { controller, requests, subs, record, timers, states } = await loaded();
  record.take();
  const sub = subs[0];
  const last = HISTORY.at(-1);
  sub.onData({ ...last, close: 50 });
  sub.onState('reconnecting');
  assert.deepEqual(record.take(), [
    ['UpdateBars', [{ ...last, close: 50 }]],
    ['SetFeedState', 2],
  ]);
  await timers.advance(5 * MIN);
  sub.onState('live');
  await flush();
  assert.equal(requests.length, 2);
  assert.equal(requests[1].request.before, undefined, 'the newest bars');
  assert.equal(requests[1].request.limit, 8, 'the minutes missed and two more');
  // Live data that comes while the gap is being filled waits for it.
  const live = { ...last, time: last.time + 6 * MIN, close: 60 };
  sub.onData(live);
  const page = bars(last.time - 2 * MIN, 8);
  requests[1].resolve({ bars: page, noMore: false });
  await flush();
  const sent = record.take();
  assert.deepEqual(sent, [
    ['UpdateBars', page.slice(2)],
    ['UpdateBars', [live]],
    ['SetFeedState', 0],
  ]);
  assert.equal(page[2].time, last.time, 'the fill starts with the bar the core has last, which it replaces');
  assert.deepEqual(states, ['live', 'reconnecting', 'live']);
  assert.equal(controller.stats.gapFills, 1);
  assert.equal(controller.stats.reconnects, 1);
});

test('a drop and a return during a gap fill fill again when it ends', async () => {
  const { requests, subs, record } = await loaded();
  record.take();
  const sub = subs[0];
  const last = HISTORY.at(-1);
  sub.onState('reconnecting');
  sub.onState('live');
  await flush();
  sub.onState('reconnecting');
  sub.onState('live');
  requests[1].resolve({ bars: bars(last.time, 2), noMore: false });
  await flush();
  assert.equal(requests.length, 3, 'a second fill, at once');
  requests[2].resolve({ bars: bars(last.time + MIN, 3), noMore: false });
  await flush();
  assert.deepEqual(record.take(), [
    ['SetFeedState', 2],
    ['UpdateBars', bars(last.time, 2)],
    ['UpdateBars', bars(last.time + MIN, 3)],
    ['SetFeedState', 0],
  ]);
});

test('a page on its way when a long gap reloads the series is dropped', async () => {
  const { controller, requests, subs, record, timers } = await loaded({ controller: { pageBars: 10 } });
  void controller.needHistory(0, 10);
  await flush();
  const page = requests[1];
  subs[0].onState('reconnecting');
  await timers.advance(200 * MIN);
  subs[0].onState('live');
  for (let i = 0; i < 5; i++) {
    await flush();
    const before = requests.at(-1).request.before ?? T + 230 * MIN;
    requests.at(-1).resolve({ bars: bars(before - 10 * MIN, 10), noMore: false });
  }
  await flush();
  record.take();
  page.resolve({ bars: bars(HISTORY[0].time - 10 * MIN, 10), noMore: false });
  await flush();
  assert.deepEqual(record.log, [], 'its bars belong to the series that was replaced');
  // The core may ask again for the new series.
  void controller.needHistory(0, 10);
  await flush();
  assert.equal(requests.length, 8);
});

test('no gap fill runs while the connection is still down', async () => {
  const { requests, subs, record } = await loaded();
  record.take();
  subs[0].onState('reconnecting');
  subs[0].onState('reconnecting');
  await flush();
  assert.equal(requests.length, 1);
  assert.deepEqual(record.take(), [['SetFeedState', 2]]);
});

test('a drop during a gap fill fills again once the connection is back', async () => {
  const { requests, subs, record, timers } = await loaded();
  record.take();
  const sub = subs[0];
  sub.onState('reconnecting');
  sub.onState('live');
  await flush();
  sub.onState('reconnecting');
  const last = HISTORY.at(-1);
  requests[1].resolve({ bars: bars(last.time, 2), noMore: false });
  await flush();
  assert.equal(requests.length, 2, 'not while it is down');
  assert.deepEqual(names(record.take()), ['SetFeedState', 'UpdateBars']);
  await timers.advance(3 * MIN);
  sub.onState('live');
  await flush();
  assert.equal(requests.length, 3);
  requests[2].resolve({ bars: bars(last.time + MIN, 4), noMore: false });
  await flush();
  assert.deepEqual(record.take(), [
    ['UpdateBars', bars(last.time + MIN, 4)],
    ['SetFeedState', 0],
  ]);
});

test('a reconnect while the history loads fills the gap after it', async () => {
  const { controller, requests, subs, record } = setup();
  const loading = controller.load('BTC', '1m');
  await flush();
  subs[0].onState('reconnecting');
  subs[0].onState('live');
  requests[0].resolve({ bars: HISTORY, noMore: false });
  await loading;
  assert.equal(requests.length, 2, 'a gap fill');
  requests[1].resolve({ bars: bars(HISTORY.at(-1).time, 2), noMore: false });
  await flush();
  assert.deepEqual(names(record.take()), ['SetSymbol', 'SetTimeZone', 'SetBars', 'SetInterval', 'UpdateBars', 'SetFeedState']);
});

test('a gap longer than a few pages reloads the newest page', async () => {
  const { requests, subs, record, timers } = await loaded({ controller: { pageBars: 10 } });
  record.take();
  subs[0].onState('reconnecting');
  await timers.advance(200 * MIN);
  subs[0].onState('live');
  for (let page = 0; page < 5; page++) {
    await flush();
    const before = requests.at(-1).request.before ?? T + 230 * MIN;
    requests.at(-1).resolve({ bars: bars(before - 10 * MIN, 10), noMore: false });
  }
  await flush();
  assert.equal(requests.length, 6);
  assert.deepEqual(names(record.take()), ['SetFeedState', 'SetTimeZone', 'SetBars', 'SetInterval', 'SetFeedState']);
});

test('a failed gap fill is reported and live data resumes', async () => {
  const { requests, subs, record, timers, errors } = await loaded({ controller: { tries: 1 } });
  record.take();
  subs[0].onState('reconnecting');
  subs[0].onState('live');
  await flush();
  requests[1].reject(new Error('HTTP 502'));
  await flush();
  assert.deepEqual(errors, ['HTTP 502']);
  assert.deepEqual(record.take(), [
    ['SetFeedState', 2],
    ['SetFeedState', 0],
  ]);
  assert.equal(timers.pending, 1);
});

// ---- State ----

test('silence while connected makes the feed stale, and data makes it live again', async () => {
  assert.equal(staleThreshold(MIN), 2 * MIN);
  assert.equal(staleThreshold(1000), MIN);
  assert.equal(staleThreshold(86_400_000), 10 * MIN);
  const { subs, record, timers, states } = await loaded();
  record.take();
  await timers.advance(MIN);
  subs[0].onData({ ...HISTORY.at(-1), close: 1 });
  await timers.advance(2 * MIN - 1);
  assert.deepEqual(states, ['live'], 'the data reset the clock');
  await timers.advance(1);
  assert.deepEqual(states, ['live', 'stale']);
  subs[0].onData({ ...HISTORY.at(-1), close: 2 });
  assert.deepEqual(states, ['live', 'stale', 'live']);
  assert.deepEqual(names(record.take()), ['UpdateBars', 'SetFeedState', 'SetFeedState', 'UpdateBars']);
  assert.equal(timers.pending, 1);
});

test('a feed that is reconnecting is not stale', async () => {
  const { subs, timers, states } = await loaded();
  subs[0].onState('reconnecting');
  await timers.advance(30 * MIN);
  assert.deepEqual(states, ['live', 'reconnecting']);
  assert.equal(timers.pending, 0);
});

test('a feed that ends before its history is in reports ended after the history', async () => {
  const { record, states, timers } = await loaded({ onSubscribe: (sub) => sub.onState('ended') });
  assert.deepEqual(names(record.take()), ['SetSymbol', 'SetTimeZone', 'SetBars', 'SetInterval', 'SetFeedState']);
  assert.deepEqual(record.log, []);
  assert.deepEqual(states, ['ended']);
  assert.equal(timers.pending, 0, 'an ended feed is never stale');
});

// ---- Time zones ----

test('a time zone sends its offset table for the loaded range, and older pages extend it', async () => {
  const { controller, requests, record } = await loaded({ controller: { timeZone: 'Europe/Berlin' } });
  const [, table] = record.take()[1];
  assert.equal(table[0], HISTORY[0].time - 86_400_000);
  assert.equal(table[1], 3600, 'winter time in December');
  assert.equal(table.length, 2, 'no change between the first bar and a month from now');
  void controller.needHistory(0, 100);
  await flush();
  const summer = bars(Date.UTC(2026, 6, 1), 100);
  requests[1].resolve({ bars: summer, noMore: false });
  await flush();
  const [zone, prepend] = record.take();
  assert.equal(zone[0], 'SetTimeZone');
  assert.equal(zone[1][0], summer[0].time - 86_400_000);
  assert.equal(zone[1][1], 7200);
  assert.equal(zone[1][3], 3600, 'the change to winter time in October');
  assert.equal(zone[1][2], Date.UTC(2026, 9, 25, 1));
  assert.equal(prepend[0], 'PrependBars');
});

test('setTimeZone sends the table again for a loaded symbol', async () => {
  const { controller, record } = await loaded();
  record.take();
  controller.setTimeZone('America/New_York');
  const [[name, table]] = record.take();
  assert.equal(name, 'SetTimeZone');
  assert.equal(table[1], -5 * 3600);
});

// ---- Teardown ----

test('stop aborts what is on its way, stops live data and leaves no timer', async () => {
  const { controller, requests, subs, timers, record } = await loaded();
  void controller.needHistory(0, 100);
  await flush();
  requests[1].reject(new Error('HTTP 500'));
  await flush();
  assert.equal(timers.pending, 2, 'the retry and the stale check');
  await timers.advance(1000);
  assert.equal(requests.length, 3, 'the second try is on its way');
  controller.stop();
  assert.equal(requests[2].request.signal.aborted, true);
  assert.equal(subs[0].stopped, true);
  assert.equal(timers.pending, 0);
  record.take();
  requests[2].resolve({ bars: bars(0, 5), noMore: false });
  subs[0].onData({ ...HISTORY.at(-1), close: 1 });
  subs[0].onState('reconnecting');
  await timers.advance(HOUR);
  assert.deepEqual(record.log, []);
  assert.equal(requests.length, 3);
});

test('stop while a retry waits leaves no timer and makes no request', async () => {
  const { controller, requests, timers } = await loaded();
  void controller.needHistory(0, 100);
  await flush();
  requests[1].reject(new Error('HTTP 500'));
  await flush();
  controller.stop();
  assert.equal(timers.pending, 0);
  await timers.advance(HOUR);
  assert.equal(requests.length, 2);
});

test('stop during the first load aborts its request and the load resolves', async () => {
  const { controller, requests, subs, timers, record } = setup();
  const loading = controller.load('BTC', '1m');
  await flush();
  controller.stop();
  assert.equal(requests[0].request.signal.aborted, true);
  requests[0].reject(new DOMException('aborted', 'AbortError'));
  await loading;
  assert.equal(subs[0].stopped, true);
  assert.equal(timers.pending, 0);
  assert.deepEqual(record.log, []);
});

test('stop while a gap fill waits to try again leaves nothing behind', async () => {
  const { controller, requests, subs, timers } = await loaded();
  subs[0].onState('reconnecting');
  subs[0].onState('live');
  await flush();
  requests[1].reject(new Error('HTTP 500'));
  await flush();
  assert.equal(timers.pending, 1, 'the retry');
  controller.stop();
  assert.equal(timers.pending, 0);
  await timers.advance(HOUR);
  assert.equal(requests.length, 2);
});

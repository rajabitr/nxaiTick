// createChart as a synchronous call, its events, and charts driven by a feed. Every test
// runs on a scripted stub core: the real core in dist/ predates the live-data commands.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { Engine, createChart } from '../dist/index.js';
import { decodeCommands, fakeBrowser, interceptLoad, join, msg, scriptCore, stubCore } from './helpers.mjs';
import { bars, deferred, flush as tick } from './fakes.mjs';

/** Lets promise callbacks run, and the feed controller's module load the first time. */
const flush = async () => {
  for (let i = 0; i < 5; i++) await tick();
};

const MIN = 60_000;
const T = 1_797_760_020_000;
const HISTORY = bars(T - 9 * MIN, 10);

function browser(t, options) {
  const fake = fakeBrowser(options);
  t.after(() => fake.restore());
  return fake;
}

/** A browser and a stub core whose submits are recorded. `sent()` decodes what came since the last call. */
function setup(t) {
  const fake = browser(t);
  const cores = [];
  interceptLoad(t, Engine, (engine) => cores.push(scriptCore(engine)));
  const sent = () => cores[0].submits.splice(0).flatMap(decodeCommands);
  const names = () => sent().map((command) => command.name);
  return { fake, cores, sent, names, get core() {
    return cores[0];
  } };
}

function scriptedFeed() {
  const requests = [];
  const subs = [];
  const feed = {
    async resolveSymbol(symbol) {
      return { name: symbol, description: `${symbol} coin`, baseIntervals: ['1m'], pricePrecision: 2 };
    },
    getBars(request) {
      const answer = deferred();
      requests.push({ request, ...answer });
      return answer.promise;
    },
    subscribe(request, onData, onState) {
      const sub = { request, onData, onState, stopped: false };
      subs.push(sub);
      return () => {
        sub.stopped = true;
      };
    },
  };
  return { feed, requests, subs };
}

const needHistory = (before, count) => {
  const payload = new DataView(new ArrayBuffer(16));
  payload.setBigInt64(0, BigInt(before), true);
  payload.setUint32(8, count, true);
  return msg(0x0203, new Uint8Array(payload.buffer));
};
const rangeChanged = (from, to, first, last) => {
  const payload = new DataView(new ArrayBuffer(24));
  payload.setBigInt64(0, BigInt(from), true);
  payload.setBigInt64(8, BigInt(to), true);
  payload.setInt32(16, first, true);
  payload.setInt32(20, last, true);
  return msg(0x0204, new Uint8Array(payload.buffer));
};

// ---- The synchronous API ----

test('createChart returns the chart at once, which has no then, so awaiting it gives the chart', async (t) => {
  const { fake } = setup(t);
  const chart = createChart(fake.container, { wasm: stubCore() });
  assert.equal('then' in chart, false);
  assert.equal(await chart, chart);
  await chart.ready;
  chart.destroy();
});

test('calls made before the core is ready are applied in order after the first Resize', async (t) => {
  const { fake, sent } = setup(t);
  const chart = createChart(fake.container, { wasm: stubCore() });
  const first = [{ time: 0, open: 1, high: 2, low: 0, close: 1 }, { time: MIN, open: 1, high: 3, low: 1, close: 2 }];
  chart.setData(first);
  first[0].close = 99; // a change after setData does not reach the core
  chart.setTheme('light');
  chart.fit();
  chart.setData({ time: Float64Array.of(5 * MIN), open: [1], high: [1], low: [1], close: [1] });
  fake.wrapper.dispatch('wheel', { deltaX: 0, deltaY: 10, deltaMode: 0 }); // input before the core is dropped
  await chart.ready;
  const commands = sent();
  assert.deepEqual(
    commands.map((command) => command.name),
    ['Resize', 'Invalidate', 'SetBars', 'SetTheme', 'Fit', 'SetBars'],
  );
  assert.equal(commands[2].bars[0][4], 1);
  assert.equal(commands[3].theme, 1);
  chart.destroy();
});

test('a light theme given to createChart is the first SetTheme, and a later one follows it', async (t) => {
  const { fake, sent } = setup(t);
  const chart = createChart(fake.container, { wasm: stubCore(), theme: 'light' });
  chart.setTheme('dark');
  await chart.ready;
  assert.deepEqual(
    sent().filter((command) => command.name === 'SetTheme').map((command) => command.theme),
    [1, 0],
  );
  chart.destroy();
});

test('ready rejects when the core cannot load, on("error") fires, and the chart is gone', async (t) => {
  const { fake } = setup(t);
  const chart = createChart(fake.container, { wasm: new Uint8Array([1, 2, 3]) });
  const errors = [];
  chart.on('error', (error) => errors.push(error));
  let rejection;
  await chart.ready.catch((error) => {
    rejection = error;
  });
  assert.match(rejection.message, /^nxaiTick: not a WebAssembly module/);
  assert.deepEqual(errors, [rejection]);
  assert.deepEqual(fake.container.children, []);
  // Calls afterwards do nothing.
  chart.setData([]);
  chart.fit();
  await chart.setInterval('5m');
});

test('with no error listener, a core that cannot load goes to the console', async (t) => {
  const { fake } = setup(t);
  const logged = t.mock.method(console, 'error', () => undefined);
  const chart = createChart(fake.container, { wasm: Promise.resolve(new Uint8Array([0])) });
  await assert.rejects(chart.ready, /^Error: nxaiTick: not a WebAssembly module/);
  assert.equal(logged.mock.callCount(), 1);
});

test('the default core is nxt.wasm next to the module, fetched', async (t) => {
  const { fake } = setup(t);
  const urls = [];
  const saved = globalThis.fetch;
  globalThis.fetch = async (url) => {
    urls.push(String(url));
    return new Response(stubCore(), { headers: { 'content-type': 'application/wasm' } });
  };
  t.after(() => {
    globalThis.fetch = saved;
  });
  const chart = createChart(fake.container);
  await chart.ready;
  assert.deepEqual(urls, [new URL('../dist/nxt.wasm', import.meta.url).href]);
  chart.destroy();

  // A URL as a string, and a response that is not wasm-typed, work too.
  globalThis.fetch = async (url) => {
    urls.push(String(url));
    return new Response(stubCore());
  };
  const other = createChart(fake.container, { wasm: 'https://cdn.test/nxt.wasm' });
  await other.ready;
  assert.equal(urls.at(-1), 'https://cdn.test/nxt.wasm');
  other.destroy();
});

test('a core URL that answers with an error status rejects ready with the status', async (t) => {
  const { fake } = setup(t);
  const saved = globalThis.fetch;
  globalThis.fetch = async () => new Response('missing', { status: 404 });
  t.after(() => {
    globalThis.fetch = saved;
  });
  const chart = createChart(fake.container, { wasm: new URL('https://cdn.test/x.wasm') });
  chart.on('error', () => undefined);
  await assert.rejects(chart.ready, { message: 'nxaiTick: could not load the core from https://cdn.test/x.wasm (HTTP 404)' });
});

test('setData warns once when the times look like seconds', async (t) => {
  const { fake } = setup(t);
  const warn = t.mock.method(console, 'warn', () => undefined);
  const chart = createChart(fake.container, { wasm: stubCore() });
  await chart.ready;
  chart.setData([{ time: T, open: 1, high: 1, low: 1, close: 1 }]);
  assert.equal(warn.mock.callCount(), 0, 'milliseconds');
  const seconds = [{ time: T / 1000, open: 1, high: 1, low: 1, close: 1 }];
  chart.setData(seconds);
  chart.setData(seconds);
  assert.equal(warn.mock.callCount(), 1);
  assert.match(warn.mock.calls[0].arguments[0], /seconds since the Unix epoch.*multiply them by 1000/);
  chart.destroy();
});

test('options that are wrong throw at once, before anything is created', async (t) => {
  const { fake } = setup(t);
  assert.throws(() => createChart(fake.container, { wasm: stubCore(), timeZone: 'Mars/Olympus' }), /time zone "Mars\/Olympus"/);
  assert.throws(() => createChart(fake.container, { wasm: stubCore(), interval: '1y' }), /interval "1y"/);
  assert.throws(() => createChart(fake.container, { wasm: stubCore(), feed: { getBars() {} } }), {
    message: 'nxaiTick: the feed has no resolveSymbol method, so it is not a DataFeed',
  });
  assert.deepEqual(fake.container.children, []);
});

test('on refuses an event that does not exist, and the function it returns stops the handler', async (t) => {
  const context = setup(t);
  const { fake } = context;
  const chart = createChart(fake.container, { wasm: stubCore() });
  assert.throws(() => chart.on('click', () => undefined), { message: `nxaiTick: there is no event "click"; there are range, feedState, error, drawing:created, drawing:changed, drawing:removed, drawing:rejected, selection, tool, alert, signal:click, crosshair, replay, order:drag, order:cancel, position:close, position:drag, position:moving, trade:click, order:moving, layout, indicator:added, indicator:removed, pane:changed` });
  assert.throws(() => chart.on('range', 5), /is not a function/);
  await chart.ready;
  const ranges = [];
  const off = chart.on('range', (range) => ranges.push(range));
  context.core.frames.push({ events: rangeChanged(1000, 2000, 3, 4) }, { events: rangeChanged(1000, 3000, 3, 5) });
  chart.fit();
  fake.refresh();
  off();
  chart.fit();
  fake.refresh();
  assert.deepEqual(ranges, [{ from: 1000, to: 2000, firstIndex: 3, lastIndex: 4 }]);
  chart.destroy();
});

// ---- Static data: intervals and time zones ----

test('setInterval on static data sends SetInterval when the bars can build it', async (t) => {
  const { fake, sent } = setup(t);
  const chart = createChart(fake.container, { wasm: stubCore() });
  await chart.ready;
  await assert.rejects(chart.setInterval('5m'), /cannot be built from bars 0 ms apart/);
  chart.setData(HISTORY);
  sent();
  const shown = chart.setInterval('5m');
  fake.refresh();
  await shown;
  assert.deepEqual(sent().filter((command) => command.name === 'SetInterval'), [{ name: 'SetInterval', unit: 2, count: 5, len: 16 }]);
  await assert.rejects(chart.setInterval('90s'), { message: 'nxaiTick: interval 90s cannot be built from bars 60000 ms apart' });
  await assert.rejects(chart.setInterval('nope'), /interval "nope"/);
  chart.destroy();
});

test('a time zone sends its table for static data, and UTC an empty one', async (t) => {
  const { fake, sent } = setup(t);
  const chart = createChart(fake.container, { wasm: stubCore(), timeZone: 'Europe/Berlin' });
  chart.setData(HISTORY);
  await chart.ready;
  const zone = sent().find((command) => command.name === 'SetTimeZone');
  assert.deepEqual(zone.entries[0], [HISTORY[0].time - 86_400_000, 3600, 0]);
  chart.setTimeZone('UTC');
  fake.refresh();
  assert.deepEqual(sent().find((command) => command.name === 'SetTimeZone').entries, []);
  assert.throws(() => chart.setTimeZone('Nowhere/Land'), /time zone/);
  chart.destroy();
});

// ---- Feeds ----

async function feedChart(t, options = {}) {
  const context = setup(t);
  const { feed, requests, subs } = scriptedFeed();
  const chart = createChart(context.fake.container, { wasm: stubCore(), feed, symbol: 'BTC', interval: '1m', ...options });
  const states = [];
  const errors = [];
  chart.on('feedState', (state) => states.push(state));
  chart.on('error', (error) => errors.push(error.message));
  await chart.ready;
  await flush();
  requests[0].resolve({ bars: HISTORY, noMore: false });
  await flush();
  context.fake.refresh();
  t.after(() => chart.destroy());
  return { ...context, chart, feed, requests, subs, states, errors };
}

test('a chart with a feed loads the symbol and reports the feed state', async (t) => {
  const { sent, states, requests, subs } = await feedChart(t);
  const commands = sent();
  assert.deepEqual(
    commands.map((command) => command.name),
    ['Resize', 'Invalidate', 'SetSymbol', 'SetTimeZone', 'SetBars', 'SetInterval', 'SetFeedState'],
  );
  assert.deepEqual(commands[2], { name: 'SetSymbol', precision: 2, session: 0, symbol: 'BTC', description: 'BTC coin', len: 40 });
  assert.equal(commands[4].count, 10);
  assert.equal(commands[4].interval, MIN);
  assert.deepEqual(commands.at(-1), { name: 'SetFeedState', state: 0, reserved: 0, len: 16 });
  assert.deepEqual(states, ['live']);
  assert.equal(requests[0].request.symbol, 'BTC');
  assert.equal(subs.length, 1);
});

test('live data reaches the core at the next frame', async (t) => {
  const { fake, sent, subs } = await feedChart(t);
  sent();
  subs[0].onData({ ...HISTORY.at(-1), close: 7 });
  subs[0].onData({ time: T + MIN + 1, price: 8, size: 1 });
  assert.equal(fake.waiting, 1);
  fake.refresh();
  assert.deepEqual(
    sent().map((command) => command.name),
    ['UpdateBars', 'Tick'],
  );
});

test('the core asks for history with NeedHistory and gets a PrependBars', async (t) => {
  const { fake, core, sent, requests, chart } = await feedChart(t);
  sent();
  core.frames.push({ events: needHistory(HISTORY[0].time, 50) });
  chart.fit();
  fake.refresh();
  await flush();
  assert.equal(requests.length, 2);
  assert.equal(requests[1].request.before, HISTORY[0].time);
  assert.equal(requests[1].request.limit, 50);
  const older = bars(HISTORY[0].time - 50 * MIN, 50);
  requests[1].resolve({ bars: older, noMore: true });
  await flush();
  fake.refresh();
  const prepend = sent().find((command) => command.name === 'PrependBars');
  assert.equal(prepend.count, 50);
  assert.equal(prepend.noMore, 1);
});

test('setSymbol keeps the old symbol live until the new one is in, then stops it and resolves without a display refresh', async (t) => {
  const { fake, sent, requests, subs, chart } = await feedChart(t);
  sent();
  let done = false;
  const switching = chart.setSymbol('ETH').then(() => {
    done = true;
  });
  await flush();
  assert.equal(requests[1].request.symbol, 'ETH');
  assert.equal(subs[0].stopped, false, 'BTC runs while ETH loads');
  subs[0].onData({ ...HISTORY.at(-1), close: 1 });
  fake.refresh();
  assert.deepEqual(sent().map((command) => command.name), ['UpdateBars']);
  requests[1].resolve({ bars: bars(T - 4 * MIN, 5, MIN, 2000), noMore: false });
  await flush();
  assert.equal(subs[0].stopped, true);
  assert.equal(done, true, 'painted at once, not at the next display refresh');
  await switching;
  const commands = sent();
  assert.deepEqual(commands.map((command) => command.name), ['SetSymbol', 'SetTimeZone', 'SetBars', 'SetInterval', 'SetFeedState']);
  assert.equal(commands[0].symbol, 'ETH');
  // A late answer for BTC changes nothing.
  subs[0].onData({ ...HISTORY.at(-1), close: 2 });
  fake.refresh();
  assert.deepEqual(sent(), []);
});

test('setInterval with a feed reloads at the new interval', async (t) => {
  const { fake, sent, requests, subs, chart } = await feedChart(t);
  sent();
  const switching = chart.setInterval('5m');
  await flush();
  assert.equal(subs[0].stopped, false);
  assert.equal(requests[1].request.interval, '1m', 'the base interval the feed has');
  requests[1].resolve({ bars: HISTORY, noMore: false });
  await flush();
  assert.equal(subs[0].stopped, true);
  await switching;
  assert.deepEqual(sent().find((command) => command.name === 'SetInterval'), { name: 'SetInterval', unit: 2, count: 5, len: 16 });
});

test('a symbol that fails to load rejects setSymbol and fires on("error")', async (t) => {
  const { chart, feed, errors } = await feedChart(t);
  feed.resolveSymbol = async () => {
    throw new Error('symbol XYZ not found');
  };
  await assert.rejects(chart.setSymbol('XYZ'), { message: 'symbol XYZ not found' });
  assert.deepEqual(errors, ['symbol XYZ not found']);
  await assert.rejects(chart.setFeed({}, { symbol: 'A' }), /not a DataFeed/);
});

test('setFeed replaces the feed', async (t) => {
  const { fake, sent, subs, chart } = await feedChart(t);
  const other = scriptedFeed();
  sent();
  const loading = chart.setFeed(other.feed, { symbol: 'SOL' });
  await flush();
  assert.equal(subs[0].stopped, false);
  assert.deepEqual({ ...other.requests[0].request, signal: undefined }, { symbol: 'SOL', interval: '1m', limit: 1000, signal: undefined });
  other.requests[0].resolve({ bars: HISTORY, noMore: false });
  await flush();
  assert.equal(subs[0].stopped, true);
  await loading;
  assert.equal(sent()[0].symbol, 'SOL');
});

test('setData stops the feed, and setSymbol then needs a feed again', async (t) => {
  const { fake, sent, subs, chart, states } = await feedChart(t);
  chart.setData(HISTORY);
  assert.equal(subs[0].stopped, true);
  subs[0].onData({ ...HISTORY.at(-1), close: 1 });
  subs[0].onState('reconnecting');
  sent();
  fake.refresh();
  assert.deepEqual(sent().map((command) => command.name), ['SetBars']);
  assert.deepEqual(states, ['live']);
  await assert.rejects(chart.setSymbol('ETH'), /setSymbol needs a feed/);
});

test('destroy stops the feed and aborts a request on its way', async (t) => {
  const { chart, requests, subs, core } = await feedChart(t);
  core.frames.push({ events: needHistory(HISTORY[0].time, 10) });
  chart.redraw();
  await flush();
  assert.equal(requests.length, 2);
  chart.destroy();
  assert.equal(subs[0].stopped, true);
  assert.equal(requests[1].request.signal.aborted, true);
});

test('a feed chart created with only a feed waits for setSymbol', async (t) => {
  const { fake, sent } = setup(t);
  const { feed, requests } = scriptedFeed();
  const chart = createChart(fake.container, { wasm: stubCore(), feed, interval: '1m' });
  await chart.ready;
  await flush();
  assert.equal(requests.length, 0);
  const loading = chart.setSymbol('BTC');
  await flush();
  requests[0].resolve({ bars: HISTORY, noMore: false });
  await flush();
  fake.refresh();
  await loading;
  assert.ok(sent().some((command) => command.name === 'SetSymbol'));
  chart.destroy();
});

test('the main module does not import the feed controller until a feed is used', async () => {
  const { readFile } = await import('node:fs/promises');
  const source = await readFile(new URL('../dist/index.js', import.meta.url), 'utf8');
  assert.doesNotMatch(source, /^import [^;]*controller/m);
  assert.match(source, /import\('\.\/controller\.js'\)/);
});

test('setData before the feed controller arrives cancels the load', async (t) => {
  const { fake, sent } = setup(t);
  const { feed, requests, subs } = scriptedFeed();
  const chart = createChart(fake.container, { wasm: stubCore(), feed, symbol: 'BTC', interval: '1m' });
  chart.setData(HISTORY);
  await chart.ready;
  await flush();
  assert.equal(requests.length, 0);
  assert.equal(subs.length, 0);
  assert.ok(!sent().some((command) => command.name === 'SetSymbol'));
  chart.destroy();
});

// ---- Fixes found while writing the M2 guides ----

test('a feed that ends without ever being live shows no notice; one that was live shows Ended', async (t) => {
  const { fake, sent } = setup(t);
  const { feed, requests, subs } = scriptedFeed();
  const chart = createChart(fake.container, { wasm: stubCore(), feed, symbol: 'CSV', interval: '1m' });
  const states = [];
  chart.on('feedState', (state) => states.push(state));
  await chart.ready;
  await flush();
  subs[0].onState('ended'); // plain history: the feed says so before the first page
  requests[0].resolve({ bars: HISTORY, noMore: true });
  await flush();
  fake.refresh();
  assert.deepEqual(sent().filter((command) => command.name === 'SetFeedState').map((command) => command.state), [0]);
  assert.deepEqual(states, ['ended'], 'the event still says ended');
  // A live feed that ends later shows the notice.
  const loaded = chart.setSymbol('LIVE');
  await flush();
  requests.at(-1).resolve({ bars: HISTORY, noMore: true });
  await loaded;
  subs.at(-1).onState('live');
  subs.at(-1).onState('ended');
  fake.refresh();
  assert.deepEqual(sent().filter((command) => command.name === 'SetFeedState').map((command) => command.state), [0, 3]);
  chart.destroy();
});

test("the symbol's time zone is used when the chart has no timeZone option", async (t) => {
  const run = async (options) => {
    const { fake, sent } = setup(t);
    const { feed, requests } = scriptedFeed();
    const resolve = feed.resolveSymbol;
    feed.resolveSymbol = async (symbol) => ({ ...(await resolve(symbol)), timeZone: 'America/New_York' });
    const chart = createChart(fake.container, { wasm: stubCore(), feed, symbol: 'SPY', interval: '1m', ...options });
    await chart.ready;
    await flush();
    requests[0].resolve({ bars: HISTORY, noMore: true });
    await flush();
    fake.refresh();
    const zone = sent().find((command) => command.name === 'SetTimeZone');
    chart.destroy();
    return zone.entries.map((entry) => entry[1]);
  };
  const offsets = await run({});
  assert.ok(offsets.length > 0 && offsets.every((offset) => offset === -5 * 3600 || offset === -4 * 3600), `New York: ${offsets}`);
  assert.deepEqual(await run({ timeZone: 'UTC' }), [], 'the option wins: UTC has no entries');
});

test('feed bars whose times look like seconds warn once, as setData does', async (t) => {
  const { fake } = setup(t);
  const warn = t.mock.method(console, 'warn', () => undefined);
  const { feed, requests } = scriptedFeed();
  const chart = createChart(fake.container, { wasm: stubCore(), feed, symbol: 'S', interval: '1m' });
  await chart.ready;
  await flush();
  requests[0].resolve({ bars: bars(T / 1000 - 9 * MIN, 10), noMore: true });
  await flush();
  assert.equal(warn.mock.callCount(), 1);
  assert.match(warn.mock.calls[0].arguments[0], /seconds since the Unix epoch/);
  chart.destroy();
});

test('initialBars, pageBars and staleAfterMs are chart options, checked at once', async (t) => {
  const { fake, cores } = setup(t);
  const { feed, requests } = scriptedFeed();
  for (const bad of [0, -1, 1.5, '10', Number.NaN]) {
    assert.throws(() => createChart(fake.container, { wasm: stubCore(), pageBars: bad }), /^(Type|Range)Error: nxaiTick: pageBars .* is not a whole number above 0$/);
  }
  const chart = createChart(fake.container, { wasm: stubCore(), feed, symbol: 'S', interval: '1m', initialBars: 50, pageBars: 7, staleAfterMs: 1000 });
  await chart.ready;
  await flush();
  assert.equal(requests[0].request.limit, 50);
  requests[0].resolve({ bars: HISTORY, noMore: false });
  await flush();
  cores[0].frames.push({ events: needHistory(HISTORY[0].time, 100) });
  chart.redraw();
  await flush();
  assert.equal(requests[1].request.limit, 7);
  chart.destroy();
});

test("setData takes '1M' and other names as its interval: one-day bars, combined into months", async (t) => {
  const { fake, sent } = setup(t);
  const chart = createChart(fake.container, { wasm: stubCore() });
  await chart.ready;
  const DAY = 24 * 60 * MIN;
  const days = bars(Date.UTC(2026, 0, 1), 3, DAY);
  chart.setData(days, { interval: '1M' });
  chart.setData(days, { interval: '4h' });
  fake.refresh();
  const commands = sent().filter((command) => command.name === 'SetBars' || command.name === 'SetInterval');
  assert.deepEqual(commands.map(({ name, interval, unit, count }) => [name, interval ?? [unit, count]]), [
    ['SetBars', DAY],
    ['SetInterval', [6, 1]],
    ['SetBars', 4 * 60 * MIN],
  ]);
  assert.throws(() => chart.setData(days, { interval: '1y' }), /interval "1y"/);
  chart.destroy();
});

import { test } from 'node:test';
import assert from 'node:assert/strict';
import { binance, fromBinanceInterval, klineBar, toBinanceInterval } from '../dist/feeds/binance.js';
import { candleBar, fromHyperliquidInterval, hyperliquid, toHyperliquidInterval } from '../dist/feeds/hyperliquid.js';
import { restWs } from '../dist/feeds/restws.js';
import { fromUdfResolution, toUdfResolution, udf } from '../dist/feeds/udf.js';
import { csv, intervalOfGap, parseCsv } from '../dist/feeds/csv.js';
import { bars as makeBars, fakeFetch, fakeSocketClass, fakeTimers, fixture } from './fakes.mjs';

const MIN = 60_000;
// Inside the last bar of the recorded 1m history (which opens at 1797759420000).
const NOW = 1_797_759_450_000;

/** Fakes for the live tests: a socket class, timers, and the options that hand them to a feed. */
function live() {
  const timers = fakeTimers(NOW);
  const Socket = fakeSocketClass();
  return { timers, Socket, net: { WebSocket: Socket, timers, random: () => 0.5 } };
}

/** Subscribes, and collects what comes out. */
function listen(feed, request) {
  const data = [];
  const states = [];
  const stop = feed.subscribe(request, (item) => data.push(item), (state) => states.push(state));
  return { data, states, stop };
}

const rejectsWith = (promise, pattern) =>
  assert.rejects(promise, (error) => {
    assert.match(error.message, pattern);
    return true;
  });

/** The bar of a Binance kline row. */
const klineRow = (row) => ({
  time: row[0],
  open: Number(row[1]),
  high: Number(row[2]),
  low: Number(row[3]),
  close: Number(row[4]),
  volume: Number(row[5]),
});

/** The bar of a Hyperliquid candle. */
const candle = (c) => ({ time: c.t, open: Number(c.o), high: Number(c.h), low: Number(c.l), close: Number(c.c), volume: Number(c.v) });

const increasing = (list) => list.every((bar, i) => i === 0 || bar.time > list[i - 1].time);

// ---------------------------------------------------------------------------------------
// Binance

const spotRows = [...fixture('binance-spot-klines-1m-page2.json'), ...fixture('binance-spot-klines-1m-page1.json')];

/** A Binance spot server: klines from `rows` by `endTime` and `limit`, exchangeInfo for BTCUSDT. */
function spotRoute(rows = spotRows) {
  return (url) => {
    const u = new URL(url);
    if (u.pathname.endsWith('/klines')) {
      const end = u.searchParams.has('endTime') ? Number(u.searchParams.get('endTime')) : Infinity;
      return { body: rows.filter((row) => row[0] <= end).slice(-Number(u.searchParams.get('limit'))) };
    }
    if (u.pathname.endsWith('/exchangeInfo')) {
      if (u.searchParams.get('symbol') === 'BTCUSDT') return { body: fixture('binance-spot-exchangeinfo-btcusdt.json') };
      if (u.searchParams.has('symbol')) return { status: 400, body: fixture('binance-error-invalid-symbol.json') };
      return { body: fixture('binance-spot-exchangeinfo-btcusdt.json') };
    }
    return { status: 404, body: {} };
  };
}

const usdmRows = fixture('binance-usdm-klines-1h.json');

function usdmRoute() {
  return (url) => {
    const u = new URL(url);
    if (u.pathname.endsWith('/klines')) {
      const end = u.searchParams.has('endTime') ? Number(u.searchParams.get('endTime')) : Infinity;
      return { body: usdmRows.filter((row) => row[0] <= end).slice(-Number(u.searchParams.get('limit'))) };
    }
    if (u.pathname.endsWith('/exchangeInfo')) return { body: fixture('binance-usdm-exchangeinfo.json') };
    return { status: 404, body: {} };
  };
}

test('binance spot: pages back to the first kline and asks for endTime = before - 1', async () => {
  const fetch = fakeFetch(spotRoute());
  const feed = binance({ fetch });
  const request = { symbol: 'BTCUSDT', interval: '1m', limit: 20 };

  const first = await feed.getBars(request);
  assert.equal(fetch.calls[0].url, 'https://data-api.binance.vision/api/v3/klines?symbol=BTCUSDT&interval=1m&limit=20');
  assert.deepEqual(first.bars, fixture('binance-spot-klines-1m-page1.json').map(klineRow));
  assert.equal(first.noMore, false);

  const second = await feed.getBars({ ...request, before: first.bars[0].time });
  assert.equal(fetch.calls[1].url, `https://data-api.binance.vision/api/v3/klines?symbol=BTCUSDT&interval=1m&limit=20&endTime=${first.bars[0].time - 1}`);
  assert.deepEqual(second.bars, fixture('binance-spot-klines-1m-page2.json').map(klineRow));
  assert.equal(second.bars.at(-1).time, first.bars[0].time - MIN, 'the pages touch');
  assert.equal(second.noMore, false, 'a full page is not the end');

  const third = await feed.getBars({ ...request, before: second.bars[0].time });
  assert.deepEqual(third, { bars: [], noMore: true });
});

test('binance spot: a short page means the listing is reached', async () => {
  const fetch = fakeFetch(spotRoute());
  const feed = binance({ fetch });
  const request = { symbol: 'BTCUSDT', interval: '1m', limit: 30 };
  const first = await feed.getBars(request);
  assert.equal(first.bars.length, 30);
  assert.equal(first.noMore, false);
  const second = await feed.getBars({ ...request, before: first.bars[0].time });
  assert.equal(second.bars.length, 10);
  assert.equal(second.noMore, true);
  const all = [...second.bars, ...first.bars];
  assert.deepEqual(all, spotRows.map(klineRow));
  assert.ok(increasing(all));
});

test('binance spot: the first listing page of 1d klines has times in ms and numbers parsed', async () => {
  const rows = fixture('binance-spot-klines-1d-first.json');
  const feed = binance({ fetch: fakeFetch(() => ({ body: rows })) });
  const result = await feed.getBars({ symbol: 'BTCUSDT', interval: '1d', limit: 1000 });
  assert.equal(result.noMore, true, '2 rows of 1000');
  assert.deepEqual(result.bars[0], { time: 1502928000000, open: 4261.48, high: 4485.39, low: 4200.74, close: 4285.08, volume: 795.150377 });
  assert.equal(result.bars[1].time, 1503014400000);
});

test('binance: bars at or after before are dropped, and malformed rows are skipped', async () => {
  const before = spotRows[30][0];
  const rows = [...fixture('binance-spot-klines-1m-page2.json'), ...fixture('binance-spot-klines-1m-page1.json'), 'junk', [1, 'x', 2, 3, 4, 5]];
  const feed = binance({ fetch: fakeFetch(() => ({ body: rows })) });
  const result = await feed.getBars({ symbol: 'BTCUSDT', interval: '1m', limit: 1000, before });
  assert.equal(result.bars.length, 30);
  assert.ok(result.bars.every((bar) => bar.time < before));
  assert.ok(increasing(result.bars));
});

test('binance: the limit is clamped to what the market allows, and bad intervals are refused', async () => {
  const spot = fakeFetch(() => ({ body: [] }));
  await binance({ fetch: spot }).getBars({ symbol: 'btcusdt', interval: '1m', limit: 5000 });
  assert.match(spot.calls[0].url, /symbol=BTCUSDT&interval=1m&limit=1000$/);
  const usdm = fakeFetch(() => ({ body: [] }));
  await binance({ market: 'usdm', fetch: usdm }).getBars({ symbol: 'BTCUSDT', interval: '1h', limit: 5000 });
  assert.equal(usdm.calls[0].url, 'https://fapi.binance.com/fapi/v1/klines?symbol=BTCUSDT&interval=1h&limit=1500');
  await rejectsWith(binance({ fetch: spot }).getBars({ symbol: 'BTCUSDT', interval: '7m', limit: 10 }), /^nxaiTick: binance: no 7m klines on spot/);
  await rejectsWith(binance({ market: 'usdm', fetch: usdm }).getBars({ symbol: 'BTCUSDT', interval: '1s', limit: 10 }), /no 1s klines on usdm/);
  assert.throws(() => binance({ market: 'options', fetch: spot }), /market "options" is not 'spot' or 'usdm'/);
});

test('binance usdm: pages the 1h klines, then reports the end', async () => {
  const fetch = fakeFetch(usdmRoute());
  const feed = binance({ market: 'usdm', fetch });
  const request = { symbol: 'BTCUSDT', interval: '1h', limit: 12 };
  const first = await feed.getBars(request);
  assert.equal(fetch.calls[0].url, 'https://fapi.binance.com/fapi/v1/klines?symbol=BTCUSDT&interval=1h&limit=12');
  assert.deepEqual(first.bars, usdmRows.map(klineRow));
  assert.equal(first.noMore, false);
  const second = await feed.getBars({ ...request, before: first.bars[0].time });
  assert.ok(fetch.calls[1].url.endsWith(`&endTime=${first.bars[0].time - 1}`));
  assert.deepEqual(second, { bars: [], noMore: true });
  const short = await feed.getBars({ ...request, limit: 20 });
  assert.equal(short.noMore, true);
});

test('binance spot: live updates of the last bar, then the new bar', async () => {
  const { Socket, net } = live();
  const lines = fixture('binance-spot-ws-kline-1m.jsonl');
  const { data, states } = listen(binance(net), { symbol: 'BTCUSDT', interval: '1m' });
  const socket = Socket.last;
  assert.equal(socket.url, 'wss://data-stream.binance.vision/ws/btcusdt@kline_1m');
  socket.open();
  assert.deepEqual(states, ['live']);
  for (const line of lines) socket.receive(line);
  assert.equal(data.length, 12);
  assert.deepEqual(data.slice(0, 6).map((bar) => bar.time), Array(6).fill(1797759780000));
  assert.deepEqual(data.slice(6).map((bar) => bar.time), Array(6).fill(1797759840000));
  assert.deepEqual(data[0], { time: 1797759780000, open: 46562.63, high: 46566.61, low: 46552.32, close: 46564.47, volume: 1.90838 });
  assert.deepEqual(data[5], { time: 1797759780000, open: 46562.63, high: 46566.61, low: 46552.32, close: 46564.46, volume: 1.92363 });
  assert.deepEqual(data[6], { time: 1797759840000, open: 46564.46, high: 46564.46, low: 46560.01, close: 46560.01, volume: 0.07606 });
  assert.deepEqual(data[11], { time: 1797759840000, open: 46564.46, high: 46564.46, low: 46560.01, close: 46563.79, volume: 1.03857 });
});

test('binance usdm: live from the futures stream', async () => {
  const { Socket, net } = live();
  const { data, states } = listen(binance({ market: 'usdm', ...net }), { symbol: 'BTCUSDT', interval: '1m' });
  assert.equal(Socket.last.url, 'wss://fstream.binance.com/market/ws/btcusdt@kline_1m');
  Socket.last.open();
  for (const line of fixture('binance-usdm-ws-kline-1m.jsonl')) Socket.last.receive(line);
  assert.deepEqual(states, ['live']);
  assert.equal(data.length, 12);
  assert.deepEqual(data[5], { time: 1797759780000, open: 46537.3, high: 46540.8, low: 46530.6, close: 46536.9, volume: 26.395 });
  assert.deepEqual(data[11], { time: 1797759840000, open: 46536.9, high: 46536.9, low: 46535, close: 46535, volume: 4.778 });
});

test('binance: a custom streamUrl is used, and a trailing slash is dropped', () => {
  const { Socket, net } = live();
  listen(binance({ streamUrl: 'wss://stream.binance.com:9443/ws/', ...net }), { symbol: 'ETHUSDT', interval: '5m' });
  assert.equal(Socket.last.url, 'wss://stream.binance.com:9443/ws/ethusdt@kline_5m');
});

test('binance: reconnects after a drop, and unsubscribe leaves nothing behind', async () => {
  const { Socket, timers, net } = live();
  const { data, states, stop } = listen(binance(net), { symbol: 'BTCUSDT', interval: '1m' });
  Socket.last.open();
  Socket.last.drop();
  assert.deepEqual(states, ['live', 'reconnecting']);
  assert.equal(Socket.sockets.length, 1);
  await timers.advance(1000);
  assert.equal(Socket.sockets.length, 2);
  Socket.last.open();
  assert.deepEqual(states, ['live', 'reconnecting', 'live']);
  Socket.last.receive(fixture('binance-spot-ws-kline-1m.jsonl')[0]);
  assert.equal(data.length, 1);
  stop();
  assert.ok(Socket.last.closed);
  assert.equal(timers.pending, 0);
  assert.equal(Socket.live.length, 0);
});

test('binance: messages that are not klines are ignored', () => {
  const { Socket, net } = live();
  const { data } = listen(binance(net), { symbol: 'BTCUSDT', interval: '1m' });
  const socket = Socket.last;
  socket.open();
  const good = JSON.parse(fixture('binance-spot-ws-kline-1m.jsonl')[0]);
  const bad = structuredClone(good);
  bad.k.c = 'not a price';
  for (const text of ['not json at all', '', 'null', '42', '[1,2]', '{"result":null,"id":1}', '{"e":"trade","p":"1"}', '{"e":"kline"}', '{"e":"kline","k":5}']) {
    socket.receive(text);
  }
  socket.receive(bad);
  socket.onmessage({ data: new ArrayBuffer(16) });
  socket.onmessage({ data: new Uint8Array([1, 2, 3]) });
  socket.onmessage({ data: undefined });
  assert.equal(data.length, 0);
  socket.receive(good);
  assert.equal(data.length, 1, 'a good message still gets through');
});

test('binance: klineBar reads a kline message and nothing else', () => {
  const message = JSON.parse(fixture('binance-spot-ws-kline-1m.jsonl')[0]);
  assert.equal(klineBar(message).time, 1797759780000);
  assert.equal(klineBar(null), undefined);
  assert.equal(klineBar('kline'), undefined);
  assert.equal(klineBar({ e: 'kline', k: { t: 1, o: '1', h: '1', l: '1', c: '1', v: 'x' } }), undefined, 'a volume that is not a number is not a bar');
});

test('binance: HTTP errors reject with the label, the status and the server message', async () => {
  const body500 = fakeFetch(() => ({ status: 500, body: '<html>Bad gateway</html>' }));
  await rejectsWith(binance({ fetch: body500 }).getBars({ symbol: 'BTCUSDT', interval: '1m', limit: 5 }), /^nxaiTick: binance: HTTP 500 from https:\/\/data-api\.binance\.vision\/api\/v3\/klines.*Bad gateway/);
  const body400 = fakeFetch(() => ({ status: 400, body: { code: -1100, msg: 'Illegal characters found in parameter' } }));
  await rejectsWith(binance({ fetch: body400 }).getBars({ symbol: 'BTC$', interval: '1m', limit: 5 }), /^nxaiTick: binance: HTTP 400 from .*: Illegal characters found in parameter$/);
  const notJson = fakeFetch(() => ({ body: 'ok but not json' }));
  await rejectsWith(binance({ fetch: notJson }).getBars({ symbol: 'BTCUSDT', interval: '1m', limit: 5 }), /^nxaiTick: binance: the answer from .* is not JSON/);
  const notList = fakeFetch(() => ({ body: { code: 1 } }));
  await rejectsWith(binance({ fetch: notList }).getBars({ symbol: 'BTCUSDT', interval: '1m', limit: 5 }), /are not a list/);
  // An error other than "Invalid symbol" on resolve is not taken for a missing symbol.
  await rejectsWith(binance({ fetch: body500 }).resolveSymbol('BTCUSDT'), /^nxaiTick: binance: HTTP 500/);
});

test('binance: a missing fetch is reported', () => {
  const saved = globalThis.fetch;
  globalThis.fetch = undefined;
  try {
    assert.throws(() => binance(), /^Error: nxaiTick: binance: no fetch/);
  } finally {
    globalThis.fetch = saved;
  }
});

test('binance spot: an unknown symbol is "not found", and the failure is not cached', async () => {
  const fetch = fakeFetch(spotRoute());
  const feed = binance({ fetch });
  await rejectsWith(feed.resolveSymbol('NOPEUSDT'), /^nxaiTick: binance: symbol NOPEUSDT not found on spot$/);
  await rejectsWith(feed.resolveSymbol('nopeusdt'), /symbol NOPEUSDT not found on spot/);
  assert.equal(fetch.calls.length, 2);
  assert.equal(fetch.calls[0].url, 'https://data-api.binance.vision/api/v3/exchangeInfo?symbol=NOPEUSDT');
});

test('binance usdm: a symbol that is not in exchangeInfo is "not found"', async () => {
  const feed = binance({ market: 'usdm', fetch: fakeFetch(usdmRoute()) });
  await rejectsWith(feed.resolveSymbol('NOPEUSDT'), /^nxaiTick: binance: symbol NOPEUSDT not found on usdm$/);
});

test('binance spot: resolveSymbol reads the tick size and caches the answer', async () => {
  const fetch = fakeFetch(spotRoute());
  const feed = binance({ fetch });
  const info = await feed.resolveSymbol('BTCUSDT');
  assert.equal(info.name, 'BTCUSDT');
  assert.equal(info.description, 'BTC / USDT');
  assert.equal(info.pricePrecision, 2);
  assert.equal(info.timeZone, 'UTC');
  assert.deepEqual(info.baseIntervals, ['1s', '1m', '3m', '5m', '15m', '30m', '1h', '2h', '4h', '6h', '8h', '12h', '1d', '3d', '1w', '1M']);
  const again = await feed.resolveSymbol('btcusdt');
  assert.equal(again, info);
  assert.equal(fetch.calls.length, 1);
});

test('binance usdm: resolveSymbol, search and the exchangeInfo fetched once', async () => {
  const fetch = fakeFetch(usdmRoute());
  const feed = binance({ market: 'usdm', fetch });
  const btc = await feed.resolveSymbol('BTCUSDT');
  assert.equal(btc.pricePrecision, 1, 'tick size 0.10');
  assert.ok(!btc.baseIntervals.includes('1s'));
  assert.equal(btc.baseIntervals[0], '1m');
  assert.equal(btc.baseIntervals.length, 15);
  assert.equal((await feed.resolveSymbol('ETHUSDT')).pricePrecision, 2);
  assert.equal((await feed.resolveSymbol('SOLUSDT')).pricePrecision, 2, 'tick size 0.0100 has two decimals that count');
  const found = await feed.searchSymbols('eth');
  assert.deepEqual(found.map((info) => info.name), ['ETHBTC', 'ETHUSDT'], 'shorter names first');
  assert.equal(found[0].pricePrecision, 6);
  assert.deepEqual((await feed.searchSymbols('USDT')).map((info) => info.name).sort(), ['BTCUSDT', 'ETHUSDT', 'SOLUSDT']);
  assert.deepEqual(await feed.searchSymbols('ZZZ'), []);
  assert.equal(fetch.calls.length, 1, 'one exchangeInfo for all of it');
  assert.equal(fetch.calls[0].url, 'https://fapi.binance.com/fapi/v1/exchangeInfo');
});

test('binance spot: search uses the full exchangeInfo', async () => {
  const feed = binance({ fetch: fakeFetch(spotRoute()) });
  assert.deepEqual((await feed.searchSymbols('btc')).map((info) => info.name), ['BTCUSDT']);
});

test('binance: a failed exchangeInfo is fetched again next time', async () => {
  let fail = true;
  const fetch = fakeFetch(() => (fail ? { status: 503, body: { msg: 'maintenance' } } : { body: fixture('binance-usdm-exchangeinfo.json') }));
  const feed = binance({ market: 'usdm', fetch });
  await rejectsWith(feed.resolveSymbol('BTCUSDT'), /HTTP 503.*maintenance/);
  fail = false;
  assert.equal((await feed.resolveSymbol('BTCUSDT')).name, 'BTCUSDT');
  assert.equal(fetch.calls.length, 2);
});

test('binance: the interval names map both ways', () => {
  for (const name of ['1s', '1m', '3m', '15m', '1h', '4h', '12h', '1d', '3d', '1w', '1M']) {
    assert.equal(toBinanceInterval(name), name);
    assert.equal(fromBinanceInterval(name), name);
  }
  for (const name of ['2m', '7m', '1D', '1W', '', 'x', '60']) {
    assert.equal(toBinanceInterval(name), undefined, name);
    assert.equal(fromBinanceInterval(name), undefined, name);
  }
  assert.equal(toBinanceInterval('1s', 'usdm'), undefined);
  assert.equal(fromBinanceInterval('1s', 'usdm'), undefined);
  assert.equal(toBinanceInterval('1m', 'usdm'), '1m');
});

test('binance: the signal goes to fetch, and an aborted one rejects', async () => {
  const fetch = fakeFetch(spotRoute());
  const feed = binance({ fetch });
  const controller = new AbortController();
  await feed.getBars({ symbol: 'BTCUSDT', interval: '1m', limit: 20, signal: controller.signal });
  assert.equal(fetch.calls[0].signal, controller.signal);
  controller.abort();
  await rejectsWith(feed.getBars({ symbol: 'BTCUSDT', interval: '1m', limit: 20, signal: controller.signal }), /aborted/);
});

// ---------------------------------------------------------------------------------------
// Hyperliquid

const hlCandles = [...fixture('hyperliquid-candles-1m-page2.json'), ...fixture('hyperliquid-candles-1m-page1.json')];

/** A Hyperliquid server: candles in the window of the request, and the meta. */
function hlRoute(candles = hlCandles) {
  return (_url, call) => {
    if (call.body.type === 'meta') return { body: fixture('hyperliquid-meta.json') };
    const { startTime, endTime } = call.body.req;
    return { body: candles.filter((c) => c.t >= startTime && c.t <= endTime) };
  };
}

test('hyperliquid: pages back with candleSnapshot windows until the window is empty', async () => {
  const fetch = fakeFetch(hlRoute());
  const timers = fakeTimers(NOW);
  const feed = hyperliquid({ fetch, timers });
  const request = { symbol: 'BTC', interval: '1m', limit: 20 };

  const first = await feed.getBars(request);
  assert.equal(fetch.calls[0].url, 'https://api.hyperliquid.xyz/info');
  assert.equal(fetch.calls[0].method, 'POST');
  assert.deepEqual(fetch.calls[0].body, { type: 'candleSnapshot', req: { coin: 'BTC', interval: '1m', startTime: 1797758250001, endTime: 1797759450000 } });
  assert.equal(first.bars.length, 20, 'the window holds exactly `limit` candle starts');
  assert.equal(first.noMore, false);

  const second = await feed.getBars({ ...request, before: first.bars[0].time });
  assert.deepEqual(fetch.calls[1].body.req, { coin: 'BTC', interval: '1m', startTime: first.bars[0].time - 20 * MIN, endTime: first.bars[0].time - 1 });
  assert.equal(second.bars.at(-1).time, first.bars[0].time - MIN);

  const pages = [first, second];
  while (!pages.at(-1).noMore) pages.push(await feed.getBars({ ...request, before: pages.at(-1).bars[0]?.time ?? 0 }));
  const all = pages.flatMap((page) => page.bars).sort((a, b) => a.time - b.time);
  assert.deepEqual(all, hlCandles.map(candle));
  assert.equal(pages.at(-1).bars.length, 0);
  assert.ok(pages.every((page) => increasing(page.bars)));
});

test('hyperliquid: no candle at or after before is returned', async () => {
  const before = hlCandles[25].t;
  const feed = hyperliquid({ fetch: fakeFetch(() => ({ body: hlCandles })), timers: fakeTimers(NOW) });
  const result = await feed.getBars({ symbol: 'BTC', interval: '1m', limit: 40, before });
  assert.ok(result.bars.length > 0);
  assert.ok(result.bars.every((bar) => bar.time < before));
  assert.ok(increasing(result.bars));
});

test('hyperliquid: history older than the 5000 candles kept is the end, bars or not', async () => {
  const now = 1_797_759_450_000;
  const old = now - 5000 * MIN + 2 * MIN;
  const fetch = fakeFetch((_url, call) => ({ body: [{ t: call.body.req.startTime + MIN, T: 0, s: 'BTC', i: '1m', o: '1', h: '2', l: '0.5', c: '1.5', v: '3', n: 1 }] }));
  const feed = hyperliquid({ fetch, timers: fakeTimers(now) });
  const result = await feed.getBars({ symbol: 'BTC', interval: '1m', limit: 5, before: old });
  assert.equal(result.bars.length, 1);
  assert.equal(result.noMore, true);
  const recent = await feed.getBars({ symbol: 'BTC', interval: '1m', limit: 5, before: now - 100 * MIN });
  assert.equal(recent.noMore, false);
});

test('hyperliquid: a month window counts 31 days, and an unknown interval is refused', async () => {
  const fetch = fakeFetch(() => ({ body: [] }));
  const feed = hyperliquid({ fetch, timers: fakeTimers(NOW) });
  const before = 1_790_000_000_000;
  await feed.getBars({ symbol: 'BTC', interval: '1M', limit: 3, before });
  assert.equal(fetch.calls[0].body.req.startTime, before - 3 * 31 * 86_400_000);
  await rejectsWith(feed.getBars({ symbol: 'BTC', interval: '7m', limit: 3 }), /^nxaiTick: hyperliquid: no 7m candles/);
});

test('hyperliquid: live candles, with the subscription sent on open and again after a reconnect', async () => {
  const { Socket, timers, net } = live();
  const lines = fixture('hyperliquid-ws-candle-1m.jsonl');
  const { data, states, stop } = listen(hyperliquid(net), { symbol: 'BTC', interval: '1m' });
  const subscribe = JSON.stringify({ method: 'subscribe', subscription: { type: 'candle', coin: 'BTC', interval: '1m' } });
  assert.equal(Socket.last.url, 'wss://api.hyperliquid.xyz/ws');
  assert.deepEqual(Socket.last.sent, [], 'nothing is sent before the socket opens');
  Socket.last.open();
  assert.deepEqual(states, ['live']);
  assert.deepEqual(Socket.last.sent, [subscribe]);
  for (const line of lines) Socket.last.receive(line);
  assert.equal(data.length, 12, 'the subscription response is not data');
  assert.deepEqual(data[5], { time: 1797759780000, open: 46548, high: 46549, low: 46540, close: 46549, volume: 1.68245 });
  assert.deepEqual(data[6], { time: 1797759840000, open: 46549, high: 46549, low: 46549, close: 46549, volume: 0.00058 });
  assert.deepEqual(data.map((bar) => bar.time), [...Array(6).fill(1797759780000), ...Array(6).fill(1797759840000)]);

  Socket.last.drop();
  assert.deepEqual(states, ['live', 'reconnecting']);
  await timers.advance(1000);
  assert.equal(Socket.sockets.length, 2);
  Socket.last.open();
  assert.deepEqual(states, ['live', 'reconnecting', 'live']);
  assert.deepEqual(Socket.last.sent, [subscribe], 'subscribed again');

  const socket = Socket.last;
  stop();
  assert.ok(socket.closed);
  assert.equal(JSON.parse(socket.sent.at(-1)).method, 'unsubscribe');
  assert.equal(timers.pending, 0);
});

test('hyperliquid: unsubscribe before the socket opens leaves nothing behind', () => {
  const { Socket, timers, net } = live();
  const { stop } = listen(hyperliquid(net), { symbol: 'BTC', interval: '1m' });
  stop();
  assert.ok(Socket.last.closed);
  assert.deepEqual(Socket.last.sent, []);
  assert.equal(timers.pending, 0);
});

test('hyperliquid: other coins, other intervals and malformed candles are ignored', () => {
  const { Socket, net } = live();
  const { data } = listen(hyperliquid(net), { symbol: 'BTC', interval: '1m' });
  const socket = Socket.last;
  socket.open();
  const good = JSON.parse(fixture('hyperliquid-ws-candle-1m.jsonl')[1]);
  const send = (change) => socket.receive({ ...good, data: { ...good.data, ...change } });
  send({ s: 'ETH' });
  send({ i: '5m' });
  send({ c: 'abc' });
  send({ t: 'soon' });
  socket.receive({ ...good, channel: 'trades' });
  socket.receive({ channel: 'candle' });
  socket.receive({ channel: 'candle', data: null });
  socket.receive('pong text');
  socket.receive('{"channel":"pong"}');
  socket.receive('[]');
  socket.onmessage({ data: new ArrayBuffer(8) });
  assert.equal(data.length, 0);
  socket.receive(good);
  assert.equal(data.length, 1);
});

test('hyperliquid: candleBar reads a candle object', () => {
  assert.deepEqual(candleBar({ t: 5, o: '1', h: '2', l: '0.5', c: '1.5', v: '9' }), { time: 5, open: 1, high: 2, low: 0.5, close: 1.5, volume: 9 });
  assert.equal(candleBar(null), undefined);
  assert.equal(candleBar({ t: 5, o: '1', h: '2', l: '', c: '1.5', v: '9' }), undefined);
});

test('hyperliquid: resolveSymbol sets the price precision from szDecimals, and meta is fetched once', async () => {
  const fetch = fakeFetch(hlRoute());
  const feed = hyperliquid({ fetch, timers: fakeTimers(NOW) });
  const btc = await feed.resolveSymbol('BTC');
  assert.equal(btc.name, 'BTC');
  assert.equal(btc.pricePrecision, 1, '6 - 5');
  assert.equal(btc.description, 'BTC perpetual');
  assert.deepEqual(btc.baseIntervals, ['1m', '3m', '5m', '15m', '30m', '1h', '2h', '4h', '8h', '12h', '1d', '3d', '1w', '1M']);
  assert.equal((await feed.resolveSymbol('ETH')).pricePrecision, 2);
  assert.equal((await feed.resolveSymbol('ATOM')).pricePrecision, 4);
  assert.equal((await feed.resolveSymbol('MATIC')).description, 'MATIC perpetual (delisted)');
  await feed.searchSymbols('a');
  assert.equal(fetch.calls.length, 1);
  assert.deepEqual(fetch.calls[0].body, { type: 'meta' });
});

test('hyperliquid: searchSymbols matches names, in any case, and leaves out delisted coins', async () => {
  const feed = hyperliquid({ fetch: fakeFetch(hlRoute()) });
  assert.deepEqual((await feed.searchSymbols('t')).map((info) => info.name), ['BTC', 'ETH', 'ATOM'], 'MATIC is delisted');
  assert.deepEqual((await feed.searchSymbols('sol')).map((info) => info.name), ['SOL']);
  assert.deepEqual(await feed.searchSymbols('nothing'), []);
});

test('hyperliquid: a coin that is not in meta is "not found"; a failed meta is fetched again', async () => {
  const fetch = fakeFetch(hlRoute());
  await rejectsWith(hyperliquid({ fetch }).resolveSymbol('NOPE'), /^nxaiTick: hyperliquid: coin NOPE not found$/);
  let fail = true;
  const flaky = fakeFetch(() => (fail ? { status: 500, body: 'down' } : { body: fixture('hyperliquid-meta.json') }));
  const feed = hyperliquid({ fetch: flaky });
  await rejectsWith(feed.resolveSymbol('BTC'), /HTTP 500/);
  fail = false;
  assert.equal((await feed.resolveSymbol('BTC')).name, 'BTC');
  await rejectsWith(hyperliquid({ fetch: fakeFetch(() => ({ body: { nope: 1 } })) }).resolveSymbol('BTC'), /meta has no universe/);
});

test('hyperliquid: HTTP errors reject with the status and what the server said', async () => {
  const plain = fakeFetch(() => ({ status: 500, body: 'Internal server error' }));
  await rejectsWith(hyperliquid({ fetch: plain }).getBars({ symbol: 'BTC', interval: '1m', limit: 5 }), /^nxaiTick: hyperliquid: HTTP 500 from https:\/\/api\.hyperliquid\.xyz\/info: Internal server error$/);
  const json = fakeFetch(() => ({ status: 422, body: { error: 'Unknown coin' } }));
  await rejectsWith(hyperliquid({ fetch: json }).getBars({ symbol: 'BTC', interval: '1m', limit: 5 }), /^nxaiTick: hyperliquid: HTTP 422 .*: Unknown coin$/);
  const notList = fakeFetch(() => ({ body: { a: 1 } }));
  await rejectsWith(hyperliquid({ fetch: notList }).getBars({ symbol: 'BTC', interval: '1m', limit: 5 }), /candles of BTC are not a list/);
});

test('hyperliquid: the interval names map both ways', () => {
  for (const name of ['1m', '3m', '15m', '1h', '4h', '12h', '1d', '3d', '1w', '1M']) {
    assert.equal(toHyperliquidInterval(name), name);
    assert.equal(fromHyperliquidInterval(name), name);
  }
  for (const name of ['1s', '6h', '2d', '1D', 'x', '']) {
    assert.equal(toHyperliquidInterval(name), undefined, name);
    assert.equal(fromHyperliquidInterval(name), undefined, name);
  }
});

test('hyperliquid: the signal goes to fetch, and an aborted one rejects', async () => {
  const fetch = fakeFetch(hlRoute());
  const feed = hyperliquid({ fetch, timers: fakeTimers(NOW) });
  const controller = new AbortController();
  await feed.getBars({ symbol: 'BTC', interval: '1m', limit: 20, signal: controller.signal });
  assert.equal(fetch.calls[0].signal, controller.signal);
  controller.abort();
  await rejectsWith(feed.getBars({ symbol: 'BTC', interval: '1m', limit: 20, signal: controller.signal }), /aborted/);
});

// ---------------------------------------------------------------------------------------
// restWs

const SERIES_START = 1797757080000;
const series = makeBars(SERIES_START, 40);
const asRow = (bar, unit = 1) => [bar.time / unit, String(bar.open), String(bar.high), String(bar.low), String(bar.close), String(bar.volume)];
const HISTORY = 'https://x.test/k?s={symbol}&i={interval}&from={from}&to={to}&limit={limit}';

/** A server for the restWs history URL: the newest `limit` rows up to `to` (it ignores `from`), times divided by `unit`. */
function restRoute(unit = 1) {
  return (url) => {
    const q = new URL(url).searchParams;
    const to = Number(q.get('to')) * unit;
    const rows = series.filter((bar) => bar.time <= to).slice(-Number(q.get('limit')));
    return { body: rows.map((bar) => asRow(bar, unit)) };
  };
}

test('restWs: pages back to the end, filling the URL template', async () => {
  const fetch = fakeFetch(restRoute());
  const feed = restWs({ historyUrl: HISTORY, fetch, timers: fakeTimers(NOW) });
  const request = { symbol: 'BTC-USD', interval: '1m', limit: 20 };
  const first = await feed.getBars(request);
  assert.equal(fetch.calls[0].url, 'https://x.test/k?s=BTC-USD&i=1m&from=1797758250001&to=1797759450000&limit=20');
  assert.equal(first.bars.length, 20);
  assert.equal(first.noMore, false);
  assert.deepEqual(first.bars[0], series[20]);
  const second = await feed.getBars({ ...request, before: first.bars[0].time });
  assert.ok(fetch.calls[1].url.includes(`to=${first.bars[0].time - 1}&limit=20`));
  assert.deepEqual(second.bars, series.slice(0, 20));
  assert.equal(second.noMore, false);
  const third = await feed.getBars({ ...request, before: second.bars[0].time });
  assert.deepEqual(third, { bars: [], noMore: true });
  assert.ok(increasing(first.bars) && increasing(second.bars));
});

test('restWs: a short page is the end, and bars at or after before are dropped', async () => {
  const rows = series.map((bar) => asRow(bar));
  const feed = restWs({ historyUrl: HISTORY, fetch: fakeFetch(() => ({ body: rows })), timers: fakeTimers(NOW), maxLimit: 100 });
  const before = series[10].time;
  const result = await feed.getBars({ symbol: 'X', interval: '1m', limit: 100, before });
  assert.equal(result.bars.length, 10);
  assert.ok(result.bars.every((bar) => bar.time < before));
  assert.equal(result.noMore, true, '40 rows of 100');
});

test('restWs: isLastPage decides where history ends, from the body and the row count', async () => {
  const rows = series.slice(0, 10).map((bar) => asRow(bar));
  const seen = [];
  const feed = restWs({
    historyUrl: HISTORY,
    fetch: fakeFetch(() => ({ body: rows })),
    timers: fakeTimers(NOW),
    isLastPage(body, count, limit) {
      seen.push([Array.isArray(body), count, limit]);
      return false; // a server that caps its pages at 10 rows: a short page is not the end
    },
  });
  const result = await feed.getBars({ symbol: 'X', interval: '1m', limit: 100 });
  assert.equal(result.bars.length, 10);
  assert.equal(result.noMore, false);
  assert.deepEqual(seen, [[true, 10, 100]]);
  const truthy = restWs({ historyUrl: HISTORY, fetch: fakeFetch(() => ({ body: rows })), timers: fakeTimers(NOW), isLastPage: () => 1 });
  assert.equal((await truthy.getBars({ symbol: 'X', interval: '1m', limit: 10 })).noMore, false, 'only true ends history');
});

test('the feed kit exports fill and parseMessage for adapters of other exchanges', async () => {
  const kit = await import('../dist/feeds/kit.js');
  assert.equal(kit.fill('a/{symbol}/{limit}', { symbol: 'BTC USD', limit: 5 }), 'a/BTC%20USD/5');
  assert.deepEqual(kit.parseMessage('{"a":1}'), { a: 1 });
  assert.equal(kit.parseMessage('not json'), undefined);
  assert.equal(kit.parseMessage(new ArrayBuffer(2)), undefined);
  assert.equal(typeof kit.getJson, 'function');
});

test('restWs: seconds, names for fields, a rows function and rows in any order', async () => {
  const fetch = fakeFetch((url) => {
    const q = new URL(url).searchParams;
    const objects = series
      .filter((bar) => bar.time / 1000 >= Number(q.get('from')) && bar.time / 1000 <= Number(q.get('to')))
      .map((bar) => ({ ts: bar.time / 1000, o: bar.open, h: bar.high, l: bar.low, c: bar.close }))
      .reverse();
    return { body: { result: { list: objects } } };
  });
  const feed = restWs({
    historyUrl: HISTORY,
    timeUnit: 's',
    rows: (body) => body.result.list,
    fields: { time: 'ts', open: 'o', high: 'h', low: 'l', close: 'c' },
    fetch,
    timers: fakeTimers(NOW),
  });
  const result = await feed.getBars({ symbol: 'X', interval: '1m', limit: 5, before: series[10].time });
  assert.equal(fetch.calls[0].url, `https://x.test/k?s=X&i=1m&from=${series[10].time / 1000 - 300}&to=${series[10].time / 1000 - 1}&limit=5`);
  assert.deepEqual(result.bars.map((bar) => bar.time), series.slice(5, 10).map((bar) => bar.time), 'sorted, in ms');
  assert.ok(result.bars.every((bar) => bar.volume === 0));
});

test('restWs: intervalNames are used in URLs, and other intervals are refused', async () => {
  const fetch = fakeFetch(() => ({ body: [] }));
  const feed = restWs({ historyUrl: HISTORY, intervals: ['1m', '1h'], intervalNames: { '1h': '60' }, fetch, timers: fakeTimers(NOW) });
  await feed.getBars({ symbol: 'X', interval: '1h', limit: 5 });
  await feed.getBars({ symbol: 'X', interval: '1m', limit: 5 });
  assert.match(fetch.calls[0].url, /&i=60&/);
  assert.match(fetch.calls[1].url, /&i=1m&/);
  await rejectsWith(feed.getBars({ symbol: 'X', interval: '5m', limit: 5 }), /^nxaiTick: restWs: no 5m bars/);
  assert.deepEqual((await feed.resolveSymbol('X')).baseIntervals, ['1m', '1h']);
});

test('restWs: HTTP errors and bad answers reject with the label', async () => {
  const request = { symbol: 'X', interval: '1m', limit: 5 };
  const http500 = restWs({ historyUrl: HISTORY, fetch: fakeFetch(() => ({ status: 500, body: 'upstream down' })), timers: fakeTimers(NOW) });
  await rejectsWith(http500.getBars(request), /^nxaiTick: restWs: HTTP 500 from https:\/\/x\.test\/k\?s=X.*: upstream down$/);
  const http400 = restWs({ historyUrl: HISTORY, fetch: fakeFetch(() => ({ status: 400, body: { message: 'bad pair' } })), timers: fakeTimers(NOW) });
  await rejectsWith(http400.getBars(request), /HTTP 400 .*: bad pair$/);
  const object = restWs({ historyUrl: HISTORY, fetch: fakeFetch(() => ({ body: { rows: [] } })), timers: fakeTimers(NOW) });
  await rejectsWith(object.getBars(request), /is not a list of rows/);
  assert.throws(() => restWs({ fetch: fakeFetch(() => ({})) }), /historyUrl is required/);
});

test('restWs: the symbols option decides what exists', async () => {
  const feed = restWs({
    historyUrl: HISTORY,
    fetch: fakeFetch(() => ({ body: [] })),
    symbols: (symbol) => (symbol === 'GOOD' ? { description: 'A good one', pricePrecision: 3 } : undefined),
  });
  assert.deepEqual(await feed.resolveSymbol('GOOD'), { name: 'GOOD', baseIntervals: ['1m'], description: 'A good one', pricePrecision: 3 });
  await rejectsWith(feed.resolveSymbol('BAD'), /^nxaiTick: restWs: symbol BAD not found$/);
  const open = restWs({ historyUrl: HISTORY, fetch: fakeFetch(() => ({ body: [] })) });
  assert.deepEqual(await open.resolveSymbol('ANY'), { name: 'ANY', baseIntervals: ['1m'] });
});

test('restWs: the signal goes to fetch, and an aborted one rejects', async () => {
  const fetch = fakeFetch(restRoute());
  const feed = restWs({ historyUrl: HISTORY, fetch, timers: fakeTimers(NOW) });
  const controller = new AbortController();
  await feed.getBars({ symbol: 'X', interval: '1m', limit: 20, signal: controller.signal });
  assert.equal(fetch.calls[0].signal, controller.signal);
  controller.abort();
  await rejectsWith(feed.getBars({ symbol: 'X', interval: '1m', limit: 20, signal: controller.signal }), /aborted/);
});

/** The mapper for the recorded USD-M kline messages. */
const mapKline = (m) => m.k && { time: m.k.t, open: Number(m.k.o), high: Number(m.k.h), low: Number(m.k.l), close: Number(m.k.c), volume: Number(m.k.v) };

test('restWs stream: URL and subscribe message are filled in, and the mapper turns messages into bars', async () => {
  const { Socket, timers, net } = live();
  const feed = restWs({
    historyUrl: HISTORY,
    streamUrl: 'wss://x.test/ws/{symbol}@{interval}',
    subscribeMessage: '{"op":"sub","args":["{symbol}:{interval}"]}',
    intervalNames: { '1m': 'M1' },
    message: mapKline,
    fetch: fakeFetch(() => ({ body: [] })),
    ...net,
  });
  const { data, states, stop } = listen(feed, { symbol: 'BTC/USD', interval: '1m' });
  assert.equal(Socket.last.url, 'wss://x.test/ws/BTC%2FUSD@M1', 'the symbol is URL-encoded in the URL');
  Socket.last.open();
  assert.deepEqual(states, ['live']);
  assert.deepEqual(Socket.last.sent, ['{"op":"sub","args":["BTC/USD:M1"]}'], 'the message is not URL-encoded');
  for (const line of fixture('binance-usdm-ws-kline-1m.jsonl')) Socket.last.receive(line);
  assert.equal(data.length, 12);
  assert.deepEqual(data[5], { time: 1797759780000, open: 46537.3, high: 46540.8, low: 46530.6, close: 46536.9, volume: 26.395 });
  assert.deepEqual(data[6].time, 1797759840000);

  Socket.last.drop();
  assert.deepEqual(states, ['live', 'reconnecting']);
  await timers.advance(1000);
  assert.equal(Socket.sockets.length, 2);
  Socket.last.open();
  assert.deepEqual(Socket.last.sent, ['{"op":"sub","args":["BTC/USD:M1"]}'], 'subscribed again');
  assert.deepEqual(states, ['live', 'reconnecting', 'live']);
  stop();
  assert.ok(Socket.last.closed);
  assert.equal(timers.pending, 0);
});

test('restWs stream: a mapper may return several items, and without one, rows are read as bars', () => {
  const { Socket, net } = live();
  const many = restWs({ historyUrl: HISTORY, streamUrl: 'wss://x.test/ws', message: (m) => [{ time: 1, price: m.p }, { time: 2, price: m.p + 1 }], fetch: fakeFetch(() => ({})), ...net });
  const a = listen(many, { symbol: 'X', interval: '1m' });
  Socket.last.open();
  Socket.last.receive({ p: 10 });
  assert.deepEqual(a.data, [{ time: 1, price: 10 }, { time: 2, price: 11 }]);

  const plain = restWs({ historyUrl: HISTORY, streamUrl: 'wss://x.test/ws', fetch: fakeFetch(() => ({})), ...net });
  const b = listen(plain, { symbol: 'X', interval: '1m' });
  Socket.last.open();
  Socket.last.receive([1797759780000, '1', '2', '0.5', '1.5', '7']);
  assert.deepEqual(b.data, [{ time: 1797759780000, open: 1, high: 2, low: 0.5, close: 1.5, volume: 7 }]);
});

test('restWs stream: messages the mapper does not know are ignored', () => {
  const { Socket, net } = live();
  const seen = [];
  const feed = restWs({
    historyUrl: HISTORY,
    streamUrl: 'wss://x.test/ws',
    message: (m) => {
      seen.push(m);
      if (m === 5) throw new Error('mapper does not know numbers');
      return mapKline(m);
    },
    fetch: fakeFetch(() => ({})),
    ...net,
  });
  const { data } = listen(feed, { symbol: 'X', interval: '1m' });
  const socket = Socket.last;
  socket.open();
  socket.receive('not json');
  socket.receive('5');
  socket.receive('{"hello":"world"}');
  socket.receive({ k: { t: 1, o: 'abc', h: '1', l: '1', c: '1', v: '1' } });
  socket.onmessage({ data: new ArrayBuffer(4) });
  assert.equal(data.length, 0);
  assert.equal(seen.length, 3, 'the text that is not JSON and the binary message never reach the mapper');
  socket.receive(fixture('binance-usdm-ws-kline-1m.jsonl')[0]);
  assert.equal(data.length, 1);
});

test('restWs polling: asks for the newest two bars every pollMs, and reports failure once', async () => {
  const timers = fakeTimers(NOW);
  const fetch = fakeFetch(restRoute());
  const feed = restWs({ historyUrl: HISTORY, pollMs: 5000, fetch, timers });
  const { data, states, stop } = listen(feed, { symbol: 'X', interval: '1m' });
  assert.equal(fetch.calls.length, 0, 'nothing happens before the first period');
  await timers.advance(4999);
  assert.equal(fetch.calls.length, 0);
  await timers.advance(1);
  assert.equal(fetch.calls.length, 1);
  assert.match(fetch.calls[0].url, /limit=2$/);
  assert.deepEqual(data, series.slice(-2));
  assert.deepEqual(states, [], 'the first success says nothing');

  // The server fails twice, then answers again.
  let failing = true;
  const flaky = fakeFetch((url, call) => {
    if (failing) throw new Error('network down');
    return restRoute()(url, call);
  });
  const timers2 = fakeTimers(NOW);
  const second = listen(restWs({ historyUrl: HISTORY, pollMs: 5000, fetch: flaky, timers: timers2 }), { symbol: 'X', interval: '1m' });
  await timers2.advance(5000);
  assert.deepEqual(second.states, ['reconnecting']);
  await timers2.advance(5000);
  assert.deepEqual(second.states, ['reconnecting'], 'once, not on every failed poll');
  failing = false;
  await timers2.advance(5000);
  assert.deepEqual(second.states, ['reconnecting', 'live']);
  assert.equal(second.data.length, 2);
  await timers2.advance(5000);
  assert.deepEqual(second.states, ['reconnecting', 'live']);
  assert.equal(second.data.length, 4);
  second.stop();
  assert.equal(timers2.pending, 0);
  stop();
  assert.equal(timers.pending, 0);
});

test('restWs polling: the default period is the interval, between 5 s and 60 s', async () => {
  const timers = fakeTimers(NOW);
  const feed = restWs({ historyUrl: HISTORY, intervals: ['1m', '1h'], fetch: fakeFetch(() => ({ body: [] })), timers });
  listen(feed, { symbol: 'X', interval: '1h' });
  assert.deepEqual(timers.delays, [60_000]);
  const quick = fakeTimers(NOW);
  listen(restWs({ historyUrl: HISTORY, intervals: ['1s'], fetch: fakeFetch(() => ({ body: [] })), timers: quick }), { symbol: 'X', interval: '1s' });
  assert.deepEqual(quick.delays, [5000]);
});

test('restWs polling: stopping aborts the request on its way', async () => {
  const timers = fakeTimers(NOW);
  let signal;
  const fetch = fakeFetch((_url, call) => {
    signal = call.signal;
    return new Promise(() => {});
  });
  const { stop, data } = listen(restWs({ historyUrl: HISTORY, pollMs: 1000, fetch, timers }), { symbol: 'X', interval: '1m' });
  await timers.advance(1000);
  assert.equal(signal.aborted, false);
  stop();
  assert.equal(signal.aborted, true);
  assert.equal(timers.pending, 0);
  assert.equal(data.length, 0);
});

// ---------------------------------------------------------------------------------------
// UDF

const BASE = 'https://udf.test';

/** A UDF server over `series`: /config, /symbols, /history (the newest `countback` bars up to `to`). */
function udfRoute(extra) {
  return (url, call) => {
    const answer = extra?.(url, call);
    if (answer) return answer;
    const u = new URL(url);
    if (u.pathname === '/config') return { body: { supported_resolutions: ['1', '60', 'D'] } };
    if (u.pathname === '/symbols') {
      const name = u.searchParams.get('symbol');
      if (name === 'NOPE') return { body: { s: 'error', errmsg: 'unknown_symbol NOPE' } };
      return { body: { name, ticker: name, description: `${name} desc`, pricescale: 100, timezone: 'Etc/UTC', supported_resolutions: ['1', '15', '240', 'D', '1W', '1440', 'bogus'] } };
    }
    if (u.pathname === '/history') {
      // As in the UDF protocol, `countback` wins over `from`.
      const to = Number(u.searchParams.get('to'));
      const found = series.filter((bar) => bar.time / 1000 <= to).slice(-Number(u.searchParams.get('countback')));
      if (found.length === 0) return { body: { s: 'no_data' } };
      return { body: { s: 'ok', t: found.map((b) => b.time / 1000), o: found.map((b) => b.open), h: found.map((b) => b.high), l: found.map((b) => b.low), c: found.map((b) => b.close), v: found.map((b) => b.volume) } };
    }
    if (u.pathname === '/search') return { body: [{ symbol: 'AAPL', description: 'Apple' }, { symbol: 'AAL' }, { nothing: true }] };
    return { status: 404, body: {} };
  };
}

test('udf: pages back to no_data, asking in seconds with countback', async () => {
  const fetch = fakeFetch(udfRoute());
  const feed = udf({ baseUrl: BASE, fetch, timers: fakeTimers(NOW) });
  const request = { symbol: 'AAA', interval: '1m', limit: 20 };
  const first = await feed.getBars(request);
  assert.equal(fetch.calls[0].url, `${BASE}/history?symbol=AAA&resolution=1&from=${1797759450 - 1200}&to=1797759450&countback=20`);
  assert.equal(first.bars.length, 20);
  assert.deepEqual(first.bars, series.slice(20));
  assert.equal(first.noMore, false);

  const pages = [first];
  while (!pages.at(-1).noMore) pages.push(await feed.getBars({ ...request, before: pages.at(-1).bars[0]?.time }));
  assert.ok(fetch.calls[1].url.includes(`&to=${first.bars[0].time / 1000 - 1}&`));
  const all = pages.flatMap((page) => page.bars).sort((a, b) => a.time - b.time);
  assert.deepEqual(all, series);
  assert.deepEqual(pages.at(-1), { bars: [], noMore: true });
  assert.ok(pages.every((page) => increasing(page.bars)));
});

test('udf: no bar at or after before is returned, and the last page of a window keeps its order', async () => {
  const body = { s: 'ok', t: [...series.map((b) => b.time / 1000)].reverse(), o: [], h: [], l: [], c: [] };
  for (const bar of [...series].reverse()) {
    body.o.push(bar.open);
    body.h.push(bar.high);
    body.l.push(bar.low);
    body.c.push(bar.close);
  }
  const feed = udf({ baseUrl: BASE, fetch: fakeFetch(() => ({ body })), timers: fakeTimers(NOW) });
  const before = series[15].time;
  const result = await feed.getBars({ symbol: 'AAA', interval: '1m', limit: 100, before });
  assert.equal(result.bars.length, 15);
  assert.ok(result.bars.every((bar) => bar.time < before && bar.volume === 0));
  assert.ok(increasing(result.bars));
});

test('udf: no_data with nextTime makes one more request up to nextTime', async () => {
  const next = series[5].time / 1000;
  const fetch = fakeFetch(
    udfRoute((url) => {
      if (new URL(url).pathname !== '/history') return undefined;
      if (new URL(url).searchParams.get('to') === String(next)) return undefined;
      return { body: { s: 'no_data', nextTime: next } };
    }),
  );
  const feed = udf({ baseUrl: BASE, fetch, timers: fakeTimers(NOW) });
  const result = await feed.getBars({ symbol: 'AAA', interval: '1m', limit: 3, before: series[30].time });
  assert.equal(fetch.calls.length, 2);
  assert.match(fetch.calls[1].url, new RegExp(`&to=${next}&countback=3$`));
  assert.deepEqual(result.bars.map((bar) => bar.time), series.slice(3, 6).map((bar) => bar.time));
  assert.equal(result.noMore, false);
});

test('udf: a second no_data, or a nextTime that does not move back, ends the history', async () => {
  const twice = fakeFetch(() => ({ body: { s: 'no_data', nextTime: 1000 } }));
  const feed = udf({ baseUrl: BASE, fetch: twice, timers: fakeTimers(NOW) });
  assert.deepEqual(await feed.getBars({ symbol: 'AAA', interval: '1m', limit: 3, before: series[30].time }), { bars: [], noMore: true });
  assert.equal(twice.calls.length, 2, 'one follow-up and no more');
  const stuck = fakeFetch(() => ({ body: { s: 'no_data', nextTime: 4_000_000_000 } }));
  const other = udf({ baseUrl: BASE, fetch: stuck, timers: fakeTimers(NOW) });
  assert.equal((await other.getBars({ symbol: 'AAA', interval: '1m', limit: 3, before: series[30].time })).noMore, true);
  assert.equal(stuck.calls.length, 1);
});

test('udf: errors in a history answer reject with the server message', async () => {
  const request = { symbol: 'AAA', interval: '1m', limit: 3 };
  const bad = udf({ baseUrl: BASE, fetch: fakeFetch(() => ({ body: { s: 'error', errmsg: 'Symbol is closed' } })), timers: fakeTimers(NOW) });
  await rejectsWith(bad.getBars(request), /^nxaiTick: udf: history of AAA: Symbol is closed$/);
  const strange = udf({ baseUrl: BASE, fetch: fakeFetch(() => ({ body: { s: 'maybe' } })), timers: fakeTimers(NOW) });
  await rejectsWith(strange.getBars(request), /history of AAA: status "maybe"/);
  const noColumns = udf({ baseUrl: BASE, fetch: fakeFetch(() => ({ body: { s: 'ok', t: [1] } })), timers: fakeTimers(NOW) });
  await rejectsWith(noColumns.getBars(request), /has no t, o, h, l and c lists/);
  const http500 = udf({ baseUrl: BASE, fetch: fakeFetch(() => ({ status: 500, body: 'Server Error' })), timers: fakeTimers(NOW) });
  await rejectsWith(http500.getBars(request), /^nxaiTick: udf: HTTP 500 from https:\/\/udf\.test\/history\?symbol=AAA.*: Server Error$/);
  const http400 = udf({ baseUrl: BASE, fetch: fakeFetch(() => ({ status: 400, body: { errmsg: 'bad resolution' } })), timers: fakeTimers(NOW) });
  await rejectsWith(http400.getBars(request), /HTTP 400 .*: bad resolution$/);
  await rejectsWith(bad.getBars({ ...request, interval: 'x' }), /^nxaiTick: udf: no resolution for x/);
  assert.throws(() => udf({ fetch: fakeFetch(() => ({})) }), /baseUrl is required/);
});

test('udf: resolveSymbol reads the symbol and the resolutions, and /config is fetched once', async () => {
  const fetch = fakeFetch(udfRoute());
  const feed = udf({ baseUrl: `${BASE}/`, fetch, timers: fakeTimers(NOW) });
  const info = await feed.resolveSymbol('AAA');
  assert.equal(info.name, 'AAA');
  assert.equal(info.description, 'AAA desc');
  assert.equal(info.pricePrecision, 2);
  assert.equal(info.timeZone, 'Etc/UTC');
  assert.deepEqual(info.baseIntervals, ['1m', '15m', '4h', '1d', '1w', '24h'], '"bogus" is left out');
  await feed.resolveSymbol('BBB');
  assert.equal(fetch.calls.filter((call) => call.url.endsWith('/config')).length, 1);
  assert.ok(fetch.calls.some((call) => call.url === `${BASE}/symbols?symbol=BBB`));
});

test('udf: resolutions and price scale fall back to the config, and a scale that is not a power of ten is no precision', async () => {
  const fetch = fakeFetch(udfRoute((url) => (new URL(url).pathname === '/symbols' ? { body: { name: 'ZZZ', pricescale: 25 } } : undefined)));
  const info = await udf({ baseUrl: BASE, fetch }).resolveSymbol('ZZZ');
  assert.deepEqual(info.baseIntervals, ['1m', '1h', '1d']);
  assert.equal(info.pricePrecision, undefined);
  const thousand = fakeFetch(udfRoute((url) => (new URL(url).pathname === '/symbols' ? { body: { ticker: 'T', pricescale: 1000 } } : undefined)));
  const second = await udf({ baseUrl: BASE, fetch: thousand }).resolveSymbol('T');
  assert.equal(second.pricePrecision, 3);
  assert.equal(second.name, 'T');
});

test('udf: an unknown symbol is "not found" with the server message', async () => {
  const feed = udf({ baseUrl: BASE, fetch: fakeFetch(udfRoute()) });
  await rejectsWith(feed.resolveSymbol('NOPE'), /^nxaiTick: udf: symbol NOPE not found \(unknown_symbol NOPE\)$/);
});

test('udf: searchSymbols keeps the entries that have a symbol', async () => {
  const fetch = fakeFetch(udfRoute());
  const found = await udf({ baseUrl: BASE, fetch }).searchSymbols('A L');
  assert.equal(fetch.calls[0].url, `${BASE}/search?query=A%20L&limit=50`);
  assert.deepEqual(found.map((info) => info.name), ['AAPL', 'AAL']);
  assert.equal(found[0].description, 'Apple');
  const empty = await udf({ baseUrl: BASE, fetch: fakeFetch(() => ({ body: { s: 'error' } })) }).searchSymbols('x');
  assert.deepEqual(empty, []);
});

test('udf polling: the newest two bars every pollMs, failure reported once, then live', async () => {
  const timers = fakeTimers(NOW);
  let failing = false;
  const route = udfRoute();
  const fetch = fakeFetch((url, call) => {
    if (failing) throw new Error('offline');
    return route(url, call);
  });
  const { data, states, stop } = listen(udf({ baseUrl: BASE, pollMs: 5000, fetch, timers }), { symbol: 'AAA', interval: '1m' });
  await timers.advance(5000);
  assert.match(fetch.calls[0].url, /countback=2$/);
  assert.deepEqual(data, series.slice(-2));
  failing = true;
  await timers.advance(5000);
  await timers.advance(5000);
  assert.deepEqual(states, ['reconnecting']);
  failing = false;
  await timers.advance(5000);
  assert.deepEqual(states, ['reconnecting', 'live']);
  assert.equal(data.length, 4);
  stop();
  assert.equal(timers.pending, 0);
});

test('udf: the signal goes to fetch, and an aborted one rejects', async () => {
  const fetch = fakeFetch(udfRoute());
  const feed = udf({ baseUrl: BASE, fetch, timers: fakeTimers(NOW) });
  const controller = new AbortController();
  await feed.getBars({ symbol: 'AAA', interval: '1m', limit: 20, signal: controller.signal });
  assert.equal(fetch.calls[0].signal, controller.signal);
  controller.abort();
  await rejectsWith(feed.getBars({ symbol: 'AAA', interval: '1m', limit: 20, signal: controller.signal }), /aborted/);
});

test('udf: resolutions and interval names map both ways', () => {
  const pairs = [['1m', '1'], ['15m', '15'], ['1h', '60'], ['4h', '240'], ['24h', '1440'], ['30s', '30S'], ['1d', '1D'], ['3d', '3D'], ['1w', '1W'], ['1M', '1M'], ['3M', '3M']];
  for (const [name, resolution] of pairs) {
    assert.equal(toUdfResolution(name), resolution, `to ${name}`);
    assert.equal(fromUdfResolution(resolution), name, `from ${resolution}`);
  }
  assert.equal(fromUdfResolution('D'), '1d');
  assert.equal(fromUdfResolution('W'), '1w');
  assert.equal(fromUdfResolution('M'), '1M');
  assert.equal(fromUdfResolution('S'), '1s');
  assert.equal(fromUdfResolution('d'), '1d', 'case does not matter');
  assert.equal(toUdfResolution('60m'), '60');
  assert.equal(fromUdfResolution('120'), '2h');
  assert.equal(fromUdfResolution('90'), '90m');
  assert.equal(fromUdfResolution('1440'), '24h');
  assert.equal(fromUdfResolution('2880'), undefined, 'more than a day of minutes is not an interval');
  for (const garbage of ['', 'bogus', 'X', '1.5', '-5', '15 m', '0', 'DD']) assert.equal(fromUdfResolution(garbage), undefined, JSON.stringify(garbage));
  for (const garbage of ['', 'x', '0m', '1.5h', '25h']) assert.equal(toUdfResolution(garbage), undefined, JSON.stringify(garbage));
});

// ---------------------------------------------------------------------------------------
// csv

const DAY = 86_400_000;
const dailyRows = Array.from({ length: 50 }, (_, i) => [1_700_000_000_000 + i * DAY, 10 + i, 12 + i, 9 + i, 11 + i, 100 + i]);

test('csv: pages back from the end, and the first bar reached is the end', async () => {
  const feed = csv(dailyRows, { symbol: 'D' });
  const request = { symbol: 'D', interval: '1d', limit: 20 };
  const first = await feed.getBars(request);
  assert.equal(first.bars.length, 20);
  assert.deepEqual(first.bars[0], { time: dailyRows[30][0], open: 40, high: 42, low: 39, close: 41, volume: 130 });
  assert.equal(first.bars.at(-1).time, dailyRows[49][0]);
  assert.equal(first.noMore, false);
  const second = await feed.getBars({ ...request, before: first.bars[0].time });
  assert.equal(second.bars.length, 20);
  assert.equal(second.bars.at(-1).time, dailyRows[29][0]);
  assert.equal(second.noMore, false);
  const third = await feed.getBars({ ...request, before: second.bars[0].time });
  assert.equal(third.bars.length, 10);
  assert.equal(third.bars[0].time, dailyRows[0][0]);
  assert.equal(third.noMore, true);
  const all = [...third.bars, ...second.bars, ...first.bars];
  assert.equal(all.length, 50);
  assert.ok(increasing(all));
  assert.deepEqual(await feed.getBars({ ...request, before: dailyRows[0][0] }), { bars: [], noMore: true });
  assert.equal((await feed.getBars({ ...request, limit: 500 })).noMore, true);
  // A page that starts at the second bar is not the end.
  const second2 = await feed.getBars({ ...request, before: dailyRows[11][0], limit: 10 });
  assert.equal(second2.bars[0].time, dailyRows[1][0]);
  assert.equal(second2.noMore, false);
  const mid = await feed.getBars({ ...request, before: dailyRows[10][0], limit: 500 });
  assert.ok(mid.bars.every((bar) => bar.time < dailyRows[10][0]));
  assert.equal(mid.bars.length, 10);
});

test('csv: text with a header, ISO times and any column order of names', async () => {
  const text = 'Date,Volume,Close,Open,High,Low\n2024-01-03T00:00:00Z,30,3.5,3,4,2.5\n2024-01-02T00:00:00Z,20,2.5,2,3,1.5\n2024-01-01T00:00:00Z,10,1.5,1,2,0.5\n';
  const feed = csv(text, { symbol: 'X' });
  const { bars } = await feed.getBars({ symbol: 'X', interval: '1d', limit: 10 });
  assert.deepEqual(bars, [
    { time: Date.parse('2024-01-01T00:00:00Z'), open: 1, high: 2, low: 0.5, close: 1.5, volume: 10 },
    { time: Date.parse('2024-01-02T00:00:00Z'), open: 2, high: 3, low: 1.5, close: 2.5, volume: 20 },
    { time: Date.parse('2024-01-03T00:00:00Z'), open: 3, high: 4, low: 2.5, close: 3.5, volume: 30 },
  ]);
  assert.deepEqual((await feed.resolveSymbol('X')).baseIntervals, ['1d'], 'guessed from the gaps');
});

test('csv: with no header, columns 0 to 5, and times in seconds or milliseconds are told apart', async () => {
  const seconds = csv('1700000000,1,2,0.5,1.5,7\n1700000060,2,3,1.5,2.5,8\n', { symbol: 'S' });
  const a = (await seconds.getBars({ symbol: 'S', interval: '1m', limit: 5 })).bars;
  assert.deepEqual(a.map((bar) => bar.time), [1_700_000_000_000, 1_700_000_060_000]);
  assert.deepEqual(a[0], { time: 1_700_000_000_000, open: 1, high: 2, low: 0.5, close: 1.5, volume: 7 });
  assert.deepEqual((await seconds.resolveSymbol('S')).baseIntervals, ['1m']);
  const millis = csv('1700000000000,1,2,0.5,1.5,7\n1700000060000,2,3,1.5,2.5,8', { symbol: 'S' });
  assert.deepEqual((await millis.getBars({ symbol: 'S', interval: '1m', limit: 5 })).bars.map((bar) => bar.time), [1_700_000_000_000, 1_700_000_060_000]);
  const forced = csv('5,1,2,0.5,1.5,7', { symbol: 'S', timeUnit: 'ms' });
  assert.equal((await forced.getBars({ symbol: 'S', interval: '1m', limit: 5 })).bars[0].time, 5);
  const iso = csv('2024-01-01 00:00:00,1,2,0.5,1.5,7', { symbol: 'S', timeUnit: 'iso' });
  assert.equal((await iso.getBars({ symbol: 'S', interval: '1m', limit: 5 })).bars[0].time, Date.parse('2024-01-01 00:00:00'));
});

test('csv: semicolons and tabs separate fields, and quoted fields are read', async () => {
  const semi = csv('time;open;high;low;close;volume\n1700000000;1;2;0.5;1.5;7\n', { symbol: 'S' });
  assert.equal((await semi.getBars({ symbol: 'S', interval: '1m', limit: 5 })).bars[0].close, 1.5);
  const tab = csv('time\topen\thigh\tlow\tclose\n1700000000\t1\t2\t0.5\t1.5', { symbol: 'S' });
  assert.equal((await tab.getBars({ symbol: 'S', interval: '1m', limit: 5 })).bars[0].volume, 0);
  const quoted = csv('"time","open","high","low","close","volume"\n"1700000000","1","2","0.5","1.5","7"\n', { symbol: 'S' });
  assert.equal((await quoted.getBars({ symbol: 'S', interval: '1m', limit: 5 })).bars[0].volume, 7);
  const forced = csv('1700000000|1|2|0.5|1.5|7', { symbol: 'S', delimiter: '|' });
  assert.equal((await forced.getBars({ symbol: 'S', interval: '1m', limit: 5 })).bars[0].high, 2);
  assert.deepEqual(parseCsv('a,"b,c","d ""q"" e"\r\n1,2,3\n\n"x\ny",5,6'), [['a', 'b,c', 'd "q" e'], ['1', '2', '3'], ['x\ny', '5', '6']]);
  assert.deepEqual(parseCsv('a;b\n1;2'), [['a', 'b'], ['1', '2']]);
  assert.deepEqual(parseCsv(''), []);
});

test('csv: columns by index and by name', async () => {
  const text = '1700000000,1.5,2,0.5,1\n1700000060,2.5,3,1.5,2';
  const byIndex = csv(text, { symbol: 'S', columns: { time: 0, open: 4, high: 2, low: 3, close: 1 } });
  assert.deepEqual((await byIndex.getBars({ symbol: 'S', interval: '1m', limit: 1 })).bars[0], { time: 1_700_000_060_000, open: 2, high: 3, low: 1.5, close: 2.5, volume: 0 });

  const named = 'ts,px_o,px_h,px_l,px_c,qty\n1700000000,1,2,0.5,1.5,7\n';
  const byName = csv(named, { symbol: 'S', columns: { time: 'TS', open: 'px_o', high: 'px_h', low: 'px_l', close: 'px_c', volume: 'qty' } });
  assert.deepEqual((await byName.getBars({ symbol: 'S', interval: '1m', limit: 1 })).bars[0], { time: 1_700_000_000_000, open: 1, high: 2, low: 0.5, close: 1.5, volume: 7 });
  assert.throws(() => csv(named, { columns: { time: 'ts', open: 'nope', high: 'px_h', low: 'px_l', close: 'px_c' } }), /^Error: nxaiTick: csv: there is no column "nope"/);
});

test('csv: unsorted rows are sorted, duplicate times keep the last, bad rows are skipped', async () => {
  const feed = csv(
    [
      ['time', 'open', 'high', 'low', 'close', 'volume'],
      [3000, 3, 3, 3, 3, 3],
      [1000, 1, 1, 1, 1, 1],
      [2000, 2, 2, 2, 2, 2],
      [1000, 9, 9, 9, 9, 9],
      [4000, 'n/a', 4, 4, 4, 4],
      'not a row',
      [5000, 5, 5, 5, 5, ''],
    ],
    { symbol: 'S', timeUnit: 'ms', interval: '1s' },
  );
  const { bars } = await feed.getBars({ symbol: 'S', interval: '1s', limit: 10 });
  assert.deepEqual(bars.map((bar) => [bar.time, bar.close, bar.volume]), [[1000, 9, 9], [2000, 2, 2], [3000, 3, 3], [5000, 5, 0]]);
});

test('csv: the interval comes from the option, or from the middle gap of the bars', async () => {
  const hourly = Array.from({ length: 10 }, (_, i) => [1_700_000_000_000 + i * 3_600_000, 1, 2, 0.5, 1.5, 1]);
  assert.deepEqual((await csv(hourly, { symbol: 'S' }).resolveSymbol('S')).baseIntervals, ['1h']);
  assert.deepEqual((await csv(hourly, { symbol: 'S', interval: '4h' }).resolveSymbol('S')).baseIntervals, ['4h']);
  assert.deepEqual((await csv(hourly.slice(0, 1), { symbol: 'S' }).resolveSymbol('S')).baseIntervals, ['1d'], 'one bar: the default');
  const gappy = [...hourly.slice(0, 5), [1_800_000_000_000, 1, 2, 0.5, 1.5, 1]];
  assert.deepEqual((await csv(gappy, { symbol: 'S' }).resolveSymbol('S')).baseIntervals, ['1h'], 'one long gap does not matter');
});

test('csv: resolveSymbol returns the options, and another name is "not found"', async () => {
  const feed = csv(dailyRows, { symbol: 'D', description: 'Daily test', pricePrecision: 2 });
  assert.deepEqual(await feed.resolveSymbol('D'), { name: 'D', description: 'Daily test', pricePrecision: 2, baseIntervals: ['1d'] });
  await rejectsWith(feed.resolveSymbol('OTHER'), /^nxaiTick: csv: symbol OTHER not found: this feed has only D$/);
  await rejectsWith(feed.getBars({ symbol: 'OTHER', interval: '1d', limit: 5 }), /^nxaiTick: csv: symbol OTHER not found/);
  assert.equal((await csv(dailyRows).resolveSymbol('CSV')).name, 'CSV', 'the default name');
  assert.deepEqual((await feed.searchSymbols('d')).map((info) => info.name), ['D']);
  assert.deepEqual(await feed.searchSymbols('zzz'), []);
  assert.throws(() => csv(42), /neither CSV text nor a list of rows/);
});

test('csv: subscribe says the feed has ended and sends no data', () => {
  const feed = csv(dailyRows);
  const { data, states, stop } = listen(feed, { symbol: 'CSV', interval: '1d' });
  assert.deepEqual(states, ['ended']);
  assert.deepEqual(data, []);
  assert.equal(typeof stop, 'function');
  stop();
  assert.deepEqual(data, []);
});

test('csv: intervalOfGap names the interval of a gap', () => {
  assert.equal(intervalOfGap(1000), '1s');
  assert.equal(intervalOfGap(60_000), '1m');
  assert.equal(intervalOfGap(300_000), '5m');
  assert.equal(intervalOfGap(3_600_000), '1h');
  assert.equal(intervalOfGap(14_400_000), '4h');
  assert.equal(intervalOfGap(DAY), '1d');
  assert.equal(intervalOfGap(3 * DAY), '3d');
  assert.equal(intervalOfGap(7 * DAY), '1w');
  assert.equal(intervalOfGap(14 * DAY), '2w');
  assert.equal(intervalOfGap(28 * DAY), '1M');
  assert.equal(intervalOfGap(30 * DAY), '1M');
  assert.equal(intervalOfGap(31 * DAY), '1M');
  assert.equal(intervalOfGap(1500), undefined);
  assert.equal(intervalOfGap(0), undefined);
  assert.equal(intervalOfGap(-60_000), undefined);
  assert.equal(intervalOfGap(Number.NaN), undefined);
});

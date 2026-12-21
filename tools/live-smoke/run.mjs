// Shared by the live smoke scripts: drives the real FeedController and an adapter against a
// recording fake engine for a number of seconds, then checks the result against the
// exchange's own REST history. Plain Node 22: global fetch and WebSocket.
//
// The fake engine keeps the base series the way the core does: SetBars replaces it,
// UpdateBars replaces the last bar or appends, PrependBars adds older bars, and anything
// out of order is counted as rejected.

import { FeedController } from '../../packages/tick/dist/feeds/kit.js';
import { intervalMs, parseInterval } from '../../packages/tick/dist/interval.js';

/** Command-line options: `--seconds 60 --symbol X --interval 1m --pages 3 --drop-at 30`. */
export function args(defaults) {
  const out = { seconds: 60, interval: '1m', pages: 3, ...defaults };
  const argv = process.argv.slice(2);
  for (let i = 0; i < argv.length; i += 2) {
    const key = argv[i].replace(/^--/, '').replace(/-(\w)/g, (_, c) => c.toUpperCase());
    out[key] = Number.isNaN(Number(argv[i + 1])) ? argv[i + 1] : Number(argv[i + 1]);
  }
  out.dropAt ??= Math.floor(out.seconds / 2);
  return out;
}

/** A WebSocket class that remembers its instances, so the run can cut one connection. */
export function trackedWebSocket() {
  const sockets = [];
  class Tracked extends WebSocket {
    constructor(url) {
      super(url);
      sockets.push(this);
    }
  }
  return { Tracked, sockets };
}

function recordingEngine() {
  const series = new Map(); // time → bar
  let first;
  let last;
  const counts = { setBars: 0, updates: 0, opened: 0, prepends: 0, prepended: 0, rejected: 0, noMore: 0, states: [] };
  const rows = (bars) => bars.map((bar) => ({ ...bar }));
  return {
    series,
    counts,
    sink: {
      setSymbol() {},
      setTimeZone() {},
      setInterval() {},
      setBars(bars) {
        counts.setBars++;
        series.clear();
        for (const bar of rows(bars)) series.set(bar.time, bar);
        first = bars[0]?.time;
        last = bars.at(-1)?.time;
      },
      updateBars(bars) {
        counts.updates++;
        if (bars.length === 0) return;
        if (last !== undefined && bars[0].time < last) {
          counts.rejected++;
          return;
        }
        for (const bar of rows(bars)) {
          if (last === undefined || bar.time > last) counts.opened++;
          series.set(bar.time, bar);
          last = bar.time;
          first ??= bar.time;
        }
      },
      prependBars(bars, noMore) {
        counts.prepends++;
        if (noMore) counts.noMore++;
        if (bars.length === 0) return;
        if (first !== undefined && bars.at(-1).time >= first) {
          counts.rejected++;
          return;
        }
        for (const bar of rows(bars)) series.set(bar.time, bar);
        counts.prepended += bars.length;
        first = bars[0].time;
      },
      tick() {
        throw new Error('this smoke run expects bars, not ticks');
      },
      setFeedState(state) {
        counts.states.push(['live', 'stale', 'reconnecting', 'ended'][state]);
      },
    },
  };
}

const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

/**
 * Runs one smoke test and prints its numbers. `feed` is the adapter; `sockets` the list of
 * its WebSocket instances, of which one is cut at `dropAt` seconds to force a reconnect.
 */
export async function runSmoke({ name, feed, sockets, symbol, interval, seconds, pages, dropAt }) {
  const engine = recordingEngine();
  const errors = [];
  const controller = new FeedController({
    feed,
    sink: engine.sink,
    timers: { setTimeout, clearTimeout, now: Date.now },
    onError: (error) => errors.push(error.message),
    initialBars: 500,
    pageBars: 500,
  });
  const started = Date.now();
  console.log(`${name}: ${symbol} ${interval} for ${seconds} s (one connection cut at ${dropAt} s, ${pages} older pages)`);
  await controller.load(symbol, interval);
  const loadedIn = Date.now() - started;
  const initial = engine.series.size;

  // The core asks for older history as the user scrolls back; here it asks `pages` times.
  for (let page = 0; page < pages; page++) await controller.needHistory(Math.min(...engine.series.keys()), 500);

  let dropped = false;
  while (Date.now() - started < seconds * 1000) {
    await sleep(250);
    if (!dropped && Date.now() - started >= dropAt * 1000) {
      dropped = true;
      // Cut the connection without telling the adapter: it sees a close it did not ask for.
      sockets.at(-1)?.close();
    }
  }
  // Let a gap fill that is still on its way finish, then stop.
  for (let wait = 0; wait < 40 && engine.counts.states.at(-1) !== 'live'; wait++) await sleep(250);
  controller.stop();
  const stoppedAt = Date.now();

  // Compare with the exchange's own REST history over the same range, closed candles only.
  const ms = intervalMs(parseInterval(interval));
  const times = [...engine.series.keys()].sort((a, b) => a - b);
  const from = times[0];
  // Candles that had closed a few seconds before the stop, so their last update had come.
  const lastClosed = Math.floor((stoppedAt - 5000) / ms) * ms - ms;
  const reference = new Map();
  let before = lastClosed + ms;
  while (before > from) {
    const page = await feed.getBars({ symbol, interval, before, limit: 500 });
    for (const bar of page.bars) if (bar.time >= from) reference.set(bar.time, bar);
    if (page.bars.length === 0 || page.noMore) break;
    before = page.bars[0].time;
  }
  let missing = 0;
  let extra = 0;
  let differ = 0;
  const differences = [];
  let duplicates = 0;
  for (let i = 1; i < times.length; i++) if (times[i] === times[i - 1]) duplicates++;
  for (const [time, bar] of reference) {
    if (time > lastClosed) continue;
    const mine = engine.series.get(time);
    if (!mine) missing++;
    else if (['open', 'high', 'low', 'close'].some((field) => mine[field] !== bar[field]) || Math.abs(mine.volume - bar.volume) > 1e-9 * Math.max(1, bar.volume)) {
      differ++;
      const fields = ['open', 'high', 'low', 'close', 'volume'].filter((field) => mine[field] !== bar[field]);
      differences.push(`${new Date(time).toISOString()} ${fields.map((field) => `${field} ${mine[field]} vs ${bar[field]}`).join(', ')}`);
    }
  }
  for (const time of times) if (time <= lastClosed && !reference.has(time)) extra++;
  // Gaps inside the series itself: consecutive bars more than one interval apart.
  let holes = 0;
  for (let i = 1; i < times.length; i++) if (times[i] - times[i - 1] !== ms) holes++;

  const { stats } = controller;
  console.log(`  first page loaded in ${loadedIn} ms: ${initial} bars`);
  console.log(`  bars loaded:            ${engine.series.size} (${initial} first page + ${engine.counts.prepended} older + ${engine.counts.opened} opened live)`);
  console.log(`  pages fetched:          ${stats.pages} (first page, ${pages} older, gap fills)`);
  console.log(`  live messages:          ${stats.liveMessages}`);
  console.log(`  candles opened live:    ${engine.counts.opened}`);
  console.log(`  reconnects:             ${stats.reconnects} (gap fills ${stats.gapFills})`);
  console.log(`  feed states sent:       ${engine.counts.states.join(' → ')}`);
  console.log(`  rejected by the engine: ${engine.counts.rejected}; live data dropped as older: ${stats.dropped}`);
  console.log(`  against REST (${reference.size} closed candles from ${new Date(from).toISOString()}):`);
  console.log(`    missing ${missing}, extra ${extra}, values differ ${differ}, duplicates ${duplicates}, holes in the series ${holes}`);
  for (const line of differences.slice(0, 5)) console.log(`    differs: ${line} (live vs REST)`);
  console.log(`  errors: ${errors.length === 0 ? 'none' : errors.join('; ')}`);
  return { missing, extra, differ, duplicates, holes, errors };
}

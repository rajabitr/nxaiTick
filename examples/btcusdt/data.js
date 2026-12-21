// Where the bars come from: Binance's public market data, or the recordings beside this page.
// Both go through `tap`, which keeps a copy of every bar the chart is given, so that the page
// can look up the bars the detector worked on (times, highs and lows of its pivots).

/** The intervals of the page, and their length in milliseconds. */
export const INTERVALS = ['15m', '1h', '4h', '1d'];
export const INTERVAL_MS = { '15m': 900_000, '1h': 3_600_000, '4h': 14_400_000, '1d': 86_400_000 };

const here = (path) => new URL(path, import.meta.url).href;
/** The recording of an interval: closed BTCUSDT klines, `[time, open, high, low, close, volume]`. */
export const recordingUrl = (interval) => here(`./data/btcusdt-${interval}.json`);

/** A row of a recording, or of Binance's klines (strings), as a bar. */
export const barOf = ([time, open, high, low, close, volume]) => ({ time, open: +open, high: +high, low: +low, close: +close, volume: +volume });

/**
 * A feed of the recordings: BTCUSDT only, the four intervals of the page, no live data.
 * `load(interval)` returns the bars of a recording; a browser page passes one that fetches.
 */
export function recordedFeed(load = async (interval) => (await (await fetch(recordingUrl(interval))).json()).map(barOf)) {
  const cache = new Map();
  const bars = (interval) => {
    if (!cache.has(interval)) cache.set(interval, load(interval));
    return cache.get(interval);
  };
  const info = { name: 'BTCUSDT', description: 'Bitcoin / TetherUS · recorded from Binance', baseIntervals: INTERVALS, pricePrecision: 2 };
  return {
    resolveSymbol: async (name) => {
      if (name !== 'BTCUSDT') throw new Error(`only BTCUSDT is recorded, not ${name}`);
      return info;
    },
    getBars: async ({ interval, before, limit }) => {
      const all = await bars(interval);
      const older = before === undefined ? all : all.filter((bar) => bar.time < before);
      return { bars: older.slice(-limit), noMore: older.length <= limit };
    },
    subscribe: () => () => undefined,
    searchSymbols: async (text) => ('BTCUSDT'.includes(text.toUpperCase()) ? [info] : []),
  };
}

/**
 * Wraps a feed and keeps the bars it hands to the chart, by symbol and interval, live updates
 * included. `bars(symbol, interval)` is that series, oldest first. `loaded(symbol, interval)`
 * resolves when the newest page of that series has arrived.
 */
export function tap(feed) {
  const series = new Map(); // `${symbol} ${interval}` → Map(time → bar)
  const waiters = new Map();
  const key = (symbol, interval) => `${symbol} ${interval}`;
  const keep = (k, bars) => {
    if (!series.has(k)) series.set(k, new Map());
    const map = series.get(k);
    for (const bar of bars) map.set(bar.time, { time: bar.time, open: bar.open, high: bar.high, low: bar.low, close: bar.close, volume: bar.volume ?? 0 });
  };
  const settle = (k) => {
    for (const resolve of waiters.get(k) ?? []) resolve();
    waiters.delete(k);
  };
  const wrapped = {
    resolveSymbol: (symbol) => feed.resolveSymbol(symbol),
    getBars: async (request) => {
      const result = await feed.getBars(request);
      const k = key(request.symbol, request.interval);
      if (request.before === undefined) series.delete(k); // a fresh load replaces the series
      keep(k, result.bars);
      if (request.before === undefined) settle(k);
      return result;
    },
    subscribe: (request, onData, onState) =>
      feed.subscribe(
        request,
        (data) => {
          if ('open' in data) keep(key(request.symbol, request.interval), [data]);
          onData(data);
        },
        onState,
      ),
  };
  if (feed.searchSymbols) wrapped.searchSymbols = (query) => feed.searchSymbols(query);
  return {
    feed: wrapped,
    bars(symbol, interval) {
      const map = series.get(key(symbol, interval));
      return map ? [...map.values()].sort((a, b) => a.time - b.time) : [];
    },
    /** Drops a series, so that `loaded` waits for the next fresh load of it. */
    forget(symbol, interval) {
      series.delete(key(symbol, interval));
    },
    loaded(symbol, interval) {
      const k = key(symbol, interval);
      if (series.has(k)) return Promise.resolve();
      return new Promise((resolve) => waiters.set(k, [...(waiters.get(k) ?? []), resolve]));
    },
  };
}

/** Whether Binance's public market data answers within `ms`. */
export async function binanceReachable(ms = 5000) {
  const controller = new AbortController();
  const timer = setTimeout(() => controller.abort(), ms);
  try {
    const response = await fetch('https://data-api.binance.vision/api/v3/klines?symbol=BTCUSDT&interval=1d&limit=1', { signal: controller.signal });
    if (!response.ok) return `HTTP ${response.status}`;
    await response.json();
    return true;
  } catch (error) {
    return error.name === 'AbortError' ? `no answer in ${ms / 1000} s` : error.message;
  } finally {
    clearTimeout(timer);
  }
}

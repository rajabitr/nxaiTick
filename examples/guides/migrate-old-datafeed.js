// A made-up datafeed in the callback style, standing in for the one your application has. It
// serves 2,000 hourly bars of an imaginary symbol, up to 10 January 2026, from memory, and has
// no live data.
const HOUR = 3_600_000;
const END = Date.UTC(2026, 0, 10);
const series = Array.from({ length: 2000 }, (_, i) => {
  const open = 50 + 10 * Math.sin(i / 60) + 2 * Math.sin(i / 7);
  const close = 50 + 10 * Math.sin((i + 1) / 60) + 2 * Math.sin((i + 1) / 7);
  return { time: END - (2000 - i) * HOUR, open, high: Math.max(open, close) + 0.4, low: Math.min(open, close) - 0.4, close, volume: 100 + (i % 50) };
});

export const oldDatafeed = {
  resolveSymbol(name, onResolved) {
    setTimeout(() => onResolved({ name, description: 'An imaginary symbol', pricescale: 100, timezone: 'Etc/UTC' }), 0);
  },
  // The bars of the range, or at least the `countBack` bars before its end.
  getBars(symbolInfo, resolution, { from, to, countBack }, onResult) {
    const before = series.filter((bar) => bar.time < to * 1000);
    const inRange = before.filter((bar) => bar.time >= from * 1000);
    const bars = inRange.length >= countBack ? inRange : before.slice(-countBack);
    setTimeout(() => onResult(bars, { noData: bars.length === 0 }), 0);
  },
  subscribeBars() {},
  unsubscribeBars() {},
};

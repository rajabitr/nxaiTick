// Made-up bars in a rising channel, so that the detector has something to find. The same bars on every run.
export function channelBars(count = 300, stepMs = 3_600_000, endMs = Date.UTC(2026, 0, 10)) {
  let seed = 12345;
  const random = () => (seed = (seed * 16807) % 2147483647) / 2147483647 - 0.5;
  const first = Math.floor(endMs / stepMs) * stepMs - (count - 1) * stepMs;
  let close = 100;
  return Array.from({ length: count }, (_, i) => {
    const open = close;
    const target = 100 + i * 0.12 + 6 * Math.sin(i / 7);
    close = open + (target - open) * 0.5 + random() * 1.2;
    const high = Math.max(open, close) + Math.abs(random()) * 1.2;
    const low = Math.min(open, close) - Math.abs(random()) * 1.2;
    return { time: first + i * stepMs, open, high, low, close, volume: 1000 + Math.abs(random()) * 800 };
  });
}

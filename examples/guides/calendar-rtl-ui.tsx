import { mountTerminal } from '@nxai/tick-ui';

const bars = Array.from({ length: 500 }, (_, i) => {
  const open = 100 + 10 * Math.sin(i / 40), close = open + 3 * Math.sin(i * 1.7);
  return { time: Date.UTC(2026, 0, 1) + i * 3_600_000, open, high: Math.max(open, close) + 1, low: Math.min(open, close) - 1, close, volume: 1000 };
});

mountTerminal(document.getElementById('app')!, {
  data: bars,
  locale: 'fa',               // Persian texts, and the chrome laid out right to left
  digits: 'native',           // ۰۱۲۳۴۵۶۷۸۹ in the chrome
  calendar: 'jalali',         // the chart's dates are not set by the locale: say so
  priceAxis: 'left',          // so is the side of the price axis
  timeZone: 'Asia/Tehran',
});

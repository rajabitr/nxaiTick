import { mountTerminal } from '@nxai/tick-ui';

const bars = Array.from({ length: 500 }, (_, i) => {
  const open = 100 + 10 * Math.sin(i / 40), close = open + 3 * Math.sin(i * 1.7);
  return { time: Date.UTC(2026, 0, 1) + i * 3_600_000, open, high: Math.max(open, close) + 1, low: Math.min(open, close) - 1, close, volume: 1000 };
});

// A page with <div id="app" style="height: 100vh"></div>.
const terminal = mountTerminal(document.getElementById('app')!, { data: bars, theme: 'dark', layout: '1' });
terminal.charts[0].on('range', ({ firstIndex, lastIndex }) => console.log('bars in view', firstIndex, lastIndex));

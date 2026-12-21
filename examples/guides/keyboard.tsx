import { createChart } from '@nxai/tick';
import { Session, installShortcuts } from '@nxai/tick-ui';

const bars = Array.from({ length: 500 }, (_, i) => {
  const c = 100 + 10 * Math.sin(i / 40);
  return { time: Date.UTC(2026, 0, 1) + i * 3_600_000, open: c - 1, high: c + 2, low: c - 2, close: c + 1, volume: 1000 };
});
const chart = createChart(document.getElementById('chart')!);
chart.setData(bars, { interval: '1h' });
const session = new Session(chart);
// What mountTerminal does for you: Alt+T arms the trend line, Cmd/Ctrl+Z undoes, Delete removes the selection.
const stop = installShortcuts(document.getElementById('app')!, session, { document: true });
window.addEventListener('pagehide', stop);   // later, when the screen goes away

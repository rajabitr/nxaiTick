import { mountTerminal } from '@nxai/tick-ui';

const bars = Array.from({ length: 500 }, (_, i) => {
  const c = 100 + 10 * Math.sin(i / 40);
  return { time: Date.UTC(2026, 0, 1) + i * 3_600_000, open: c - 1, high: c + 2, low: c - 2, close: c + 1, volume: 1000 };
});
const app = document.getElementById('app')!;
// The chrome reads CSS custom properties; set them on the container or on :root.
app.style.setProperty('--nxt-ui-accent', '#f59e0b');
app.style.setProperty('--nxt-ui-accent-soft', 'rgba(245, 158, 11, 0.16)');
app.style.setProperty('--nxt-ui-radius', '2px');
const terminal = mountTerminal(app, { data: bars, theme: 'dark' });
terminal.session.setTheme('light');                    // the chrome and every chart
terminal.charts[0].setStyle({ up: '#f59e0b', down: '#6366f1' }); // the candles are the chart's, not the chrome's

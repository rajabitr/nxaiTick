import { createChart } from '@nxai/tick';
import { Session } from '@nxai/tick-ui'; // importing the package defines <nxt-toolbar> and <nxt-top-bar>

const bars = Array.from({ length: 500 }, (_, i) => {
  const c = 100 + 10 * Math.sin(i / 40);
  return { time: Date.UTC(2026, 0, 1) + i * 3_600_000, open: c - 1, high: c + 2, low: c - 2, close: c + 1, volume: 1000 };
});
const chart = createChart(document.getElementById('chart')!);
chart.setData(bars, { interval: '1h' });
const session = new Session(chart);       // what the elements share: the chart, the tool, favourites, magnet
const toolbar = document.createElement('nxt-toolbar');
toolbar.session = session;                // or: toolbar.chart = chart, and the element makes its own session
document.getElementById('side')!.append(toolbar);
session.setMagnet('weak');                // the magnet button shows it
session.on('change', (kind) => kind === 'tool' && console.log('tool', session.state().tool));

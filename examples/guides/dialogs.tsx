import { createChart } from '@nxai/tick';
import { Session, openIndicatorDialog, openSettingsDialog } from '@nxai/tick-ui';

const bars = Array.from({ length: 500 }, (_, i) => {
  const c = 100 + 10 * Math.sin(i / 40);
  return { time: Date.UTC(2026, 0, 1) + i * 3_600_000, open: c - 1, high: c + 2, low: c - 2, close: c + 1, volume: 1000 };
});
const chart = createChart(document.getElementById('chart')!);
chart.setData(bars, { interval: '1h' });
const session = new Session(chart);       // dialogs go in the page's body unless session.root is set
document.getElementById('add')!.onclick = () => openIndicatorDialog(session);
document.getElementById('settings')!.onclick = () => openSettingsDialog(session);
const first = () => session.state().indicators[0];   // the first indicator the dialog added
document.getElementById('edit')!.onclick = () => first() && openIndicatorDialog(session, first());

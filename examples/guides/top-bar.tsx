import { binance } from '@nxai/tick/feeds/binance';
import { createChart } from '@nxai/tick';
import { Session } from '@nxai/tick-ui';

const feed = binance();
const chart = createChart(document.getElementById('chart')!, { feed, symbol: 'BTCUSDT', interval: '1h' });
const session = new Session([], { theme: 'dark' });
session.add(chart, { symbol: 'BTCUSDT', interval: '1h' });   // what the symbol field and interval button show
const bar = document.createElement('nxt-top-bar');
// search: results with a name and maybe a description; layouts [] hides the layout menu (one chart)
Object.assign(bar, { session, search: (q: string) => feed.searchSymbols!(q), intervals: ['1m', '15m', '1h', '4h', '1d'], layouts: [] });
bar.addEventListener('nxt-action', (event) => {
  if ((event as CustomEvent).detail.action === 'screenshot') (event.preventDefault(), chart.screenshot().then((b) => console.log(b.size)));
});
document.getElementById('top')!.append(bar);

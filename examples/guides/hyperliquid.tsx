import { createChart } from '@nxai/tick';
import { hyperliquid } from '@nxai/tick/feeds/hyperliquid';

const chart = createChart(document.getElementById('chart')!, {
  feed: hyperliquid(),
  symbol: 'BTC',
  interval: '1h',
});
chart.on('feedState', (state) => console.log('Hyperliquid feed:', state));

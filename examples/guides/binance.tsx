import { createChart } from '@nxai/tick';
import { binance } from '@nxai/tick/feeds/binance';

const chart = createChart(document.getElementById('chart')!, {
  feed: binance(),
  symbol: 'BTCUSDT',
  interval: '15m',
});
chart.on('feedState', (state) => console.log('Binance feed:', state));

import { createChart } from '@nxai/tick';
import { restWs } from '@nxai/tick/feeds/restws';

const feed = restWs({
  historyUrl: 'https://api.example.com/candles?symbol={symbol}&interval={interval}&to={to}&limit={limit}',
  streamUrl: 'wss://stream.example.com/{symbol}/{interval}',
  intervals: ['1m', '5m', '1h'],
  fields: { time: 't', open: 'o', high: 'h', low: 'l', close: 'c', volume: 'v' },
  rows: (body) => (body as { candles: unknown[] }).candles,
});
createChart(document.getElementById('chart')!, { feed, symbol: 'BTC-USD', interval: '5m' });

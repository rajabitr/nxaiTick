import { createChart } from '@nxai/tick';
import { udf } from '@nxai/tick/feeds/udf';

createChart(document.getElementById('chart')!, {
  feed: udf({ baseUrl: 'https://udf.example.com' }),
  symbol: 'AAPL',
  interval: '1d',
});

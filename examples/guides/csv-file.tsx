import { createChart } from '@nxai/tick';
import { csv } from '@nxai/tick/feeds/csv';

const text = await (await fetch('/data/btc-daily.csv')).text();
createChart(document.getElementById('chart')!, {
  feed: csv(text, { symbol: 'BTC' }),
  symbol: 'BTC',
  interval: '1d',
});

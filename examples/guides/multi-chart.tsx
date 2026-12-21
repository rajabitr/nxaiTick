import { binance } from '@nxai/tick/feeds/binance';
import { mountLayout } from '@nxai/tick-ui';

const layout = mountLayout(document.getElementById('grid')!, {
  feed: binance(),
  interval: '1h',
  layout: '2h',
  link: { crosshair: true, time: true, interval: true, symbol: false },
  charts: [{ symbol: 'BTCUSDT' }, { symbol: 'ETHUSDT' }],   // options of the chart at each index
});

layout.setLayout('4');                                 // a 2 × 2 grid: the two new charts copy the active one
layout.setLink({ time: false });                       // stop following each other's times
layout.screenshot({ scale: 1 }).then((blob) => console.log('one picture of', layout.charts.length, 'charts,', blob.size, 'bytes'));
layout.session.setActive(layout.charts[1]);            // what the top bar and the toolbar act on

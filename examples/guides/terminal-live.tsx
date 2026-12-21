import { binance } from '@nxai/tick/feeds/binance';
import { mountTerminal } from '@nxai/tick-ui';

const feed = binance();
const terminal = mountTerminal(document.getElementById('app')!, {
  feed,                                   // data, and the symbol search of the top bar (feed.searchSymbols)
  symbol: 'BTCUSDT',
  interval: '1h',
  intervals: ['1m', '5m', '15m', '1h', '4h', '1d'], // the interval menu; custom ones can still be typed
  layout: '2h',                           // two charts side by side
  link: { symbol: true, interval: true, crosshair: true, time: false },
  objectTree: true,                       // open the object tree at first
  locale: 'en',
});

terminal.session.on('toast', (message) => console.log('the chrome says:', message));
window.addEventListener('beforeunload', () => terminal.destroy());

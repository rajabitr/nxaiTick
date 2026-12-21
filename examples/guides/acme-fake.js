// Acme's answers, made up, so that acme-adapter.js can run with no network.
import { bars, fakeNetwork } from './fake-network.js';

const STEP = { M1: 60_000, M5: 300_000, H1: 3_600_000, D: 86_400_000 };

export function fakeAcme() {
  const now = Date.now();
  return fakeNetwork({
    http: (url) => {
      if (url.includes('/v1/instruments/')) {
        return { symbol: 'EURUSD', display: 'Euro / US dollar', digits: 5, granularities: ['M1', 'M5', 'H1', 'D'], dayStartHour: 17 };
      }
      const query = new URL(url).searchParams;
      const end = query.has('endTime') ? Number(query.get('endTime')) * 1000 : now;
      const list = bars(end, STEP[query.get('granularity')], Number(query.get('count')));
      return { hasMore: true, candles: list.map((b) => ({ ts: b.time / 1000, o: b.open, h: b.high, l: b.low, c: b.close, v: b.volume })) };
    },
    stream: () => [
      { type: 'candle', symbol: 'EURUSD', granularity: 'M5', ts: (Math.floor(now / 300_000) + 1) * 300, o: 103, h: 106, l: 102, c: 105, v: 40 },
    ],
  });
}

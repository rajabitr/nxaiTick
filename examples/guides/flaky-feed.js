// A feed that acts out a lost connection, with no network. The exchange has 400 bars in all.
import { bars } from './fake-network.js';

const store = bars(Date.UTC(2026, 0, 1), 60_000, 400);
const later = async (n) => { for (let i = 0; i < n; i++) await null; }; // lets the chart finish loading

export function flakyFeed() {
  let known = 300; // how many of the bars the exchange has made known so far
  return {
    resolveSymbol: async (name) => ({ name, baseIntervals: ['1m'] }),
    getBars: async ({ before = Infinity, limit }) => ({ bars: store.slice(0, known).filter((b) => b.time < before).slice(-limit), noMore: false }),
    subscribe: (request, onData, onState) => {
      later(30)
        .then(() => { onState('reconnecting'); known = 380; return later(30); }) // 80 bars appear while we are away
        .then(() => { onState('live'); return later(60); })
        .then(() => onState('ended'));
      return () => {};
    },
  };
}

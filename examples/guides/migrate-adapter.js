// Wraps a callback-style datafeed (resolveSymbol, getBars, subscribeBars, unsubscribeBars) in the
// four functions of a nxaiTick feed. `resolutions` maps each chart interval you serve to the
// resolution string your datafeed understands.
// In your own project, import from '@nxai/tick'. This path is the one inside a clone.
import { intervalMs, parseInterval } from '../../packages/tick/dist/index.js';

export function fromCallbackDatafeed(old, { resolutions }) {
  const symbols = new Map();
  const info = (symbol) => {
    if (!symbols.has(symbol)) {
      symbols.set(symbol, new Promise((resolve, reject) => old.resolveSymbol(symbol, resolve, (reason) => reject(new Error(String(reason))))));
    }
    return symbols.get(symbol);
  };
  let nextId = 1;

  return {
    async resolveSymbol(symbol) {
      const found = await info(symbol);
      return {
        name: found.name,
        description: found.description,
        // A price scale of 100 means two decimals.
        pricePrecision: Math.round(Math.log10(found.pricescale ?? 100)),
        baseIntervals: Object.keys(resolutions),
      };
    },

    // The chart asks for `limit` bars before a time; the old call takes a range in seconds.
    async getBars({ symbol, interval: name, before, limit }) {
      const found = await info(symbol);
      const step = intervalMs(parseInterval(name));
      const to = Math.floor((before ?? Date.now() + step) / 1000);
      const from = to - Math.ceil((limit * step) / 1000);
      const period = { from, to, countBack: limit, firstDataRequest: before === undefined };
      return new Promise((resolve, reject) =>
        old.getBars(
          found,
          resolutions[name],
          period,
          (bars, meta) => resolve({ bars: bars.slice(-limit), noMore: Boolean(meta?.noData) && bars.length === 0 }),
          (reason) => reject(new Error(String(reason))),
        ),
      );
    },

    // Each update of the current bar goes to the chart as it is: bars there are in milliseconds too.
    subscribe({ symbol, interval: name }, onData) {
      const id = `nxaitick-${nextId++}`;
      let state = 'starting';
      info(symbol).then((found) => {
        if (state !== 'starting') return;
        state = 'on';
        old.subscribeBars(found, resolutions[name], (bar) => onData(bar), id, () => {});
      });
      return () => {
        if (state === 'on') old.unsubscribeBars(id);
        state = 'off';
      };
    },
  };
}

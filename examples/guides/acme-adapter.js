// An adapter for Acme, an imaginary broker with a REST API for candles and a WebSocket for live ones.
// In your own project, import from '@nxai/tick/feeds/kit'. This path is the one inside a clone.
import { ReconnectingSocket, barOf, getJson } from '../../packages/tick/dist/feeds/kit.js';

const GRANULARITY = { '1m': 'M1', '5m': 'M5', '1h': 'H1', '1d': 'D' }; // chart name -> Acme name
const CHART_NAME = Object.fromEntries(Object.entries(GRANULARITY).map(([chart, acme]) => [acme, chart]));
const MOST = 500; // the most candles Acme returns for one request

export function acme({ apiKey, restUrl = 'https://api.acme-broker.example', streamUrl = 'wss://stream.acme-broker.example/v1', fetch = globalThis.fetch, WebSocket } = {}) {
  const headers = { authorization: `Bearer ${apiKey}` };
  // Acme times are seconds; the chart wants milliseconds. barOf returns undefined for a bad row.
  const candle = (c) => barOf(c.ts * 1000, c.o, c.h, c.l, c.c, c.v);

  return {
    // 1. What is this symbol? Its name, its decimals and which intervals Acme can serve.
    async resolveSymbol(symbol) {
      const info = await getJson(fetch, 'acme', `${restUrl}/v1/instruments/${encodeURIComponent(symbol)}`, { headers });
      return {
        name: info.symbol,
        description: info.display,
        pricePrecision: info.digits,
        baseIntervals: info.granularities.map((g) => CHART_NAME[g]).filter(Boolean),
        sessionStartSeconds: info.dayStartHour * 3600,
      };
    },

    // 2. Give me bars. Without `before`, the newest. With it, only bars that open before it.
    async getBars({ symbol, interval, before, limit, signal }) {
      let url = `${restUrl}/v1/candles?symbol=${encodeURIComponent(symbol)}&granularity=${GRANULARITY[interval]}&count=${Math.min(limit, MOST)}`;
      if (before !== undefined) url += `&endTime=${Math.floor((before - 1) / 1000)}`; // Acme's endTime includes the candle at that second
      const body = await getJson(fetch, 'acme', url, { headers, signal });
      return { bars: body.candles.map(candle).filter(Boolean), noMore: !body.hasMore };
    },

    // 3. Tell me about every new or changed bar. Return a function that stops it.
    subscribe({ symbol, interval }, onData, onState) {
      const socket = new ReconnectingSocket({
        url: streamUrl,
        WebSocket,
        keepAlive: { message: JSON.stringify({ op: 'ping' }), everyMs: 20_000 },
        onOpen: (open) => open.send(JSON.stringify({ op: 'subscribe', symbol, granularity: GRANULARITY[interval] })),
        onMessage(data) {
          let message;
          try { message = JSON.parse(String(data)); } catch { return; }
          if (message.type !== 'candle' || message.symbol !== symbol) return;
          const bar = candle(message);
          if (bar) onData(bar);
        },
        onState: (state) => onState?.(state === 'open' ? 'live' : 'reconnecting'),
      });
      return () => socket.close();
    },

    // 4. Optional: find symbols for a search box. The chart never calls it; you do.
    async searchSymbols(query) {
      const found = await getJson(fetch, 'acme', `${restUrl}/v1/instruments?query=${encodeURIComponent(query)}`, { headers });
      return found.map((entry) => ({ name: entry.symbol, description: entry.display, baseIntervals: [] }));
    },
  };
}

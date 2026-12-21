// A stand-in for `fetch` and `WebSocket`, so that a page runs with no network.
// `http(url, init)` answers a request with a value that becomes JSON. `stream(url)` lists
// the messages a socket receives right after it opens.
export function fakeNetwork({ http, stream = () => [] }) {
  const fetch = async (url, init) => ({ ok: true, status: 200, text: async () => JSON.stringify(http(url, init)) });
  class WebSocket {
    readyState = 0;
    onopen = null;
    onmessage = null;
    onclose = null;
    onerror = null;
    constructor(url) {
      setTimeout(() => {
        this.readyState = 1;
        this.onopen?.({});
        for (const message of stream(url)) this.onmessage?.({ data: JSON.stringify(message) });
      }, 1);
    }
    send() {}
    close() { this.readyState = 3; }
  }
  return { fetch, WebSocket };
}

// Made-up market data: the newest `limit` bars of `stepMs` that open at or before `endMs`.
export function bars(endMs, stepMs, limit) {
  const last = Math.floor(endMs / stepMs) * stepMs;
  return Array.from({ length: limit }, (_, i) => {
    const time = last - (limit - 1 - i) * stepMs;
    const open = 100 + 10 * Math.sin(time / (stepMs * 40)), close = open + 3 * Math.sin(time / stepMs);
    return { time, open, high: Math.max(open, close) + 1, low: Math.min(open, close) - 1, close, volume: 1000 + (time / stepMs) % 500 };
  });
}

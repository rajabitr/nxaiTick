// A stand-in for a chart that records every call, for the tests of the prop sync. Its name
// does not match `*.test.mjs`, so it is never run as a test.

/** `calls` holds `[path, ...args]` for each call; `handlers` the live event handlers by name. */
export function fakeChart({ rejectWith } = {}) {
  const calls = [];
  const handlers = new Map();
  let nextHandle = 1;
  let exports = 0;
  let saves = 0;
  const record = (path) => (...args) => {
    calls.push([path, ...args]);
    if (rejectWith && rejectWith[path]) return Promise.reject(rejectWith[path]);
    return path.startsWith('set') && ['setSymbol', 'setInterval', 'setFeed'].includes(path) ? Promise.resolve() : undefined;
  };
  let resolveReady;
  const chart = {
    calls,
    handlers,
    ready: new Promise((resolve) => (resolveReady = resolve)),
    resolveReady: () => resolveReady(),
    get exports() {
      return exports;
    },
    setData: record('setData'),
    setSymbol: record('setSymbol'),
    setInterval: record('setInterval'),
    setTimeZone: record('setTimeZone'),
    setFeed: record('setFeed'),
    setTheme: record('setTheme'),
    setType: record('setType'),
    setStyle: record('setStyle'),
    setPrecision: record('setPrecision'),
    setCalendar: record('setCalendar'),
    setCrosshairMode: record('setCrosshairMode'),
    setPriceAxisSide: record('setPriceAxisSide'),
    setVisibleRange: record('setVisibleRange'),
    loadLayout(layout) {
      calls.push(['loadLayout', layout]);
      return Promise.resolve();
    },
    saveLayout() {
      calls.push(['saveLayout']);
      saves++;
      return Promise.resolve({ version: 1, saved: saves });
    },
    get saves() {
      return saves;
    },
    destroy: record('destroy'),
    on(name, handler) {
      calls.push(['on', name]);
      if (!handlers.has(name)) handlers.set(name, new Set());
      handlers.get(name).add(handler);
      return () => {
        calls.push(['off', name]);
        handlers.get(name).delete(handler);
      };
    },
    /** Fires event `name` as the chart would. */
    emit(name, value) {
      for (const handler of handlers.get(name) ?? []) handler(value);
    },
    addIndicator(name, params, options) {
      const h = nextHandle++;
      calls.push(['addIndicator', name, params, options && { ...options, pane: options.pane?.handle ? `handle ${options.pane.handle}` : options.pane }]);
      return {
        handle: h,
        set: (p) => calls.push([`handle ${h}.set`, p]),
        style: (plot, style) => calls.push([`handle ${h}.style`, plot, style]),
        remove: () => calls.push([`handle ${h}.remove`]),
      };
    },
    signals: {
      setMap: record('signals.setMap'),
      set: record('signals.set'),
      clear: record('signals.clear'),
    },
    drawings: {
      import: record('drawings.import'),
      export() {
        calls.push(['drawings.export']);
        exports++;
        return Promise.resolve({ version: 1, drawings: [exports] });
      },
    },
    trading: {
      setOrder: record('trading.setOrder'),
      removeOrder: record('trading.removeOrder'),
      setPosition: record('trading.setPosition'),
      removePosition: record('trading.removePosition'),
      setTrades: record('trading.setTrades'),
      clear: record('trading.clear'),
    },
    /** The calls since the last `take`, without `on` and `off`. */
    take() {
      return calls.splice(0).filter(([path]) => path !== 'on' && path !== 'off');
    },
  };
  return chart;
}

/** `n` one-minute bars from 2024-01-01. */
export function bars(n, start = Date.UTC(2024, 0, 1)) {
  return Array.from({ length: n }, (_, i) => {
    const open = 100 + Math.sin(i / 5) * 5;
    const close = open + Math.cos(i / 3);
    return { time: start + i * 60_000, open, high: Math.max(open, close) + 1, low: Math.min(open, close) - 1, close, volume: 10 + i };
  });
}

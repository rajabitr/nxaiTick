// A stand-in for a chart that records every call the chrome makes. Its name does not match
// `*.test.mjs`, so it is never run as a test.

/**
 * `calls` holds `[path, ...args]`; `emit(name, value)` fires an event as the chart would.
 * `extra` adds methods newer charts have (`setVisibleRange`, `setCalendar`, …), recorded too.
 */
export function spyChart({ extra = [], name = 'chart' } = {}) {
  const calls = [];
  const handlers = new Map();
  const record =
    (path, result) =>
    (...args) => {
      calls.push([path, ...args]);
      return typeof result === 'function' ? result(...args) : result;
    };
  let nextDrawing = 100;
  let nextSource = 1;
  let nextPane = 1;
  const handle = (id) => ({
    id,
    update: record(`drawing ${id}.update`),
    remove: record(`drawing ${id}.remove`),
    lock: record(`drawing ${id}.lock`),
    hide: record(`drawing ${id}.hide`),
    select: record(`drawing ${id}.select`),
    toFront: record(`drawing ${id}.toFront`),
    toBack: record(`drawing ${id}.toBack`),
  });
  const chart = {
    name,
    calls,
    handlers,
    ready: Promise.resolve(),
    setData: record('setData'),
    setSymbol: record('setSymbol', () => Promise.resolve()),
    setInterval: record('setInterval', () => Promise.resolve()),
    setTimeZone: record('setTimeZone'),
    setTheme: record('setTheme'),
    setType: record('setType', (type, options) => {
      if (type === 'line-break' && options?.lines > 10) throw new Error('nxaiTick: lines 11 is not a whole number from 1 to 10');
    }),
    setStyle: record('setStyle'),
    addPane: record('addPane', () => nextPane++ + 10),
    removePane: record('removePane'),
    fit: record('fit'),
    destroy: record('destroy'),
    screenshot: record('screenshot', () => Promise.resolve({ blob: name })),
    values: record('values', () => Promise.resolve([[1], [2], [0.5], [60000], [10]])),
    addIndicator(kind, params, options) {
      const id = nextSource++;
      const pane = options?.pane ?? (['rsi', 'macd', 'stoch', 'atr', 'adx', 'cci', 'obv', 'mfi', 'willr', 'volume'].includes(kind) ? 5 : 0);
      calls.push(['addIndicator', kind, params, options]);
      return {
        id,
        pane,
        set: record(`source ${id}.set`),
        style: record(`source ${id}.style`),
        remove: record(`source ${id}.remove`),
        values: () => Promise.resolve([]),
      };
    },
    on(event, handler) {
      if (!handlers.has(event)) handlers.set(event, new Set());
      handlers.get(event).add(handler);
      return () => handlers.get(event).delete(handler);
    },
    emit(event, value) {
      for (const handler of handlers.get(event) ?? []) handler(value);
    },
    drawings: {
      setTool: record('drawings.setTool'),
      add: (tool, anchors, style, options) => {
        const id = nextDrawing++;
        calls.push(['drawings.add', tool, anchors, style, options]);
        return handle(id);
      },
      get: (id) => handle(id),
      remove: record('drawings.remove'),
      clear: record('drawings.clear'),
      undo: record('drawings.undo'),
      redo: record('drawings.redo'),
      setMagnet: record('drawings.setMagnet'),
    },
    /** The calls since the last take. */
    take() {
      return calls.splice(0);
    },
  };
  for (const method of extra) chart[method] = record(method);
  return chart;
}

/** A drawing as the chart's events report it. */
export const drawing = (id, tool = 'trend_line', style = { lineColor: '#22c55eff', lineWidth: 1, lineDash: 'solid' }, more = {}) => ({
  id,
  tool,
  pane: 0,
  z: 0,
  locked: false,
  hidden: false,
  selected: false,
  anchors: [
    { time: 1000, price: 1 },
    { time: 2000, price: 2 },
  ],
  style,
  ...more,
});

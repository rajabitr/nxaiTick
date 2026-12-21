// The page side of the bridge: runs in the WebView, next to the chart. It reads batches from
// React Native, calls the chart, and sends events, answers and feed requests back in batches.
// It takes `createChart` as a parameter, so that tests can run it on the real web host in a
// fake browser, and so that this file imports no chart code itself.

import type { BarsRequest, Chart, ChartOptions, DataFeed, FeedState, StreamRequest } from '@nxai/tick';
import {
  COALESCED_EVENTS,
  PROTOCOL_VERSION,
  decodeBatch,
  encodeBatch,
  type FromPage,
  type ToPage,
} from './protocol.js';

export interface PageOptions {
  createChart: (container: HTMLElement, options: ChartOptions) => Chart;
  /** The element the chart fills. */
  container: HTMLElement;
  /** Sends one batch to React Native (`window.ReactNativeWebView.postMessage`). */
  post: (json: string) => void;
  /** The core, as `createChart` takes it. The page passes the bytes it carries. */
  wasm?: ChartOptions['wasm'];
  /** Runs `flush` soon. Default `queueMicrotask`. */
  schedule?: (flush: () => void) => void;
}

export interface PageRuntime {
  /** Handles one batch from React Native. */
  receive(json: string): void;
  /** The chart, once `create` came. */
  readonly chart: Chart | undefined;
  destroy(): void;
}

type Call = (chart: Chart, args: any[], handle: any) => unknown;

const chartCall = (name: keyof Chart): Call => (chart, args) => (chart[name] as (...a: unknown[]) => unknown)(...args);
const sub = (part: 'signals' | 'drawings' | 'trading' | 'replay', name: string): Call => (chart, args) =>
  (chart[part] as unknown as Record<string, (...a: unknown[]) => unknown>)[name](...args);

/** The methods React Native may call, by path. Anything else is refused. */
const CALLS: Record<string, Call> = {};
for (const name of [
  'setData',
  'setSymbol',
  'setInterval',
  'setTimeZone',
  'setFeed',
  'setTheme',
  'setType',
  'setStyle',
  'setPrecision',
  'setCalendar',
  'setPriceAxisSide',
  'setVisibleRange',
  'setCrosshair',
  'setCrosshairMode',
  'saveLayout',
  'loadLayout',
  'addPane',
  'removePane',
  'setPaneWeights',
  'addIndicator',
  'addCompare',
  'values',
  'fit',
  'redraw',
] as const) {
  CALLS[name] = chartCall(name);
}
CALLS['scale.setMode'] = (chart, [side, pane, mode]) => chart.scale(side, pane).setMode(mode);
CALLS['scale.setRange'] = (chart, [side, pane, range]) => chart.scale(side, pane).setRange(range);
CALLS['scale.setAuto'] = (chart, [side, pane]) => chart.scale(side, pane).setAuto(true);
for (const name of ['setMap', 'set', 'clear']) CALLS[`signals.${name}`] = sub('signals', name);
for (const name of ['setTool', 'remove', 'clear', 'undo', 'redo', 'setMagnet', 'export', 'import', 'setDefaults', 'removeAlert']) {
  CALLS[`drawings.${name}`] = sub('drawings', name);
}
// A drawing handle cannot cross the bridge: `add` answers with the id, and the handle's methods
// take the id first.
CALLS['drawings.add'] = (chart, args) => (chart.drawings.add as (...a: unknown[]) => { id: number })(...args).id;
for (const name of ['update', 'lock', 'hide', 'select', 'toFront', 'toBack', 'setAlert']) {
  CALLS[`drawing.${name}`] = (chart, [id, ...rest]) =>
    (chart.drawings.get(id) as unknown as Record<string, (...a: unknown[]) => unknown>)[name](...rest);
}
for (const name of ['setOrder', 'removeOrder', 'setPosition', 'removePosition', 'setTrades', 'clear', 'acceptDrag', 'rejectDrag']) {
  CALLS[`trading.${name}`] = sub('trading', name);
}
for (const name of ['start', 'stop', 'play', 'pause', 'step', 'back', 'seek', 'pick']) CALLS[`replay.${name}`] = sub('replay', name);
for (const name of ['set', 'style', 'remove', 'values']) {
  CALLS[`handle.${name}`] = (_chart, args, handle) => handle[name](...args);
}

/** The options `create` may set; anything else in it is ignored. */
const CREATE_KEYS = ['theme', 'timeZone', 'symbol', 'interval', 'fontFamily', 'initialBars', 'pageBars', 'staleAfterMs', 'calendar', 'priceAxis', 'precision'] as const;

/** Starts the page side and says hello. */
export function startPage(options: PageOptions): PageRuntime {
  const schedule = options.schedule ?? queueMicrotask;
  let chart: Chart | undefined;
  let destroyed = false;
  const handles = new Map<number, unknown>();
  const events = new Map<string, () => void>();

  // ---- Sending, in batches ----
  let queue: FromPage[] = [];
  let scheduled = false;
  const flush = (): void => {
    scheduled = false;
    if (queue.length === 0) return;
    const batch = queue;
    queue = [];
    options.post(encodeBatch(batch));
  };
  const send = (message: FromPage): void => {
    if (message.t === 'event' && COALESCED_EVENTS.has(message.event)) {
      const at = queue.findIndex((queued) => queued.t === 'event' && queued.event === message.event);
      if (at >= 0) {
        queue[at] = message;
        return;
      }
    }
    queue.push(message);
    if (!scheduled) {
      scheduled = true;
      schedule(flush);
    }
  };
  const fail = (error: unknown): void => send({ t: 'error', error: fields(error) });

  // ---- The feed of the React Native side ----
  let nextRequest = 1;
  let nextSub = 1;
  const requests = new Map<number, { resolve: (value: any) => void; reject: (error: Error) => void }>();
  const subs = new Map<number, { onData: (data: any) => void; onState?: (state: FeedState) => void }>();
  const ask = (method: string, args: unknown[], signal?: AbortSignal): Promise<any> =>
    new Promise((resolve, reject) => {
      if (signal?.aborted) return reject(signal.reason ?? new Error('aborted'));
      const id = nextRequest++;
      requests.set(id, { resolve, reject });
      signal?.addEventListener('abort', () => {
        if (!requests.delete(id)) return;
        send({ t: 'feedCancel', id });
        reject(signal.reason ?? new Error('aborted'));
      });
      send({ t: 'feedCall', id, method, args });
    });
  /** A feed whose every call goes to React Native. A new one for each `setFeed`, so that the chart sees a new feed. */
  const remoteFeed = (): DataFeed => ({
    resolveSymbol: (symbol) => ask('resolveSymbol', [symbol]),
    getBars: ({ signal, ...request }: BarsRequest) => ask('getBars', [request], signal),
    searchSymbols: (query) => ask('searchSymbols', [query]),
    subscribe(request: StreamRequest, onData, onState) {
      const id = nextSub++;
      subs.set(id, { onData, onState });
      send({ t: 'feedSubscribe', sub: id, request });
      return () => {
        if (subs.delete(id)) send({ t: 'feedUnsubscribe', sub: id });
      };
    },
  });

  // ---- Receiving ----
  const create = (message: Extract<ToPage, { t: 'create' }>): void => {
    if (chart) return fail(new Error('nxaiTick bridge: the chart was created already'));
    const chartOptions: ChartOptions = { wasm: options.wasm };
    for (const name of CREATE_KEYS) {
      const value = message.options?.[name];
      if (value !== undefined) (chartOptions as Record<string, unknown>)[name] = value;
    }
    if (message.feed) chartOptions.feed = remoteFeed();
    try {
      chart = options.createChart(options.container, chartOptions);
    } catch (error) {
      return fail(error);
    }
    chart.ready.then(
      () => send({ t: 'ready' }),
      (error) => fail(error),
    );
  };

  const call = (message: Extract<ToPage, { t: 'call' }>): void => {
    const reply = (ok: boolean, value: unknown): void => {
      if (message.id !== undefined) send(ok ? { t: 'result', id: message.id, ok, value } : { t: 'result', id: message.id, ok, error: fields(value) });
      else if (!ok) fail(value);
    };
    const run = CALLS[message.path];
    if (!run) return reply(false, new Error(`nxaiTick bridge: there is no method ${message.path}`));
    if (!chart) return reply(false, new Error(`nxaiTick bridge: ${message.path} before create`));
    const handle = message.handle === undefined ? undefined : handles.get(message.handle);
    if (message.path.startsWith('handle.') && !handle) return reply(false, new Error(`nxaiTick bridge: there is no handle ${message.handle}`));
    let result: unknown;
    try {
      // JSON has no undefined: an argument left out in the middle arrives as null.
      const args = Array.isArray(message.args) ? message.args.map((arg) => (arg === null ? undefined : arg)) : [];
      result = run(chart, args, handle);
    } catch (error) {
      return reply(false, error);
    }
    if (message.ret !== undefined) {
      handles.set(message.ret, result);
      result = { id: (result as { id?: number }).id };
    }
    if (message.path === 'handle.remove' && message.handle !== undefined) handles.delete(message.handle);
    if (result && typeof (result as Promise<unknown>).then === 'function') {
      (result as Promise<unknown>).then(
        (value) => reply(true, value),
        (error) => reply(false, error),
      );
    } else reply(true, result);
  };

  const dispatch = (message: ToPage): void => {
    switch (message.t) {
      case 'create':
        return create(message);
      case 'call':
        return call(message);
      case 'on': {
        if (!chart || events.has(message.event)) return;
        const name = message.event as Parameters<Chart['on']>[0];
        try {
          events.set(message.event, chart.on(name, (value: unknown) => send({ t: 'event', event: message.event, value })));
        } catch (error) {
          fail(error);
        }
        return;
      }
      case 'off':
        events.get(message.event)?.();
        events.delete(message.event);
        return;
      case 'feedResult': {
        const waiting = requests.get(message.id);
        if (!waiting) return;
        requests.delete(message.id);
        if (message.ok) waiting.resolve(message.value);
        else waiting.reject(message.error instanceof Error ? message.error : new Error(String(message.error)));
        return;
      }
      case 'feedData':
        subs.get(message.sub)?.onData(message.data);
        return;
      case 'feedState':
        subs.get(message.sub)?.onState?.(message.state as FeedState);
        return;
      case 'destroy':
        return destroy();
      default:
        fail(new Error(`nxaiTick bridge: unknown message ${JSON.stringify((message as { t?: unknown }).t)}`));
    }
  };

  const receive = (json: string): void => {
    if (destroyed) return;
    let batch;
    try {
      batch = decodeBatch(json, { handle: (n) => handles.get(n), feed: remoteFeed });
    } catch (error) {
      return fail(error);
    }
    if (batch.version !== PROTOCOL_VERSION) {
      return fail(new Error(`nxaiTick bridge: React Native speaks protocol ${batch.version}, the page ${PROTOCOL_VERSION}`));
    }
    for (const message of batch.messages) dispatch(message as ToPage);
  };

  const destroy = (): void => {
    if (destroyed) return;
    for (const off of events.values()) off();
    events.clear();
    chart?.destroy();
    handles.clear();
    flush();
    destroyed = true;
  };

  send({ t: 'hello', version: PROTOCOL_VERSION });
  return {
    receive,
    get chart() {
      return chart;
    },
    destroy,
  };
}

/** An error to send: `encodeBatch` sends an Error as its fields, and the other end makes an Error of them. */
const fields = (error: unknown): Error => (error instanceof Error ? error : new Error(String(error)));

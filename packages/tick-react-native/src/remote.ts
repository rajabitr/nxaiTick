// The React Native side of the bridge: a chart object whose methods become messages to the
// page in the WebView. It has the methods the declarative props need (the `ChartLike` of
// @nxai/tick-react/sync) and the common ones of the web chart; methods that return a value
// there return a promise here. Messages wait until the page says hello, and leave in one
// batch per turn of the event loop.

import type {
  Bars,
  Calendar,
  ChartEvents,
  ChartOptions,
  ChartType,
  CrosshairMode,
  CompareOptions,
  DataFeed,
  DataOptions,
  DrawingAnchor,
  DrawingStyle,
  AddOptions,
  LayoutJson,
  AlertOptions,
  OrderLine,
  PlotStyle,
  PositionLine,
  ReplayStartOptions,
  ReportTrade,
  ScaleMode,
  Side,
  Signal,
  SignalTemplate,
  StyleColors,
  Theme,
  ToolName,
  TradeMark,
  ValuesOptions,
} from '@nxai/tick';
import type { ChartLike, DrawingsJson } from '@nxai/tick-react/sync';
import {
  PROTOCOL_VERSION,
  decodeBatch,
  encodeBatch,
  toError,
  type FromPage,
  type RemoteCreateOptions,
  type ToPage,
} from './protocol.js';

type Params = Record<string, number | string> | readonly (number | string)[];

/** An indicator or compare series on the page. `id` is the chart's source id, once the page answered. */
export class RemoteHandle {
  id: number | undefined;
  constructor(
    private readonly chart: RemoteChart,
    /** The number the bridge knows it by. */
    readonly ref: number,
  ) {}
  set(params: Params): void {
    this.chart.call('handle.set', [params], { handle: this.ref });
  }
  style(plot: number | string, style: PlotStyle): void {
    this.chart.call('handle.style', [plot, style], { handle: this.ref });
  }
  remove(): void {
    this.chart.call('handle.remove', [], { handle: this.ref });
  }
  values(options?: ValuesOptions): Promise<number[][]> {
    return this.chart.ask('handle.values', options === undefined ? [] : [options], { handle: this.ref }) as Promise<number[][]>;
  }
}

export interface RemoteChartOptions {
  /** Sends one batch to the page; the view injects it into the WebView. */
  send: (json: string) => void;
  /** Runs `flush` soon. Default `queueMicrotask`. */
  schedule?: (flush: () => void) => void;
  /** The page said hello a second time: it was loaded again and its chart is gone. */
  onReload?: () => void;
  /** A problem the page reported that belongs to no call. Default: the chart's `error` handlers, else the console. */
  onError?: (error: Error) => void;
}

/** The chart of a page in a WebView, driven by messages. */
export class RemoteChart implements ChartLike {
  readonly ready: Promise<void>;
  private resolveReady!: () => void;
  private queue: ToPage[] = [];
  private scheduled = false;
  private connected = false;
  private destroyed = false;
  private nextCall = 1;
  private nextHandle = 1;
  private readonly answers = new Map<number, { resolve: (value: unknown) => void; reject: (error: Error) => void }>();
  private readonly handlers = new Map<string, Set<(value: any) => void>>();
  private readonly handles = new WeakMap<object, number>();
  private feed: DataFeed | undefined;
  private readonly feedCalls = new Map<number, AbortController>();
  private readonly feedSubs = new Map<number, () => void>();
  private readonly options: RemoteChartOptions;

  constructor(options: RemoteChartOptions) {
    this.options = options;
    this.ready = new Promise((resolve) => (this.resolveReady = resolve));
  }

  // ---- The bridge ----

  /** Asks the page to create the chart. Call it once, before anything else. */
  create(options: ChartOptions): void {
    const remote: RemoteCreateOptions = {};
    for (const name of ['theme', 'timeZone', 'symbol', 'interval', 'fontFamily', 'initialBars', 'pageBars', 'staleAfterMs', 'calendar', 'priceAxis', 'precision'] as const) {
      if (options[name] !== undefined) (remote as Record<string, unknown>)[name] = options[name];
    }
    this.feed = options.feed;
    this.queue.unshift({ t: 'create', options: remote, feed: options.feed !== undefined });
    this.schedule();
  }

  /** Handles one batch from the page (the `data` of the WebView's `onMessage`). */
  receive(json: string): void {
    if (this.destroyed) return;
    let batch;
    try {
      batch = decodeBatch(json);
    } catch (error) {
      return this.problem(error as Error);
    }
    if (batch.version !== PROTOCOL_VERSION) {
      return this.problem(new Error(`nxaiTick bridge: the page speaks protocol ${batch.version}, React Native ${PROTOCOL_VERSION}`));
    }
    for (const message of batch.messages) this.dispatch(message as FromPage);
  }

  /** Sends a call. With `handle`, the call is for that handle; `ret` keeps the handle it returns. */
  call(path: string, args: unknown[], extra: { handle?: number; ret?: number; id?: number } = {}): void {
    this.post({ t: 'call', path, args, ...extra });
  }

  /** Sends a call and resolves with the page's answer. */
  ask(path: string, args: unknown[], extra: { handle?: number } = {}): Promise<unknown> {
    if (this.destroyed) return Promise.reject(new Error('nxaiTick bridge: the chart was destroyed'));
    const id = this.nextCall++;
    return new Promise((resolve, reject) => {
      this.answers.set(id, { resolve, reject });
      this.call(path, args, { ...extra, id });
    });
  }

  private post(message: ToPage): void {
    if (this.destroyed) return;
    this.queue.push(message);
    this.schedule();
  }

  private schedule(): void {
    if (this.scheduled || !this.connected) return;
    this.scheduled = true;
    (this.options.schedule ?? queueMicrotask)(() => this.flush());
  }

  /** Sends what waits, now. Nothing before the page said hello. */
  flush(): void {
    this.scheduled = false;
    if (!this.connected || this.queue.length === 0) return;
    const batch = this.queue;
    this.queue = [];
    this.options.send(encodeBatch(batch, (value) => (value instanceof RemoteHandle ? value.ref : this.handles.get(value))));
  }

  private dispatch(message: FromPage): void {
    switch (message.t) {
      case 'hello':
        if (this.connected) {
          this.options.onReload?.();
          return;
        }
        if (message.version !== PROTOCOL_VERSION) {
          return this.problem(new Error(`nxaiTick bridge: the page speaks protocol ${message.version}, React Native ${PROTOCOL_VERSION}`));
        }
        this.connected = true;
        this.schedule();
        return;
      case 'ready':
        this.resolveReady();
        return;
      case 'result': {
        const answer = this.answers.get(message.id);
        if (!answer) return;
        this.answers.delete(message.id);
        if (message.ok) answer.resolve(message.value);
        else answer.reject(toError(message.error));
        return;
      }
      case 'event':
        for (const handler of [...(this.handlers.get(message.event) ?? [])]) handler(message.value);
        return;
      case 'error':
        return this.problem(toError(message.error));
      case 'feedCall':
        return this.feedCall(message.id, message.method, message.args);
      case 'feedCancel':
        this.feedCalls.get(message.id)?.abort();
        this.feedCalls.delete(message.id);
        return;
      case 'feedSubscribe': {
        if (!this.feed) return this.problem(new Error('nxaiTick bridge: the page subscribed, but there is no feed'));
        try {
          const stop = this.feed.subscribe(
            message.request as { symbol: string; interval: string },
            (data) => this.post({ t: 'feedData', sub: message.sub, data }),
            (state) => this.post({ t: 'feedState', sub: message.sub, state }),
          );
          this.feedSubs.set(message.sub, stop);
        } catch (error) {
          this.problem(error as Error);
        }
        return;
      }
      case 'feedUnsubscribe':
        this.feedSubs.get(message.sub)?.();
        this.feedSubs.delete(message.sub);
        return;
    }
  }

  private feedCall(id: number, method: string, args: unknown[]): void {
    const feed = this.feed as unknown as Record<string, ((...a: unknown[]) => Promise<unknown>) | undefined> | undefined;
    const reply = (ok: boolean, value: unknown): void => {
      if (!this.feedCalls.delete(id)) return;
      this.post(ok ? { t: 'feedResult', id, ok, value } : { t: 'feedResult', id, ok, error: value instanceof Error ? value : new Error(String(value)) });
    };
    const controller = new AbortController();
    this.feedCalls.set(id, controller);
    const run = feed?.[method];
    if (!run || !['resolveSymbol', 'getBars', 'searchSymbols'].includes(method)) {
      return reply(false, new Error(`nxaiTick bridge: the feed has no ${method}`));
    }
    const given = method === 'getBars' ? [{ ...(args[0] as object), signal: controller.signal }] : args;
    let result: Promise<unknown>;
    try {
      result = Promise.resolve(run.apply(feed, given));
    } catch (error) {
      return reply(false, error);
    }
    result.then(
      (value) => reply(true, value),
      (error) => reply(false, error),
    );
  }

  private problem(error: Error): void {
    if (this.options.onError) this.options.onError(error);
    else if (this.handlers.get('error')?.size) this.dispatch({ t: 'event', event: 'error', value: error });
    else console.error(error);
  }

  // ---- The chart ----

  setData(bars: Bars, options?: DataOptions): void {
    this.call('setData', options === undefined ? [bars] : [bars, options]);
  }
  setSymbol(symbol: string): Promise<void> {
    return this.ask('setSymbol', [symbol]) as Promise<void>;
  }
  setInterval(interval: string): Promise<void> {
    return this.ask('setInterval', [interval]) as Promise<void>;
  }
  setTimeZone(timeZone: string): void {
    this.call('setTimeZone', [timeZone]);
  }
  /** The feed's methods run here, in React Native; the page asks for bars and live data through messages. */
  setFeed(feed: DataFeed, options: { symbol: string; interval?: string }): Promise<void> {
    this.feed = feed;
    return this.ask('setFeed', [{ $feed: 1 }, options]) as Promise<void>;
  }
  on<K extends keyof ChartEvents>(name: K, handler: (value: ChartEvents[K]) => void): () => void {
    let set = this.handlers.get(name);
    if (!set) this.handlers.set(name, (set = new Set()));
    if (set.size === 0) this.post({ t: 'on', event: name });
    const entry = handler as (value: unknown) => void;
    set.add(entry);
    return () => {
      if (set!.delete(entry) && set!.size === 0) this.post({ t: 'off', event: name });
    };
  }
  setTheme(theme: Theme): void {
    this.call('setTheme', [theme]);
  }
  setType(type: ChartType, options?: unknown): void {
    this.call('setType', options === undefined ? [type] : [type, options]);
  }
  setCrosshairMode(mode: CrosshairMode): void {
    this.call('setCrosshairMode', [mode]);
  }
  setStyle(colors: StyleColors): void {
    this.call('setStyle', [colors]);
  }
  setPrecision(precision: number | 'auto' | undefined): void {
    this.call('setPrecision', [precision ?? 'auto']);
  }
  setCalendar(calendar: Calendar): void {
    this.call('setCalendar', [calendar]);
  }
  setPriceAxisSide(side: Side): void {
    this.call('setPriceAxisSide', [side]);
  }
  /** Times cross the bridge as milliseconds. */
  setVisibleRange(range: { from: number | Date; to: number | Date }): void {
    this.call('setVisibleRange', [{ from: +range.from, to: +range.to }]);
  }
  setCrosshair(at: { time: number | Date; price?: number } | number | null): void {
    this.call('setCrosshair', [at !== null && typeof at === 'object' ? { ...at, time: +at.time } : at]);
  }
  saveLayout(): Promise<LayoutJson> {
    return this.ask('saveLayout', []) as Promise<LayoutJson>;
  }
  loadLayout(layout: LayoutJson | string): Promise<void> {
    return this.ask('loadLayout', [layout]) as Promise<void>;
  }
  addPane(weight?: number): Promise<number> {
    return this.ask('addPane', weight === undefined ? [] : [weight]) as Promise<number>;
  }
  removePane(pane: number): void {
    this.call('removePane', [pane]);
  }
  setPaneWeights(weights: Record<number, number>): void {
    this.call('setPaneWeights', [weights]);
  }
  setScaleMode(mode: ScaleMode, side: Side = 'right', pane: number | RemoteHandle = 0): void {
    this.call('scale.setMode', [side, pane, mode]);
  }
  /** A manual price range for a scale; `setScaleAuto` makes it automatic again. */
  setScaleRange(range: { from: number; to: number }, side: Side = 'right', pane: number | RemoteHandle = 0): void {
    this.call('scale.setRange', [side, pane, range]);
  }
  setScaleAuto(side: Side = 'right', pane: number | RemoteHandle = 0): void {
    this.call('scale.setAuto', [side, pane]);
  }
  addIndicator(name: string | number, params?: Params, options?: { pane?: number | RemoteHandle; side?: Side }): RemoteHandle {
    return this.made('addIndicator', [name, params, options]);
  }
  addCompare(symbolOrBars: string | Bars, options?: CompareOptions): RemoteHandle {
    return this.made('addCompare', options === undefined ? [symbolOrBars] : [symbolOrBars, options]);
  }
  private made(path: string, args: unknown[]): RemoteHandle {
    const handle = new RemoteHandle(this, this.nextHandle++);
    this.handles.set(handle, handle.ref);
    const id = this.nextCall++;
    this.answers.set(id, {
      resolve: (value) => (handle.id = (value as { id?: number } | undefined)?.id),
      reject: (error) => {
        if (!this.destroyed) this.problem(error);
      },
    });
    this.call(path, trimUndefined(args), { ret: handle.ref, id });
    return handle;
  }
  values(options?: ValuesOptions): Promise<number[][]> {
    return this.ask('values', options === undefined ? [] : [options]) as Promise<number[][]>;
  }
  fit(): void {
    this.call('fit', []);
  }
  redraw(): void {
    this.call('redraw', []);
  }

  readonly signals = {
    setMap: (map: Record<string, readonly SignalTemplate[]>): void => this.call('signals.setMap', [map]),
    set: (signals: readonly Signal[], options?: { merge?: boolean }): void =>
      this.call('signals.set', options === undefined ? [signals] : [signals, options]),
    clear: (options?: { id?: number; type?: string }): void => this.call('signals.clear', options === undefined ? [] : [options]),
  };

  readonly drawings = {
    setTool: (tool: ToolName, options?: { stay?: boolean }): void => this.call('drawings.setTool', trimUndefined([tool, options])),
    /** Resolves with the id of the drawing. Use the id with `update`, `remove`, `lock`, `hide`, `select`. */
    add: (tool: ToolName, anchors: readonly DrawingAnchor[], style?: DrawingStyle, options?: AddOptions): Promise<number> =>
      this.ask('drawings.add', trimUndefined([tool, anchors, style, options])) as Promise<number>,
    update: (id: number, anchors?: readonly DrawingAnchor[] | null, style?: DrawingStyle): void =>
      this.call('drawing.update', trimUndefined([id, anchors ?? null, style])),
    lock: (id: number, locked = true): void => this.call('drawing.lock', [id, locked]),
    hide: (id: number, hidden = true): void => this.call('drawing.hide', [id, hidden]),
    select: (id: number): void => this.call('drawing.select', [id]),
    setAlert: (id: number, options?: AlertOptions): Promise<number> =>
      this.ask('drawing.setAlert', trimUndefined([id, options])) as Promise<number>,
    removeAlert: (id: number | 'all'): void => this.call('drawings.removeAlert', [id]),
    remove: (id: number): void => this.call('drawings.remove', [id]),
    clear: (): void => this.call('drawings.clear', []),
    undo: (): void => this.call('drawings.undo', []),
    redo: (): void => this.call('drawings.redo', []),
    setMagnet: (mode: 'off' | 'weak' | 'strong'): void => this.call('drawings.setMagnet', [mode]),
    setDefaults: (tool: ToolName, style: DrawingStyle): void => this.call('drawings.setDefaults', [tool, style]),
    export: (): Promise<DrawingsJson> => this.ask('drawings.export', []) as Promise<DrawingsJson>,
    import: (json: object | string, options?: { replace?: boolean }): void =>
      this.call('drawings.import', options === undefined ? [json] : [json, options]),
  };

  readonly trading = {
    setOrder: (order: OrderLine): void => this.call('trading.setOrder', [order]),
    removeOrder: (id: number): void => this.call('trading.removeOrder', [id]),
    setPosition: (position: PositionLine): void => this.call('trading.setPosition', [position]),
    removePosition: (id: number): void => this.call('trading.removePosition', [id]),
    /** For an order line with `confirmDrag`: keeps the price it was dropped at. */
    acceptDrag: (id: number): void => this.call('trading.acceptDrag', [id]),
    /** For an order line with `confirmDrag`: puts it back where it was. */
    rejectDrag: (id: number): void => this.call('trading.rejectDrag', [id]),
    setTrades: (trades: readonly (TradeMark | ReportTrade)[], options?: { append?: boolean }): void =>
      this.call('trading.setTrades', options === undefined ? [trades] : [trades, options]),
    clear: (options?: { orders?: boolean; positions?: boolean; trades?: boolean }): void =>
      this.call('trading.clear', options === undefined ? [] : [options]),
  };

  readonly replay = {
    start: (at: number | Date | ReplayStartOptions): void => this.call('replay.start', [at]),
    stop: (): void => this.call('replay.stop', []),
    play: (options?: { speed?: number }): void => this.call('replay.play', options === undefined ? [] : [options]),
    pause: (): void => this.call('replay.pause', []),
    step: (n?: number): void => this.call('replay.step', n === undefined ? [] : [n]),
    back: (n?: number): void => this.call('replay.back', n === undefined ? [] : [n]),
    seek: (at: number | Date): void => this.call('replay.seek', [at]),
  };

  /** Destroys the page's chart and stops the feed subscriptions here. Safe to call twice. */
  destroy(): void {
    if (this.destroyed) return;
    this.post({ t: 'destroy' });
    this.flush();
    this.abandon();
  }

  /**
   * Lets go of a page that is gone (loaded again, or unmounted with its WebView): stops the feed
   * subscriptions here, rejects the calls that wait, and sends nothing.
   */
  abandon(): void {
    this.destroyed = true;
    this.queue = [];
    for (const stop of this.feedSubs.values()) stop();
    this.feedSubs.clear();
    for (const controller of this.feedCalls.values()) controller.abort();
    this.feedCalls.clear();
    for (const answer of this.answers.values()) answer.reject(new Error('nxaiTick bridge: the chart was destroyed'));
    this.answers.clear();
    this.handlers.clear();
  }
}

/** Drops trailing undefined arguments, so that the page sees the defaults. */
function trimUndefined(args: unknown[]): unknown[] {
  let end = args.length;
  while (end > 0 && args[end - 1] === undefined) end--;
  return args.slice(0, end);
}

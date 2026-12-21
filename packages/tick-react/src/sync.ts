// Applies declarative props to a chart with as few calls as it can. No React here: the web
// component (`NxaiChart`) and the React Native bridge (`NxaiChartView`) share this file, so
// it imports only types from `@nxai/tick` and runs where the chart's code cannot load.

import type {
  Bars,
  Calendar,
  ChartEvents,
  ChartOptions,
  ChartType,
  ChartTypeOptions,
  CrosshairMode,
  DataFeed,
  DataOptions,
  LayoutJson,
  OrderLine,
  PlotStyle,
  PositionLine,
  ReportTrade,
  Side,
  Signal,
  SignalTemplate,
  StyleColors,
  Theme,
  TradeMark,
} from '@nxai/tick';

/** One indicator of the `indicators` prop. */
export interface IndicatorSpec {
  /** Your key for it: kept from render to render, unique in the list. */
  id: string;
  /** A built-in indicator (`'ema'`, `'rsi'`, …), its kind number, or a name given to `registerIndicator`. */
  name: string | number;
  /** By name (`{ length: 20 }`) or by position. */
  params?: Record<string, number | string> | readonly (number | string)[];
  /** A pane id, or the `id` of an indicator earlier in the list whose pane it shares. */
  pane?: number | string;
  /** The price scale it is drawn against. Default `'right'`. */
  side?: Side;
  /** Plot styles, by plot index or plot name. */
  styles?: Record<string, PlotStyle>;
}

/** The `type` prop: a chart type, or one with the parameters of Renko, Kagi, Line Break or Point & Figure. */
export type TypeProp =
  | ChartType
  | { [T in ChartType]: { type: T; options?: T extends keyof ChartTypeOptions ? ChartTypeOptions[T] : never } }[ChartType];

/** The `trading` prop: lines and marks drawn by the trading overlay. */
export interface TradingProps {
  orders?: readonly OrderLine[];
  positions?: readonly PositionLine[];
  trades?: readonly (TradeMark | ReportTrade)[];
}

/** The JSON of `chart.drawings.export()`. */
export interface DrawingsJson {
  version: number;
  drawings: unknown[];
}

/** The handler props, one for each chart event. */
export interface ChartEventProps<C> {
  onRange?: (value: ChartEvents['range']) => void;
  onFeedState?: (value: ChartEvents['feedState']) => void;
  /** An error of the chart, or of a call made for a prop (a refused interval, say). */
  onError?: (error: Error) => void;
  onDrawingCreated?: (value: ChartEvents['drawing:created']) => void;
  onDrawingChanged?: (value: ChartEvents['drawing:changed']) => void;
  onDrawingRemoved?: (value: ChartEvents['drawing:removed']) => void;
  onDrawingRejected?: (value: ChartEvents['drawing:rejected']) => void;
  onSelection?: (value: ChartEvents['selection']) => void;
  onTool?: (value: ChartEvents['tool']) => void;
  onAlert?: (value: ChartEvents['alert']) => void;
  onSignalClick?: (value: ChartEvents['signal:click']) => void;
  onCrosshair?: (value: ChartEvents['crosshair']) => void;
  onReplay?: (value: ChartEvents['replay']) => void;
  onOrderDrag?: (value: ChartEvents['order:drag']) => void;
  onOrderCancel?: (value: ChartEvents['order:cancel']) => void;
  onPositionClose?: (value: ChartEvents['position:close']) => void;
  onPositionDrag?: (value: ChartEvents['position:drag']) => void;
  onPositionMoving?: (value: ChartEvents['position:moving']) => void;
  onTradeClick?: (value: ChartEvents['trade:click']) => void;
  onOrderMoving?: (value: ChartEvents['order:moving']) => void;
  onIndicatorAdded?: (value: ChartEvents['indicator:added']) => void;
  onIndicatorRemoved?: (value: ChartEvents['indicator:removed']) => void;
  onPaneChanged?: (value: ChartEvents['pane:changed']) => void;
  /** The chart painted its first frame with the core loaded. */
  onReady?: (chart: C) => void;
  /** The drawings changed (made, edited, removed, imported): their JSON, as `drawings.export()` gives it. */
  onDrawingsChange?: (json: DrawingsJson) => void;
  /**
   * Something the layout holds changed (drawings, indicators, panes, scales, type, interval,
   * symbol, theme): the whole layout, as `saveLayout()` gives it. Once for a burst of changes.
   */
  onLayout?: (layout: LayoutJson) => void;
}

/** The options read once, when the chart is created. Later changes are ignored. */
export type CreateOptions = Omit<ChartOptions, 'theme' | 'feed' | 'symbol' | 'interval' | 'timeZone' | 'calendar' | 'priceAxis' | 'precision' | 'crosshairMode'>;

/** The declarative props of a chart. */
export interface ChartProps<C = unknown> extends ChartEventProps<C> {
  /** The instrument to load from `feed`. */
  symbol?: string;
  /** The interval shown, such as `'15m'`. With `data`, the bars are combined into it. */
  interval?: string;
  /** A source of market data. Compared by identity: a new object reloads. */
  feed?: DataFeed;
  /** Static bars, used when there is no `feed`. Compared by identity: a new array is sent again. */
  data?: Bars;
  /** The options of `setData`: the bars' own interval, the price precision. */
  dataOptions?: DataOptions;
  theme?: Theme;
  /** Colors that replace the theme's. */
  colors?: StyleColors;
  timeZone?: string;
  /** A chart type such as `'candles'`, or `{ type: 'renko', options: { box: 50 } }`. Compared by value. */
  type?: TypeProp;
  /** How the crosshair follows the pointer. Default `'normal'`. */
  crosshairMode?: CrosshairMode;
  indicators?: readonly IndicatorSpec[];
  /** Signals the application computed, drawn through `signalMap`. Diffed by `id`. */
  signals?: readonly Signal[];
  /** The mapping table of the signal overlay: templates by signal type. */
  signalMap?: Record<string, readonly SignalTemplate[]>;
  /** Drawings to import when the chart is created (the JSON of `drawings.export()`). Read once. */
  drawings?: DrawingsJson | string;
  /** Digits after the point of prices, 0 to 12, or `'auto'` (the default) for the data's own. */
  precision?: number | 'auto';
  /** The calendar of the time axis and the readout. Default `'gregorian'`. */
  calendar?: Calendar;
  /** The side of the main price axis. `'left'` suits right-to-left pages. Default `'right'`. */
  priceAxis?: Side;
  /** The bars shown, times in milliseconds. Applied when `from` or `to` changes; the user may scroll away after. */
  visibleRange?: { from: number | Date; to: number | Date };
  /** A layout to load when the chart is created (from `saveLayout()` or `onLayout`). Read once. */
  layout?: LayoutJson | string;
  /** Order lines and position lines (diffed by `id`) and trade marks (by identity). */
  trading?: TradingProps;
  /** The other options of `createChart`, read once. */
  options?: CreateOptions;
}

/** What the sync needs of an indicator handle. */
export interface HandleLike {
  set(params: Record<string, number | string> | readonly (number | string)[]): void;
  style(plot: number | string, style: PlotStyle): void;
  remove(): void;
}

/** What the sync needs of a chart. `Chart` of `@nxai/tick` has it; so has the React Native bridge's. */
export interface ChartLike {
  readonly ready: Promise<void>;
  setData(bars: Bars, options?: DataOptions): void;
  setSymbol(symbol: string): Promise<void>;
  setInterval(interval: string): Promise<void>;
  setTimeZone(timeZone: string): void;
  setFeed(feed: DataFeed, options: { symbol: string; interval?: string }): Promise<void>;
  on<K extends keyof ChartEvents>(name: K, handler: (value: ChartEvents[K]) => void): () => void;
  setTheme(theme: Theme): void;
  setType(type: ChartType, options?: unknown): void;
  setCrosshairMode(mode: CrosshairMode): void;
  setStyle(colors: StyleColors): void;
  setPrecision(precision: number | 'auto' | undefined): void;
  setCalendar(calendar: Calendar): void;
  setPriceAxisSide(side: Side): void;
  setVisibleRange(range: { from: number | Date; to: number | Date }): void;
  saveLayout(): Promise<LayoutJson>;
  loadLayout(layout: LayoutJson | string): Promise<void>;
  addIndicator(
    name: string | number,
    params?: Record<string, number | string> | readonly (number | string)[],
    options?: { pane?: number | any; side?: Side },
  ): HandleLike;
  readonly signals: {
    setMap(map: Record<string, readonly SignalTemplate[]>): void;
    set(signals: readonly Signal[], options?: { merge?: boolean }): void;
    clear(options?: { id?: number; type?: string }): void;
  };
  readonly drawings: {
    import(json: object | string, options?: { replace?: boolean }): void;
    export(): Promise<DrawingsJson>;
  };
  readonly trading: {
    setOrder(order: OrderLine): void;
    removeOrder(id: number): void;
    setPosition(position: PositionLine): void;
    removePosition(id: number): void;
    setTrades(trades: readonly (TradeMark | ReportTrade)[], options?: { append?: boolean }): void;
    clear(options?: { orders?: boolean; positions?: boolean; trades?: boolean }): void;
  };
  destroy(): void;
}

/** The handler prop of each chart event. */
export const EVENT_PROPS = {
  range: 'onRange',
  feedState: 'onFeedState',
  error: 'onError',
  'drawing:created': 'onDrawingCreated',
  'drawing:changed': 'onDrawingChanged',
  'drawing:removed': 'onDrawingRemoved',
  'drawing:rejected': 'onDrawingRejected',
  selection: 'onSelection',
  tool: 'onTool',
  alert: 'onAlert',
  'signal:click': 'onSignalClick',
  crosshair: 'onCrosshair',
  replay: 'onReplay',
  'order:drag': 'onOrderDrag',
  'order:cancel': 'onOrderCancel',
  'position:close': 'onPositionClose',
  'position:drag': 'onPositionDrag',
  'position:moving': 'onPositionMoving',
  'trade:click': 'onTradeClick',
  'order:moving': 'onOrderMoving',
  'indicator:added': 'onIndicatorAdded',
  'indicator:removed': 'onIndicatorRemoved',
  'pane:changed': 'onPaneChanged',
} as const satisfies Record<Exclude<keyof ChartEvents, 'layout'>, keyof ChartEventProps<unknown>>;

type EventName = keyof typeof EVENT_PROPS;
const DRAWING_EVENTS = ['drawing:created', 'drawing:changed', 'drawing:removed'] as const;

interface AppliedIndicator {
  spec: IndicatorSpec;
  handle: HandleLike;
  place: string;
  params: string;
  styles: Record<string, string>;
}

/** What was applied to one chart. Made by `createSync`, updated by `sync`. */
export interface SyncState<C extends ChartLike = ChartLike> {
  readonly chart: C;
  props: ChartProps<C>;
  disposed: boolean;
  feed: DataFeed | undefined;
  symbol: string | undefined;
  interval: string | undefined;
  data: Bars | undefined;
  dataOptions: string;
  theme: Theme;
  colors: string;
  timeZone: string | undefined;
  /** The type and its options, as JSON. */
  type: string;
  crosshairMode: CrosshairMode;
  indicators: Map<string, AppliedIndicator>;
  signalMap: string;
  signalsRef: readonly Signal[] | undefined;
  signals: Map<number, string>;
  orders: Map<number, string>;
  positions: Map<number, string>;
  trades: readonly (TradeMark | ReportTrade)[] | undefined;
  /** Unsubscribers, by event name; `'drawings'` for the subscriptions of `onDrawingsChange`. */
  subs: Map<string, () => void>;
  exporting: 'idle' | 'queued' | 'running' | 'again';
  /** The same for `onLayout`. */
  saving: 'idle' | 'queued' | 'running' | 'again';
  precision: number | 'auto';
  calendar: Calendar;
  priceAxis: Side;
  visibleRange: string;
}

const key = (value: unknown): string => (value === undefined ? '' : JSON.stringify(value));

/** The options of `createChart` for these props. */
export function createOptions(props: ChartProps<any>): ChartOptions {
  const options: ChartOptions = { ...props.options, theme: props.theme ?? 'dark' };
  if (props.timeZone !== undefined) options.timeZone = props.timeZone;
  if (props.calendar !== undefined) options.calendar = props.calendar;
  if (props.priceAxis !== undefined) options.priceAxis = props.priceAxis;
  if (props.precision !== undefined) options.precision = props.precision;
  if (props.crosshairMode !== undefined) options.crosshairMode = props.crosshairMode;
  if (props.feed) {
    options.feed = props.feed;
    if (props.symbol !== undefined) options.symbol = props.symbol;
    if (props.interval !== undefined) options.interval = props.interval;
  }
  return options;
}

/**
 * The state of a chart just made with `createOptions(props)`: what `createChart` applied
 * already. Pass it to `sync` with the same props to apply the rest, then on every change.
 */
export function createSync<C extends ChartLike>(chart: C, props: ChartProps<C>): SyncState<C> {
  const state: SyncState<C> = {
    chart,
    props,
    disposed: false,
    feed: props.feed,
    symbol: props.feed ? props.symbol : undefined,
    interval: props.feed ? props.interval : undefined,
    data: undefined,
    dataOptions: '',
    theme: props.theme ?? 'dark',
    colors: '',
    timeZone: props.timeZone,
    type: key({ type: 'candles' }),
    crosshairMode: props.crosshairMode ?? 'normal',
    indicators: new Map(),
    signalMap: '',
    signalsRef: undefined,
    signals: new Map(),
    orders: new Map(),
    positions: new Map(),
    trades: undefined,
    subs: new Map(),
    exporting: 'idle',
    saving: 'idle',
    precision: props.precision ?? 'auto',
    calendar: props.calendar ?? 'gregorian',
    priceAxis: props.priceAxis ?? 'right',
    visibleRange: '',
  };
  chart.ready.then(
    () => {
      if (!state.disposed) state.props.onReady?.(chart);
    },
    // The chart reports a core that cannot load through on('error') too.
    (error) => {
      if (!state.disposed && !state.props.onError) console.error(error);
    },
  );
  if (props.drawings !== undefined) attempt(state, () => chart.drawings.import(props.drawings!));
  if (props.layout !== undefined) attempt(state, () => chart.loadLayout(props.layout!));
  return state;
}

/** Reports an error of a call made for a prop: to `onError`, else to the console. */
function report(state: SyncState<any>, error: unknown): void {
  if (state.disposed) return;
  const err = error instanceof Error ? error : new Error(String(error));
  if (state.props.onError) state.props.onError(err);
  else console.error(err);
}

function attempt(state: SyncState<any>, action: () => unknown): void {
  try {
    const result = action();
    if (result && typeof (result as Promise<unknown>).then === 'function') {
      (result as Promise<unknown>).then(undefined, (error) => report(state, error));
    }
  } catch (error) {
    report(state, error);
  }
}

/** Applies `props` to the chart of `state`: only what differs from what was applied. */
export function sync<C extends ChartLike>(state: SyncState<C>, props: ChartProps<C>): void {
  if (state.disposed) return;
  state.props = props;
  const chart = state.chart;
  syncEvents(state, props);
  syncSeries(state, props);

  if (props.timeZone !== undefined && props.timeZone !== state.timeZone) {
    state.timeZone = props.timeZone;
    attempt(state, () => chart.setTimeZone(props.timeZone!));
  }

  const theme = props.theme ?? 'dark';
  const colors = key(props.colors);
  if (theme !== state.theme) {
    state.theme = theme;
    attempt(state, () => chart.setTheme(theme));
    // setTheme removes the colors of setStyle: send them again.
    if (props.colors) attempt(state, () => chart.setStyle(props.colors!));
    state.colors = colors;
  } else if (colors !== state.colors) {
    if (props.colors) attempt(state, () => chart.setStyle(props.colors!));
    else {
      // No call removes colors but setTheme, and it does nothing for the theme shown.
      const other: Theme = theme === 'dark' ? 'light' : 'dark';
      attempt(state, () => chart.setTheme(other));
      attempt(state, () => chart.setTheme(theme));
    }
    state.colors = colors;
  }

  const given = props.type ?? 'candles';
  const { type: name, options } = typeof given === 'string' ? { type: given, options: undefined } : given;
  const type = key({ type: name, options });
  if (type !== state.type) {
    state.type = type;
    attempt(state, () => (options === undefined ? chart.setType(name) : chart.setType(name, options)));
  }
  const crosshairMode = props.crosshairMode ?? 'normal';
  if (crosshairMode !== state.crosshairMode) {
    state.crosshairMode = crosshairMode;
    attempt(state, () => chart.setCrosshairMode(crosshairMode));
  }

  const precision = props.precision ?? 'auto';
  if (precision !== state.precision) {
    state.precision = precision;
    attempt(state, () => chart.setPrecision(precision));
  }
  const calendar = props.calendar ?? 'gregorian';
  if (calendar !== state.calendar) {
    state.calendar = calendar;
    attempt(state, () => chart.setCalendar(calendar));
  }
  const priceAxis = props.priceAxis ?? 'right';
  if (priceAxis !== state.priceAxis) {
    state.priceAxis = priceAxis;
    attempt(state, () => chart.setPriceAxisSide(priceAxis));
  }

  syncIndicators(state, props.indicators ?? []);
  syncSignals(state, props);
  syncTrading(state, props.trading ?? {});

  // Last, so that it applies to the bars of this render.
  const range = props.visibleRange;
  const rangeKey = range ? `${+range.from} ${+range.to}` : '';
  if (rangeKey !== state.visibleRange) {
    state.visibleRange = rangeKey;
    if (range) attempt(state, () => chart.setVisibleRange(range));
  }
}

function syncEvents<C extends ChartLike>(state: SyncState<C>, props: ChartProps<C>): void {
  const { chart, subs } = state;
  for (const [name, prop] of Object.entries(EVENT_PROPS) as [EventName, keyof ChartEventProps<C>][]) {
    const wanted = typeof props[prop] === 'function';
    const has = subs.has(name);
    if (wanted && !has) {
      // The handler is read when the event comes, so a new function costs no call.
      subs.set(
        name,
        chart.on(name, (value: unknown) => {
          if (!state.disposed) (state.props[prop] as ((value: unknown) => void) | undefined)?.(value);
        }),
      );
    } else if (!wanted && has) {
      subs.get(name)!();
      subs.delete(name);
    }
  }
  const wantDrawings = typeof props.onDrawingsChange === 'function';
  if (wantDrawings && !subs.has('drawings')) {
    const offs = DRAWING_EVENTS.map((name) => chart.on(name, () => drawingsChanged(state)));
    subs.set('drawings', () => offs.forEach((off) => off()));
  } else if (!wantDrawings && subs.has('drawings')) {
    subs.get('drawings')!();
    subs.delete('drawings');
  }
  const wantLayout = typeof props.onLayout === 'function';
  if (wantLayout && !subs.has('layout')) {
    subs.set('layout', chart.on('layout', () => layoutChanged(state)));
  } else if (!wantLayout && subs.has('layout')) {
    subs.get('layout')!();
    subs.delete('layout');
  }
}

/** Saves the layout once for all the `layout` events of one turn of the event loop. */
function layoutChanged(state: SyncState<any>): void {
  if (state.saving === 'running') state.saving = 'again';
  if (state.saving !== 'idle') return;
  state.saving = 'queued';
  queueMicrotask(() => runSave(state));
}

function runSave(state: SyncState<any>): void {
  if (state.disposed) return;
  state.saving = 'running';
  state.chart.saveLayout().then(
    (layout: LayoutJson) => {
      if (state.disposed) return;
      const again = state.saving === 'again';
      state.saving = 'idle';
      state.props.onLayout?.(layout);
      if (again) layoutChanged(state);
    },
    (error: unknown) => {
      state.saving = 'idle';
      report(state, error);
    },
  );
}

/** Exports the drawings once for all the changes of one turn of the event loop. */
function drawingsChanged(state: SyncState<any>): void {
  if (state.exporting === 'running') state.exporting = 'again';
  if (state.exporting !== 'idle') return;
  state.exporting = 'queued';
  queueMicrotask(() => runExport(state));
}

function runExport(state: SyncState<any>): void {
  if (state.disposed) return;
  state.exporting = 'running';
  state.chart.drawings.export().then(
    (json: DrawingsJson) => {
      if (state.disposed) return;
      const again = state.exporting === 'again';
      state.exporting = 'idle';
      state.props.onDrawingsChange?.(json);
      if (again) drawingsChanged(state);
    },
    (error: unknown) => {
      state.exporting = 'idle';
      report(state, error);
    },
  );
}

function syncSeries<C extends ChartLike>(state: SyncState<C>, props: ChartProps<C>): void {
  const { chart } = state;
  const { feed, symbol, interval } = props;
  if (feed) {
    const symbolChanged = symbol !== undefined && symbol !== state.symbol;
    const intervalChanged = interval !== undefined && interval !== state.interval;
    if (symbol !== undefined && (feed !== state.feed || state.symbol === undefined || (symbolChanged && intervalChanged))) {
      const options = interval === undefined ? { symbol } : { symbol, interval };
      attempt(state, () => chart.setFeed(feed, options));
    } else if (feed === state.feed && symbolChanged) {
      attempt(state, () => chart.setSymbol(symbol!));
    } else if (feed === state.feed && intervalChanged) {
      attempt(state, () => chart.setInterval(interval!));
    }
    if (symbol !== undefined || feed !== state.feed) {
      state.feed = feed;
      state.symbol = symbol;
      if (interval !== undefined) state.interval = interval;
    }
    state.data = undefined;
    return;
  }
  const dropFeed = state.feed !== undefined;
  const dataOptions = key(props.dataOptions);
  if (dropFeed || props.data !== state.data || dataOptions !== state.dataOptions) {
    state.feed = undefined;
    state.symbol = undefined;
    state.data = props.data;
    state.dataOptions = dataOptions;
    // setData stops a feed; with neither, an empty series stops it.
    if (props.data || dropFeed) attempt(state, () => chart.setData(props.data ?? [], props.dataOptions));
    state.interval = undefined;
  }
  if (interval !== undefined && interval !== state.interval && state.data) {
    state.interval = interval;
    attempt(state, () => chart.setInterval(interval));
  }
}

function syncIndicators<C extends ChartLike>(state: SyncState<C>, specs: readonly IndicatorSpec[]): void {
  const { chart, indicators } = state;
  const ids = new Set(specs.map((spec) => spec.id));
  for (const [id, applied] of indicators) {
    if (!ids.has(id)) {
      indicators.delete(id);
      attempt(state, () => applied.handle.remove());
    }
  }
  const remade = new Set<string>();
  for (const spec of specs) {
    const place = key([spec.name, spec.pane ?? null, spec.side ?? null]);
    const params = key(spec.params);
    const styles = Object.fromEntries(Object.entries(spec.styles ?? {}).map(([plot, style]) => [plot, key(style)]));
    let applied = indicators.get(spec.id);
    if (applied) {
      const movedWith = typeof spec.pane === 'string' && remade.has(spec.pane);
      const paramsGone = !sameOrMore(applied.spec.params, spec.params);
      const styleGone = Object.keys(applied.styles).some((plot) => !(plot in styles));
      if (applied.place !== place || movedWith || paramsGone || styleGone) {
        indicators.delete(spec.id);
        attempt(state, () => applied!.handle.remove());
        applied = undefined;
      }
    }
    if (!applied) {
      let pane: number | HandleLike | undefined;
      if (typeof spec.pane === 'string') {
        pane = indicators.get(spec.pane)?.handle;
        if (!pane) report(state, new Error(`nxaiTick: indicator ${spec.id} names pane ${spec.pane}, which is not an indicator before it`));
      } else pane = spec.pane;
      const options = pane === undefined && spec.side === undefined ? undefined : { pane, side: spec.side };
      let handle: HandleLike;
      try {
        handle = chart.addIndicator(spec.name, spec.params, options);
      } catch (error) {
        report(state, error);
        continue;
      }
      for (const [plot, style] of Object.entries(spec.styles ?? {})) attempt(state, () => handle.style(plotKey(plot), style));
      indicators.set(spec.id, { spec, handle, place, params, styles });
      remade.add(spec.id);
      continue;
    }
    if (applied.params !== params) attempt(state, () => applied!.handle.set(spec.params ?? {}));
    for (const [plot, style] of Object.entries(spec.styles ?? {})) {
      if (applied.styles[plot] !== styles[plot]) attempt(state, () => applied!.handle.style(plotKey(plot), style));
    }
    applied.spec = spec;
    applied.params = params;
    applied.styles = styles;
  }
}

/** A plot key of `styles`: a number for an index, else a name. */
const plotKey = (plot: string): number | string => (/^\d+$/.test(plot) ? Number(plot) : plot);

/** `set` changes the parameters given and keeps the others: it can stand in only when none is dropped. */
function sameOrMore(before: IndicatorSpec['params'], after: IndicatorSpec['params']): boolean {
  if (before === undefined) return true;
  if (after === undefined) return Array.isArray(before) ? before.length === 0 : Object.keys(before).length === 0;
  if (Array.isArray(before) !== Array.isArray(after)) return false;
  if (Array.isArray(before)) return (after as readonly unknown[]).length >= before.length;
  return Object.keys(before).every((name) => name in after);
}

function syncSignals<C extends ChartLike>(state: SyncState<C>, props: ChartProps<C>): void {
  const { chart } = state;
  const map = key(props.signalMap);
  let resend = false;
  if (map !== state.signalMap) {
    state.signalMap = map;
    if (props.signalMap) attempt(state, () => chart.signals.setMap(props.signalMap!));
    resend = true;
  }
  const next = props.signals;
  if (next === state.signalsRef && !resend) return;
  state.signalsRef = next;
  const list = next ?? [];
  const keys = new Map<number, string>();
  const changed: Signal[] = [];
  for (const signal of list) {
    const k = key(signal);
    keys.set(signal.id, k);
    if (state.signals.get(signal.id) !== k) changed.push(signal);
  }
  const removed = [...state.signals.keys()].filter((id) => !keys.has(id));
  const before = state.signals;
  state.signals = keys;
  if (resend) {
    if (list.length > 0 || before.size > 0) attempt(state, () => chart.signals.set(list));
    return;
  }
  if (removed.length === 0 && changed.length === 0) return;
  if (removed.length > 0 && removed.length >= list.length) {
    // Most are gone: one replace is fewer calls than a clear for each.
    attempt(state, () => chart.signals.set(list));
    return;
  }
  for (const id of removed) attempt(state, () => chart.signals.clear({ id }));
  if (changed.length > 0) attempt(state, () => chart.signals.set(changed, { merge: true }));
}

function syncLines<T extends { id: number }>(
  state: SyncState<any>,
  applied: Map<number, string>,
  lines: readonly T[],
  set: (line: T) => void,
  remove: (id: number) => void,
): void {
  const ids = new Set<number>();
  for (const line of lines) {
    ids.add(line.id);
    const k = key(line);
    if (applied.get(line.id) !== k) {
      applied.set(line.id, k);
      attempt(state, () => set(line));
    }
  }
  for (const id of [...applied.keys()]) {
    if (!ids.has(id)) {
      applied.delete(id);
      attempt(state, () => remove(id));
    }
  }
}

function syncTrading<C extends ChartLike>(state: SyncState<C>, trading: TradingProps): void {
  const { trading: overlay } = state.chart;
  if (trading.orders || state.orders.size > 0) {
    syncLines(state, state.orders, trading.orders ?? [], (line) => overlay.setOrder(line), (id) => overlay.removeOrder(id));
  }
  if (trading.positions || state.positions.size > 0) {
    syncLines(state, state.positions, trading.positions ?? [], (line) => overlay.setPosition(line), (id) => overlay.removePosition(id));
  }
  if (trading.trades !== state.trades) {
    const had = state.trades !== undefined && state.trades.length > 0;
    state.trades = trading.trades;
    if (trading.trades && trading.trades.length > 0) attempt(state, () => overlay.setTrades(trading.trades!));
    else if (had) attempt(state, () => overlay.clear({ trades: true }));
  }
}

/** Stops the subscriptions of `state`. The caller destroys the chart. */
export function disposeSync(state: SyncState<any>): void {
  state.disposed = true;
  for (const off of state.subs.values()) off();
  state.subs.clear();
}

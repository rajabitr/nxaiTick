// What the elements share: the charts, which one is active, and what the chrome knows about
// each (drawings, selection, armed tool, indicators it added, symbol, interval, type). The
// elements call the session; the session calls the charts and tells the elements what changed.

import type { Chart, ChartType, Drawing, IndicatorHandle, PlotStyle, StyleColors, Theme } from '@nxai/tick';
import { digits, t } from './i18n.js';
import { method, setAxisSide, setCalendar, setCrosshairMode, setPrecision } from './compat.js';
import { load, save } from './dom.js';

export type Placement = 'overlay' | 'new' | number;

/** An indicator the chrome added. */
export interface IndicatorEntry {
  /** A number the chrome gives it, unique in the session. */
  readonly key: number;
  readonly chart: Chart;
  name: string;
  params: Record<string, number | string>;
  /** Where it was asked to go; undefined: where the chart puts it by default. */
  placement?: Placement;
  styles: Record<string, PlotStyle>;
  hidden: boolean;
  handle: IndicatorHandle;
  /** A pane the chrome made for it, removed with it. */
  ownPane?: number;
}

/** What the chrome knows about one chart. */
export interface ChartState {
  drawings: Map<number, Drawing>;
  selection: number | null;
  tool: string;
  indicators: IndicatorEntry[];
  symbol?: string;
  interval?: string;
  type: ChartType;
  typeOptions?: unknown;
}

export type ChangeKind = 'drawings' | 'selection' | 'tool' | 'indicators' | 'symbol' | 'interval' | 'type' | 'toggles' | 'charts';

/** Which charts a change of symbol or interval goes to. A layout sets it. */
export type Linker = (kind: 'symbol' | 'interval', from: Chart) => Chart[];

export interface SessionEvents {
  theme: Theme;
  change: ChangeKind;
  active: Chart;
  toast: string;
}

export interface SessionOptions {
  theme?: Theme;
  /** Where dialogs are put; default the document's body. */
  root?: HTMLElement;
  /** The symbol of the charts given, when they cannot say it themselves (`chart.symbol()`). */
  symbol?: string;
  /** Their interval, likewise (`chart.interval()`). */
  interval?: string;
}

/** What the settings dialog chose; charts added later get it too. */
export interface UiSettings {
  colors: StyleColors;
  timeZone?: string;
  /** Decimal places of prices; undefined: the core chooses. */
  precision?: number;
  calendar?: 'gregorian' | 'jalali';
  axisSide?: 'left' | 'right';
  crosshairMode?: string;
}

/** An indicator registered with `registerIndicator`, for the indicator dialog. */
export interface CustomIndicator {
  name: string;
  title?: string;
}

const SHORT: Record<string, string> = { willr: '%R', ichimoku: 'Ichimoku', supertrend: 'Supertrend', donchian: 'Donchian', keltner: 'Keltner', pivots: 'Pivots', volume: 'Volume', stoch: 'Stoch', stochrsi: 'Stoch RSI' };

/** A short title of an indicator with its parameters: `RSI 14 close`. */
export function indicatorTitle(name: string, params: Record<string, number | string> = {}): string {
  const values = Object.values(params);
  return (SHORT[name] ?? name.toUpperCase()) + (values.length ? ` ${digits(values.join(' '))}` : '');
}

let keys = 0;

export class Session {
  readonly charts: Chart[] = [];
  active: Chart | undefined;
  theme: Theme;
  magnet: 'off' | 'weak' | 'strong' = 'off';
  locked = false;
  hidden = false;
  /** Tools stay armed after a drawing. */
  keepTool = false;
  favourites: string[] = load<string[]>('nxt-ui-favourites') ?? [];
  root: HTMLElement | undefined;
  linker: Linker | undefined;
  /** Takes the screenshot the top bar asks for; a layout sets one that composes all its charts. */
  shoot: (() => Promise<Blob>) | undefined;
  /** Replaces the layout; set by the terminal. */
  relayout: ((layout: string) => void) | undefined;
  layoutName = '1';
  settings: UiSettings = { colors: {} };
  customIndicators: CustomIndicator[] = [];
  private states = new Map<Chart, ChartState>();
  private unsubscribe = new Map<Chart, (() => void)[]>();
  private handlers = new Map<string, Set<(value: never) => void>>();

  constructor(charts: Chart | Chart[] = [], options: SessionOptions = {}) {
    this.theme = options.theme ?? 'dark';
    this.root = options.root;
    const init: { symbol?: string; interval?: string } = {};
    if (options.symbol !== undefined) init.symbol = options.symbol;
    if (options.interval !== undefined) init.interval = options.interval;
    for (const chart of ([] as Chart[]).concat(charts)) this.add(chart, init);
  }

  on<K extends keyof SessionEvents>(name: K, handler: (value: SessionEvents[K]) => void): () => void {
    let set = this.handlers.get(name);
    if (!set) this.handlers.set(name, (set = new Set()));
    set.add(handler as (value: never) => void);
    return () => set!.delete(handler as (value: never) => void);
  }

  emit<K extends keyof SessionEvents>(name: K, value: SessionEvents[K]): void {
    for (const handler of [...(this.handlers.get(name) ?? [])]) (handler as (value: SessionEvents[K]) => void)(value);
  }

  /** A short message for the user, shown by the terminal. */
  toast(message: string): void {
    this.emit('toast', message);
  }

  /**
   * Follows `chart`; `init` says what it shows, for the selectors. What `init` leaves out is
   * asked of the chart (`symbol()`, `interval()`, `type()`) when it has those methods.
   */
  add(chart: Chart, init: { symbol?: string; interval?: string; type?: ChartType } = {}): void {
    if (this.states.has(chart)) return;
    const asked = (name: 'symbol' | 'interval' | 'type'): unknown => {
      try {
        return method(chart, name)?.();
      } catch {
        return undefined;
      }
    };
    const state: ChartState = { drawings: new Map(), selection: null, tool: 'cursor', indicators: [], type: 'candles' };
    for (const name of ['symbol', 'interval', 'type'] as const) {
      const value = init[name] ?? asked(name);
      if (typeof value === 'string') (state as unknown as Record<string, string>)[name] = value;
    }
    this.states.set(chart, state);
    this.charts.push(chart);
    const changed = (kind: ChangeKind) => () => this.emit('change', kind);
    const offs = [
      chart.on('drawing:created', (drawing) => {
        state.drawings.set(drawing.id, drawing);
        if (this.locked && !drawing.locked) chart.drawings.get(drawing.id).lock(true);
        if (this.hidden && !drawing.hidden) chart.drawings.get(drawing.id).hide(true);
        changed('drawings')();
      }),
      chart.on('drawing:changed', (drawing) => {
        state.drawings.set(drawing.id, drawing);
        changed('drawings')();
      }),
      chart.on('drawing:removed', ({ id }) => {
        state.drawings.delete(id);
        if (state.selection === id) state.selection = null;
        changed('drawings')();
      }),
      chart.on('selection', ({ id }) => {
        state.selection = id;
        if (id !== null) this.setActive(chart);
        changed('selection')();
      }),
      chart.on('tool', ({ tool }) => {
        state.tool = String(tool);
        changed('tool')();
      }),
      chart.on('error', (error) => {
        const entry = state.indicators.find((e) => e.handle.id === error.source);
        if (entry || error.source === undefined) this.toast(t('ui.error', { message: error.message.replace(/^nxaiTick: /, '') }));
      }),
    ];
    this.unsubscribe.set(chart, offs);
    if (this.magnet !== 'off') chart.drawings.setMagnet(this.magnet);
    this.active ??= chart;
    this.emit('change', 'charts');
  }

  /** Stops following `chart` (it is not destroyed). */
  remove(chart: Chart): void {
    for (const off of this.unsubscribe.get(chart) ?? []) off();
    this.unsubscribe.delete(chart);
    this.states.delete(chart);
    this.charts.splice(this.charts.indexOf(chart) >>> 0, 1);
    if (this.active === chart) this.setActive(this.charts[0]);
    this.emit('change', 'charts');
  }

  state(chart: Chart | undefined = this.active): ChartState {
    return (chart && this.states.get(chart)) ?? { drawings: new Map(), selection: null, tool: 'cursor', indicators: [], type: 'candles' };
  }

  setActive(chart: Chart | undefined): void {
    if (chart === this.active) return;
    this.active = chart;
    if (chart) this.emit('active', chart);
  }

  /** The palette of every chart; colours the settings chose are set again over it. */
  setTheme(theme: Theme): void {
    this.theme = theme;
    for (const chart of this.charts) {
      chart.setTheme(theme);
      if (Object.keys(this.settings.colors).length) chart.setStyle(this.settings.colors);
    }
    this.emit('theme', theme);
  }

  /**
   * Applies `settings` to `chart` (all charts when left out); with `only`, just that setting,
   * so that changing one does not send the others again.
   */
  applySettings(chart?: Chart, only?: keyof UiSettings): void {
    const { colors, timeZone, precision, calendar, axisSide, crosshairMode } = this.settings;
    const want = (key: keyof UiSettings) => !only || only === key;
    for (const c of chart ? [chart] : this.charts) {
      if (want('colors') && Object.keys(colors).length) c.setStyle(colors);
      if (want('timeZone') && timeZone) c.setTimeZone(timeZone);
      if (want('precision') && 'precision' in this.settings) setPrecision(c, precision);
      if (want('calendar') && calendar) setCalendar(c, calendar);
      if (want('axisSide') && axisSide) setAxisSide(c, axisSide);
      if (want('crosshairMode') && crosshairMode) setCrosshairMode(c, crosshairMode);
    }
  }

  // ---- Drawings ----

  setTool(tool: string): void {
    this.active?.drawings.setTool(tool, { stay: this.keepTool });
  }

  setMagnet(mode: 'off' | 'weak' | 'strong'): void {
    this.magnet = mode;
    for (const chart of this.charts) chart.drawings.setMagnet(mode);
    this.emit('change', 'toggles');
  }

  private eachDrawing(action: (chart: Chart, drawing: Drawing) => void): void {
    for (const chart of this.charts) for (const drawing of this.state(chart).drawings.values()) action(chart, drawing);
  }

  lockAll(locked: boolean): void {
    this.locked = locked;
    this.eachDrawing((chart, d) => chart.drawings.get(d.id).lock(locked));
    this.emit('change', 'toggles');
  }

  hideAll(hidden: boolean): void {
    this.hidden = hidden;
    this.eachDrawing((chart, d) => chart.drawings.get(d.id).hide(hidden));
    this.emit('change', 'toggles');
  }

  setKeepTool(keep: boolean): void {
    this.keepTool = keep;
    const tool = this.state().tool;
    if (tool !== 'cursor') this.setTool(tool);
    this.emit('change', 'toggles');
  }

  toggleFavourite(tool: string): void {
    const at = this.favourites.indexOf(tool);
    if (at < 0) this.favourites.push(tool);
    else this.favourites.splice(at, 1);
    save('nxt-ui-favourites', this.favourites);
    this.emit('change', 'toggles');
  }

  /** Removes every drawing of the active chart. */
  removeAll(): void {
    this.active?.drawings.clear();
  }

  undo(): void {
    this.active?.drawings.undo();
  }

  redo(): void {
    this.active?.drawings.redo();
  }

  /** Removes the selected drawing of the active chart, unless it is locked. */
  removeSelected(): boolean {
    const state = this.state();
    const drawing = state.selection === null ? undefined : state.drawings.get(state.selection);
    if (!drawing || drawing.locked || !this.active) return false;
    this.active.drawings.remove(drawing.id);
    return true;
  }

  /** Adds a copy of drawing `id` of the active chart and selects it. */
  clone(id: number): void {
    const drawing = this.state().drawings.get(id);
    if (!drawing || !this.active) return;
    this.active.drawings.add(String(drawing.tool), drawing.anchors, drawing.style, { pane: drawing.pane, z: drawing.z }).select();
  }

  // ---- Symbol, interval, type ----

  private targets(kind: 'symbol' | 'interval'): Chart[] {
    if (!this.active) return [];
    return this.linker?.(kind, this.active) ?? [this.active];
  }

  setSymbol(symbol: string): Promise<void> {
    return this.each('symbol', symbol, (chart) => chart.setSymbol(symbol));
  }

  setInterval(interval: string): Promise<void> {
    return this.each('interval', interval, (chart) => chart.setInterval(interval));
  }

  private async each(kind: 'symbol' | 'interval', value: string, action: (chart: Chart) => Promise<void>): Promise<void> {
    const charts = this.targets(kind);
    for (const chart of charts) this.state(chart)[kind] = value;
    this.emit('change', kind);
    const results = await Promise.allSettled(charts.map(action));
    const failed = results.find((r): r is PromiseRejectedResult => r.status === 'rejected');
    if (failed) this.toast(t('ui.error', { message: String(failed.reason?.message ?? failed.reason).replace(/^nxaiTick: /, '') }));
  }

  /** Sets the type of the active chart. Throws (and changes nothing) for options the chart refuses. */
  setType(type: ChartType, options?: unknown): void {
    const chart = this.active;
    if (!chart) return;
    (chart.setType as (type: ChartType, options?: unknown) => void)(type, options);
    const state = this.state(chart);
    state.type = type;
    state.typeOptions = options;
    this.emit('change', 'type');
  }

  // ---- Indicators ----

  private place(chart: Chart, placement: Placement | undefined): { options?: { pane: number }; ownPane?: number } {
    if (placement === undefined) return {};
    if (placement === 'overlay') return { options: { pane: 0 } };
    if (placement === 'new') {
      const pane = chart.addPane();
      return { options: { pane }, ownPane: pane };
    }
    return { options: { pane: placement } };
  }

  /** Adds indicator `name` to the active chart. */
  addIndicator(name: string, params: Record<string, number | string> = {}, placement?: Placement): IndicatorEntry | undefined {
    const chart = this.active;
    if (!chart) return undefined;
    const { options, ownPane } = this.place(chart, placement);
    const handle = chart.addIndicator(name, params, options);
    const entry: IndicatorEntry = { key: ++keys, chart, name, params: { ...params }, placement, styles: {}, hidden: false, handle, ownPane };
    this.state(chart).indicators.push(entry);
    this.emit('change', 'indicators');
    return entry;
  }

  /** Changes parameters, plot styles or the pane of an indicator. A new pane adds it again. */
  updateIndicator(entry: IndicatorEntry, change: { params?: Record<string, number | string>; styles?: Record<string, PlotStyle>; placement?: Placement }): void {
    if (change.placement !== undefined && change.placement !== entry.placement) {
      const { chart } = entry;
      entry.handle.remove();
      this.dropPane(entry);
      const { options, ownPane } = this.place(chart, change.placement);
      entry.params = { ...entry.params, ...change.params };
      entry.handle = chart.addIndicator(entry.name, entry.params, options);
      entry.placement = change.placement;
      entry.ownPane = ownPane;
      for (const [plot, style] of Object.entries(entry.styles)) entry.handle.style(plot, style);
    } else if (change.params) {
      entry.params = { ...entry.params, ...change.params };
      entry.handle.set(change.params);
    }
    for (const [plot, style] of Object.entries(change.styles ?? {})) {
      entry.styles[plot] = { ...entry.styles[plot], ...style };
      entry.handle.style(plot, style);
    }
    this.emit('change', 'indicators');
  }

  /** Shows or hides every plot of `entry`. `plots` are its plot names. */
  setIndicatorHidden(entry: IndicatorEntry, hidden: boolean, plots: readonly string[]): void {
    entry.hidden = hidden;
    for (const plot of plots) {
      const own = entry.styles[plot]?.hidden;
      entry.handle.style(plot, { hidden: hidden || !!own });
    }
    this.emit('change', 'indicators');
  }

  private dropPane(entry: IndicatorEntry): void {
    if (entry.ownPane !== undefined) entry.chart.removePane(entry.ownPane);
    entry.ownPane = undefined;
  }

  removeIndicator(entry: IndicatorEntry): void {
    entry.handle.remove();
    this.dropPane(entry);
    const list = this.state(entry.chart).indicators;
    list.splice(list.indexOf(entry) >>> 0, 1);
    this.emit('change', 'indicators');
  }

  /** Stops following every chart. */
  destroy(): void {
    for (const chart of [...this.charts]) this.remove(chart);
    this.handlers.clear();
  }
}

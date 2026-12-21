import type { FeedController, FeedSink } from './controller.js';
import type { ChartDrawings, Drawing, DrawingHandle, DrawingRejection, Drawings } from './drawings.js';
import type { AlertEvent, Candidate, ChartSignals, DetectOptions, Signals } from './signals.js';
import type { ChartReplay, Replay, ReplayState, ValuesOptions } from './replay.js';
import type { ChartTrading, LevelDrag, Trading } from './trading.js';
import type { LayoutJson } from './layout.js';
import type { Detector } from './detect.js';
import { Engine, type FrameHost, type WasmSource } from './engine.js';
import { type DataFeed, type FeedState, realTimers } from './feed.js';
import type { IndicatorName, IndicatorParams, IndicatorPlots } from './indicators.js';
import { type Interval, interval as parseIntervalName, intervalMs as nominalMs, parseInterval } from './interval.js';
import type { IndicatorDefinition, Mirror, PlotInfo, StudyHost, Studies } from './studies.js';
import { resolveTimeZone, zoneTable } from './timezone.js';
import { DEFAULT_FONT_FAMILY, fontString, setFont } from './painter.js';
import { MODES, SIDES, numberOf, oneOf, paneRef, plotStyle, priceRange, rangeError, stylePairs, typeError, weightOf } from './checks.js';
import { show } from './color.js';
import { lineId, orderLineOf, positionLineOf, tradesOf } from './trading-lines.js';
import {
  type Bar,
  type BarColumns,
  type Bars,
  type CrosshairBar,
  CMD_SET_CALENDAR,
  CMD_SET_CROSSHAIR,
  CMD_SET_CROSSHAIR_MODE,
  CMD_SET_PRICE_AXIS_SIDE,
  CMD_SET_PRICE_PRECISION,
  CMD_SET_VISIBLE_RANGE,
  CURSOR_NAMES,
  EVENT_CROSSHAIR,
  EVENT_PANES_CHANGED,
  LAYER_COUNT,
  type PaneState,
  MAX_BARS,
  MOD_ALT,
  MOD_CONTROL,
  MOD_META,
  MOD_SHIFT,
  POINTER_CANCEL,
  POINTER_DOUBLE_CLICK,
  POINTER_DOWN,
  POINTER_LEAVE,
  POINTER_MOVE,
  POINTER_TYPE_MOUSE,
  POINTER_TYPE_PEN,
  POINTER_TYPE_TOUCH,
  POINTER_UP,
  PRICE_PRECISION_AUTO,
  SET_CHART_TYPE_LEN,
  SET_CHART_TYPE_PARAMS_LEN,
  barCount,
  readCrosshair,
  readPanes,
  THEME_DARK,
  THEME_LIGHT,
  UNIT_MONTH,
  UNIT_WEEK,
  viewLength,
  writeSetChartType,
  writeView,
} from './protocol.js';

export {
  ALIGN_CENTER,
  ALIGN_LEFT,
  ALIGN_RIGHT,
  BASELINE_ALPHABETIC,
  BASELINE_BOTTOM,
  BASELINE_MIDDLE,
  BASELINE_TOP,
  CMD_FIT,
  CMD_INVALIDATE,
  CMD_PREPEND_BARS,
  CMD_SET_FEED_STATE,
  CMD_SET_INTERVAL,
  CMD_SET_SYMBOL,
  CMD_SET_TIME_ZONE,
  CMD_TICK,
  CMD_UPDATE_BARS,
  CMD_POINTER,
  CMD_RESIZE,
  CMD_SET_BARS,
  CMD_SET_THEME,
  CMD_TEXT_METRICS,
  CMD_WHEEL,
  CURSOR_NAMES,
  DASH_DASHED,
  DASH_DOTTED,
  DASH_SOLID,
  DRAW_CLIP_CLEAR,
  DRAW_CLIP_SET,
  DRAW_LAYER,
  DRAW_LINES,
  DRAW_RECT_BATCH,
  DRAW_TEXT,
  EVENT_CROSSHAIR,
  EVENT_CURSOR,
  EVENT_MEASURE_TEXT,
  EVENT_NEED_HISTORY,
  EVENT_RANGE_CHANGED,
  FEED_ENDED,
  FEED_LIVE,
  FEED_RECONNECTING,
  FEED_STALE,
  PREPEND_NO_MORE,
  SET_FEED_STATE_LEN,
  SET_INTERVAL_LEN,
  TICK_LEN,
  UNIT_DAY,
  UNIT_HOUR,
  UNIT_MINUTE,
  UNIT_MONTH,
  UNIT_SECOND,
  UNIT_WEEK,
  barsUpdateLength,
  setSymbolLength,
  setTimeZoneLength,
  writeBarsUpdate,
  writeSetFeedState,
  writeSetInterval,
  writeSetSymbol,
  writeSetTimeZone,
  writeTick,
  FIT_LEN,
  HEADER_LEN,
  INVALIDATE_LEN,
  INVALIDATE_TEXT,
  LAYER_BASE,
  LAYER_COUNT,
  LAYER_DRAWINGS,
  LAYER_OVERLAY,
  LAYER_REPAINT,
  MAX_BARS,
  MAX_INPUT_LEN,
  MOD_ALT,
  MOD_CONTROL,
  MOD_META,
  MOD_SHIFT,
  POINTER_CANCEL,
  POINTER_DOUBLE_CLICK,
  POINTER_DOWN,
  POINTER_LEAVE,
  POINTER_LEN,
  POINTER_MOVE,
  POINTER_TYPE_MOUSE,
  POINTER_TYPE_PEN,
  POINTER_TYPE_TOUCH,
  POINTER_UP,
  PRICE_PRECISION_AUTO,
  PROTOCOL_VERSION,
  RESIZE_LEN,
  SET_THEME_LEN,
  STATUS_NAMES,
  THEME_DARK,
  THEME_LIGHT,
  WHEEL_LEN,
  barCount,
  pad8,
  readCrosshair,
  readEvents,
  readPanes,
  viewLength,
  writeView,
  CMD_SET_VISIBLE_RANGE,
  CMD_SET_PRICE_RANGE,
  CMD_SET_PRICE_PRECISION,
  CMD_SET_CALENDAR,
  CMD_SET_PRICE_AXIS_SIDE,
  CMD_SET_CROSSHAIR,
  CMD_SET_CROSSHAIR_MODE,
  EVENT_PANES_CHANGED,
  type PaneState,
  type ScaleState,
  setBarsLength,
  statusName,
  textMetricsLength,
  writeFit,
  writeInvalidate,
  writePointer,
  writeResize,
  writeSetBars,
  writeSetTheme,
  writeTextMetrics,
  writeWheel,
  type Bar,
  type BarColumns,
  type Bars,
  type CrosshairBar,
  type EventSink,
} from './protocol.js';
export { DEFAULT_FONT_FAMILY, fontString, paint, type Surface } from './painter.js';
export { Engine, type FrameHost, type FrameResult, type WasmSource } from './engine.js';
export type { BarsRequest, BarsResult, DataFeed, FeedState, StreamRequest, SymbolInfo, Tick, Timers } from './feed.js';
export type { FeedControllerOptions, FeedSink, FeedStats } from './controller.js';
export { type Interval, chooseBase, divides, intervalMs, intervalName, parseInterval } from './interval.js';
export { offsetAt, resolveTimeZone, zoneTable } from './timezone.js';
export type { IndicatorName, IndicatorParams, IndicatorPlots } from './indicators.js';
export type { CustomPlot, IndicatorDefinition, PlotInfo, SourceState } from './studies.js';
export type { LayoutJson, PaneLayout, ScaleLayout } from './layout.js';
export type {
  AddOptions,
  Drawing,
  DrawingAnchor,
  DrawingHandle,
  DrawingLevel,
  DrawingRejection,
  Drawings,
  DrawingStyle,
  ToolName,
} from './drawings.js';
export type {
  AlertEvent,
  AlertOptions,
  Candidate,
  DetectKind,
  DetectOptions,
  LevelsTemplate,
  Signal,
  SignalDirection,
  SignalPrice,
  Signals,
  SignalTemplate,
  TemplateAnchor,
  ToolTemplate,
} from './signals.js';
export type { Replay, ReplayMode, ReplayStartOptions, ReplayState, SubBarSource, ValuesOptions } from './replay.js';
export type { ReplayBar, ReplayBarOptions } from './replay-bar.js';
export type { DragPhase, LevelDrag, OrderLine, OrderLineKind, OrderSide, PositionLine, ReportTrade, TradeMark, Trading } from './trading.js';

export type Theme = 'dark' | 'light';

/** The calendar of the time axis, the crosshair's time label and the readout. */
export type Calendar = 'gregorian' | 'jalali';

/** The theme's colors with what `setStyle` replaced, as `#rrggbbaa`: `chart.theme().colors`. */
export type ThemeColors = { [K in Exclude<keyof StyleColors, 'plots'>]-?: string } & { plots: string[] };

export interface ChartOptions {
  /**
   * The core: the bytes of `nxt.wasm`, its URL (a string or a `URL`), a `Response`, or a
   * promise of any of these. Default `new URL('./nxt.wasm', import.meta.url)`, fetched.
   */
  wasm?: WasmSource | string | URL | Promise<WasmSource | string | URL>;
  /**
   * The pattern detector of `chart.detect`, in the same forms as `wasm`. Default
   * `new URL('./nxt-detect.wasm', import.meta.url)`, fetched the first time `detect` is called.
   */
  detectWasm?: WasmSource | string | URL | Promise<WasmSource | string | URL>;
  /** The palette. Default `'dark'`. */
  theme?: Theme;
  /** The CSS font family of all text in the chart. Default a system interface font. */
  fontFamily?: string;
  /**
   * Called after each frame the chart paints, with the time the frame took in the script,
   * in milliseconds: measuring the chart, the core's work and painting. For benchmarks and
   * monitoring. It must not call the chart.
   */
  onFrame?: (ms: number) => void;
  /** A source of market data. With `symbol` and `interval`, the chart loads and follows it. */
  feed?: DataFeed;
  /** The instrument to load from `feed`. */
  symbol?: string;
  /** The interval to show, such as `'15m'`, `'4h'`, `'1d'`. Default `'1m'` with a feed. */
  interval?: string;
  /**
   * `'UTC'`, `'local'` or an IANA name such as `'America/New_York'`. Left out, a chart with
   * a feed uses the time zone the feed gives for the symbol, if any; otherwise UTC.
   */
  timeZone?: string;
  /** Bars in the first page of history from the feed. Default 1000. */
  initialBars?: number;
  /** The most bars asked of the feed in one request for older history. Default 1000. */
  pageBars?: number;
  /** With no live data for this long while connected, the feed is shown as stale. Default from the interval. */
  staleAfterMs?: number;
  /**
   * Runs the core and the painting in a Web Worker, on the layers handed to it as
   * `OffscreenCanvas`, so that a frame costs the page's thread almost nothing. The API is the
   * same; events arrive a moment later. Where `Worker` or `OffscreenCanvas` is missing the
   * chart runs on the page's thread. Text is measured in the worker: a web font must be one the
   * worker can use too (a system font, or one added to the worker's `fonts`). Default false.
   */
  worker?: boolean;
  /**
   * `'webgl'` paints with WebGL2 (a module loaded on first use), for very large charts; where
   * WebGL2 is missing, and if its context is lost, the chart paints with Canvas 2D. In worker
   * mode the worker paints with WebGL2 where it can. Default `'canvas'`.
   */
  renderer?: 'canvas' | 'webgl';
  /** The calendar of dates on the time axis and in the readout. Default `'gregorian'`. */
  calendar?: Calendar;
  /** Where the price axis is: `'left'` for right-to-left layouts. Default `'right'`. */
  priceAxis?: Side;
  /** Decimal places of prices, 0 to 12, whatever the data says; `'auto'` the data's. Default `'auto'`. */
  precision?: number | 'auto';
  /** How the crosshair follows the pointer. Default `'normal'`. */
  crosshairMode?: CrosshairMode;
}

/**
 * How the crosshair follows the pointer: `'normal'` freely; `'magnet'` with its price line on the
 * nearest open, high, low or close of the bar under the pointer, in the main pane; `'hidden'` not
 * drawn, while the readout, the legend and `on('crosshair')` still follow the pointer.
 */
export type CrosshairMode = 'normal' | 'magnet' | 'hidden';

/** What `chart.screenshot` makes. */
export interface ScreenshotOptions {
  /** `'image/png'` (the default), `'image/jpeg'` or `'image/webp'`. */
  type?: string;
  /** Pixels per CSS pixel, above 0 and at most 16. Default the device pixel ratio. */
  scale?: number;
}

/** How the main series is drawn. */
export type ChartType =
  | 'candles'
  | 'hollow-candles'
  | 'bars'
  | 'line'
  | 'step-line'
  | 'area'
  | 'baseline'
  | 'high-low'
  | 'columns'
  | 'heikin-ashi'
  | 'renko'
  | 'kagi'
  | 'line-break'
  | 'point-figure';

/**
 * The parameters of the chart types that build their own elements from the closes. A size is
 * in price, or `{ atr: length }`: the Wilder ATR of `length` bars (1 to 500) as of each bar.
 */
export interface ChartTypeOptions {
  /** Bricks of one box. Default `{ atr: 14 }`. `wicks` draws the lows and highs since the brick before. */
  renko: { box?: number | { atr: number }; wicks?: boolean };
  /** A line that turns on a reversal; `{ percent }` is of the price, above 0 and at most 100. Default `{ atr: 14 }`. */
  kagi: { reversal?: number | { atr: number } | { percent: number } };
  /** Lines that turn beyond the last `lines` lines, 1 to 10. Default 3. */
  'line-break': { lines?: number };
  /** Columns of X and O: `box` in price (default 1), `reversal` in boxes, 1 to 10 (default 3). */
  'point-figure': { box?: number; reversal?: number };
}

/** How a price scale maps prices to heights. */
export type ScaleMode = 'normal' | 'log' | 'percent' | 'indexed';

/** A side of a pane, where its price scale is. */
export type Side = 'right' | 'left';

/** A color: `'#rgb'`, `'#rgba'`, `'#rrggbb'`, `'#rrggbbaa'`, `'rgb(…)'`, `'rgba(…)'`, or the number `0xRRGGBBAA`. */
export type Color = string | number;

/** How one plot is drawn. Left out, a field keeps its value. */
export interface PlotStyle {
  color?: Color;
  /** CSS pixels, above 0 and at most 16. */
  width?: number;
  dash?: 'solid' | 'dashed' | 'dotted';
  hidden?: boolean;
}

/** Colors that replace the theme's, until the next `setTheme`. */
export interface StyleColors {
  background?: Color;
  grid?: Color;
  /** Axis labels. */
  text?: Color;
  /** Pane separators and axis borders. */
  border?: Color;
  up?: Color;
  down?: Color;
  volumeUp?: Color;
  volumeDown?: Color;
  crosshair?: Color;
  crosshairLabel?: Color;
  crosshairText?: Color;
  lastPriceText?: Color;
  /** The legend's title. */
  title?: Color;
  /** The feed-state notice. */
  notice?: Color;
  /** The line of the line, step-line, area and high-low types. */
  line?: Color;
  /** The fill of the area type. */
  area?: Color;
  baselineUp?: Color;
  baselineDown?: Color;
  /** Indicator levels. */
  level?: Color;
  /** Up to 8 plot colors, the default colors of indicators in turn. */
  plots?: Color[];
  /** The trading overlay: order lines, positions and trade entries by side. */
  buy?: Color;
  sell?: Color;
  /** The trading overlay: results, take-profit and stop-loss lines, trade exits. */
  profit?: Color;
  loss?: Color;
}

/** Where a source goes. */
export interface PlaceOptions {
  /** A pane id, or a source whose pane is meant. Left out: over the price, or a new pane for an oscillator. */
  pane?: number | SourceHandle;
  /** The price scale it is drawn against. Default `'right'`. */
  side?: Side;
}

/** An indicator, custom indicator or compare series on the chart. */
export interface SourceHandle {
  readonly id: number;
  /** The id of the pane it is in, once it is on the chart; undefined after it was removed or refused. */
  readonly pane: number | undefined;
  /** Styles a plot, by its index or its name. */
  style(plot: number | string, style: PlotStyle): void;
  /** Removes it, and the pane that was made for it. */
  remove(): void;
  /**
   * Its values as the next frame draws them, `[plot][bar]` from bar `from` (an index of the
   * displayed series), cut to the bars there are: during a replay, to the cursor. NaN where a
   * plot has no value. A source the core does not have gives `[]`.
   */
  values(options?: ValuesOptions): Promise<number[][]>;
  /** Its plots as they are drawn: name, color, width, dash. `[]` until it is on the chart. */
  plots(): PlotInfo[];
}

export interface IndicatorHandle<P = Record<string, number | string>, N extends string = string> extends SourceHandle {
  /** Changes some parameters, by name or by position. The others stay. */
  set(params: Partial<P> | readonly (number | string)[]): void;
  style(plot: number | N, style: PlotStyle): void;
}

/** One price scale. */
export interface PriceScale {
  setMode(mode: ScaleMode): void;
  /** Fixes the bottom and the top, in the units of the labels (percent for a percent scale). */
  setRange(range: { from: number; to: number }): void;
  /** `true`: the scale fits its data again. A scale stops being automatic with `setRange`. */
  setAuto(auto?: true): void;
}

export interface CompareOptions {
  color?: Color;
  /** The legend title. Default the symbol. */
  name?: string;
  /** For bars: their interval, as in `setData`. Default the median gap. */
  interval?: number | string;
}

export interface DataOptions {
  /**
   * The nominal time from one bar to the next: a whole number of milliseconds, or a count
   * and a unit such as `'1s'`, `'15m'`, `'4h'`, `'1d'`, `'1w'`. Left out, it is the median
   * gap between consecutive bars.
   */
  interval?: number | string;
  /** Decimal places of a price label, 0 to 12. Left out, the core chooses. */
  pricePrecision?: number;
}

/** What `on('error')` reports for an indicator: the source and the code of the core's SourceError, if any. */
export interface SourceError extends Error {
  source?: number;
  /** 1 unknown kind, 2 too many parameters, 3 not finite, 4 out of range, 5 not a whole number, 6 invalid combination. */
  code?: number;
}

/** What `on('range')` reports: the times of the first and last visible bars, and their indexes. */
export interface VisibleRange {
  from: number;
  to: number;
  firstIndex: number;
  lastIndex: number;
}

/** The events of a chart and what each handler receives. */
export interface ChartEvents {
  range: VisibleRange;
  feedState: FeedState;
  error: SourceError;
  /** A drawing was made: by the user, by code, by an import, a clone, an undo or a redo. */
  'drawing:created': Drawing;
  /** A drawing changed: its anchors, style, flags, order or pane. */
  'drawing:changed': Drawing;
  'drawing:removed': { id: number };
  /** The core refused a drawing command. Without a handler it goes to `on('error')`. */
  'drawing:rejected': DrawingRejection;
  /** The selected drawing, or null. */
  selection: { id: number | null };
  /** The armed tool, and whether it stays armed after a drawing. */
  tool: { tool: string | number; stay: boolean };
  /** An alert of a drawing fired. */
  alert: AlertEvent;
  /** The user pressed on a drawing of a signal. */
  'signal:click': { id: number };
  /** The bar under the crosshair changed, or its pane: `index` −1 and nulls when there is none. */
  crosshair: CrosshairBar;
  /** The replay changed: its mode, cursor, speed, sub-bars or picking. */
  replay: ReplayState;
  /**
   * A level of an order line was dropped (phase `'done'`) or its drag was cancelled (`'cancelled'`):
   * `which` is `'price'` or `'price2'`. The line stays where it was dropped until it is set again.
   */
  'order:drag': LevelDrag;
  /** The cancel button of an order line was pressed. The line stays until it is removed. */
  'order:cancel': { id: number };
  /** The close button of a position line was pressed. */
  'position:close': { id: number };
  /** The stop-loss (`which` `'stop'`) or take-profit (`'target'`) of a position line was dropped, or its drag cancelled. */
  'position:drag': LevelDrag;
  /** A stop-loss or take-profit is being dragged: where it is now, phase `'moving'`. */
  'position:moving': LevelDrag;
  /** The entry of trade `index` (in the order the trades were sent) was pressed. */
  'trade:click': { index: number };
  /** A level of an order line is being dragged: where it is now, phase `'moving'`. */
  'order:moving': LevelDrag;
  /**
   * Something `saveLayout` saves changed: drawings, indicators, panes, scales, type, interval,
   * symbol, time zone, theme. At most once a frame; once for a whole `loadLayout`, when it is shown.
   */
  layout: undefined;
  /** An indicator, custom indicator or compare series was added. */
  'indicator:added': { id: number; name: string; pane: number };
  /** One was removed, also with its pane, or refused by the core. */
  'indicator:removed': { id: number };
  /** The panes or their price scales changed, by code or by the user: every pane, top to bottom. */
  'pane:changed': PaneState[];
}

export interface Chart {
  /**
   * Resolves after the first frame is painted with the core loaded. Rejects if the core
   * cannot be loaded or the first frame fails; the chart is then destroyed.
   */
  readonly ready: Promise<void>;
  /**
   * Replaces the series and stops any feed. `bars` is an array of `{ time, open, high, low,
   * close, volume }` or one column per field (`{ time: Float64Array, … }`); `time` is
   * milliseconds since the Unix epoch and `volume` may be left out. The bars are copied.
   * Throws, and changes nothing, if a bar cannot be shown; the message names the bar.
   */
  setData(bars: Bars, options?: DataOptions): void;
  /** Loads another symbol from the feed. Resolves when its first page of history is shown. */
  setSymbol(symbol: string): Promise<void>;
  /**
   * Shows another interval. With a feed, it reloads from the feed's best base interval;
   * with static data, the core combines the bars it has. Resolves when it is shown.
   */
  setInterval(interval: string): Promise<void>;
  /** `'UTC'`, `'local'` or an IANA name. Throws for a name `Intl` does not know. */
  setTimeZone(timeZone: string): void;
  /** Replaces the feed and loads `symbol` at `interval` from it. */
  setFeed(feed: DataFeed, options: { symbol: string; interval?: string }): Promise<void>;
  /** Calls `handler` on each event `name`. Returns a function that stops it. */
  on<K extends keyof ChartEvents>(name: K, handler: (value: ChartEvents[K]) => void): () => void;
  /** Selects the palette, and removes the colors `setStyle` set. */
  setTheme(theme: Theme): void;
  /**
   * How the main series is drawn. Renko, Kagi, Line Break and Point & Figure take parameters,
   * checked here: a mistake throws and changes nothing. Their elements take the place of the
   * bars for the time scale, indicators, the readout and the crosshair event.
   */
  setType<T extends ChartType>(type: T, options?: T extends keyof ChartTypeOptions ? ChartTypeOptions[T] : never): void;
  /** Replaces colors of the theme, until the next `setTheme`. */
  setStyle(colors: StyleColors): void;
  /** Adds a pane below the others, `weight` its share of the height (default 1). Returns its id. */
  addPane(weight?: number): number;
  /** Removes a pane and what is in it. The main pane, 0, stays. */
  removePane(pane: number): void;
  /** The shares of the height, by pane id: `{ 0: 3, [rsi.pane]: 1 }`. */
  setPaneWeights(weights: Record<number, number>): void;
  /** A price scale: of pane `pane` (default the main pane, 0), on side `side` (default `'right'`). */
  scale(side?: Side, pane?: number | SourceHandle): PriceScale;
  /** The panes and their price scales as the core last reported them, top to bottom. */
  panes(): PaneState[];
  /**
   * Shows the bars from time `from` to time `to` (milliseconds or Dates) across the plot. Until
   * the user pans or zooms, a new width shows the same bars. Throws for a range that is none.
   */
  setVisibleRange(range: { from: number | Date; to: number | Date }): void;
  /** The bars in view, as `on('range')` last reported them; null before the first frame with bars. */
  visibleRange(): VisibleRange | null;
  /** Decimal places of prices, 0 to 12; `'auto'` (or undefined) goes back to the data's. Throws for another value. */
  setPrecision(precision: number | 'auto' | undefined): void;
  setCalendar(calendar: Calendar): void;
  /** Puts the price axis on the left, for right-to-left layouts, or back on the right. */
  setPriceAxisSide(side: Side): void;
  /**
   * Shows the crosshair at a time (and a price, default the close of the bar there) of the main
   * pane, as charts that follow each other do; null removes it. The pointer takes its place.
   */
  setCrosshair(at: { time: number | Date; price?: number } | number | null): void;
  /** How the crosshair follows the pointer: `'normal'`, `'magnet'` or `'hidden'`. */
  setCrosshairMode(mode: CrosshairMode): void;
  crosshairMode(): CrosshairMode;
  /** The feed's symbol; undefined for static data. */
  symbol(): string | undefined;
  /** The interval shown, such as `'1h'`. */
  interval(): string;
  type(): ChartType;
  /** The theme's name, and its colors with what `setStyle` replaced. */
  theme(): { name: Theme; colors: ThemeColors };
  /**
   * The whole layout as JSON: symbol, interval, type, time zone, theme, calendar, axis side,
   * precision, panes and their scales, indicators and drawings. Resolves once the drawings are read.
   */
  saveLayout(): Promise<LayoutJson>;
  /**
   * Replaces the layout with one `saveLayout` gave, as an object or its JSON text. Rejects, and
   * changes nothing, for a document it cannot read or of another version. Resolves when it is shown.
   */
  loadLayout(layout: LayoutJson | string): Promise<void>;
  /**
   * Adds a built-in indicator (by name or kind number) or one made with `registerIndicator`.
   * Parameters are by name (`{ length: 14 }`) or by position; a choice is its name or its
   * index. A mistake in them is reported through `on('error')`, and the handle does nothing.
   */
  addIndicator<K extends IndicatorName>(
    name: K,
    params?: IndicatorParams[K] | readonly (number | string)[],
    options?: PlaceOptions,
  ): IndicatorHandle<IndicatorParams[K], IndicatorPlots[K]>;
  addIndicator(name: string | number, params?: Record<string, number | string> | readonly (number | string)[], options?: PlaceOptions): IndicatorHandle;
  /**
   * Draws another series over the price, in percent from the first visible bar: a symbol,
   * loaded through the chart's feed and followed live, or bars. The first one puts the
   * main price scale in percent mode.
   */
  addCompare(symbolOrBars: string | Bars, options?: CompareOptions): SourceHandle;
  /** The drawings: tools for the user, drawings by code, undo, save and load. Loaded on first use. */
  readonly drawings: Drawings;
  /** The signal overlay: signals the application computed, drawn through a mapping table. Loaded on first use. */
  readonly signals: Signals;
  /**
   * Looks for trend lines, channels, wedges and triangles, swings and levels in the displayed
   * bars. Resolves with the candidates, best first; none is drawn until its `add`.
   */
  detect(options?: DetectOptions): Promise<Candidate[]>;
  /**
   * The open, high, low, close and volume of the main series as the next frame draws them,
   * `[plot][bar]`; see `SourceHandle.values`.
   */
  values(options?: ValuesOptions): Promise<number[][]>;
  /** Plays the history back from a bar. Loaded on first use. */
  readonly replay: Replay;
  /** The trading overlay: order lines, position lines and trades the host sends. Loaded on first use. */
  readonly trading: Trading;
  /** Shows the whole series and returns the price scale to automatic. */
  fit(): void;
  /** Re-measures the chart and repaints every layer, now. */
  redraw(): void;
  /**
   * A picture of the chart as it is painted once what was called so far is applied: every
   * layer, composed. Rejects if the chart is destroyed or the browser cannot encode it.
   */
  screenshot(options?: ScreenshotOptions): Promise<Blob>;
  /**
   * Removes the chart's elements and listeners, stops the feed and releases the engine.
   * Safe to call twice. Every other method does nothing afterwards.
   */
  destroy(): void;
}

// The layout size comes from the container alone. `contain: size` keeps what is inside the
// wrapper out of its layout, so the size the chart measures never depends on the size the
// chart set. `touch-action: none` gives every touch gesture to the chart.
const WRAPPER_CSS =
  'position:relative;display:block;width:100%;height:100%;contain:size;overflow:hidden;' +
  'touch-action:none;user-select:none;-webkit-user-select:none;-webkit-touch-callout:none;' +
  '-webkit-tap-highlight-color:transparent;cursor:default';
// `font-variant-numeric` gives digits one width, so that numbers do not shift as they change.
// The canvas has no property for it, but Chromium applies the style of a canvas that is in
// the document to the text drawn on it. Where it is ignored, digits are proportional, and
// widths still add up because kerning is off (see `setFont`).
const CANVAS_CSS =
  'position:absolute;left:0;top:0;display:block;width:100%;height:100%;font-variant-numeric:tabular-nums';

/** CSS pixels for one line of a wheel event that reports lines. */
const WHEEL_LINE = 16;

/** The chart forgets every width it measured when it holds this many. */
const MAX_WIDTHS = 8192;

const CHART_TYPES = 'candles,hollow-candles,bars,line,step-line,area,baseline,high-low,columns,heikin-ashi,renko,kagi,line-break,point-figure'.split(',');
/** The options of types 10 to 13, by type less 10. */
const TYPE_OPTIONS = ['box,wicks', 'reversal', 'lines', 'box,reversal'];

/**
 * The parameters of SetChartType for chart type `type` (`name`): `[mode, value, count, flags]`
 * for types 10 to 13, undefined for the others. Throws for options that break a rule of the
 * specification, so that the core never answers BadPayload.
 */
function chartParams(type: number, name: string, options: unknown): number[] | undefined {
  const given = (options ?? {}) as Record<string, { atr?: unknown; percent?: unknown } | undefined>;
  const allowed = (TYPE_OPTIONS[type - 10] ?? '').split(',');
  const fail = (key: string, value: unknown, rule: string): never => {
    throw rangeError(`${name} ${key} ${show(value)} is not ${rule}`);
  };
  for (const key in given) if (given[key] !== undefined && !allowed.includes(key)) fail('option', key, `one of: ${allowed}`);
  if (type < 10) return undefined;
  // A number above 0 and at most `max`, whole if `whole`; `missing` when left out.
  const num = (key: string, value: unknown, max: number, whole: boolean, missing?: number): number =>
    value === undefined && missing !== undefined
      ? missing
      : typeof value === 'number' && value > 0 && value <= max && (!whole || Number.isInteger(value))
        ? value
        : fail(key, value, whole ? `a whole number from 1 to ${max}` : `a number above 0${max < 1e300 ? ` and at most ${max}` : ', finite'}`);
  // A box or a reversal: a price (mode 0), { atr } (mode 1) or, for Kagi, { percent } (mode 2). Default ATR 14.
  const size = (key: string, value: (typeof given)[string]): number[] =>
    value === undefined
      ? [1, 0, 14]
      : typeof value !== 'object' || !value
        ? [0, num(key, value, Number.MAX_VALUE, false), 0]
        : 'atr' in value
          ? [1, 0, num(`${key}.atr`, value.atr, 500, true)]
          : type === 11 && 'percent' in value
            ? [2, num(`${key}.percent`, value.percent, 100, false), 0]
            : fail(key, value, `a price or { atr: length }${type === 11 ? ' or { percent }' : ''}`);
  return type === 10
    ? [...size('box', given.box), given.wicks ? 1 : 0]
    : type === 11
      ? [...size('reversal', given.reversal), 0]
      : type === 12
        ? [0, 0, num('lines', given.lines, 10, true, 3), 0]
        : [0, num('box', given.box, Number.MAX_VALUE, false, 1), num('reversal', given.reversal, 10, true, 3), 0];
}

const POINTER_TYPES: Record<string, number> = {
  mouse: POINTER_TYPE_MOUSE,
  touch: POINTER_TYPE_TOUCH,
  pen: POINTER_TYPE_PEN,
};

/** The device pixel ratio, or 1 where there is none or it makes no sense. */
function devicePixelRatio(): number {
  const dpr = globalThis.devicePixelRatio;
  return Number.isFinite(dpr) && dpr > 0 ? dpr : 1;
}

/** `value` if it is one of `names`, or a RangeError that lists them. */
const oneOfNames = <T>(names: readonly T[], value: unknown, what: string): T => names[oneOf(names, value, what)];

/** A time in milliseconds, from milliseconds or a Date; NaN for anything else. */
const msOf = (value: unknown): number => Math.round(value instanceof Date ? value.getTime() : typeof value === 'number' ? value : NaN);

/** `0xRRGGBBAA` as `#rrggbbaa`. */
const hex = (rgba: number): string => '#' + (rgba >>> 0).toString(16).padStart(8, '0');

/** The name of an interval of `ms` milliseconds, in the largest unit that divides it. */
function msName(ms: number): string | undefined {
  for (const [unit, length] of [['d', DAY_MS], ['h', 3_600_000], ['m', 60_000], ['s', 1000]] as const) {
    if (ms % length === 0 && ms / length <= 999) return `${ms / length}${unit}`;
  }
  return undefined;
}

function themeNumber(theme: unknown): number {
  if (theme === 'dark') return THEME_DARK;
  if (theme === 'light') return THEME_LIGHT;
  throw rangeError(`theme ${show(theme)} is not 'dark' or 'light'`);
}

/** Bars' interval in ms, from ms or a name; month bars are sent as days and shown as months. */
function barsInterval(interval: unknown): [number, Interval?] {
  if (typeof interval === 'number' && Number.isSafeInteger(interval) && interval > 0) return [interval];
  if (typeof interval === 'string') {
    const parsed = parseInterval(interval);
    if (parsed) return parsed.unit === UNIT_MONTH ? [DAY_MS, parsed] : [nominalMs(parsed)];
  }
  throw (typeof interval === 'string' ? rangeError : typeError)(
    `interval ${show(interval)} is not a whole number of milliseconds above 0, ` +
      `nor a count and a unit (s, m, h, d, w, M) such as '1s', '15m', '4h', '1d', '1w' or '1M'`,
  );
}

function precisionNumber(precision: unknown): number {
  if (precision === undefined) return PRICE_PRECISION_AUTO;
  if (typeof precision === 'number' && Number.isInteger(precision) && precision >= 0 && precision <= 12) {
    return precision;
  }
  throw (typeof precision === 'number' ? rangeError : typeError)(`pricePrecision ${show(precision)} is not a whole number from 0 to 12`);
}

const COLUMNS = ['time', 'open', 'high', 'low', 'close'] as const;

/**
 * Checks bars the way the core does, and returns how many there are. The core answers
 * only "bad payload"; this throws an error that names the first bar that is wrong.
 */
function checkBars(bars: Bars): number {
  const rows = Array.isArray(bars) ? (bars as readonly Bar[]) : undefined;
  const columns = bars as BarColumns;
  let count: number;
  if (rows) {
    count = rows.length;
  } else {
    if (bars === null || typeof bars !== 'object') {
      throw typeError('setData needs an array of bars, or columns { time, open, high, low, close, volume }');
    }
    for (const name of COLUMNS) {
      if (typeof columns[name]?.length !== 'number') throw typeError(`the ${name} column is missing`);
    }
    count = columns.time.length;
    for (const name of [...COLUMNS, 'volume'] as const) {
      const column = columns[name];
      if (column != null && column.length !== count) {
        throw rangeError(`the ${name} column has ${column.length} values and the time column has ${count}`);
      }
    }
  }
  if (count > MAX_BARS) {
    throw rangeError(`${count} bars are more than one call to setData takes (${MAX_BARS})`);
  }

  const notFinite = (i: number, name: string, value: unknown): Error => typeError(`bar ${i} has ${name} ${show(value)}, which is not a finite number`);
  const volumes = columns.volume;
  let previous = 0;
  for (let i = 0; i < count; i++) {
    let time: number, open: number, high: number, low: number, close: number, volume: number;
    if (rows) {
      const bar = rows[i];
      if (bar === null || typeof bar !== 'object') throw typeError(`bar ${i} is ${show(bar)}, not a bar`);
      time = bar.time;
      open = bar.open;
      high = bar.high;
      low = bar.low;
      close = bar.close;
      volume = bar.volume ?? 0;
    } else {
      time = columns.time[i];
      open = columns.open[i];
      high = columns.high[i];
      low = columns.low[i];
      close = columns.close[i];
      volume = volumes ? volumes[i] : 0;
    }
    if (!Number.isFinite(time)) throw notFinite(i, 'time', time);
    if (!Number.isSafeInteger(time)) {
      throw rangeError(`bar ${i} has time ${time}, which is not a whole number of milliseconds`);
    }
    if (i > 0 && time <= previous) {
      throw rangeError(`bar ${i} has time ${time}, which is not after the time of bar ${i - 1} (${previous})`);
    }
    previous = time;
    if (!Number.isFinite(open)) throw notFinite(i, 'open', open);
    if (!Number.isFinite(high)) throw notFinite(i, 'high', high);
    if (!Number.isFinite(low)) throw notFinite(i, 'low', low);
    if (!Number.isFinite(close)) throw notFinite(i, 'close', close);
    if (!Number.isFinite(volume)) throw notFinite(i, 'volume', volume);
  }
  return count;
}

/**
 * The median gap between consecutive bars, for bars that passed `checkBars`. With an even
 * number of gaps it is the lower of the two in the middle, so it is always a gap that
 * occurs. Fewer than two bars have no gap: one minute.
 */
function medianGap(bars: Bars, count: number): number {
  if (count < 2) return 60_000;
  const rows = Array.isArray(bars) ? (bars as readonly Bar[]) : undefined;
  const times = (bars as BarColumns).time;
  const gaps = new Float64Array(count - 1);
  let previous = rows ? rows[0].time : times[0];
  for (let i = 1; i < count; i++) {
    const time = rows ? rows[i].time : times[i];
    gaps[i - 1] = time - previous;
    previous = time;
  }
  gaps.sort();
  return gaps[(count - 2) >> 1];
}

/** Copies bars, so that the caller may change them before the core is ready. */
function copyBars(bars: Bars): Bars {
  if (Array.isArray(bars)) return (bars as readonly Bar[]).map((bar) => ({ ...bar }));
  const columns = bars as BarColumns;
  return {
    time: Float64Array.from(columns.time),
    open: Float64Array.from(columns.open),
    high: Float64Array.from(columns.high),
    low: Float64Array.from(columns.low),
    close: Float64Array.from(columns.close),
    volume: columns.volume ? Float64Array.from(columns.volume) : null,
  };
}

/** The time of bar `i`. */
const timeAt = (bars: Bars, i: number): number =>
  Array.isArray(bars) ? (bars as readonly Bar[])[i].time : (bars as BarColumns).time[i];

let feedModule: Promise<typeof import('./controller.js')> | undefined;
/** The feed controller's module, imported once, when the first chart uses a feed. */
const controllerModule = (): Promise<typeof import('./controller.js')> => (feedModule ??= import('./controller.js'));

/** Below this, a time in milliseconds is before 1973: the times are probably seconds. */
const SECONDS_HINT = 100_000_000_000;

const DAY_MS = 86_400_000;

const EVENT_NAMES = 'range,feedState,error,drawing:created,drawing:changed,drawing:removed,drawing:rejected,selection,tool,alert,signal:click,crosshair,replay,order:drag,order:cancel,position:close,position:drag,position:moving,trade:click,order:moving,layout,indicator:added,indicator:removed,pane:changed'.split(',');
/** Events after which `on('layout')` fires; `indicator:changed` is the chart's own. */
const LAYOUT_EVENTS = 'drawing:created,drawing:changed,drawing:removed,indicator:added,indicator:removed,indicator:changed,pane:changed'.split(',');
const CALENDARS: Calendar[] = ['gregorian', 'jalali'];
const SIDE_NAMES = SIDES as Side[];
/** The names of `ThemeColors` other than the plots, by style key from 0, then keys 27 to 30. */
const COLOR_NAMES = 'background,grid,text,border,up,down,volumeUp,volumeDown,crosshair,crosshairLabel,crosshairText,lastPriceText,title,notice,line,area,baselineUp,baselineDown,level'.split(',');
const TRADING_COLORS = ['buy', 'sell', 'profit', 'loss'];
/** The core's palettes, dark then light: the 31 style keys in order, 8 hex digits each. */
const PALETTES = [
  '0f131aff1d2430ff9ba6b7ff2c3646ff34c98efff2637eff34c98e59f2637e598a96a8ff3b475bfff3f6faff0b0e13ffd5dce6ffc9a25bff4c8df6ff4c8df63334c98e33f2637e339ba6b799f5a524ff4c8df6ffb07cf6ff2ec4d6ffec6fc0ff9cd34bfff0803cffc8d0dcff3b82f6ffef5350ff34c98efff2637eff',
  'fbfcfdffe8ecf1ff556070ffc9d0daff0a8f66ffd63a57ff0a8f6659d63a57596b7686ff2e3847ffffffffffffffffff1f2733ff9a6a1cff2563ebff2563eb260a8f6626d63a572655607099d97706ff2563ebff7c3aedff0891b2ffdb2777ff65a30dffea580cff475569ff2563ebffdc2626ff0a8f66ffd63a57ff',
];
const AUTO_SCALE = { mode: 'normal', auto: true, from: 0, to: 0 } as const;
const VIEW_NAMES = 'SetVisibleRange,SetPriceRange,SetPricePrecision,SetCalendar,SetPriceAxisSide,SetCrosshair,SetCrosshairMode'.split(',');
const CROSSHAIR_MODES: CrosshairMode[] = ['normal', 'magnet', 'hidden'];
const SHOT_TYPES = ['image/png', 'image/jpeg', 'image/webp'];
let layoutModule: Promise<typeof import('./layout.js')> | undefined;

let studiesModule: Promise<typeof import('./studies.js')> | undefined;
let drawingsModule: Promise<typeof import('./drawings.js')> | undefined;
let signalsModule: Promise<typeof import('./signals.js')> | undefined;
let replayModule: Promise<typeof import('./replay.js')> | undefined;
let tradingModule: Promise<typeof import('./trading.js')> | undefined;
let detectModule: Promise<typeof import('./detect.js')> | undefined;

/** Custom indicators by name. */
const customs = new Map<string, IndicatorDefinition>();

/**
 * Registers an indicator computed in JavaScript, for `chart.addIndicator(name)`. Throws for
 * a name that is taken; the rest is checked when it is added, through `on('error')`.
 */
export function registerIndicator<P extends Record<string, number>>(definition: IndicatorDefinition<P>): void {
  const name = definition?.name;
  if (typeof name !== 'string' || typeof definition.compute !== 'function' || customs.has(name)) {
    throw (typeof name === 'string' && typeof definition.compute === 'function' ? rangeError : typeError)(`indicator ${show(name)} is taken, or is not a name with a compute function`);
  }
  customs.set(name, definition as unknown as IndicatorDefinition);
}

/** The wasm option as a promise of what `Engine.load` takes: bytes or a `Response`. */
async function wasmSource(option: ChartOptions['wasm']): Promise<WasmSource> {
  const value = await (option ?? new URL('./nxt.wasm', import.meta.url));
  if (typeof value === 'string' || value instanceof URL) {
    if (typeof fetch !== 'function') throw new Error(`nxaiTick: cannot fetch ${value}: there is no fetch`);
    const response = await fetch(value);
    if (!response.ok) throw new Error(`nxaiTick: could not load the core from ${value} (HTTP ${response.status})`);
    return response;
  }
  return value;
}

/**
 * Mounts a candlestick chart in `container`, at once. The core loads in the background;
 * every method called before it is ready is applied, in order, when it is. `chart.ready`
 * says when the first frame is painted.
 *
 * The chart creates its own elements, which fill the container. The container's CSS decides
 * the chart's size: give the container a height. A container with no height gives a chart
 * of height 0, which is valid and draws nothing.
 *
 * Throws at once for options that are wrong or outside a browser. A core that cannot be
 * loaded rejects `ready` and fires `on('error')`.
 */
export function createChart(container: HTMLElement, options: ChartOptions = {}): Chart {
  if (
    typeof document === 'undefined' ||
    typeof ResizeObserver === 'undefined' ||
    typeof requestAnimationFrame === 'undefined'
  ) {
    throw typeError('createChart needs a browser: document, ResizeObserver and requestAnimationFrame');
  }
  if (!container || typeof container.appendChild !== 'function') {
    throw typeError('createChart needs a container element');
  }
  options ??= {};
  let theme = themeNumber(options.theme ?? 'dark');
  /** The theme of the first frame. A setTheme before the core is ready is queued after it. */
  const initialTheme = theme;
  const fontFamily = options.fontFamily ?? DEFAULT_FONT_FAMILY;
  if (typeof fontFamily !== 'string' || fontFamily.trim() === '') {
    throw typeError(`fontFamily ${show(fontFamily)} is not a CSS font family`);
  }
  const fonts = [fontFamily];
  if (options.onFrame != null && typeof options.onFrame !== 'function') {
    throw typeError(`onFrame ${show(options.onFrame)} is not a function`);
  }
  let zone = resolveTimeZone(options.timeZone ?? 'UTC');
  /** The time zone was chosen: the symbol's is not used. */
  let ownZone = options.timeZone !== undefined;
  for (const key of ['initialBars', 'pageBars', 'staleAfterMs'] as const) {
    const value = options[key];
    if (value !== undefined && !(Number.isSafeInteger(value) && value > 0)) {
      throw (typeof value === 'number' ? rangeError : typeError)(`${key} ${show(value)} is not a whole number above 0`);
    }
  }
  if (options.feed != null) checkFeed(options.feed);
  if (options.interval !== undefined) parseIntervalName(options.interval);
  if (options.worker != null && typeof options.worker !== 'boolean') throw typeError(`worker ${show(options.worker)} is not true or false`);
  // Checked here, before anything is made; applied at the end.
  if (options.calendar !== undefined) oneOf(CALENDARS, options.calendar, 'calendar');
  if (options.priceAxis !== undefined) oneOf(SIDES, options.priceAxis, 'price axis side');
  if (options.precision !== undefined && options.precision !== 'auto') precisionNumber(options.precision);
  if (options.crosshairMode !== undefined) oneOf(CROSSHAIR_MODES, options.crosshairMode, 'crosshair mode');
  // Worker mode needs a worker and canvases that can be handed to it; without them the chart
  // runs here. With `workerPaint: 'page'` (for measurements) the worker sends display lists back.
  const list = (options as { workerPaint?: string }).workerPaint === 'page';
  const remote =
    !!options.worker &&
    typeof Worker === 'function' &&
    typeof OffscreenCanvas === 'function' &&
    typeof HTMLCanvasElement === 'function' &&
    'transferControlToOffscreen' in HTMLCanvasElement.prototype;

  const wrapper = document.createElement('div');
  wrapper.style.cssText = WRAPPER_CSS;
  const webgl = options.renderer === 'webgl';
  // One canvas per layer, stacked in layer order. The contexts are asked for before the
  // core is loaded, so that a missing context fails at once. In worker mode the worker asks.
  // With WebGL2, one canvas holds every layer (see webgl.ts).
  const canvases: HTMLCanvasElement[] = [];
  const surfaces: CanvasRenderingContext2D[] = [];
  // Whether WebGL2 works is known once its module has loaded; until then nothing is painted.
  let glCanvas = webgl && !remote ? document.createElement('canvas') : undefined;
  let gl: import('./webgl.js').GlPainter | undefined;
  const addLayers = (): void => {
    for (let layer = 0; layer < (glCanvas ? 1 : LAYER_COUNT); layer++) {
      const canvas = glCanvas ?? document.createElement('canvas');
      canvas.style.cssText = CANVAS_CSS;
      if (!glCanvas && (!remote || list)) {
        const ctx = canvas.getContext('2d');
        if (!ctx) throw new Error('nxaiTick: 2D canvas is not available');
        surfaces.push(ctx);
      }
      wrapper.appendChild(canvas);
      canvases.push(canvas);
    }
  };
  addLayers();

  let engine: Engine | undefined;
  let destroyed = false;
  /** What was called before the core was ready, in order. */
  const waiting: (() => void)[] = [];
  /** What was called while a module loads (the sources, the drawings), and how many load. */
  let gate: (() => void)[] | undefined;
  let loading = 0;
  /** Runs `action` on the engine now, or when it is ready and nothing is held before it. */
  const withEngine = (action: (engine: Engine) => void): void => {
    if (destroyed) return;
    if (gate) gate.push(() => withEngine(action));
    else if (engine) action(engine);
    else waiting.push(() => action(engine!));
  };

  // ---- Events ----

  const handlers = new Map<string, Set<(value: never) => void>>();
  // Something a layout saves changed: `on('layout')` fires once, after the events already
  // queued, which are those of the same frame.
  let layoutDirty = false;
  /** Layouts being loaded: the changes they make fire one `layout`, once they are shown. */
  let quiet = 0;
  const changed = (): void => {
    if (layoutDirty || quiet) return;
    layoutDirty = true;
    queueMicrotask(() => {
      layoutDirty = false;
      if (!destroyed) emit('layout', undefined);
    });
  };
  const emit = <K extends keyof ChartEvents>(name: K, value: ChartEvents[K]): boolean => {
    if (LAYOUT_EVENTS.includes(name)) changed();
    const set = handlers.get(name);
    if (!set || set.size === 0) return false;
    for (const handler of [...set]) {
      try {
        (handler as (value: ChartEvents[K]) => void)(value);
      } catch (error) {
        if (name !== 'error') reportError(error);
        else console.error(error);
      }
    }
    return true;
  };
  /** An error with no caller to throw to: to `on('error')`, or the console when nobody listens. */
  const reportError = (error: unknown): void => {
    const value = error instanceof Error ? error : new Error(String(error));
    if (!emit('error', value)) console.error(value);
  };

  // ---- Text ----

  // Widths by font string, then by text. The font string is the one the painter draws with.
  const widths = new Map<string, Map<string, number>>();
  let widthCount = 0;
  /** Measures where no layer has a 2D context (WebGL). */
  let spare: CanvasRenderingContext2D | undefined;
  const measure = (font: number, size: number, text: string): number => {
    const key = fontString(fonts, font, size);
    let width = widths.get(key)?.get(text);
    if (width === undefined) {
      if (widthCount >= MAX_WIDTHS) {
        widths.clear();
        widthCount = 0;
      }
      // Layer 0's context does the measuring, with the font settings the painter draws with.
      // The painter sets them again before every text.
      const measurer = (surfaces[0] ?? (spare ??= document.createElement('canvas').getContext('2d')!)) as CanvasRenderingContext2D;
      setFont(measurer, fonts, font, size);
      width = measurer.measureText(text).width;
      let byText = widths.get(key);
      if (!byText) widths.set(key, (byText = new Map()));
      byText.set(text, width);
      widthCount++;
    }
    return width;
  };

  // ---- Feed ----

  /** The controller shown, and one still loading. */
  let controller: FeedController | undefined;
  let pending: FeedController | undefined;
  /** The feed, symbol and interval asked for last; `current` has those of `controller`. */
  let feed: DataFeed | undefined;
  let symbol = options.symbol;
  let shown = options.interval ?? '1m';
  let current: [DataFeed, string | undefined, string] | undefined;

  // ---- What the getters and a layout read ----

  let typeName: ChartType = 'candles';
  let typeOptions: unknown;
  /** The time zone the caller set; undefined while the feed's or UTC applies. */
  let zoneName = options.timeZone;
  let calendar: Calendar = 'gregorian';
  let axisSide: Side = 'right';
  let precision: number | 'auto' = 'auto';
  let crosshair: CrosshairMode = 'normal';
  let lastRange: VisibleRange | null = null;
  let paneStates: PaneState[] = [{ id: 0, weight: 3, right: AUTO_SCALE, left: AUTO_SCALE }];

  // ---- Sources ----

  /** The series as the core has it, for custom indicators. */
  const mirror: Mirror = { bars: [], ms: 60_000, zone: [], session: 0, version: 0, from: Infinity, loads: 0 };
  const touch = (from: number): void => {
    mirror.version++;
    mirror.from = Math.min(mirror.from, from);
  };
  let studies: Studies | undefined;
  /** Source and pane ids share one counter: an indicator's own pane has its id. */
  let nextId = 1;
  const studyHost: StudyHost = {
    mirror,
    command: (len, name, write) => engine!.command(len, name, write),
    error: (error) => reportError(error),
    theme: () => theme,
    feed: () => (controller && current ? { feed: current[0], interval: current[2] } : undefined),
    schedule: () => schedule(),
    emit: (name, value) => queueMicrotask(() => !destroyed && emit(name as 'range', value as VisibleRange)),
  };
  /**
   * `withStudies`, `withDrawings`: runs `action` with what `get` gives once `load` has made
   * it, in the order of the calls. While a module loads, every call to the chart waits.
   */
  const lazily = <T>(get: () => T | undefined, load: () => Promise<unknown>) => {
    let started = false;
    // `missing` runs instead of `action` when the module could not be loaded or the chart is gone.
    return (action: (part: T) => void, missing?: () => void): void => {
      if (destroyed) return missing?.();
      if (!get() && !started) {
        started = true;
        gate ??= [];
        loading++;
        load()
          .catch(reportError)
          .finally(() => {
            started = false; // a load that failed is tried again by the next call
            if (--loading) return;
            const held = gate!;
            gate = undefined;
            for (const run of held) run();
            schedule();
          });
      }
      command(() => {
        const part = get();
        if (part) action(part);
        else missing?.();
      });
    };
  };
  const withStudies = lazily(
    () => studies,
    () =>
      (studiesModule ??= import('./studies.js')).then(
        (module) => {
          if (!destroyed) studies = new module.Studies(studyHost);
        },
        (error) => {
          studiesModule = undefined;
          throw error;
        },
      ),
  );

  let drawings: ChartDrawings | undefined;
  let signals: ChartSignals | undefined;
  let detector: Promise<Detector> | undefined;
  const moduleHost = { command: (...a: [number, string, (view: DataView, offset: number) => void]) => command((e) => e.command(...a)), emit: emit as never, error: reportError };
  const loadDrawings = (): Promise<unknown> =>
    (drawingsModule ??= import('./drawings.js')).then(
      (module) => {
        if (!destroyed) drawings ??= new module.ChartDrawings({ ...moduleHost, wrapper, seen });
      },
      (error) => {
        drawingsModule = undefined;
        throw error;
      },
    );
  const withDrawings = lazily(() => drawings, loadDrawings);
  // The signals come with the drawings: their refusals are DrawingRejected events.
  const withSignals = lazily(
    () => signals,
    () =>
      loadDrawings()
        .then(() => (signalsModule ??= import('./signals.js')))
        .then(
          (module) => {
            if (!destroyed)
              signals = new module.ChartSignals({
                ...moduleHost,
                add: (...args) => (drawingApi as unknown as Drawings).add(...(args as [string, []])),
                detect: (kinds, from, to, sensitivity) =>
                  new Promise((resolve, reject) =>
                    withStudies(
                      (s) => {
                        const on = replay && replay.state.mode !== 'off';
                        const bars = s.barsAt(on ? replay!.state.cursor : null, on ? replay!.subMs : 0);
                        (detector ??= (detectModule ??= import('./detect.js')).then((m) => m.Detector.load(options.detectWasm ?? new URL('./nxt-detect.wasm', import.meta.url))))
                          .then((d) => d.run(bars, kinds, from, to, sensitivity))
                          .then(resolve, (error) => {
                            detector = undefined;
                            reject(error);
                          });
                      },
                      () => reject(new Error('nxaiTick: the studies module did not load, so detect cannot read the bars')),
                    ),
                  ),
              });
          },
          (error) => {
            signalsModule = undefined;
            throw error;
          },
        ),
  );
  // `chart.drawings`, `chart.signals` and the handles call their module by name, in order.
  // Arguments are read when the call is applied: at once, once the chart and the module are ready.
  const forward =
    (method: string, id?: number, via = withDrawings as (action: (part: ChartDrawings | ChartSignals) => void) => void) =>
    (...args: unknown[]): void =>
      via((d) => d.run(method, id, args));
  const toSignals = (method: string, id?: number) => forward(method, id, withSignals as never);
  let replay: ChartReplay | undefined;
  const withReplay = lazily(
    () => replay,
    () =>
      (replayModule ??= import('./replay.js')).then(
        (module) => {
          if (!destroyed)
            replay = new module.ChartReplay({
              ...moduleHost,
              queue: (len, name, write) => engine!.command(len, name, write),
              schedule: () => schedule(),
              frame: () => {
                try {
                  frame();
                } catch (error) {
                  reportError(error);
                }
              },
              now,
              bars: () => [barCount(mirror.bars), mirror.ms],
              feed: () => (controller && current?.[1] !== undefined ? { feed: current[0], symbol: current[1] } : undefined),
            });
        },
        (error) => {
          replayModule = undefined;
          throw error;
        },
      ),
  );
  const values = (id: number, options?: ValuesOptions): Promise<number[][]> =>
    new Promise((resolve, reject) =>
      withReplay(
        // A chart without bars has nothing to ask the core: the main series has five empty plots.
        (r) => (id === 0 && barCount(mirror.bars) === 0 ? resolve([[], [], [], [], []]) : r.values(id, options, resolve, reject)),
        () => reject(new Error(destroyed ? 'nxaiTick: the chart was destroyed before the values came' : 'nxaiTick: the replay module did not load, so values cannot be read')),
      ),
    );
  const replayApi: Record<string, unknown> = {
    get state() {
      return replay?.state ?? { mode: 'off', cursor: null, index: -1, speed: 1, subBars: false, picking: false };
    },
  };
  for (const method of 'start,stop,play,pause,step,back,seek,pick'.split(',')) replayApi[method] = forward(method, undefined, withReplay as never);
  let trading: ChartTrading | undefined;
  const withTrading = lazily(
    () => trading,
    () =>
      (tradingModule ??= import('./trading.js')).then(
        (module) => {
          if (!destroyed) trading = new module.ChartTrading(moduleHost);
        },
        (error) => {
          tradingModule = undefined;
          throw error;
        },
      ),
  );
  const tradingApi: Record<string, unknown> = {};
  // Lines and trades are checked here, when they are called: a mistake throws and sends nothing.
  const dragLine = (id: unknown, line: unknown = 'order'): unknown => lineId(id, `${['order', 'position'][oneOf(['order', 'position'], line, 'line')]} line`);
  const checks: Record<string, (...args: never[]) => unknown> = {
    setOrder: orderLineOf,
    setPosition: positionLineOf,
    setTrades: tradesOf,
    removeOrder: (id: unknown) => lineId(id, 'order line'),
    removePosition: (id: unknown) => lineId(id, 'position line'),
    acceptDrag: dragLine,
    rejectDrag: dragLine,
  };
  for (const method of 'setOrder,removeOrder,setPosition,removePosition,setTrades,clear,acceptDrag,rejectDrag'.split(',')) {
    const send = forward(method, undefined, withTrading as never);
    tradingApi[method] = (...args: unknown[]): void => {
      (checks[method] as ((...args: unknown[]) => unknown) | undefined)?.(...args);
      // Copied, so that a line changed after the call is sent as it was.
      send(...args.map((arg) => (Array.isArray(arg) ? [...arg] : arg && typeof arg === 'object' ? { ...arg } : arg)));
    };
  }
  let nextAlert = 1;
  const drawingHandle = (id: number): DrawingHandle => {
    const handle: Record<string, unknown> = {
      id,
      setAlert(options?: { id?: number }) {
        const alert = options?.id ?? nextAlert;
        if (alert >= nextAlert && alert < 0xffffffff) nextAlert = alert + 1;
        toSignals('setAlert', id)(options, alert);
        return alert;
      },
    };
    for (const method of 'update,remove,lock,hide,select,toFront,toBack'.split(',')) handle[method] = forward(method, id);
    return handle as unknown as DrawingHandle;
  };
  let nextDrawing = 1;
  /** A drawing id was given or seen: the ids `add` hands out go on past it. The core numbers the user's from 2^31. */
  const seen = (id: unknown): void => {
    if (Number.isInteger(id) && (id as number) >= nextDrawing && (id as number) < 0x80000000) nextDrawing = (id as number) + 1;
  };
  const drawingApi: Record<string, unknown> = {
    get: drawingHandle,
    add(...args: [string, unknown, unknown, { id?: number }?]) {
      const id = args[3]?.id ?? nextDrawing;
      seen(id);
      forward('add', id)(...args);
      return drawingHandle(id);
    },
    // The ids of the document are taken now, so that an `add` right after does not reuse one.
    import(json: unknown, options: unknown) {
      try {
        for (const d of (typeof json === 'string' ? JSON.parse(json) : json)?.drawings) seen(d?.id);
      } catch {
        // The drawings module says what is wrong, or the core refuses it: code 7.
      }
      forward('import')(json, options);
    },
    export: () => new Promise((resolve, reject) => withDrawings((d) => d.export(resolve, reject))),
    removeAlert: toSignals('removeAlert'),
    addDetected: (found: Candidate[], style?: unknown) => found.map((c) => c.add(typeof style === 'function' ? style(c) : style)),
  };
  for (const method of 'setTool,remove,clear,undo,redo,setMagnet,setDefaults'.split(',')) drawingApi[method] = forward(method);
  const signalApi: Record<string, unknown> = {};
  for (const method of 'setMap,set,clear'.split(',')) signalApi[method] = toSignals(method);

  const host: FrameHost = {
    surfaces,
    fonts,
    measure,
    cursor: (cursor) => {
      wrapper.style.cursor = CURSOR_NAMES[cursor];
    },
    // The controller answers later, through the queue: it never calls into the core here.
    needHistory: (before, count) => {
      void controller?.needHistory(before, count);
    },
    rangeChanged: (from, to, firstIndex, lastIndex) => {
      studies?.rangeChanged(from, to, firstIndex, lastIndex);
      emit('range', (lastRange = { from, to, firstIndex, lastIndex }));
    },
    sourceError: (id, code, message) => studies?.sourceError(id, code, message),
    error: reportError,
    // In worker mode a frame is timed where it is painted.
    painted: (ms) => onFrame?.(ms),
    event: (...args) => {
      if (args[0] === EVENT_CROSSHAIR) {
        const bar = readCrosshair(...(args.slice(1) as [DataView, number, number, number]));
        queueMicrotask(() => emit('crosshair', bar));
      }
      if (args[0] === EVENT_PANES_CHANGED) {
        const panes = (paneStates = readPanes(...(args.slice(1) as [DataView, number, number, number])));
        queueMicrotask(() => emit('pane:changed', panes));
      }
      drawings?.event(...args);
      signals?.event(...args);
      replay?.event(...args);
      trading?.event(...args);
    },
  };

  // ---- Frames ----

  // The size the core was last told. NaN equals nothing, so the first frame always tells it.
  let sentWidth = Number.NaN;
  let sentHeight = Number.NaN;
  let sentDpr = Number.NaN;

  /** Whether the chart's size or the device pixel ratio differs from what the core was told. */
  const sizeChanged = (): boolean => {
    const { width, height } = wrapper.getBoundingClientRect();
    return width !== sentWidth || height !== sentHeight || devicePixelRatio() !== sentDpr;
  };

  /** Measures the chart. If its size changed, queues a Resize and sizes the canvases. */
  const syncSize = (): void => {
    const { width, height } = wrapper.getBoundingClientRect(); // CSS pixels, fractional
    const dpr = devicePixelRatio();
    if (width === sentWidth && height === sentHeight && dpr === sentDpr) return;
    // Checked here, before a canvas is touched: with a size that is none, the canvases keep
    // their size and their picture.
    if (!(width >= 0 && width < Infinity && height >= 0 && height < Infinity)) {
      throw new Error(`nxaiTick: the chart measures ${width} by ${height} CSS pixels, which is not a size`);
    }
    engine!.resize(width, height, dpr);
    const pixelWidth = Math.round(width * dpr);
    const pixelHeight = Math.round(height * dpr);
    let lost = false;
    for (const ctx of surfaces) {
      const canvas = ctx.canvas;
      // Assigning either one clears the canvas and reallocates it, even with the same value.
      if (canvas.width !== pixelWidth) {
        canvas.width = pixelWidth;
        lost = true;
      }
      if (canvas.height !== pixelHeight) {
        canvas.height = pixelHeight;
        lost = true;
      }
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    }
    if (gl?.size(pixelWidth, pixelHeight, dpr)) lost = true;
    // A canvas that was sized has lost its picture, so every layer must come again.
    if (lost) engine!.invalidate();
    sentWidth = width;
    sentHeight = height;
    sentDpr = dpr;
  };

  let requested: number | undefined;
  /** Asks for one frame at the next display refresh, unless one is already asked for. */
  const schedule = (): void => {
    if (destroyed || !engine || requested !== undefined) return;
    requested = requestAnimationFrame(() => {
      requested = undefined;
      // An error here has no caller: it goes to on('error'), or is thrown as before.
      try {
        frame();
      } catch (error) {
        if (!emit('error', error instanceof Error ? error : new Error(String(error)))) throw error;
      }
    });
  };

  const onFrame = options.onFrame ?? undefined;
  const now = (): number => performance.now();
  /** Called after the next painted frame: the promises of setSymbol and its kind. */
  let painted: (() => void)[] = [];
  /** Resolves once what was called so far is painted: at once, not at a display refresh. */
  const afterPaint = (): Promise<void> =>
    new Promise((resolve) => {
      if (destroyed) return resolve();
      painted.push(resolve);
      withEngine(() =>
        queueMicrotask(() => {
          if (painted.length === 0) return;
          try {
            frame();
          } catch (error) {
            reportError(error);
          }
          for (const done of painted.splice(0)) done();
        }),
      );
    });

  /** Sends what is queued and paints. Takes the place of the frame that was asked for. */
  const frame = (): void => {
    if (destroyed || !engine) return;
    if (requested !== undefined) {
      cancelAnimationFrame(requested);
      requested = undefined;
    }
    const start = onFrame ? now() : 0;
    syncSize();
    if (!gate) {
      studies?.flush();
      // After the sources' own data, so that values are read as this frame draws them.
      replay?.beforeFrame();
    }
    let again: boolean;
    try {
      again = engine.frame(host).again;
    } catch (error) {
      // The Resize may not have reached the core. The next frame sends it again.
      sentWidth = Number.NaN;
      throw error;
    }
    studies?.afterFrame();
    if (again) schedule();
    const done = painted;
    painted = [];
    for (const resolve of done) resolve();
    if (!remote) onFrame?.(now() - start);
  };

  // A new size is painted at once, not at the next display refresh: the observer reports
  // after layout and before the browser paints, so the new size never shows an old picture.
  const onResize = (): void => {
    if (!destroyed && engine && sizeChanged()) frame();
  };
  const observer = new ResizeObserver(onResize);

  // A media query matches one device pixel ratio, so it reports one change, away from that
  // ratio. After each change a new query is made for the new ratio.
  let dprQuery: MediaQueryList | undefined;
  const onDprChange = (): void => {
    if (destroyed) return;
    watchDpr();
    onResize();
  };
  const unwatchDpr = (): void => {
    dprQuery?.removeEventListener('change', onDprChange);
    dprQuery = undefined;
  };
  const watchDpr = (): void => {
    unwatchDpr();
    if (typeof globalThis.matchMedia !== 'function') return;
    dprQuery = globalThis.matchMedia(`(resolution: ${devicePixelRatio()}dppx)`);
    dprQuery.addEventListener('change', onDprChange);
  };

  // ---- Fonts ----

  // A font that finishes loading after text was measured changes the widths of that text.
  // The chart forgets what it measured, and tells the core to forget what it was told; the
  // core then asks again.
  const fontSet = (document as { fonts?: EventTarget }).fonts;
  const onFontsLoaded = (): void => {
    if (destroyed || !engine) return;
    widths.clear();
    widthCount = 0;
    engine.invalidate(true);
    schedule();
  };

  // ---- Input ----
  //
  // Input before the core is ready is dropped: there is nothing on screen to point at.

  const modifiersOf = (event: MouseEvent): number =>
    (event.shiftKey ? MOD_SHIFT : 0) |
    (event.ctrlKey ? MOD_CONTROL : 0) |
    (event.altKey ? MOD_ALT : 0) |
    (event.metaKey ? MOD_META : 0);

  // A double click arrives as a mouse event, which does not say which pointer made it: it
  // is the one that went down last.
  let lastId = 1;
  let lastType = POINTER_TYPE_MOUSE;

  /** Queues a Pointer at the position of `event`, relative to the chart, and asks for a frame. */
  const sendPointer = (kind: number, event: MouseEvent, id: number, type: number): void => {
    if (destroyed || !engine) return;
    const { left, top } = wrapper.getBoundingClientRect();
    const args = [kind, id, event.clientX - left, event.clientY - top, event.buttons, modifiersOf(event), type] as const;
    // While a module loads, the calls made before wait for it: the pointer waits too, so that
    // a click right after the first setTool comes after the SetTool.
    if (gate) gate.push(() => engine!.pointer(...args));
    else engine.pointer(...args);
    schedule();
  };
  const onPointer = (kind: number) => (event: PointerEvent): void => {
    const type = POINTER_TYPES[event.pointerType] ?? POINTER_TYPE_MOUSE;
    if (kind === POINTER_DOWN) {
      lastId = event.pointerId;
      lastType = type;
      // Captured, the pointer keeps reporting to the chart while it is dragged outside.
      try {
        wrapper.setPointerCapture(event.pointerId);
      } catch {
        // The pointer is already gone. Its events still arrive while it is over the chart.
      }
    }
    sendPointer(kind, event, event.pointerId, type);
  };
  const onWheel = (event: WheelEvent): void => {
    if (destroyed) return;
    event.preventDefault(); // the page must not scroll or zoom
    if (!engine) return;
    // The deltas are read before the mode: asked in this order, Firefox answers in pixels.
    let dx = event.deltaX;
    let dy = event.deltaY;
    const mode = event.deltaMode;
    const { left, top, width, height } = wrapper.getBoundingClientRect();
    if (mode === 1) {
      dx *= WHEEL_LINE;
      dy *= WHEEL_LINE;
    } else if (mode === 2) {
      dx *= width;
      dy *= height;
    }
    const args = [event.clientX - left, event.clientY - top, dx, dy, modifiersOf(event)] as const;
    if (gate) gate.push(() => engine!.wheel(...args));
    else engine.wheel(...args);
    schedule();
  };

  const listeners: [string, (event: never) => void, AddEventListenerOptions?][] = [
    ['pointerdown', onPointer(POINTER_DOWN)],
    ['pointermove', onPointer(POINTER_MOVE)],
    ['pointerup', onPointer(POINTER_UP)],
    ['pointercancel', onPointer(POINTER_CANCEL)],
    ['pointerleave', onPointer(POINTER_LEAVE)],
    ['dblclick', (event: MouseEvent) => sendPointer(POINTER_DOUBLE_CLICK, event, lastId, lastType)],
    // Not passive, or preventDefault would be ignored.
    ['wheel', onWheel, { passive: false }],
    // The browser's menu would take the pointer away in the middle of a gesture.
    ['contextmenu', (event: Event) => event.preventDefault()],
  ];

  // ---- Data, feeds and time zones ----

  const command = (action: (engine: Engine) => void): void => {
    withEngine(action);
    schedule();
  };

  const setBars = (e: Engine, bars: Bars, ms: number, precision: number): void => {
    mirror.bars = bars;
    mirror.ms = ms;
    mirror.loads++;
    touch(-Infinity);
    e.setBars(bars, ms, precision);
  };
  const setInterval = (e: Engine, unit: number, count: number): void => {
    mirror.interval = { unit, count };
    touch(-Infinity);
    e.setInterval(unit, count);
  };
  const setZone = (e: Engine, entries: ArrayLike<number>): void => {
    mirror.zone = entries;
    touch(-Infinity);
    e.setTimeZone(entries);
  };

  /** The feed controller's commands, for the core: the engine's methods of the same names. */
  const direct = {} as Record<string, (...args: never[]) => void>;
  for (const key of ['setSymbol', 'setTimeZone', 'setBars', 'setInterval', 'updateBars', 'prependBars', 'tick', 'setFeedState']) {
    direct[key] = (...args) => {
      if (key === 'setBars') warnSeconds(args[0], (args[0] as Bar[]).length);
      command((e) => (e[key as keyof Engine] as (...args: never[]) => void)(...args));
    };
  }

  /** The static series: its time range and its interval, for time zones and setInterval. */
  let staticRange: [number, number] | undefined;
  let staticMs = 0;

  /** Counts loads and stops, so that a load whose controller arrives late knows it was replaced. */
  let loads = 0;
  const stopPending = (): void => {
    loads++;
    pending?.stop();
    pending = undefined;
  };
  const stopFeed = (): void => {
    stopPending();
    controller?.stop();
    controller = current = undefined;
  };
  /** A load succeeded: its controller replaces the one shown. */
  const promote = (next: FeedController): void => {
    controller?.stop();
    controller = next;
    pending = undefined;
    current = [feed!, symbol, shown];
    staticRange = undefined;
  };

  /** Loads `symbol` at `name` from `feed`. What is shown stays until it succeeds. */
  const load = (next: DataFeed, nextSymbol: string, name: string): Promise<void> => {
    if (destroyed) return Promise.resolve();
    stopPending();
    feed = next;
    symbol = nextSymbol;
    shown = name;
    const token = loads;
    changed();
    // The controller is loaded the first time a feed is used: a chart of static data never
    // downloads it.
    const promise = controllerModule().then(({ FeedController, mirrorSink }) => {
      if (token !== loads || destroyed) return undefined;
      // Only the controller shown reaches the core; a load's first command shows it.
      const inner = mirrorSink(direct as unknown as FeedSink, mirror);
      const sink = {} as Record<string, (...args: never[]) => void>;
      for (const [key, method] of Object.entries(inner)) {
        sink[key] = (...args) => {
          if (own === pending) promote(own);
          if (own === controller) (method as (...args: never[]) => void)(...args);
        };
      }
      const own: FeedController = new FeedController({
        feed: next,
        sink: sink as unknown as FeedSink,
        timers: realTimers(),
        timeZone: zone,
        symbolTimeZone: !ownZone,
        initialBars: options.initialBars,
        pageBars: options.pageBars,
        staleAfterMs: options.staleAfterMs,
        onState: (state) => {
          if (own === controller) emit('feedState', state);
        },
        onError: (error) => {
          if (own === controller || own === pending) reportError(error);
        },
      });
      pending = own;
      return own.load(nextSymbol, name).then(
        () => (controller === own ? afterPaint() : undefined),
        (error) => {
          if (own === pending) {
            pending = undefined;
            if (current) [feed, symbol, shown] = current;
            if (!destroyed) reportError(error);
          }
          throw error;
        },
      );
    });
    // Marked as handled, so that a caller who does not await it sees no unhandled rejection.
    promise.catch(() => undefined);
    return promise;
  };

  /** Sends the time-zone table for the static series. */
  const sendStaticZone = (): void => {
    if (!staticRange) return;
    const table = zoneTable(zone, staticRange[0] - DAY_MS, staticRange[1] + 30 * DAY_MS);
    command((e) => setZone(e, table));
  };

  let warnedSeconds = false;
  /** Warns once when bar times look like seconds. */
  const warnSeconds = (bars: Bars, count: number): void => {
    if (!warnedSeconds && count > 0 && timeAt(bars, count - 1) < SECONDS_HINT) {
      warnedSeconds = true;
      console.warn(
        'nxaiTick: the bar times look like seconds since the Unix epoch; the chart takes ' +
          'milliseconds, so multiply them by 1000',
      );
    }
  };

  /** A handle for source `id`. */
  const handle = (id: number): IndicatorHandle => ({
    id,
    get pane() {
      return studies?.paneOf(id);
    },
    set(params) {
      withStudies((s) => s.setParams(id, params));
    },
    style(plot, style) {
      if (!(typeof plot === 'string' || (Number.isInteger(plot) && (plot as number) >= 0))) throw typeError(`plot ${show(plot)} is not a plot index nor a plot name`);
      plotStyle(style);
      const values = { ...style };
      withStudies((s) => s.style(id, plot, values));
    },
    remove() {
      withStudies((s) => s.remove(id));
    },
    values: (options) => values(id, options),
    plots: () => studies?.plots(id) ?? [],
  });
  // ---- The chart ----

  const destroy = (): void => {
    if (destroyed) return;
    destroyed = true;
    stopFeed();
    studies?.destroy();
    drawings?.destroy();
    signals?.destroy();
    replay?.destroy();
    waiting.length = 0;
    if (requested !== undefined) cancelAnimationFrame(requested);
    requested = undefined;
    observer.disconnect();
    unwatchDpr();
    fontSet?.removeEventListener('loadingdone', onFontsLoaded);
    for (const [type, listener, options] of listeners) {
      wrapper.removeEventListener(type, listener as EventListener, options);
    }
    wrapper.remove();
    engine?.free();
    const done = painted;
    painted = [];
    for (const resolve of done) resolve();
  };

  container.appendChild(wrapper);
  for (const [type, listener, options] of listeners) {
    wrapper.addEventListener(type, listener as EventListener, options);
  }
  observer.observe(wrapper);
  watchDpr();
  fontSet?.addEventListener('loadingdone', onFontsLoaded);

  const ready = (async () => {
    let loaded: Engine;
    try {
      loaded = remote
        ? await import('./worker-host.js').then((module) => module.RemoteEngine.start(wasmSource(options.wasm), canvases, fonts, list, webgl))
        : await Engine.load(await wasmSource(options.wasm));
      if (glCanvas) {
        // Painted with WebGL2 until its context is lost or it fails to start; then on 2D layers.
        const toCanvas = (): void => {
          glCanvas!.remove();
          canvases.length = 0;
          glCanvas = gl = host.paint = undefined;
          addLayers();
          sentWidth = Number.NaN;
          engine?.invalidate();
          schedule();
        };
        gl = await import('./webgl.js').then((m) => m.GlPainter.create(glCanvas!, toCanvas), () => undefined);
        if (gl) host.paint = (d) => gl!.paint(d.buffer as ArrayBuffer, d.byteOffset, d.length, fonts);
        else toCanvas();
      }
    } catch (error) {
      if (!destroyed) {
        destroy();
        reportError(error);
      }
      throw error;
    }
    if (destroyed) {
      loaded.free();
      return;
    }
    engine = loaded;
    try {
      // The first frame: Resize, then SetTheme if the theme is not the one a new engine has,
      // then what was called meanwhile, in order.
      syncSize();
      if (initialTheme !== THEME_DARK) loaded.setTheme(initialTheme);
      for (const action of waiting.splice(0)) action();
      frame();
    } catch (error) {
      destroy();
      reportError(error);
      throw error;
    }
  })();
  // Marked as handled: the error also goes to on('error') or the console.
  ready.catch(() => undefined);

  /** Queues a view command: SetVisibleRange to SetCrosshair. */
  const sendView = (tag: number, values: number[]): void =>
    command((e) => e.command(viewLength(tag), VIEW_NAMES[tag - CMD_SET_VISIBLE_RANGE], (view, at) => writeView(view, at, tag, values)));

  /** The close of the last bar at or before `time`, of the series as the chart has it. */
  const closeAt = (time: number): number | undefined => {
    const bars = mirror.bars;
    let low = 0;
    let high = barCount(bars);
    while (low < high) {
      const middle = (low + high) >> 1;
      if (timeAt(bars, middle) <= time) low = middle + 1;
      else high = middle;
    }
    if (low === 0) return undefined;
    return Array.isArray(bars) ? (bars as readonly Bar[])[low - 1].close : (bars as BarColumns).close[low - 1];
  };

  /** Applies a layout `readLayout` checked. Resolves when it is shown. */
  const applyLayout = (layout: LayoutJson): Promise<void> => {
    // What the chart checks itself, before anything changes.
    chartParams(oneOf(CHART_TYPES, layout.type, "the layout's type"), layout.type, layout.typeOptions);
    if (layout.timeZone !== undefined) resolveTimeZone(layout.timeZone);
    parseIntervalName(layout.interval);
    chart.setTheme(layout.theme);
    chart.setType(layout.type as ChartType, layout.typeOptions as never);
    if (layout.timeZone !== undefined) chart.setTimeZone(layout.timeZone);
    chart.setCalendar(layout.calendar);
    chart.setPriceAxisSide(layout.priceAxis);
    chart.setPrecision(layout.precision);
    const weights: Record<number, number> = {};
    withStudies((s) => {
      s.clear();
      for (const pane of layout.panes) {
        weights[pane.id] = pane.weight;
        if (pane.id !== 0) s.addPane(pane.id, pane.weight);
      }
      for (const source of layout.indicators) {
        const { id, name, params, pane, side } = source;
        if (source.symbol !== undefined) s.addCompare(id, source.symbol, {});
        else if (customs.has(name)) s.addCustom(id, customs.get(name)!, params, pane, side);
        else s.addIndicator(id, name, params, pane, side);
        for (const [plot, style] of Object.entries(source.styles)) s.style(id, plot, style);
      }
      s.setPaneWeights(weights);
      for (const pane of layout.panes) {
        for (const side of SIDE_NAMES) {
          const scale = pane[side];
          s.scaleMode(pane.id, side, scale.mode);
          s.scaleRange(pane.id, side, scale.auto ? undefined : { from: scale.from, to: scale.to });
        }
      }
    });
    nextId = Math.max(nextId, ...layout.panes.map((pane) => pane.id + 1), ...layout.indicators.map((source) => source.id + 1));
    chart.drawings.import(layout.drawings, { replace: true });
    if (feed && layout.symbol !== undefined && (layout.symbol !== symbol || layout.interval !== shown)) return load(feed, layout.symbol, layout.interval);
    return layout.interval !== shown ? chart.setInterval(layout.interval) : afterPaint();
  };

  const chart: Chart = {
    ready,
    setData(bars, options = {}) {
      if (destroyed) return;
      const precision = precisionNumber(options.pricePrecision);
      const [given, months] = options.interval === undefined ? [] : barsInterval(options.interval);
      const count = checkBars(bars);
      warnSeconds(bars, count);
      stopFeed();
      feed = undefined;
      const ms = given ?? medianGap(bars, count);
      shown = months ? (options.interval as string) : (msName(ms) ?? shown);
      const copy = engine ? bars : copyBars(bars);
      staticMs = ms;
      staticRange = count > 0 ? [timeAt(bars, 0), timeAt(bars, count - 1)] : undefined;
      command((e) => setBars(e, copy, ms, precision));
      if (months) command((e) => setInterval(e, months.unit, months.count));
      if (zone !== 'UTC') sendStaticZone();
    },
    setSymbol(next) {
      if (!feed) return Promise.reject(typeError('setSymbol needs a feed: pass one to createChart or setFeed'));
      return load(feed, next, shown);
    },
    setInterval(name) {
      let parsed: Interval;
      try {
        parsed = parseIntervalName(name);
      } catch (error) {
        return Promise.reject(error);
      }
      if (destroyed) return Promise.resolve();
      if (feed && symbol !== undefined) return load(feed, symbol, name);
      // Static data: the core combines the bars it has.
      const room = parsed.unit === UNIT_MONTH || parsed.unit === UNIT_WEEK ? DAY_MS : nominalMs(parsed);
      if (staticMs === 0 || room % staticMs !== 0) {
        return Promise.reject(rangeError(`interval ${name} cannot be built from bars ${staticMs} ms apart`));
      }
      shown = name;
      changed();
      command((e) => setInterval(e, parsed.unit, parsed.count));
      return afterPaint();
    },
    setTimeZone(name) {
      if (destroyed) return;
      zone = resolveTimeZone(name);
      zoneName = name;
      ownZone = true;
      changed();
      pending?.setTimeZone(zone);
      if (controller) controller.setTimeZone(zone);
      else sendStaticZone();
    },
    setFeed(next, { symbol: nextSymbol, interval: name = shown } = {} as { symbol: string }) {
      try {
        checkFeed(next);
        parseIntervalName(name);
      } catch (error) {
        return Promise.reject(error);
      }
      return load(next, nextSymbol, name);
    },
    on(name, handler) {
      if (!EVENT_NAMES.includes(name)) throw rangeError(`there is no event ${show(name)}; there are ${EVENT_NAMES.join(', ')}`);
      if (typeof handler !== 'function') throw typeError(`the handler of ${name} is not a function`);
      let set = handlers.get(name);
      if (!set) handlers.set(name, (set = new Set()));
      const entry = handler as (value: never) => void;
      set.add(entry);
      return () => {
        set!.delete(entry);
      };
    },
    setTheme(name) {
      if (destroyed) return;
      const next = themeNumber(name);
      if (next === theme) return;
      theme = next;
      changed();
      command((e) => {
        studies?.themeChanged();
        e.setTheme(next);
      });
    },
    setType(type, options) {
      const value = CHART_TYPES.indexOf(type);
      if (value < 0) throw rangeError(`chart type ${show(type)} is not one of ${CHART_TYPES.join(', ')}`);
      const params = chartParams(value, type, options);
      typeName = type;
      typeOptions = options === undefined ? undefined : JSON.parse(JSON.stringify(options));
      changed();
      command((e) => e.command(params ? SET_CHART_TYPE_PARAMS_LEN : SET_CHART_TYPE_LEN, 'SetChartType', (view, at) => writeSetChartType(view, at, value, params)));
    },
    setStyle(colors) {
      stylePairs(colors);
      const copy = { ...colors };
      withStudies((s) => s.setStyle(copy));
    },
    addPane(weight = 1) {
      weightOf(weight);
      const id = nextId++;
      withStudies((s) => s.addPane(id, weight));
      return id;
    },
    removePane(pane) {
      paneRef(pane);
      if (pane === 0) throw rangeError('the main pane cannot be removed');
      withStudies((s) => s.removePane(pane));
    },
    setPaneWeights(weights) {
      if (weights === null || typeof weights !== 'object') throw typeError(`pane weights are { [pane id]: weight }, not ${show(weights)}`);
      Object.values(weights).forEach(weightOf);
      const copy = { ...weights };
      withStudies((s) => s.setPaneWeights(copy));
    },
    scale(side = 'right', pane = 0) {
      oneOf(SIDES, side, 'side');
      paneRef(pane);
      return {
        setMode: (mode) => {
          oneOf(MODES, mode, 'scale mode');
          withStudies((s) => s.scaleMode(pane, side, mode));
        },
        setRange: (range) => {
          const [from, to] = priceRange(range);
          withStudies((s) => s.scaleRange(pane, side, { from, to }));
        },
        setAuto: (auto = true) => {
          if (auto !== true) throw typeError(`setAuto takes true, not ${show(auto)}; a price scale stops being automatic when it is given a range: use setRange`);
          withStudies((s) => s.scaleRange(pane, side, undefined));
        },
      };
    },
    panes: () => paneStates.map((pane) => ({ ...pane, right: { ...pane.right }, left: { ...pane.left } })),
    setVisibleRange(range) {
      const from = msOf(range?.from);
      const to = msOf(range?.to);
      if (!(Number.isSafeInteger(from) && Number.isSafeInteger(to) && from <= to)) {
        throw (Number.isSafeInteger(from) && Number.isSafeInteger(to) ? rangeError : typeError)(
          `a visible range is { from, to }, times in milliseconds or Dates with from at most to, not ${show(range?.from)} and ${show(range?.to)}`,
        );
      }
      sendView(CMD_SET_VISIBLE_RANGE, [from, to]);
    },
    visibleRange: () => (lastRange ? { ...lastRange } : null),
    setPrecision(value) {
      const number = value === 'auto' || value === undefined ? PRICE_PRECISION_AUTO : (value as number);
      if (number !== PRICE_PRECISION_AUTO && !(Number.isInteger(number) && number >= 0 && number <= 12)) {
        throw (typeof value === 'number' ? rangeError : typeError)(`precision ${show(value)} is not 'auto' nor a whole number from 0 to 12`);
      }
      precision = number === PRICE_PRECISION_AUTO ? 'auto' : number;
      changed();
      sendView(CMD_SET_PRICE_PRECISION, [number]);
    },
    setCalendar(name) {
      calendar = oneOfNames(CALENDARS, name, 'calendar');
      changed();
      sendView(CMD_SET_CALENDAR, [CALENDARS.indexOf(calendar)]);
    },
    setPriceAxisSide(side) {
      axisSide = oneOfNames(SIDE_NAMES, side, 'price axis side');
      changed();
      sendView(CMD_SET_PRICE_AXIS_SIDE, [SIDE_NAMES.indexOf(axisSide)]);
    },
    setCrosshair(at) {
      if (at == null) return sendView(CMD_SET_CROSSHAIR, []);
      const time = msOf(typeof at === 'object' ? at.time : at);
      const given = typeof at === 'object' ? at.price : undefined;
      if (!Number.isSafeInteger(time) || (given !== undefined && !Number.isFinite(given))) {
        throw typeError(`the crosshair goes to { time, price }, a time in milliseconds and a finite price, not ${show(time)} and ${show(given)}`);
      }
      // Read when it is applied, so that bars set just before count.
      withEngine(() => {
        const price = given ?? closeAt(time);
        if (price !== undefined) sendView(CMD_SET_CROSSHAIR, [time, price]);
      });
    },
    setCrosshairMode(mode) {
      crosshair = oneOfNames(CROSSHAIR_MODES, mode, 'crosshair mode');
      sendView(CMD_SET_CROSSHAIR_MODE, [CROSSHAIR_MODES.indexOf(crosshair)]);
    },
    crosshairMode: () => crosshair,
    symbol: () => (feed ? symbol : undefined),
    interval: () => shown,
    type: () => typeName,
    theme() {
      const palette = PALETTES[theme === THEME_LIGHT ? 1 : 0];
      const replaced = studies?.colors ?? {};
      const color = (key: number): string => (replaced[key] !== undefined ? hex(replaced[key]) : `#${palette.slice(8 * key, 8 * key + 8)}`);
      const colors: Record<string, unknown> = {};
      COLOR_NAMES.forEach((name, key) => (colors[name] = color(key)));
      colors.plots = [0, 1, 2, 3, 4, 5, 6, 7].map((k) => color(19 + k));
      TRADING_COLORS.forEach((name, k) => (colors[name] = color(27 + k)));
      return { name: theme === THEME_LIGHT ? 'light' : 'dark', colors: colors as ThemeColors };
    },
    saveLayout: () =>
      new Promise((resolve, reject) =>
        withStudies(
          (s) => {
            const indicators = s.describe();
            const parts = { symbol: feed ? symbol : undefined, interval: shown, type: typeName, typeOptions, timeZone: zoneName, theme: theme === THEME_LIGHT ? 'light' : 'dark', calendar, priceAxis: axisSide, precision } as const;
            // The export is answered in a frame after the calls before it, with the panes'
            // event of that frame: the panes are read then.
            Promise.all([(layoutModule ??= import('./layout.js')), (drawingApi.export as Drawings['export'])()]).then(
              ([module, drawings]) => resolve(module.makeLayout({ ...parts, panes: paneStates, indicators, drawings })),
              reject,
            );
          },
          () => reject(new Error('nxaiTick: the chart was destroyed, or its studies module did not load')),
        ),
      ),
    loadLayout: (json) =>
      (layoutModule ??= import('./layout.js')).then((module) => {
        const layout = module.readLayout(json);
        quiet++;
        let shown: Promise<void>;
        try {
          shown = applyLayout(layout);
        } catch (error) {
          quiet--;
          throw error;
        }
        // Everything the layout changed fires one `layout`, after the events of the frame that shows it.
        return shown.finally(() => {
          quiet--;
          changed();
        });
      }),
    addIndicator(name: string | number, params?: unknown, place?: PlaceOptions) {
      if (typeof name !== 'string' && !Number.isInteger(name)) throw typeError(`indicator ${show(name)} is not a name nor a kind number`);
      if (params != null && typeof params !== 'object') throw typeError(`the parameters ${show(params)} are not an object such as { length: 14 } nor a list`);
      const id = nextId++;
      const custom = customs.get(name as string);
      const values = Array.isArray(params) ? [...params] : params && typeof params === 'object' ? { ...params } : params;
      const { pane, side } = { ...place };
      withStudies((s) => (custom ? s.addCustom(id, custom, values, pane, side) : s.addIndicator(id, name, values, pane, side)));
      return handle(id);
    },
    addCompare(what, options) {
      if (typeof what !== 'string') {
        if (what === null || typeof what !== 'object') throw typeError(`addCompare takes a symbol or bars, not ${show(what)}`);
        checkBars(what);
      }
      const id = nextId++;
      let copy = what;
      try {
        copy = copyBars(what as Bars);
      } catch {
        // Not bars: the sources module says what is wrong.
      }
      const values = { ...options };
      withStudies((s) => s.addCompare(id, copy, values));
      return handle(id);
    },
    drawings: drawingApi as unknown as Drawings,
    signals: signalApi as unknown as Signals,
    detect: (options) => new Promise((resolve, reject) => withSignals((s) => s.detect(options, resolve, reject))),
    values: (options) => values(0, options),
    replay: replayApi as unknown as Replay,
    trading: tradingApi as unknown as Trading,
    fit() {
      command((e) => e.fit());
    },
    redraw() {
      if (destroyed || !engine) return;
      engine.invalidate();
      frame();
    },
    screenshot({ type = 'image/png', scale }: ScreenshotOptions = {}) {
      try {
        if (typeof type !== 'string') throw typeError(`screenshot type ${show(type)} is not a string such as 'image/png'`);
        oneOf(SHOT_TYPES, type, 'screenshot type');
        if (scale !== undefined && !(numberOf(scale, 'screenshot scale') > 0 && scale <= 16)) throw rangeError(`screenshot scale ${show(scale)} is not above 0 and at most 16`);
      } catch (error) {
        return Promise.reject(error);
      }
      return ready.then(() => {
        if (destroyed) throw new Error('nxaiTick: the chart was destroyed');
        frame();
        const s = scale ?? sentDpr;
        return (engine as { shot?: (type: string, scale: number) => Promise<Blob> | undefined }).shot?.(type, s) ?? compose(canvases, sentWidth, sentHeight, s, type);
      });
    },
    destroy,
  };

  if (options.calendar !== undefined) chart.setCalendar(options.calendar);
  if (options.priceAxis !== undefined) chart.setPriceAxisSide(options.priceAxis);
  if (options.precision !== undefined) chart.setPrecision(options.precision);
  if (options.crosshairMode !== undefined) chart.setCrosshairMode(options.crosshairMode);
  if (options.feed != null && symbol !== undefined) {
    void load(options.feed, symbol, shown);
  } else if (options.feed != null) {
    feed = options.feed;
  }
  return chart;
}

/** The layers composed on one canvas of `width` × `height` CSS pixels at `scale`, encoded as `type`. */
function compose(layers: HTMLCanvasElement[], width: number, height: number, scale: number, type: string): Promise<Blob> {
  const out = document.createElement('canvas');
  out.width = Math.max(1, Math.round(width * scale));
  out.height = Math.max(1, Math.round(height * scale));
  const ctx = out.getContext('2d')!;
  for (const layer of layers) ctx.drawImage(layer, 0, 0, out.width, out.height);
  // A browser that cannot encode `type` gives a PNG, or nothing.
  return new Promise((resolve, reject) =>
    out.toBlob((blob) => (blob && blob.type === type ? resolve(blob) : reject(new Error(`nxaiTick: the browser could not encode the screenshot as ${type}`))), type),
  );
}

/** Checks that `feed` has the methods of a DataFeed. */
function checkFeed(feed: unknown): void {
  const value = feed as DataFeed;
  for (const method of ['resolveSymbol', 'getBars', 'subscribe'] as const) {
    if (typeof value?.[method] !== 'function') {
      throw typeError(`the feed has no ${method} method, so it is not a DataFeed`);
    }
  }
}

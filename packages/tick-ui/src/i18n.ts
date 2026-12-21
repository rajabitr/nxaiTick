// Message catalogs: English built in, others registered (`@nxai/tick-ui/locales/fa` registers
// Persian). `t(key)` looks a key up in the current locale, then in English, then makes a name
// from the key itself (`tool.trend_line` → "Trend line").

export type Messages = Record<string, string>;

interface Locale {
  messages: Messages;
  rtl: boolean;
  /** The digits numbers are written with, `'0123456789'` or another set of ten. */
  digits?: string;
}

/** English. Tool names not listed here are made from the tool's name. */
export const en: Messages = {
  'ui.tools': 'Drawing tools',
  'ui.topBar': 'Chart controls',
  'ui.favourites': 'Favourites',
  'ui.favAdd': 'Add to favourites',
  'ui.favRemove': 'Remove from favourites',
  'ui.more': 'More {name}',
  'ui.magnet': 'Magnet',
  'ui.magnet.off': 'Off',
  'ui.magnet.weak': 'Weak magnet',
  'ui.magnet.strong': 'Strong magnet',
  'ui.lockAll': 'Lock all drawings',
  'ui.hideAll': 'Hide all drawings',
  'ui.removeAll': 'Remove all drawings',
  'ui.keepTool': 'Keep the tool after drawing',
  'ui.symbol': 'Symbol',
  'ui.symbolSearch': 'Search a symbol',
  'ui.interval': 'Interval',
  'ui.customInterval': 'Custom interval, such as 7m or 2h',
  'ui.add': 'Add',
  'ui.chartType': 'Chart type',
  'ui.indicators': 'Indicators',
  'ui.undo': 'Undo',
  'ui.redo': 'Redo',
  'ui.settings': 'Settings',
  'ui.screenshot': 'Take a screenshot',
  'ui.layout': 'Layout',
  'ui.fullscreen': 'Full screen',
  'ui.objects': 'Object tree',
  'ui.apply': 'Apply',
  'ui.cancel': 'Cancel',
  'ui.close': 'Close',
  'ui.ok': 'OK',
  'ui.remove': 'Remove',
  'ui.color': 'Colour',
  'ui.width': 'Width',
  'ui.lineStyle': 'Line style',
  'ui.solid': 'Solid',
  'ui.dashed': 'Dashed',
  'ui.dotted': 'Dotted',
  'ui.noResults': 'Nothing found',
  'ui.visible': 'Visible',
  'ui.saved': 'Screenshot saved',
  'ui.ivShort': '{n}{u}',
  'ui.unit.s': 'second',
  'ui.unit.m': 'minute',
  'ui.unit.h': 'hour',
  'ui.unit.d': 'day',
  'ui.unit.w': 'week',
  'ui.unit.M': 'month',
  'ui.units.s': 'seconds',
  'ui.units.m': 'minutes',
  'ui.units.h': 'hours',
  'ui.units.d': 'days',
  'ui.units.w': 'weeks',
  'ui.units.M': 'months',
  'ui.short.s': 's',
  'ui.short.m': 'm',
  'ui.short.h': 'h',
  'ui.short.d': 'D',
  'ui.short.w': 'W',
  'ui.short.M': 'M',
  'ui.background': 'Background',
  'ui.error': 'Error: {message}',
  'layout.1': 'One chart',
  'layout.2h': 'Two, side by side',
  'layout.2v': 'Two, one above the other',
  'layout.3': 'Three',
  'layout.4': 'Four',
  'layout.6': 'Six',
  'layout.8': 'Eight',
  'group.cursors': 'Cursors',
  'group.lines': 'Lines',
  'group.channels': 'Channels',
  'group.pitchforks': 'Pitchforks',
  'group.gannfib': 'Gann and Fibonacci',
  'group.patterns': 'Patterns',
  'group.elliott': 'Elliott waves and cycles',
  'group.shapes': 'Shapes',
  'group.text': 'Text and notes',
  'group.measure': 'Measure and forecast',
  'type.candles': 'Candles',
  'type.hollow-candles': 'Hollow candles',
  'type.bars': 'Bars',
  'type.line': 'Line',
  'type.step-line': 'Step line',
  'type.area': 'Area',
  'type.baseline': 'Baseline',
  'type.high-low': 'High-low',
  'type.columns': 'Columns',
  'type.heikin-ashi': 'Heikin Ashi',
  'type.renko': 'Renko',
  'type.kagi': 'Kagi',
  'type.line-break': 'Line break',
  'type.point-figure': 'Point & figure',
  'tool.cursor': 'Cross',
  'tool.arrow_cursor': 'Arrow',
  'tool.extended': 'Extended line',
  'tool.disjoint_angle': 'Disjoint channel',
  'tool.flat_bottom': 'Flat top/bottom',
  'tool.fib_retracement': 'Fib retracement',
  'tool.fib_trend_ext': 'Trend-based Fib extension',
  'tool.fib_channel': 'Fib channel',
  'tool.fib_timezone': 'Fib time zone',
  'tool.fib_trend_time': 'Trend-based Fib time',
  'tool.fib_speed_resist_fan': 'Fib speed resistance fan',
  'tool.fib_speed_resist_arcs': 'Fib speed resistance arcs',
  'tool.fib_circles': 'Fib circles',
  'tool.fib_spiral': 'Fib spiral',
  'tool.fib_wedge': 'Fib wedge',
  'tool.schiff_pitchfork_modified': 'Modified Schiff pitchfork',
  'tool.gannbox': 'Gann box',
  'tool.gannbox_square': 'Gann square',
  'tool.gannbox_fixed': 'Gann square, fixed',
  'tool.gannbox_fan': 'Gann fan',
  'tool.abcd_pattern': 'ABCD pattern',
  'tool.xabcd_pattern': 'XABCD pattern',
  'tool.3divers_pattern': 'Three drives pattern',
  'tool.elliott_impulse_wave': 'Elliott impulse wave (12345)',
  'tool.elliott_correction': 'Elliott correction wave (ABC)',
  'tool.elliott_triangle_wave': 'Elliott triangle wave (ABCDE)',
  'tool.elliott_double_combo': 'Elliott double combo (WXY)',
  'tool.elliott_triple_combo': 'Elliott triple combo (WXYXZ)',
  'tool.fixed_range_volume_profile': 'Fixed range volume profile',
  'tool.icon': 'Icon',
};

const locales = new Map<string, Locale>([['en', { messages: en, rtl: false }]]);
const loaders: Record<string, () => Promise<unknown>> = { fa: () => import('./locales/fa.js') };
const listeners = new Set<() => void>();
let current = 'en';
let digitSet: string | undefined;

/** Adds or replaces a catalog. `rtl`: the chrome is laid out right to left. */
export function registerLocale(name: string, messages: Messages, options: { rtl?: boolean; digits?: string } = {}): void {
  locales.set(name, { messages, rtl: !!options.rtl, digits: options.digits });
}

/**
 * Switches every element to `name`, loading a built-in catalog (`'fa'`) on first use. With
 * `digits: 'native'` numbers in the chrome use the locale's digits (Persian for `fa`);
 * `'latin'` keeps 0–9. Resolves when the elements show the new locale.
 */
export async function setLocale(name: string, options: { digits?: 'native' | 'latin' } = {}): Promise<void> {
  if (!locales.has(name) && loaders[name]) await loaders[name]();
  if (!locales.has(name)) throw new Error(`nxaiTick UI: no locale "${name}"; registerLocale it first`);
  current = name;
  const native = locales.get(name)!.digits;
  digitSet = options.digits === 'latin' ? undefined : options.digits === 'native' ? native : digitSet && native;
  for (const listener of [...listeners]) listener();
}

export const getLocale = (): string => current;
export const isRtl = (): boolean => !!locales.get(current)?.rtl;
/** Whether numbers are written with the locale's own digits. */
export const nativeDigits = (): boolean => !!digitSet;

/** Calls `listener` after each locale change. Returns a function that stops it. */
export function onLocaleChange(listener: () => void): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

/** Writes the digits of `text` in the locale's digits, when that is chosen. */
export function digits(text: string | number): string {
  const set = digitSet;
  return set ? String(text).replace(/[0-9]/g, (d) => set[+d]) : String(text);
}

const humanize = (key: string): string => {
  const name = key.slice(key.indexOf('.') + 1).replace(/_/g, ' ');
  return name.charAt(0).toUpperCase() + name.slice(1);
};

/** The message `key` with `{name}` placeholders filled in; numbers in `vars` follow `digits`. */
export function t(key: string, vars?: Record<string, string | number>): string {
  const text = locales.get(current)?.messages[key] ?? en[key] ?? humanize(key);
  return vars ? text.replace(/\{(\w+)\}/g, (_, name) => (typeof vars[name] === 'number' ? digits(vars[name]) : String(vars[name] ?? ''))) : text;
}

/** Whether the current locale or English has `key`. */
export const has = (key: string): boolean => key in (locales.get(current)?.messages ?? {}) || key in en;

export const en = {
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
const locales = new Map([['en', { messages: en, rtl: false }]]);
const loaders = { fa: () => import('./locales/fa.js') };
const listeners = new Set();
let current = 'en';
let digitSet;
export function registerLocale(name, messages, options = {}) {
    locales.set(name, { messages, rtl: !!options.rtl, digits: options.digits });
}
export async function setLocale(name, options = {}) {
    if (!locales.has(name) && loaders[name])
        await loaders[name]();
    if (!locales.has(name))
        throw new Error(`nxaiTick UI: no locale "${name}"; registerLocale it first`);
    current = name;
    const native = locales.get(name).digits;
    digitSet = options.digits === 'latin' ? undefined : options.digits === 'native' ? native : digitSet && native;
    for (const listener of [...listeners])
        listener();
}
export const getLocale = () => current;
export const isRtl = () => !!locales.get(current)?.rtl;
export const nativeDigits = () => !!digitSet;
export function onLocaleChange(listener) {
    listeners.add(listener);
    return () => listeners.delete(listener);
}
export function digits(text) {
    const set = digitSet;
    return set ? String(text).replace(/[0-9]/g, (d) => set[+d]) : String(text);
}
const humanize = (key) => {
    const name = key.slice(key.indexOf('.') + 1).replace(/_/g, ' ');
    return name.charAt(0).toUpperCase() + name.slice(1);
};
export function t(key, vars) {
    const text = locales.get(current)?.messages[key] ?? en[key] ?? humanize(key);
    return vars ? text.replace(/\{(\w+)\}/g, (_, name) => (typeof vars[name] === 'number' ? digits(vars[name]) : String(vars[name] ?? ''))) : text;
}
export const has = (key) => key in (locales.get(current)?.messages ?? {}) || key in en;

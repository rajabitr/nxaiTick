export function method(chart, ...names) {
    for (const name of names) {
        const fn = chart?.[name];
        if (typeof fn === 'function')
            return fn.bind(chart);
    }
    return undefined;
}
const call = (chart, names, ...args) => {
    const fn = method(chart, ...names);
    if (!fn)
        return false;
    fn(...args);
    return true;
};
export function setVisibleRange(chart, from, to) {
    const fn = method(chart, 'setVisibleRange');
    if (!fn)
        return false;
    if (fn.length >= 2)
        fn(from, to);
    else
        fn({ from, to });
    return true;
}
export const NAMES = {
    calendar: ['setCalendar'],
    axisSide: ['setPriceAxisSide', 'setPriceScaleSide', 'setAxisSide'],
    precision: ['setPrecision', 'setPricePrecision'],
    crosshairMode: ['setCrosshairMode'],
    crosshair: ['setCrosshair', 'moveCrosshair'],
};
export const can = (chart, what) => !!method(chart, ...NAMES[what]);
export const setCalendar = (chart, calendar) => call(chart, [...NAMES.calendar], calendar);
export const setAxisSide = (chart, side) => call(chart, [...NAMES.axisSide], side);
export const setPrecision = (chart, decimals) => call(chart, [...NAMES.precision], decimals);
export const setCrosshairMode = (chart, mode) => call(chart, [...NAMES.crosshairMode], mode);
export const setCrosshair = (chart, time) => call(chart, [...NAMES.crosshair], time);
export function onMaybe(chart, name, handler) {
    try {
        return chart.on(name, handler);
    }
    catch {
        return () => { };
    }
}

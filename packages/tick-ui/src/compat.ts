// Methods of the chart that only newer versions of `@nxai/tick` have. Each helper calls the
// method when the chart has it and reports whether it did, so the chrome works with both.

import type { Chart } from '@nxai/tick';

type Loose = Record<string, unknown>;
type Fn = (...args: unknown[]) => unknown;

/** The first method of `chart` named in `names`, bound, or undefined. */
export function method(chart: Chart | undefined, ...names: string[]): Fn | undefined {
  for (const name of names) {
    const fn = (chart as unknown as Loose | undefined)?.[name];
    if (typeof fn === 'function') return (fn as Fn).bind(chart);
  }
  return undefined;
}

const call = (chart: Chart, names: string[], ...args: unknown[]): boolean => {
  const fn = method(chart, ...names);
  if (!fn) return false;
  fn(...args);
  return true;
};

/** Shows the bars from time `from` to time `to`. */
export function setVisibleRange(chart: Chart, from: number, to: number): boolean {
  const fn = method(chart, 'setVisibleRange');
  if (!fn) return false;
  // `setVisibleRange(from, to)` or `setVisibleRange({ from, to })`.
  if (fn.length >= 2) fn(from, to);
  else fn({ from, to });
  return true;
}

export const NAMES = {
  calendar: ['setCalendar'],
  axisSide: ['setPriceAxisSide', 'setPriceScaleSide', 'setAxisSide'],
  precision: ['setPrecision', 'setPricePrecision'],
  crosshairMode: ['setCrosshairMode'],
  crosshair: ['setCrosshair', 'moveCrosshair'],
} as const;

export const can = (chart: Chart | undefined, what: keyof typeof NAMES): boolean => !!method(chart, ...NAMES[what]);

export const setCalendar = (chart: Chart, calendar: 'gregorian' | 'jalali'): boolean => call(chart, [...NAMES.calendar], calendar);
export const setAxisSide = (chart: Chart, side: 'left' | 'right'): boolean => call(chart, [...NAMES.axisSide], side);
/** `undefined`: the core chooses. */
export const setPrecision = (chart: Chart, decimals: number | undefined): boolean => call(chart, [...NAMES.precision], decimals);
export const setCrosshairMode = (chart: Chart, mode: string): boolean => call(chart, [...NAMES.crosshairMode], mode);
/** Moves the crosshair of `chart` to bar time `time`, or hides it with null. */
export const setCrosshair = (chart: Chart, time: number | null): boolean => call(chart, [...NAMES.crosshair], time);

/** Subscribes to an event the chart may not have; a no-op when it does not. */
export function onMaybe(chart: Chart, name: string, handler: (value: unknown) => void): () => void {
  try {
    return (chart.on as (name: string, handler: (value: unknown) => void) => () => void)(name, handler);
  } catch {
    return () => {};
  }
}

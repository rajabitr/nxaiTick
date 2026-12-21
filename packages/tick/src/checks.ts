// The checks the chart makes when it is called, before it queues anything, and the errors they
// throw: a TypeError for a value that is not of the kind asked for, a RangeError for one of the
// right kind that is not allowed. The rule is in docs/guides/00-start/errors.md. The modules the
// chart loads later use the same checks.

import { parseColor, show } from './color.js';

export const typeError = (message: string): TypeError => new TypeError(`nxaiTick: ${message}`);
export const rangeError = (message: string): RangeError => new RangeError(`nxaiTick: ${message}`);

/** The index of `value` in `names`, or a RangeError that lists them. */
export function oneOf(names: readonly unknown[], value: unknown, what: string): number {
  const index = names.indexOf(value);
  if (index < 0) throw rangeError(`${what} ${show(value)} is not one of ${names.join(', ')}`);
  return index;
}

/** A finite number; a TypeError for anything else. */
export function numberOf(value: unknown, what: string): number {
  if (typeof value === 'number' && Number.isFinite(value)) return value;
  throw typeError(`${what} ${show(value)} is not a finite number`);
}

export const SIDES = ['right', 'left'];
export const MODES = ['normal', 'log', 'percent', 'indexed'];
export const DASHES = ['solid', 'dashed', 'dotted'];
/** The style keys of `setStyle` from 0; keys 19 to 26 are the plots; 27 to 30 the trading colors. */
export const STYLE_KEYS =
  'background,grid,text,border,up,down,volumeUp,volumeDown,crosshair,crosshairLabel,crosshairText,lastPriceText,title,notice,line,area,baselineUp,baselineDown,level'.split(',');
export const TRADING_KEYS = ['buy', 'sell', 'profit', 'loss'];

/** A pane weight: a number above 0 and finite. */
export function weightOf(weight: unknown): number {
  if (numberOf(weight, 'pane weight') > 0) return weight as number;
  throw rangeError(`pane weight ${show(weight)} is not a number above 0`);
}

/** A pane as `scale` and `removePane` take it: an id, or a source in the pane. */
export function paneRef(ref: unknown): void {
  if (!(Number.isInteger(ref) && (ref as number) >= 0) && typeof (ref as { id?: unknown })?.id !== 'number') {
    throw typeError(`pane ${show(ref)} is not a pane id nor an indicator`);
  }
}

/** A manual price range: `[from, to]`. */
export function priceRange(range: unknown): [number, number] {
  if (range === null || typeof range !== 'object') throw typeError(`a price range is { from, to }, two different finite numbers, not ${show(range)}`);
  const { from, to } = range as { from?: unknown; to?: unknown };
  const what = `a price range is { from, to }, two different finite numbers, not ${show(from)} and ${show(to)}`;
  if (typeof from !== 'number' || typeof to !== 'number') throw typeError(what);
  if (!(Number.isFinite(from) && Number.isFinite(to) && from !== to)) throw rangeError(what);
  return [from, to];
}

/** What `style` takes for one plot, as the wire has it; undefined for what is left out. */
export interface StyleValues {
  rgba?: number;
  width?: number;
  dash?: number;
  hidden?: boolean;
}

export function plotStyle(values: unknown): StyleValues {
  if (values === null || typeof values !== 'object') throw typeError(`a plot style is an object such as { color, width }, not ${show(values)}`);
  const { color, width, dash, hidden } = values as Record<string, unknown>;
  if (width !== undefined && !(numberOf(width, 'plot width') > 0 && (width as number) <= 16)) {
    throw rangeError(`plot width ${show(width)} is not a number above 0 and at most 16`);
  }
  return {
    rgba: color === undefined ? undefined : parseColor(color, 'plot color'),
    width: width as number | undefined,
    dash: dash === undefined ? undefined : oneOf(DASHES, dash, 'dash'),
    hidden: hidden === undefined ? undefined : !!hidden,
  };
}

/** `setStyle`'s colors as pairs of style key and `0xRRGGBBAA`. */
export function stylePairs(colors: unknown): number[] {
  if (colors === null || typeof colors !== 'object') throw typeError(`setStyle takes colors by name, not ${show(colors)}`);
  const pairs: number[] = [];
  for (const [name, color] of Object.entries(colors)) {
    if (color === undefined) continue;
    if (name === 'plots') {
      if (!Array.isArray(color)) throw typeError(`plots ${show(color)} is not a list of colors`);
      if (color.length > 8) throw rangeError(`${color.length} plot colors are more than the 8 there are`);
      color.forEach((plot, k) => pairs.push(19 + k, parseColor(plot, `plot color ${k}`)));
    } else {
      const trading = TRADING_KEYS.indexOf(name);
      pairs.push(trading >= 0 ? 27 + trading : oneOf(STYLE_KEYS, name, 'style'), parseColor(color, name));
    }
  }
  return pairs;
}

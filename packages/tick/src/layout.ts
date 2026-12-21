// A chart's whole layout as JSON: `chart.saveLayout()` and `chart.loadLayout(json)`. The chart
// loads this module the first time either is called. It builds the document from what the
// chart and its modules report, and checks a document before the chart applies it.

import { MODES, rangeError, typeError } from './checks.js';
import { show } from './color.js';
import type { PaneState, ScaleState } from './protocol.js';
import type { SourceState } from './studies.js';

/** The version this chart writes and reads. */
export const LAYOUT_VERSION = 1;

/** A price scale in a layout: `from` and `to` only for a manual one. */
export interface ScaleLayout {
  mode: ScaleState['mode'];
  auto: boolean;
  from?: number;
  to?: number;
}

/** A pane in a layout, top to bottom. */
export interface PaneLayout {
  id: number;
  weight: number;
  right: ScaleLayout;
  left: ScaleLayout;
}

/**
 * What `chart.saveLayout` gives and `chart.loadLayout` takes. Plain JSON: store it as text and
 * hand it back. The keys come in a fixed order, so a layout saved, loaded and saved again
 * gives the same text.
 */
export interface LayoutJson {
  version: 1;
  /** The feed's symbol; left out for static data. */
  symbol?: string;
  interval: string;
  type: string;
  /** The parameters of Renko, Kagi, Line Break and Point & Figure, as `setType` took them. */
  typeOptions?: Record<string, unknown>;
  /** The time zone set with `timeZone` or `setTimeZone`; left out when the feed's applies. */
  timeZone?: string;
  theme: 'dark' | 'light';
  calendar: 'gregorian' | 'jalali';
  priceAxis: 'right' | 'left';
  precision: number | 'auto';
  panes: PaneLayout[];
  indicators: SourceState[];
  /** What `chart.drawings.export()` gives. */
  drawings: { version: number; drawings: unknown[] };
}

/** What the chart knows of itself, for `makeLayout`. */
export interface LayoutParts {
  symbol?: string;
  interval: string;
  type: string;
  typeOptions?: unknown;
  timeZone?: string;
  theme: 'dark' | 'light';
  calendar: 'gregorian' | 'jalali';
  priceAxis: 'right' | 'left';
  precision: number | 'auto';
  panes: readonly PaneState[];
  indicators: SourceState[];
  drawings: { version: number; drawings: unknown[] };
}

const scaleOf = ({ mode, auto, from, to }: ScaleState): ScaleLayout => (auto ? { mode, auto } : { mode, auto, from, to });

/** The layout document, its keys in a fixed order. */
export function makeLayout(parts: LayoutParts): LayoutJson {
  const layout: Record<string, unknown> = { version: LAYOUT_VERSION };
  if (parts.symbol !== undefined) layout.symbol = parts.symbol;
  layout.interval = parts.interval;
  layout.type = parts.type;
  if (parts.typeOptions !== undefined) layout.typeOptions = JSON.parse(JSON.stringify(parts.typeOptions));
  if (parts.timeZone !== undefined) layout.timeZone = parts.timeZone;
  Object.assign(layout, {
    theme: parts.theme,
    calendar: parts.calendar,
    priceAxis: parts.priceAxis,
    precision: parts.precision,
    panes: parts.panes.map((pane) => ({ id: pane.id, weight: pane.weight, right: scaleOf(pane.right), left: scaleOf(pane.left) })),
    indicators: parts.indicators,
    drawings: parts.drawings,
  });
  return layout as unknown as LayoutJson;
}


/**
 * A layout document, from an object or its JSON text, checked. Throws an error that names
 * the first thing that is wrong; a version other than 1 is refused before anything else.
 */
export function readLayout(json: unknown): LayoutJson {
  let value = json;
  if (typeof json === 'string') {
    try {
      value = JSON.parse(json);
    } catch (error) {
      throw typeError(`the layout is not JSON: ${(error as Error).message}`);
    }
  }
  const fail = (what: string): never => {
    throw typeError(`the layout's ${what}`);
  };
  if (value === null || typeof value !== 'object' || Array.isArray(value)) throw typeError(`a layout is an object that saveLayout gave, not ${show(value)}`);
  const layout = value as Record<string, unknown>;
  if (layout.version !== LAYOUT_VERSION) {
    throw rangeError(`layout version ${show(layout.version)} is not one this chart reads; it reads version ${LAYOUT_VERSION}`);
  }
  const text = (key: string, optional = false): void => {
    if (!(typeof layout[key] === 'string' || (optional && layout[key] === undefined))) fail(`${key} ${show(layout[key])} is not a string`);
  };
  const oneOf = (key: string, names: string[]): void => {
    if (!names.includes(layout[key] as string)) fail(`${key} ${show(layout[key])} is not one of ${names.join(', ')}`);
  };
  text('symbol', true);
  text('interval');
  text('type');
  text('timeZone', true);
  if (layout.typeOptions !== undefined && (layout.typeOptions === null || typeof layout.typeOptions !== 'object')) fail('typeOptions is not an object');
  oneOf('theme', ['dark', 'light']);
  oneOf('calendar', ['gregorian', 'jalali']);
  oneOf('priceAxis', ['right', 'left']);
  const precision = layout.precision;
  if (!(precision === 'auto' || (Number.isInteger(precision) && (precision as number) >= 0 && (precision as number) <= 12))) fail(`precision ${show(precision)} is not 'auto' nor a whole number from 0 to 12`);
  const panes = layout.panes as PaneLayout[];
  if (!Array.isArray(panes) || panes.length < 1 || panes[0]?.id !== 0) fail('panes are not a list that starts with the main pane, id 0');
  const ids = new Set<number>();
  for (const pane of panes) {
    const where = `pane ${show(pane?.id)}`;
    if (!Number.isInteger(pane?.id) || pane.id < 0 || pane.id > 0xfffffffe || ids.has(pane.id)) fail(`${where} has no id of its own`);
    ids.add(pane.id);
    if (!(typeof pane.weight === 'number' && pane.weight > 0 && pane.weight < Infinity)) fail(`${where} weight ${show(pane.weight)} is not a number above 0`);
    for (const side of ['right', 'left'] as const) {
      const scale = pane[side];
      if (!MODES.includes(scale?.mode) || typeof scale.auto !== 'boolean') fail(`${where} ${side} scale is not { mode, auto }`);
      if (!scale.auto && !(Number.isFinite(scale.from) && Number.isFinite(scale.to) && scale.from !== scale.to)) {
        fail(`${where} ${side} scale is manual without a range of two different finite numbers`);
      }
    }
  }
  const indicators = layout.indicators as SourceState[];
  if (!Array.isArray(indicators)) fail('indicators are not a list');
  for (const source of indicators) {
    const where = `indicator ${show(source?.id)}`;
    if (!Number.isInteger(source?.id) || source.id < 1 || source.id > 0xfffffffe) fail(`${where} has no id from 1 up`);
    if (typeof source.name !== 'string') fail(`${where} has no name`);
    if (!ids.has(source.pane)) fail(`${where} is in pane ${show(source.pane)}, which the layout does not have`);
    if (source.side !== 'right' && source.side !== 'left') fail(`${where} side ${show(source.side)} is not right nor left`);
    for (const key of ['params', 'styles'] as const) {
      if (source[key] === null || typeof source[key] !== 'object') fail(`${where} ${key} are not an object`);
    }
    if (source.name === 'compare' && typeof source.symbol !== 'string') fail(`${where} is a compare series without a symbol`);
  }
  const drawings = layout.drawings as LayoutJson['drawings'];
  if (drawings === null || typeof drawings !== 'object' || !Array.isArray(drawings.drawings)) fail('drawings are not what drawings.export() gives');
  return layout as unknown as LayoutJson;
}

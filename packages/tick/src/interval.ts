// Interval names. Shared by the chart, the feed controller and the adapters, and small on
// purpose: an adapter that imports it pulls in nothing else.

import { UNIT_DAY, UNIT_MONTH, UNIT_WEEK } from './protocol.js';

/** An interval as the core takes it: a `UNIT_*` and a count. */
export interface Interval {
  unit: number;
  count: number;
}

const SUFFIX = 'xsmhdwM';
/** Unit numbers by suffix: s 1, m 2, h 3, d 4, w 5, M 6. */
const UNIT_OF: Record<string, number> = { s: 1, m: 2, h: 3, d: 4, D: 4, w: 5, W: 5, M: 6 };
/** Milliseconds of one unit. A month has no fixed length; 30 days is its nominal length. */
const UNIT_LENGTH = [0, 1000, 60_000, 3_600_000, 86_400_000, 604_800_000, 2_592_000_000];
/** The core takes at most one day of seconds, minutes or hours. */
const MOST = [0, 86_400, 1_440, 24, 1e9, 1e9, 1e9];

/**
 * Parses an interval name: a count and a unit, `s` second, `m` minute, `h` hour, `d` day,
 * `w` week, `M` month (`D` and `W` are taken too). Returns undefined for anything else, or
 * for more than a day of seconds, minutes or hours.
 */
export function parseInterval(name: unknown): Interval | undefined {
  if (typeof name !== 'string') return undefined;
  const parts = name.match(/^([1-9]\d{0,8})([smhdDwWM])$/);
  if (!parts) return undefined;
  const unit = UNIT_OF[parts[2]];
  const count = Number(parts[1]);
  return count <= MOST[unit] ? { unit, count } : undefined;
}

/** Parses an interval name, or throws an error that says what names look like. */
export function interval(name: unknown): Interval {
  const parsed = parseInterval(name);
  if (!parsed) {
    throw new (typeof name === 'string' ? RangeError : TypeError)(
      `nxaiTick: interval ${JSON.stringify(name)} is not a count and a unit (s, m, h, d, w, M) ` +
        `such as '1s', '15m', '4h', '1d', '1w' or '1M'`,
    );
  }
  return parsed;
}

/** The canonical name of an interval: `'15m'`, `'1d'`, `'1M'`. */
export function intervalName(value: Interval): string {
  return `${value.count}${SUFFIX[value.unit]}`;
}

/** The nominal length of an interval in milliseconds. A month counts 30 days. */
export function intervalMs(value: Interval): number {
  return value.count * UNIT_LENGTH[value.unit];
}

/**
 * Whether bars of `base` can be combined into bars of `target`. Fixed lengths must divide.
 * Weeks and months are calendar buckets (weeks start on Monday), so they are made of
 * anything that divides a day, or of weeks or months whose count divides. Seven-day bars
 * do not make weeks: fixed buckets align to the epoch, a Thursday.
 */
export function divides(base: Interval, target: Interval): boolean {
  if (base.unit === UNIT_MONTH || base.unit === UNIT_WEEK) {
    return target.unit === base.unit && target.count % base.count === 0;
  }
  const room = target.unit === UNIT_MONTH || target.unit === UNIT_WEEK ? UNIT_LENGTH[UNIT_DAY] : intervalMs(target);
  return room % intervalMs(base) === 0;
}

/**
 * The interval to ask a feed for, so that the core can show `target`: `target` itself when
 * the feed lists it, otherwise the largest listed interval that divides it. The largest one
 * keeps history requests small. Undefined when none does.
 */
export function chooseBase(target: Interval, listed: readonly string[]): Interval | undefined {
  let best: Interval | undefined;
  for (const name of listed) {
    const base = parseInterval(name);
    if (!base) continue;
    if (base.unit === target.unit && base.count === target.count) return base;
    if (divides(base, target) && (!best || intervalMs(base) > intervalMs(best))) best = base;
  }
  return best;
}

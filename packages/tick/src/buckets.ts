// Buckets of time as the core cuts them (crates/nxt-core/src/period.rs, zone.rs), so that
// the chart's copy of the series agrees with the core's bar for bar.

import { type Interval, intervalMs } from './interval.js';

const DAY = 86_400_000;
/** No offset from UTC is larger. */
const MAX_OFFSET = 18 * 3_600_000;

/** A period: 0 milliseconds, 1 days, 2 weeks, 3 months; and its length or count. */
export type Period = [number, number];

/** The period of a base series loaded with this interval, as the core reads SetBars. */
export const periodOfMs = (ms: number): Period =>
  ms % (7 * DAY) === 0 ? [2, ms / (7 * DAY)] : ms % DAY === 0 ? [1, ms / DAY] : [0, Math.max(1, ms)];

/** The period of a SetInterval. */
export const periodOf = (value: Interval): Period => (value.unit <= 3 ? periodOfMs(intervalMs(value)) : [value.unit - 3, value.count]);

/** Whether bars of `period` can be built from bars of `base`. */
export function builds(period: Period, base: Period): boolean {
  const [u, n] = period;
  const [b, m] = base;
  if (u === b && n === m) return true;
  if (b === 0) return u === 0 ? n % m === 0 : DAY % m === 0;
  return u === b ? n % m === 0 : b === 1 && m === 1 && u > 1;
}

/** Bucket rules of one chart: its time-zone table and session start. */
export class Clock {
  constructor(
    private readonly zone: ArrayLike<number>,
    private readonly session: number,
  ) {}

  /** The entry of the table in force at `t`; entry 0 before the first one. */
  private entry(t: number): number {
    let low = 0;
    let high = this.zone.length >> 1;
    while (low < high) {
      const middle = (low + high) >> 1;
      if (this.zone[2 * middle] <= t) low = middle + 1;
      else high = middle;
    }
    return Math.max(0, low - 1);
  }

  private local(t: number): number {
    return this.zone.length ? t + this.zone[2 * this.entry(t) + 1] * 1000 : t;
  }

  /** The first instant whose local time is `local` or later. */
  private firstAt(local: number): number {
    const zone = this.zone;
    const count = zone.length >> 1;
    if (count === 0) return local;
    const high = local + MAX_OFFSET;
    let best = high;
    for (let e = this.entry(local - MAX_OFFSET); e <= this.entry(high); e++) {
      const end = e + 1 < count ? zone[2 * e + 2] : Infinity;
      const candidate = Math.max(e === 0 ? -Infinity : zone[2 * e], local - zone[2 * e + 1] * 1000);
      if (candidate < end && candidate < best) best = candidate;
    }
    return best;
  }

  private dayStart(day: number): number {
    return this.firstAt(day * DAY + this.session);
  }

  /** The trading day that holds `t`. */
  private day(t: number): number {
    let day = Math.floor((this.local(t) - this.session) / DAY);
    let start = this.dayStart(day);
    for (let i = 0; i < 4; i++) {
      if (start > t) start = this.dayStart(--day);
      else if (this.dayStart(day + 1) <= t) start = this.dayStart(++day);
      else break;
    }
    return day;
  }

  /** The start of the bucket of `period` that holds `t`. */
  start([unit, n]: Period, t: number): number {
    if (unit === 0) return Math.floor((t - this.session) / n) * n + this.session;
    const day = this.day(t);
    if (unit === 1) return this.dayStart(Math.floor(day / n) * n);
    if (unit === 2) return this.dayStart(Math.floor(Math.floor((day + 3) / 7) / n) * n * 7 - 3);
    const date = new Date(day * DAY);
    const first = Math.floor((date.getUTCFullYear() * 12 + date.getUTCMonth()) / n) * n;
    return this.dayStart(Date.UTC(Math.floor(first / 12), first % 12, 1) / DAY);
  }
}


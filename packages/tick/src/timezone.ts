// UTC-offset transitions for the core's SetTimeZone, from `Intl.DateTimeFormat`. The core
// has no time-zone database; the host gives it the offsets for the range it shows.

const DAY = 86_400_000;

const formatters = new Map<string, Intl.DateTimeFormat>();

/**
 * Checks a time-zone name and returns the IANA name to use: `'UTC'` for `'UTC'`, the
 * system's zone for `'local'`, and the name itself when `Intl` knows it. Throws otherwise.
 */
export function resolveTimeZone(name: unknown): string {
  if (name === 'UTC' || name === undefined) return 'UTC';
  if (name === 'local') return new Intl.DateTimeFormat().resolvedOptions().timeZone ?? 'UTC';
  if (typeof name === 'string') {
    try {
      return new Intl.DateTimeFormat('en-US', { timeZone: name }).resolvedOptions().timeZone;
    } catch {
      // Falls through to the error below.
    }
  }
  throw new (typeof name === 'string' ? RangeError : TypeError)(`nxaiTick: time zone ${JSON.stringify(name)} is not 'UTC', 'local' or an IANA name such as 'Europe/Berlin'`);
}

/** The offset from UTC of zone `zone` at time `ms`, in whole seconds. */
export function offsetAt(zone: string, ms: number): number {
  let format = formatters.get(zone);
  if (!format) {
    format = new Intl.DateTimeFormat('en-US', {
      timeZone: zone,
      hourCycle: 'h23',
      year: 'numeric',
      month: 'numeric',
      day: 'numeric',
      hour: 'numeric',
      minute: 'numeric',
      second: 'numeric',
    });
    formatters.set(zone, format);
  }
  const at = Math.floor(ms / 1000) * 1000;
  const parts: Record<string, number> = {};
  for (const part of format.formatToParts(at)) parts[part.type] = Number(part.value);
  // Years before 1 come with an era; the chart has no such data, so they are not handled.
  const local = Date.UTC(parts.year, parts.month - 1, parts.day, parts.hour % 24, parts.minute, parts.second);
  return Math.round((local - at) / 1000);
}

/**
 * The offset table of `zone` for the times `[fromMs, toMs]`: a flat list `[from_ms,
 * offset_seconds, …]` in increasing time. The first entry is at `fromMs` with the offset
 * then; each later one is a transition. Days are sampled, and a change between two samples
 * is found to the second by binary search. `'UTC'` gives an empty table, which the core
 * reads as UTC. A zone with a transition less than a day after another may lose one of them.
 */
export function zoneTable(zone: string, fromMs: number, toMs: number): number[] {
  if (zone === 'UTC') return [];
  let offset = offsetAt(zone, fromMs);
  const table = [fromMs, offset];
  for (let low = fromMs; low < toMs; ) {
    const high = Math.min(low + DAY, toMs);
    const next = offsetAt(zone, high);
    if (next !== offset) {
      // The transition is in (low, high]: the first second at which the offset is `next`.
      let a = Math.floor(low / 1000);
      let b = Math.floor(high / 1000);
      while (b - a > 1) {
        const middle = Math.floor((a + b) / 2);
        if (offsetAt(zone, middle * 1000) === offset) a = middle;
        else b = middle;
      }
      table.push(b * 1000, next);
      offset = next;
    }
    low = high;
  }
  return table;
}

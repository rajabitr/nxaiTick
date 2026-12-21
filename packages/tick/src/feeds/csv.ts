// A static feed from CSV text or rows already split. It has history and no live data.

import type { Bar, BarsRequest, BarsResult, DataFeed, FeedState, StreamRequest, SymbolInfo } from '../feed.js';
import { intervalName } from '../interval.js';
import { barOf, feedError } from './common.js';

export interface CsvOptions {
  /** The symbol's name. Default `'CSV'`. `resolveSymbol` of any other name fails. */
  symbol?: string;
  description?: string;
  pricePrecision?: number;
  /** The interval of the bars, such as `'1d'`. Default: guessed from the gaps between them. */
  interval?: string;
  /**
   * Where each field is: a column index, or a header name. Default: from the header row,
   * by the names time (or date, datetime, timestamp), open, high, low, close and volume,
   * in any case; with no header row, columns 0 to 5 in that order.
   */
  columns?: { time: number | string; open: number | string; high: number | string; low: number | string; close: number | string; volume?: number | string };
  /**
   * How times are written: `'ms'`, `'s'`, `'iso'` (anything `Date.parse` reads), or
   * `'auto'` (default): text that is not a number is ISO, a number below 100,000,000,000
   * is seconds, a larger one milliseconds.
   */
  timeUnit?: 'auto' | 'ms' | 's' | 'iso';
  /** The field separator. Default: a comma, a semicolon or a tab, whichever the first line has. */
  delimiter?: string;
}

const LABEL = 'csv';
const NAMES: Record<string, string[]> = {
  time: ['time', 'date', 'datetime', 'timestamp', 't'],
  open: ['open', 'o'],
  high: ['high', 'h'],
  low: ['low', 'l'],
  close: ['close', 'c'],
  volume: ['volume', 'vol', 'v'],
};
const SECONDS_BELOW = 100_000_000_000;

/** Splits CSV text into rows of fields. Quoted fields may hold the separator, quotes (doubled) and line breaks. */
export function parseCsv(text: string, delimiter?: string): string[][] {
  const firstLine = text.slice(0, text.search(/\r?\n|$/));
  const separator = delimiter ?? ([',', ';', '\t'].find((candidate) => firstLine.includes(candidate)) ?? ',');
  const rows: string[][] = [];
  let row: string[] = [];
  let field = '';
  let quoted = false;
  for (let i = 0; i < text.length; i++) {
    const char = text[i];
    if (quoted) {
      if (char === '"' && text[i + 1] === '"') {
        field += '"';
        i++;
      } else if (char === '"') quoted = false;
      else field += char;
    } else if (char === '"' && field === '') quoted = true;
    else if (char === separator) {
      row.push(field);
      field = '';
    } else if (char === '\n' || char === '\r') {
      if (char === '\r' && text[i + 1] === '\n') i++;
      row.push(field);
      field = '';
      if (row.some((value) => value.trim() !== '')) rows.push(row);
      row = [];
    } else field += char;
  }
  row.push(field);
  if (row.some((value) => value.trim() !== '')) rows.push(row);
  return rows;
}

/** A time in milliseconds from a CSV field, or NaN. */
function timeOf(value: unknown, unit: CsvOptions['timeUnit']): number {
  const text = String(value).trim();
  const number = text === '' ? Number.NaN : Number(text);
  if (unit === 'iso' || (unit !== 'ms' && unit !== 's' && Number.isNaN(number))) return Date.parse(text);
  if (unit === 's' || (unit !== 'ms' && Math.abs(number) < SECONDS_BELOW)) return number * 1000;
  return number;
}

/** The interval name of bars `gap` ms apart: seconds, minutes, hours, days, weeks, or months for 28 to 31 days. */
export function intervalOfGap(gap: number): string | undefined {
  const DAY = 86_400_000;
  if (!(gap > 0)) return undefined;
  if (gap >= 28 * DAY && gap <= 31 * DAY) return '1M';
  for (const [unit, ms] of [[5, 7 * DAY], [4, DAY], [3, 3_600_000], [2, 60_000], [1, 1000]] as const) {
    if (gap % ms === 0) return intervalName({ unit, count: gap / ms });
  }
  return undefined;
}

/**
 * A static feed of the bars in a CSV text, or in rows already split into fields. Bars are
 * sorted by time; a row that is not a bar is skipped. `subscribe` reports 'ended' at once.
 */
export function csv(source: string | readonly (readonly unknown[])[], options: CsvOptions = {}): DataFeed {
  let rows: readonly (readonly unknown[])[] = typeof source === 'string' ? parseCsv(source, options.delimiter) : source;
  if (!Array.isArray(rows)) throw feedError(LABEL, 'the source is neither CSV text nor a list of rows');

  // A first row whose time field is not a time is a header.
  let columns = options.columns;
  const head: string[] = rows[0]?.map((value: unknown) => String(value).trim().toLowerCase()) ?? [];
  const find = (field: string): number => head.findIndex((name) => NAMES[field].includes(name));
  const named = columns !== undefined && Object.values(columns).some((ref) => typeof ref === 'string');
  const hasHeader = head.length > 0 && (named || (find('time') >= 0 && find('close') >= 0));
  if (hasHeader) rows = rows.slice(1);
  const index = (ref: number | string | undefined, field: string, fallback: number | undefined): number | undefined => {
    if (typeof ref === 'number') return ref;
    if (typeof ref === 'string') {
      const found = head.indexOf(ref.trim().toLowerCase());
      if (found < 0) throw feedError(LABEL, `there is no column ${JSON.stringify(ref)}`);
      return found;
    }
    if (hasHeader) {
      const found = find(field);
      return found >= 0 ? found : undefined;
    }
    return fallback;
  };
  const at = {
    time: index(columns?.time, 'time', 0),
    open: index(columns?.open, 'open', 1),
    high: index(columns?.high, 'high', 2),
    low: index(columns?.low, 'low', 3),
    close: index(columns?.close, 'close', 4),
    volume: index(columns?.volume, 'volume', 5),
  };
  for (const field of ['time', 'open', 'high', 'low', 'close'] as const) {
    if (at[field] === undefined) throw feedError(LABEL, `there is no ${field} column`);
  }

  const byTime = new Map<number, Bar>();
  for (const row of rows) {
    if (!Array.isArray(row)) continue;
    const bar = barOf(timeOf(row[at.time!], options.timeUnit), row[at.open!], row[at.high!], row[at.low!], row[at.close!], at.volume === undefined || row[at.volume] === undefined || String(row[at.volume]).trim() === '' ? undefined : row[at.volume]);
    if (bar) byTime.set(Math.floor(bar.time), { ...bar, time: Math.floor(bar.time) });
  }
  const bars = [...byTime.values()].sort((a, b) => a.time - b.time);

  const symbol = options.symbol ?? 'CSV';
  let interval = options.interval;
  if (interval === undefined) {
    const gaps = bars.slice(1).map((bar, i) => bar.time - bars[i].time).sort((a, b) => a - b);
    interval = intervalOfGap(gaps[(gaps.length - 1) >> 1]) ?? '1d';
  }
  const info: SymbolInfo = {
    name: symbol,
    description: options.description,
    pricePrecision: options.pricePrecision,
    baseIntervals: [interval],
  };

  return {
    async resolveSymbol(name) {
      if (name !== symbol) throw feedError(LABEL, `symbol ${name} not found: this feed has only ${symbol}`);
      return info;
    },
    async getBars(request: BarsRequest): Promise<BarsResult> {
      if (request.symbol !== symbol) throw feedError(LABEL, `symbol ${request.symbol} not found`);
      // The bars before `before`: binary search for the first that is not.
      let end = bars.length;
      if (request.before !== undefined) {
        let low = 0;
        while (low < end) {
          const middle = (low + end) >> 1;
          if (bars[middle].time < request.before) low = middle + 1;
          else end = middle;
        }
      }
      const start = Math.max(0, end - Math.max(1, Math.floor(request.limit)));
      return { bars: bars.slice(start, end), noMore: start === 0 };
    },
    subscribe(_request: StreamRequest, _onData, onState?: (state: FeedState) => void) {
      onState?.('ended');
      return () => undefined;
    },
    async searchSymbols(query) {
      return symbol.toUpperCase().includes(String(query).toUpperCase()) ? [info] : [];
    },
  };
}

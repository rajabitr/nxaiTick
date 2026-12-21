// The interface between a chart and a source of market data. Types only: an adapter that
// imports this file pulls in no code.

import type { Bar } from './protocol.js';

export type { Bar };

/** One trade. The core folds it into the current candle or opens the next one. */
export interface Tick {
  /** Milliseconds since the Unix epoch. */
  time: number;
  price: number;
  /** Left out, it is 0. */
  size?: number;
}

/** What a feed says about an instrument. */
export interface SymbolInfo {
  /** The name the feed knows it by, shown in the chart's readout. */
  name: string;
  description?: string;
  /** Decimal places of a price, 0 to 12. Left out, the core chooses. */
  pricePrecision?: number;
  /**
   * The intervals the feed can deliver, as names such as `'1m'`, `'1h'`, `'1d'`. The chart
   * shows any interval that one of these divides, and asks for the largest such one.
   */
  baseIntervals: string[];
  /** When the trading day starts, in seconds after local midnight. Default 0. */
  sessionStartSeconds?: number;
  /** The exchange's time zone, an IANA name. Informational. */
  timeZone?: string;
}

/** A request for bars. */
export interface BarsRequest {
  symbol: string;
  /** One of the symbol's `baseIntervals`. */
  interval: string;
  /** Only bars that open before this time, in milliseconds. Left out: the newest bars. */
  before?: number;
  /** The most bars wanted. A feed may return fewer. */
  limit: number;
  /** Aborted when the chart no longer wants the answer. */
  signal?: AbortSignal;
}

/** The answer to a request for bars. */
export interface BarsResult {
  /** In increasing time, with times in milliseconds. */
  bars: Bar[];
  /** True when no bars older than these exist. */
  noMore: boolean;
}

/** A request for live data. */
export interface StreamRequest {
  symbol: string;
  interval: string;
}

/** What a feed is doing, as the chart shows it. */
export type FeedState = 'live' | 'stale' | 'reconnecting' | 'ended';

/**
 * A source of market data. A feed is plain data plumbing: it never builds a candle and never
 * decides when to load. The chart does both.
 */
export interface DataFeed {
  resolveSymbol(symbol: string): Promise<SymbolInfo>;
  getBars(request: BarsRequest): Promise<BarsResult>;
  /**
   * Starts live data: every update of the current bar, every new bar or every trade goes to
   * `onData`. `onState` reports 'reconnecting' when the connection drops, 'live' when it is
   * back, and 'ended' when no more data will come. Returns a function that stops it.
   */
  subscribe(request: StreamRequest, onData: (data: Tick | Bar) => void, onState?: (state: FeedState) => void): () => void;
  searchSymbols?(query: string): Promise<SymbolInfo[]>;
}

/** The timer functions the chart and the adapters use. Injected in tests. */
export interface Timers {
  setTimeout(callback: () => void, ms: number): unknown;
  clearTimeout(handle: unknown): void;
  now(): number;
}

/** The global timers and clock. */
export const realTimers = (): Timers => ({
  setTimeout: (callback, ms) => globalThis.setTimeout(callback, ms),
  clearTimeout: (handle) => globalThis.clearTimeout(handle as ReturnType<typeof setTimeout>),
  now: () => Date.now(),
});

// A WebSocket that reconnects. Used by the adapters that stream; it knows nothing of markets.

import { type Timers, realTimers } from './feed.js';

/** The part of the WebSocket interface this uses. */
export interface SocketLike {
  readonly readyState: number;
  send(data: string): void;
  close(code?: number, reason?: string): void;
  onopen: ((event: unknown) => void) | null;
  onmessage: ((event: { data: unknown }) => void) | null;
  onclose: ((event: unknown) => void) | null;
  onerror: ((event: unknown) => void) | null;
}

export type SocketConstructor = new (url: string) => SocketLike;

export interface ReconnectingSocketOptions {
  url: string;
  /** Default the global `WebSocket`. */
  WebSocket?: SocketConstructor;
  timers?: Timers;
  /** A number in [0, 1), for the jitter. Default `Math.random`. */
  random?: () => number;
  /**
   * With no message for this long, the connection is taken as dead and replaced. It also
   * bounds how long a connection may take to open. Default 30 s.
   */
  heartbeatMs?: number;
  /** Sent every `keepAliveMs` while open, for servers that close quiet connections. */
  keepAlive?: { message: string; everyMs: number };
  /** Called on every open, first or not: send the subscriptions here. */
  onOpen?(socket: ReconnectingSocket): void;
  onMessage(data: unknown): void;
  /** `'open'` after each open, `'reconnecting'` after each loss. */
  onState?(state: 'open' | 'reconnecting'): void;
}

/** The first delay before a reconnect, and the longest. */
export const BACKOFF_FIRST_MS = 1000;
export const BACKOFF_MAX_MS = 30_000;
/** Each delay is spread by up to this fraction either way. */
export const BACKOFF_JITTER = 0.2;

const OPEN = 1;

/**
 * A WebSocket that reconnects after a loss, with a delay of 1 s doubling to 30 s, each
 * spread by ±20%. The delays start again from 1 s only after a connection has delivered a
 * message, so a server that accepts and drops at once does not cause a storm. A
 * constructor that throws counts as a loss. `close` stops it for good.
 */
export class ReconnectingSocket {
  private socket: SocketLike | undefined;
  private attempts = 0;
  private closed = false;
  private retry: unknown;
  private heartbeat: unknown;
  private keepAlive: unknown;
  private readonly timers: Timers;
  private readonly WebSocket: SocketConstructor;
  /** Connections opened so far, the first one included. */
  opens = 0;

  constructor(private readonly options: ReconnectingSocketOptions) {
    this.timers = options.timers ?? realTimers();
    const constructor = options.WebSocket ?? (globalThis as { WebSocket?: SocketConstructor }).WebSocket;
    if (!constructor) throw new Error('nxaiTick: no WebSocket: pass one in the options');
    this.WebSocket = constructor;
    this.connect();
  }

  /** Whether a connection is open now. */
  get open(): boolean {
    return this.socket?.readyState === OPEN;
  }

  /** Sends `data` if a connection is open. Returns whether it was sent. */
  send(data: string): boolean {
    if (!this.open) return false;
    this.socket!.send(data);
    return true;
  }

  /** Closes the connection and never reconnects. Safe to call twice. */
  close(): void {
    if (this.closed) return;
    this.closed = true;
    this.clearTimers();
    this.drop();
  }

  /** The delay before reconnect number `attempt` (0 for the first). */
  delay(attempt: number): number {
    const base = Math.min(BACKOFF_MAX_MS, BACKOFF_FIRST_MS * 2 ** attempt);
    const random = this.options.random ?? Math.random;
    return Math.round(base * (1 + BACKOFF_JITTER * (2 * random() - 1)));
  }

  private connect(): void {
    this.retry = undefined;
    if (this.closed) return;
    let socket: SocketLike;
    try {
      socket = new this.WebSocket(this.options.url);
    } catch {
      this.lost();
      return;
    }
    this.socket = socket;
    // A connection that never opens is lost too.
    this.armHeartbeat();
    socket.onopen = () => {
      if (socket !== this.socket) return;
      this.opens++;
      this.armHeartbeat();
      this.armKeepAlive();
      this.options.onState?.('open');
      this.options.onOpen?.(this);
    };
    socket.onmessage = (event) => {
      if (socket !== this.socket) return;
      this.attempts = 0;
      this.armHeartbeat();
      this.options.onMessage(event.data);
    };
    // An error is followed by a close; the close does the work.
    socket.onerror = () => undefined;
    socket.onclose = () => {
      if (socket !== this.socket) return;
      this.lost();
    };
  }

  /** The connection is gone: report it and try again later. */
  private lost(): void {
    this.drop();
    this.clearTimers();
    if (this.closed) return;
    this.options.onState?.('reconnecting');
    this.retry = this.timers.setTimeout(() => this.connect(), this.delay(this.attempts));
    this.attempts++;
  }

  /** Detaches and closes the current socket, if any. */
  private drop(): void {
    const socket = this.socket;
    this.socket = undefined;
    if (!socket) return;
    socket.onopen = socket.onmessage = socket.onclose = null;
    socket.onerror = () => undefined;
    try {
      socket.close();
    } catch {
      // Closing a socket that never opened may throw in some implementations.
    }
  }

  private armHeartbeat(): void {
    if (this.heartbeat !== undefined) this.timers.clearTimeout(this.heartbeat);
    this.heartbeat = this.timers.setTimeout(() => {
      this.heartbeat = undefined;
      this.lost();
    }, this.options.heartbeatMs ?? 30_000);
  }

  private armKeepAlive(): void {
    const keepAlive = this.options.keepAlive;
    if (!keepAlive) return;
    this.keepAlive = this.timers.setTimeout(() => {
      this.keepAlive = undefined;
      this.send(keepAlive.message);
      this.armKeepAlive();
    }, keepAlive.everyMs);
  }

  private clearTimers(): void {
    for (const timer of [this.retry, this.heartbeat, this.keepAlive]) {
      if (timer !== undefined) this.timers.clearTimeout(timer);
    }
    this.retry = this.heartbeat = this.keepAlive = undefined;
  }
}

import { realTimers } from './feed.js';
export const BACKOFF_FIRST_MS = 1000;
export const BACKOFF_MAX_MS = 30_000;
export const BACKOFF_JITTER = 0.2;
const OPEN = 1;
export class ReconnectingSocket {
    options;
    socket;
    attempts = 0;
    closed = false;
    retry;
    heartbeat;
    keepAlive;
    timers;
    WebSocket;
    opens = 0;
    constructor(options) {
        this.options = options;
        this.timers = options.timers ?? realTimers();
        const constructor = options.WebSocket ?? globalThis.WebSocket;
        if (!constructor)
            throw new Error('nxaiTick: no WebSocket: pass one in the options');
        this.WebSocket = constructor;
        this.connect();
    }
    get open() {
        return this.socket?.readyState === OPEN;
    }
    send(data) {
        if (!this.open)
            return false;
        this.socket.send(data);
        return true;
    }
    close() {
        if (this.closed)
            return;
        this.closed = true;
        this.clearTimers();
        this.drop();
    }
    delay(attempt) {
        const base = Math.min(BACKOFF_MAX_MS, BACKOFF_FIRST_MS * 2 ** attempt);
        const random = this.options.random ?? Math.random;
        return Math.round(base * (1 + BACKOFF_JITTER * (2 * random() - 1)));
    }
    connect() {
        this.retry = undefined;
        if (this.closed)
            return;
        let socket;
        try {
            socket = new this.WebSocket(this.options.url);
        }
        catch {
            this.lost();
            return;
        }
        this.socket = socket;
        this.armHeartbeat();
        socket.onopen = () => {
            if (socket !== this.socket)
                return;
            this.opens++;
            this.armHeartbeat();
            this.armKeepAlive();
            this.options.onState?.('open');
            this.options.onOpen?.(this);
        };
        socket.onmessage = (event) => {
            if (socket !== this.socket)
                return;
            this.attempts = 0;
            this.armHeartbeat();
            this.options.onMessage(event.data);
        };
        socket.onerror = () => undefined;
        socket.onclose = () => {
            if (socket !== this.socket)
                return;
            this.lost();
        };
    }
    lost() {
        this.drop();
        this.clearTimers();
        if (this.closed)
            return;
        this.options.onState?.('reconnecting');
        this.retry = this.timers.setTimeout(() => this.connect(), this.delay(this.attempts));
        this.attempts++;
    }
    drop() {
        const socket = this.socket;
        this.socket = undefined;
        if (!socket)
            return;
        socket.onopen = socket.onmessage = socket.onclose = null;
        socket.onerror = () => undefined;
        try {
            socket.close();
        }
        catch {
        }
    }
    armHeartbeat() {
        if (this.heartbeat !== undefined)
            this.timers.clearTimeout(this.heartbeat);
        this.heartbeat = this.timers.setTimeout(() => {
            this.heartbeat = undefined;
            this.lost();
        }, this.options.heartbeatMs ?? 30_000);
    }
    armKeepAlive() {
        const keepAlive = this.options.keepAlive;
        if (!keepAlive)
            return;
        this.keepAlive = this.timers.setTimeout(() => {
            this.keepAlive = undefined;
            this.send(keepAlive.message);
            this.armKeepAlive();
        }, keepAlive.everyMs);
    }
    clearTimers() {
        for (const timer of [this.retry, this.heartbeat, this.keepAlive]) {
            if (timer !== undefined)
                this.timers.clearTimeout(timer);
        }
        this.retry = this.heartbeat = this.keepAlive = undefined;
    }
}

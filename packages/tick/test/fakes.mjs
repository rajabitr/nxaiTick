// Fakes of the network and of time, for the feed tests. Its name does not match
// `*.test.mjs`, so it is never run as a test.

import { readFileSync } from 'node:fs';

/** Lets every pending promise callback run. */
export const flush = () => new Promise((resolve) => setImmediate(resolve));

/** A recorded response under `test/fixtures/`: parsed JSON, or the lines of a `.jsonl` file. */
export function fixture(name) {
  const text = readFileSync(new URL(`./fixtures/${name}`, import.meta.url), 'utf8');
  return name.endsWith('.jsonl') ? text.trim().split('\n') : JSON.parse(text);
}

/**
 * Timers that run only when the test advances them. `pending` is the number of timers
 * waiting; `log` holds every delay asked for, in order.
 */
export function fakeTimers(start = 1_000_000) {
  let now = start;
  let next = 1;
  const timers = new Map();
  const log = [];
  return {
    log,
    setTimeout(callback, ms) {
      const id = next++;
      log.push(ms);
      timers.set(id, { at: now + Math.max(0, ms), callback });
      return id;
    },
    clearTimeout(id) {
      timers.delete(id);
    },
    now: () => now,
    get pending() {
      return timers.size;
    },
    /** The delays of the timers waiting, in the order they were set. */
    get delays() {
      return [...timers.values()].map((timer) => timer.at - now);
    },
    /** Moves time on by `ms`, running each timer that comes due, in time order. */
    async advance(ms) {
      const end = now + ms;
      for (;;) {
        let due;
        for (const [id, timer] of timers) if (timer.at <= end && (!due || timer.at < due[1].at)) due = [id, timer];
        if (!due) break;
        timers.delete(due[0]);
        now = Math.max(now, due[1].at);
        due[1].callback();
        await flush();
      }
      now = end;
      await flush();
    },
  };
}

/** A promise with its `resolve` and `reject`. */
export function deferred() {
  let resolve;
  let reject;
  const promise = new Promise((yes, no) => {
    resolve = yes;
    reject = no;
  });
  return { promise, resolve, reject };
}

/**
 * A `fetch` that answers from `route(url, init)`, which returns `{ status, body }` (body
 * JSON, or a string sent as it is) or throws. Every call is logged in `calls`, with its URL,
 * its parsed JSON body if it has one, and its signal.
 */
export function fakeFetch(route) {
  const calls = [];
  const fetch = async (url, init = {}) => {
    const call = { url: String(url), body: init.body ? JSON.parse(init.body) : undefined, method: init.method ?? 'GET', signal: init.signal };
    calls.push(call);
    if (init.signal?.aborted) throw new DOMException('aborted', 'AbortError');
    const answer = await route(call.url, call);
    const status = answer.status ?? 200;
    const text = typeof answer.body === 'string' ? answer.body : JSON.stringify(answer.body);
    return { ok: status >= 200 && status < 300, status, text: async () => text };
  };
  fetch.calls = calls;
  return fetch;
}

/**
 * A WebSocket class whose instances the test drives. `FakeSocket.sockets` holds every
 * instance; `throws` makes the next constructions throw.
 */
export function fakeSocketClass() {
  class FakeSocket {
    static sockets = [];
    static throws = 0;
    constructor(url) {
      if (FakeSocket.throws > 0) {
        FakeSocket.throws--;
        throw new Error('cannot connect');
      }
      this.url = url;
      this.readyState = 0;
      this.sent = [];
      this.closed = false;
      this.onopen = this.onmessage = this.onclose = this.onerror = null;
      FakeSocket.sockets.push(this);
    }
    send(data) {
      if (this.readyState !== 1) throw new Error('not open');
      this.sent.push(data);
    }
    close() {
      this.closed = true;
      this.readyState = 3;
    }
    /** The server accepts the connection. */
    open() {
      this.readyState = 1;
      this.onopen?.({});
    }
    /** The server sends `data`, a string or a value sent as JSON. */
    receive(data) {
      this.onmessage?.({ data: typeof data === 'string' ? data : JSON.stringify(data) });
    }
    /** The connection is lost. */
    drop() {
      this.readyState = 3;
      this.onerror?.({});
      this.onclose?.({ code: 1006 });
    }
    static get last() {
      return FakeSocket.sockets.at(-1);
    }
    /** Instances that are not closed. */
    static get live() {
      return FakeSocket.sockets.filter((socket) => !socket.closed && socket.readyState !== 3);
    }
  }
  return FakeSocket;
}

/** A sink for a FeedController that records each command as `[name, ...arguments]`. */
export function recordingSink() {
  const log = [];
  const record = (name) => (...args) => log.push([name, ...args]);
  return {
    log,
    sink: {
      setSymbol: record('SetSymbol'),
      setTimeZone: record('SetTimeZone'),
      setBars: record('SetBars'),
      setInterval: record('SetInterval'),
      updateBars: record('UpdateBars'),
      prependBars: record('PrependBars'),
      tick: record('Tick'),
      setFeedState: record('SetFeedState'),
    },
    /** The names of the commands recorded since the last call, which are then forgotten. */
    take() {
      return log.splice(0);
    },
  };
}

/** `count` bars `ms` apart from `start`, with close prices from `price`. */
export function bars(start, count, ms = 60_000, price = 100) {
  return Array.from({ length: count }, (_, i) => ({
    time: start + i * ms,
    open: price + i,
    high: price + i + 1,
    low: price + i - 1,
    close: price + i + 0.5,
    volume: 10 + i,
  }));
}

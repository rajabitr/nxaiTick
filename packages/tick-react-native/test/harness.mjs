// Both ends of the bridge in one Node process: the page side on the real web host and the real
// core, in the fake browser of packages/tick/test/helpers.mjs, and the React Native side's
// RemoteChart. Messages go through JSON strings, as through a WebView. Not a test itself.

import { readFile } from 'node:fs/promises';
import { createChart } from '@nxai/tick';
import { RemoteChart, startPage } from '../dist/bridge.js';
import { fakeBrowser } from '../../tick/test/helpers.mjs';

export const wasm = await readFile(new URL('../../tick/dist/nxt.wasm', import.meta.url));

/** A fake browser for one test, removed afterwards. */
export function browser(t) {
  const fake = fakeBrowser();
  t.after(() => fake.restore());
  return fake;
}

/**
 * A page and a remote chart wired together. `toPage` and `toReactNative` record the batches,
 * decoded. `errors` collects what the remote chart reports.
 */
export function connect(t, { create = {} } = {}) {
  const fake = browser(t);
  const toPage = [];
  const toReactNative = [];
  const errors = [];
  let remote;
  const page = startPage({
    createChart,
    container: fake.container,
    wasm,
    post(json) {
      toReactNative.push(JSON.parse(json));
      setTimeout(() => remote.receive(json), 0);
    },
  });
  remote = new RemoteChart({
    send(json) {
      toPage.push(JSON.parse(json));
      setTimeout(() => page.receive(json), 0);
    },
    onError: (error) => errors.push(error),
  });
  if (create) remote.create({ wasm: 'ignored', ...create });
  t.after(() => remote.destroy());
  return { fake, page, remote, toPage, toReactNative, errors };
}

/** Lets display refreshes and timers run until `done()` is true (at most `limit` rounds). */
export async function until(fake, done, limit = 200) {
  for (let i = 0; i < limit; i++) {
    if (await done()) return true;
    fake.refresh();
    await new Promise((resolve) => setTimeout(resolve, 1));
  }
  throw new Error('timed out');
}

/** Resolves `promise` while letting display refreshes and timers run. */
export async function settled(fake, promise) {
  let state = 'pending';
  let result;
  promise.then(
    (value) => ((state = 'ok'), (result = value)),
    (error) => ((state = 'error'), (result = error)),
  );
  await until(fake, () => state !== 'pending');
  if (state === 'error') throw result;
  return result;
}

/** The messages of recorded batches, flattened, optionally only those of type `t`. */
export const messages = (batches, t) => batches.flatMap((batch) => batch.m).filter((message) => !t || message.t === t);

/** `n` bars `ms` apart from 2024-01-01. */
export function bars(n, ms = 60_000, start = Date.UTC(2024, 0, 1)) {
  return Array.from({ length: n }, (_, i) => {
    const open = 100 + Math.sin(i / 5) * 5;
    const close = open + Math.cos(i / 3);
    return { time: start + i * ms, open, high: Math.max(open, close) + 1, low: Math.min(open, close) - 1, close, volume: 10 + i };
  });
}

// The shared conformance suite (conformance/README.md) played through the web host: every
// case through the real dist/nxt.wasm, once on the page's thread with `Engine` (the code that
// copies commands in and frames out for a chart), once in the chart's worker (dist/chart-worker.js,
// what `createChart(el, { worker: true })` runs) in a Node worker thread. Statuses, display
// lists and events must equal the recorded bytes. The web core is built without `detect`, so
// that case is skipped, and the test says so.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { Worker } from 'node:worker_threads';
import { Engine, PROTOCOL_VERSION } from '../dist/index.js';

const DIR = new URL('../../../conformance/', import.meta.url);
const INDEX = JSON.parse(readFileSync(new URL('index.json', DIR), 'utf8'));
const WASM = readFileSync(new URL('../dist/nxt.wasm', import.meta.url));
/** The features of the web build of the core: tools/build-wasm.mjs builds it with `replay` only. */
const FEATURES = new Set(['replay']);

const pad8 = (n) => Math.ceil(n / 8) * 8;

/** FNV-1a 64-bit, as index.json gives it, in hexadecimal. */
function fnv1a64(bytes) {
  let hash = 0xcbf29ce484222325n;
  for (const byte of bytes) hash = BigInt.asUintN(64, (hash ^ BigInt(byte)) * 0x100000001b3n);
  return hash.toString(16).padStart(16, '0');
}

/** The steps of a case file: `{ kind: 'submit', bytes, status }` or `{ kind: 'render', status, display, events }`. */
function readCase(entry) {
  const file = readFileSync(new URL(entry.file, DIR));
  assert.equal(fnv1a64(file), entry.fnv1a64, `${entry.name}: the file is damaged`);
  assert.equal(file.subarray(0, 8).toString('latin1'), 'NXTCASE\0', `${entry.name}: magic`);
  const view = new DataView(file.buffer, file.byteOffset, file.byteLength);
  assert.equal(view.getUint32(8, true), 0, `${entry.name}: format version`);
  const count = view.getUint32(12, true);
  const steps = [];
  let at = 16;
  for (let s = 0; s < count; s++) {
    const [kind, a, b, c] = [0, 4, 8, 12].map((o) => view.getUint32(at + o, true));
    at += 16;
    if (kind === 1) {
      steps.push({ kind: 'submit', bytes: file.subarray(at, at + a), status: b });
      at += pad8(a);
    } else {
      assert.equal(kind, 2, `${entry.name} step ${s}: kind`);
      const display = file.subarray(at, at + b);
      at += pad8(b);
      steps.push({ kind: 'render', status: a, display, events: file.subarray(at, at + c) });
      at += pad8(c);
    }
  }
  assert.equal(at, file.length, `${entry.name}: nothing follows the last step`);
  return steps;
}

/** The first byte at which two byte strings differ, for a failure message. */
function firstDifference(actual, expected) {
  const n = Math.min(actual.length, expected.length);
  for (let i = 0; i < n; i++) if (actual[i] !== expected[i]) return i;
  return n;
}

/** Plays `steps` through `run` (submit and render, possibly in a worker) and compares every answer. */
async function play(name, steps, core) {
  let renders = 0;
  for (const [s, step] of steps.entries()) {
    if (step.kind === 'submit') {
      assert.equal(await core.submit(step.bytes), step.status, `${name} step ${s}: submit status`);
      continue;
    }
    const { status, display, events } = await core.render();
    renders++;
    assert.equal(status, step.status, `${name} step ${s}: render status`);
    for (const [what, got, want] of [['display list', display, step.display], ['events', events, step.events]]) {
      if (Buffer.compare(Buffer.from(got.buffer, got.byteOffset, got.byteLength), Buffer.from(want.buffer, want.byteOffset, want.byteLength)) !== 0) {
        assert.fail(`${name} step ${s}: the ${what} differs at byte ${firstDifference(got, want)} (${got.length} bytes, want ${want.length})`);
      }
    }
  }
  return renders;
}

const CASES = INDEX.cases.map((entry) => ({ entry, steps: readCase(entry) }));
const playable = CASES.filter(({ entry }) => entry.features.every((f) => FEATURES.has(f)));
const skipped = CASES.filter(({ entry }) => !entry.features.every((f) => FEATURES.has(f)));

test('the suite matches this host: its protocol version, and only detect needs a feature the web core lacks', () => {
  assert.equal(INDEX.format, 'nxaitick-conformance');
  assert.equal(INDEX.protocol_version, PROTOCOL_VERSION);
  assert.ok(CASES.length >= 15);
  assert.deepEqual(skipped.map(({ entry }) => entry.name), ['detect']);
});

test(`main thread: ${playable.length} cases of ${CASES.length} through Engine and dist/nxt.wasm (skipped, needing detect: ${skipped.map(({ entry }) => entry.name).join(', ')})`, async () => {
  for (const { entry, steps } of playable) {
    // Each case starts with a new engine.
    const engine = await Engine.load(WASM);
    const renders = await play(entry.name, steps, {
      submit: (bytes) => engine.submit(bytes),
      render: () => {
        const status = engine.render();
        return { status, display: engine.display.slice(), events: engine.events.slice() };
      },
    });
    assert.equal(renders, entry.renders, `${entry.name}: renders`);
    engine.free();
  }
});

/** The chart's worker in a Node worker thread: test/worker-thread.mjs gives it the scope of a Web Worker. */
function chartWorker() {
  const worker = new Worker(new URL('./worker-thread.mjs', import.meta.url));
  const waiting = [];
  worker.on('message', (message) => waiting.shift()?.(message));
  worker.on('error', (error) => {
    for (const resolve of waiting.splice(0)) resolve({ op: 'error', message: error.message });
  });
  /** Sends `message` and resolves with the next answer: the worker answers in order. */
  const ask = (message, transfer) =>
    new Promise((resolve) => {
      waiting.push(resolve);
      worker.postMessage(message, transfer);
    });
  return { worker, ask };
}

test(`worker: ${playable.length} cases of ${CASES.length} through dist/chart-worker.js in a worker thread (skipped, needing detect: ${skipped.map(({ entry }) => entry.name).join(', ')})`, async (t) => {
  const { worker, ask } = chartWorker();
  t.after(() => worker.terminate());
  for (const { entry, steps } of playable) {
    // A new engine for each case, loaded the way a chart in worker mode loads it.
    const wasm = new Uint8Array(WASM); // a copy: its buffer is transferred
    assert.deepEqual(await ask({ op: 'init', wasm, fonts: [] }, [wasm.buffer]), { op: 'ready' }, entry.name);
    const renders = await play(entry.name, steps, {
      submit: async (bytes) => {
        const answer = await ask({ op: 'submit', bytes: new Uint8Array(bytes) });
        assert.equal(answer.op, 'submit', answer.message);
        return answer.status;
      },
      render: async () => {
        const answer = await ask({ op: 'render' });
        assert.equal(answer.op, 'render', answer.message);
        return answer;
      },
    });
    assert.equal(renders, entry.renders, `${entry.name}: renders`);
    worker.postMessage({ op: 'free' });
  }
});

import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import {
  Engine,
  MAX_BARS,
  MAX_INPUT_LEN,
  POINTER_DOWN,
  POINTER_MOVE,
  POINTER_UP,
  THEME_LIGHT,
  setBarsLength,
} from '../dist/index.js';
import {
  ABI_FUNCTIONS,
  baseFrame,
  clearing,
  commandNames,
  cursorEvent,
  decodeCommands,
  fakeSurface,
  join,
  layerMsg,
  measureTextEvent,
  msg,
  recordCalls,
  recordSubmits,
  rectsMsg,
  SCENE_FILL,
  scriptCore,
  stubCore,
  textMsg,
  wrapCore,
} from './helpers.mjs';

const wasm = await readFile(new URL('../dist/nxt.wasm', import.meta.url));

const USED_AFTER_FREE = { message: 'nxaiTick: engine used after free' };

/** A host with three layers of 200 by 100 device pixels that share one log, and a record of what it was asked. */
function fakeHost({ measure } = {}) {
  const log = [];
  const surfaces = [0, 1, 2].map((layer) => fakeSurface({ width: 200, height: 100, log, layer }));
  const host = {
    surfaces,
    fonts: ['Inter'],
    log,
    measured: [],
    cursors: [],
    measure(font, size, text) {
      host.measured.push([font, size, text]);
      return measure ? measure(font, size, text) : text.length * 6.5;
    },
    cursor(cursor) {
      host.cursors.push(cursor);
    },
  };
  return host;
}

/** Runs one frame on a fresh host. Returns the result, the rectangles on each layer, and the host. */
function frameOf(engine, host = fakeHost()) {
  const result = engine.frame(host);
  return { ...result, calls: host.surfaces[0].calls, overlay: host.surfaces[2].calls, host };
}

/** An engine whose core is written in JavaScript and does what `script` says. */
async function scripted(script) {
  const engine = await Engine.load(stubCore());
  const core = scriptCore(engine, script);
  return { engine, core };
}

/** A frame that paints one rectangle of this color on layer 0. */
const colored = (rgba) => baseFrame(rectsMsg(rgba, [[1, 2, 3, 4]]));
const fills = (host) => host.surfaces[0].calls.map((call) => call.fill);

const CALLS_OF_A_FRAME = ['nxt_render', 'nxt_events_len', 'nxt_events_ptr', 'nxt_display_len', 'nxt_display_ptr'];
const SEND = ['nxt_input_reserve', 'nxt_input_submit'];

const EXAMPLE_ROWS = [
  { time: 1767225600000, open: 100, high: 110.5, low: 99.5, close: 105.25, volume: 1200 },
  { time: 1767225660000, open: 105.25, high: 106, low: 104, close: 104.5, volume: 800 },
];
const EXAMPLE_BARS = [
  [1767225600000, 100, 110.5, 99.5, 105.25, 1200],
  [1767225660000, 105.25, 106, 104, 104.5, 800],
];

// ---- The real core ----
//
// The scene of the real core changes as the core grows, so these tests look at the
// structure of its frames: which layers are repainted, whether anything is drawn, whether
// two frames are the same. Tests that compare what is painted call by call use a scripted
// core (see "The frame procedure" and "A scripted scene" below).

/** The layers a frame repainted: those that were cleared. */
const repainted = (host) => [...new Set(host.log.filter((entry) => entry.op === 'clearRect').map((entry) => entry.layer))];

/** What a frame drew on `layer`, in order, to compare two frames. */
const drawnOn = (host, layer) =>
  host.log
    .filter((entry) => entry.layer === layer && ['fillRect', 'stroke', 'fillText'].includes(entry.op))
    .map(({ layer: _layer, ...entry }) => entry);

const countOf = (host, op, layer) => host.log.filter((entry) => entry.op === op && entry.layer === layer).length;

/**
 * `count` one-hour bars of a random walk that is the same on every run: a small generator
 * with a fixed seed, never Math.random.
 */
function walk(count, intervalMs = 3_600_000) {
  let seed = 7;
  const random = () => ((seed = (seed * 1103515245 + 12345) % 2147483648) / 2147483648);
  const columns = Object.fromEntries(['time', 'open', 'high', 'low', 'close', 'volume'].map((key) => [key, new Float64Array(count)]));
  let price = 46_000;
  for (let i = 0; i < count; i++) {
    const open = price;
    price = Math.max(1, price + (random() - 0.5) * 200);
    columns.time[i] = 1_767_225_600_000 + i * intervalMs;
    columns.open[i] = open;
    columns.close[i] = price;
    columns.high[i] = Math.max(open, price) + random() * 50;
    columns.low[i] = Math.min(open, price) - random() * 50;
    columns.volume[i] = 100 + random() * 1000;
  }
  return columns;
}

/** A real engine of 800 by 400 CSS pixels with `count` bars, whose first frame was painted. */
async function realEngine(count = 500) {
  const engine = await Engine.load(wasm);
  engine.resize(800, 400, 1);
  engine.setBars(walk(count), 3_600_000, 2);
  const first = frameOf(engine);
  return { engine, first };
}

test('the core can be loaded from an ArrayBuffer as well as from a view', async () => {
  const copy = wasm.buffer.slice(wasm.byteOffset, wasm.byteOffset + wasm.byteLength);
  const engine = await Engine.load(copy);
  engine.resize(100, 100, 1);
  assert.ok(frameOf(engine).ops > 0);
  engine.free();
});

test('a new engine has an empty frame: nothing is painted and nothing is cleared', async () => {
  const engine = await Engine.load(wasm);
  const frame = frameOf(engine);
  assert.deepEqual({ ops: frame.ops, calls: frame.calls }, { ops: 0, calls: [] });
  assert.deepEqual(frame.host.log, []);
  engine.free();
});

test('with data, the first frame repaints every layer with rectangles and text', async () => {
  const { engine, first } = await realEngine();
  assert.deepEqual(repainted(first.host).sort(), [0, 1, 2]);
  assert.ok(countOf(first.host, 'fillRect', 0) > 0, 'candles and the background');
  assert.ok(countOf(first.host, 'fillText', 0) > 0, 'axis labels');
  assert.ok(countOf(first.host, 'stroke', 0) > 0, 'grid');
  engine.free();
});

test('the measurements end within three renders, and the next frame asks for none', async () => {
  const { engine, first } = await realEngine();
  assert.ok(first.host.measured.length > 0, 'the core asked for widths');
  assert.ok(first.renders >= 2 && first.renders <= 3, `${first.renders} renders`);
  assert.equal(first.again, false);
  // A lone space is one of the strings, and it is answered with a width like any other.
  assert.ok(first.host.measured.some(([, , text]) => text === ' '));
  engine.setBars(walk(600), 3_600_000, 2);
  const next = frameOf(engine);
  assert.equal(next.renders, 1);
  assert.deepEqual(next.host.measured, []);
  engine.free();
});

test('a second frame with no input keeps every layer', async () => {
  const { engine } = await realEngine();
  const second = frameOf(engine);
  assert.equal(second.ops, 3, 'three Layer messages, all keep');
  assert.deepEqual(second.host.log, []);
  engine.free();
});

test('a pointer move repaints only the overlay, layer 2, and the core asks for the crosshair cursor', async () => {
  const { engine } = await realEngine();
  engine.pointer(POINTER_MOVE, 1, 300, 200, 0, 0, 0);
  const moved = frameOf(engine);
  assert.deepEqual(repainted(moved.host), [2]);
  assert.ok(drawnOn(moved.host, 2).length > 0, 'the crosshair and its labels');
  assert.deepEqual(drawnOn(moved.host, 0), []);
  assert.deepEqual(drawnOn(moved.host, 1), []);
  assert.deepEqual(moved.host.cursors, [1]);
  engine.free();
});

test('a resize repaints every layer', async () => {
  const { engine } = await realEngine();
  engine.resize(600, 300, 1);
  assert.deepEqual(repainted(frameOf(engine).host).sort(), [0, 1, 2]);
  engine.free();
});

test('the light theme repaints every layer in other colors', async () => {
  const { engine, first } = await realEngine();
  engine.setTheme(THEME_LIGHT);
  const light = frameOf(engine);
  assert.deepEqual(repainted(light.host).sort(), [0, 1, 2]);
  assert.notEqual(drawnOn(light.host, 0)[0].fill, drawnOn(first.host, 0)[0].fill, 'the background');
  engine.free();
});

test('a wheel changes the frame, a drag changes it again, and fit returns to the fitted frame', async () => {
  const { engine } = await realEngine();
  engine.fit();
  const fitted = drawnOn(frameOf(engine).host, 0);
  assert.ok(fitted.length > 0);
  engine.wheel(400, 200, 0, -200, 0);
  const zoomed = drawnOn(frameOf(engine).host, 0);
  assert.notDeepEqual(zoomed, fitted);
  engine.pointer(POINTER_DOWN, 1, 400, 200, 1, 0, 0);
  engine.pointer(POINTER_MOVE, 1, 300, 150, 1, 0, 0);
  engine.pointer(POINTER_UP, 1, 300, 150, 0, 0, 0);
  const dragged = drawnOn(frameOf(engine).host, 0);
  assert.notDeepEqual(dragged, zoomed);
  engine.fit();
  assert.deepEqual(drawnOn(frameOf(engine).host, 0), fitted);
  engine.free();
});

test('empty data draws without throwing', async () => {
  const engine = await Engine.load(wasm);
  engine.resize(800, 400, 1);
  engine.setBars([], 60_000);
  const frame = frameOf(engine);
  assert.deepEqual(repainted(frame.host).sort(), [0, 1, 2]);
  assert.equal(frame.again, false);
  engine.free();
});

test('100,000 bars are accepted and drawn', async () => {
  const count = 100_000;
  const columns = walk(count, 60_000);
  const engine = await Engine.load(wasm);
  const submits = recordSubmits(engine);
  engine.resize(800, 400, 1);
  engine.setBars(columns, 60_000);
  assert.equal(engine.pending, 24 + setBarsLength(count));
  const frame = frameOf(engine);
  assert.equal(engine.pending, 0);
  assert.deepEqual(repainted(frame.host).sort(), [0, 1, 2]);
  assert.ok(countOf(frame.host, 'fillRect', 0) > 0);
  // The first submit holds the bars; a later one answers the core's measurements.
  const view = new DataView(submits[0].buffer, 24);
  assert.equal(view.getUint32(8, true), count);
  const last = 24 + 48 * (count - 1);
  assert.equal(Number(view.getBigInt64(last, true)), columns.time[count - 1]);
  assert.equal(view.getFloat64(last + 40, true), columns.volume[count - 1]);
  engine.free();
});

test('a size the core rejects makes the frame throw with the status name and the command', async () => {
  const engine = await Engine.load(wasm);
  for (const [width, height, dpr] of [
    [Number.NaN, 400, 1],
    [800, Number.POSITIVE_INFINITY, 1],
    [-1, 400, 1],
    [800, 400, 0],
    [800, 400, -2],
    [800, 400, Number.NaN],
  ]) {
    engine.resize(width, height, dpr);
    assert.throws(
      () => engine.frame(fakeHost()),
      { message: 'nxaiTick: commands rejected (bad payload): Resize' },
      `${width} x ${height} at ${dpr}`,
    );
    engine.frame(fakeHost()); // the Invalidate that the failure left behind
  }
  engine.free();
});

test('a rejected resize leaves the size as it was: the next frame is the same picture', async () => {
  const { engine, first } = await realEngine();
  engine.resize(Number.NaN, 400, 1);
  assert.throws(() => engine.frame(fakeHost()), /bad payload/);
  const after = frameOf(engine);
  assert.deepEqual(repainted(after.host).sort(), [0, 1, 2], 'the failure asked for every layer');
  assert.deepEqual(drawnOn(after.host, 0), drawnOn(first.host, 0));
  engine.free();
});

test('commands are all or nothing: one bad command takes the others of its submit with it', async () => {
  const { engine, first } = await realEngine();
  engine.resize(400, 200, 1);
  engine.setTheme(7);
  assert.throws(() => engine.frame(fakeHost()), {
    message: 'nxaiTick: commands rejected (bad payload): Resize, SetTheme',
  });
  assert.deepEqual(drawnOn(frameOf(engine).host, 0), drawnOn(first.host, 0));
  engine.free();
});

test('the core accepts every command as this host writes it', async () => {
  const engine = await Engine.load(wasm);
  const submits = recordSubmits(engine);
  engine.resize(800, 400, 2);
  engine.setTheme(THEME_LIGHT);
  engine.setBars(EXAMPLE_ROWS, 60_000, 2);
  engine.setBars({ time: new Float64Array([1, 2, 3]), open: [1, 2, 3], high: [1, 2, 3], low: [1, 2, 3], close: [1, 2, 3] }, 1);
  engine.setBars([], 1000);
  engine.pointer(POINTER_DOWN, 7, 120.5, 80, 1, 9, 2);
  engine.pointer(POINTER_MOVE, 7, -5, 9000, 1, 15, 1);
  engine.pointer(POINTER_UP, 0xffffffff, 0, 0, 0xffffffff, 0, 0);
  engine.pointer(6, 1, 10, 10, 0, 0, 0);
  engine.wheel(10, 20, -3.5, 120, 2);
  engine.fit();
  engine.textMetrics(0, 11, 52.5, '46925.65');
  engine.textMetrics(0, 11, 0, '');
  engine.textMetrics(3, 0, 10, new TextEncoder().encode('€ 12'));
  engine.invalidate();
  assert.equal(frameOf(engine).calls.length, 1);
  assert.equal(submits.length, 1);
  assert.deepEqual(commandNames(submits[0]), [
    'Resize',
    'SetTheme',
    'SetBars',
    'SetBars',
    'SetBars',
    'Pointer',
    'Pointer',
    'Pointer',
    'Pointer',
    'Wheel',
    'Fit',
    'TextMetrics',
    'TextMetrics',
    'TextMetrics',
    'Invalidate',
  ]);
  engine.free();
});

test('the core rejects bars that are out of order, and the error names SetBars', async () => {
  const engine = await Engine.load(wasm);
  engine.setBars([{ time: 2, open: 1, high: 1, low: 1, close: 1 }, { time: 2, open: 1, high: 1, low: 1, close: 1 }], 1000);
  assert.throws(() => engine.frame(fakeHost()), { message: 'nxaiTick: commands rejected (bad payload): SetBars' });
  engine.setBars([{ time: 1, open: Number.NaN, high: 1, low: 1, close: 1 }], 1000);
  assert.throws(() => engine.frame(fakeHost()), /bad payload/);
  engine.setBars([{ time: 1, open: 1, high: 1, low: 1, close: 1 }], 0);
  assert.throws(() => engine.frame(fakeHost()), /bad payload/);
  engine.free();
});

test('every command after free throws and does not call the core', async () => {
  const engine = await Engine.load(wasm);
  const calls = recordCalls(engine);
  engine.free();
  assert.deepEqual(calls.map(([name]) => name), ['nxt_engine_free']);
  for (const [name, command] of [
    ['resize', () => engine.resize(800, 400, 1)],
    ['setBars', () => engine.setBars([], 1000)],
    ['pointer', () => engine.pointer(POINTER_MOVE, 1, 0, 0, 0, 0, 0)],
    ['wheel', () => engine.wheel(0, 0, 0, 1, 0)],
    ['setTheme', () => engine.setTheme(1)],
    ['fit', () => engine.fit()],
    ['textMetrics', () => engine.textMetrics(0, 11, 5, 'x')],
    ['invalidate', () => engine.invalidate()],
  ]) {
    assert.throws(command, USED_AFTER_FREE, name);
  }
  assert.equal(engine.pending, 0);
  assert.equal(calls.length, 1);
});

test('frame after free throws, paints nothing and does not call the core', async () => {
  const engine = await Engine.load(wasm);
  engine.resize(800, 400, 1);
  const calls = recordCalls(engine);
  engine.free();
  assert.equal(engine.pending, 0, 'what was waiting is dropped');
  const host = fakeHost();
  assert.throws(() => engine.frame(host), USED_AFTER_FREE);
  assert.deepEqual(host.log, []);
  assert.deepEqual(calls.map(([name]) => name), ['nxt_engine_free']);
  assert.equal(engine.pending, 0, 'no Invalidate is queued for an engine that is gone');
});

test('free can be called twice and reaches the core once', async () => {
  const engine = await Engine.load(wasm);
  const calls = recordCalls(engine);
  // Test-only access to the private field: a freed handle can come to name another engine.
  assert.notEqual(engine.handle, 0);
  engine.free();
  assert.equal(engine.handle, 0, 'the handle is forgotten');
  engine.free();
  engine.free();
  assert.deepEqual(calls.map(([name]) => name), ['nxt_engine_free']);
});

test('two engines are independent', async () => {
  const a = await Engine.load(wasm);
  const b = await Engine.load(wasm);
  a.resize(800, 400, 1);
  b.resize(200, 100, 1);
  a.setBars(walk(300), 3_600_000, 2);
  b.setBars(walk(300), 3_600_000, 2);
  const bFirst = drawnOn(frameOf(b).host, 0);
  assert.notDeepEqual(drawnOn(frameOf(a).host, 0), bFirst);
  a.free();
  assert.throws(() => a.frame(fakeHost()), USED_AFTER_FREE);
  // Freeing one does not disturb the other: asked for every layer, it paints the same picture.
  b.invalidate();
  assert.deepEqual(drawnOn(frameOf(b).host, 0), bFirst);
  b.free();
});

test('a frame sends, renders, reads the events, then reads the frame: length before address', async () => {
  const engine = await Engine.load(wasm);
  engine.resize(800, 400, 1);
  const calls = recordCalls(engine);
  engine.frame(fakeHost());
  assert.deepEqual(calls.map(([name]) => name), [...SEND, ...CALLS_OF_A_FRAME]);
  // With nothing to send, the core is not asked for an input buffer.
  calls.length = 0;
  engine.frame(fakeHost());
  assert.deepEqual(calls.map(([name]) => name), CALLS_OF_A_FRAME);
  engine.free();
});

test('a command does not reach the core until the frame', async () => {
  const engine = await Engine.load(wasm);
  const calls = recordCalls(engine);
  engine.resize(800, 400, 1);
  engine.fit();
  assert.deepEqual(calls, []);
  assert.equal(engine.pending, 24 + 8);
  engine.frame(fakeHost());
  assert.deepEqual(calls.slice(0, 2).map(([name, , len]) => [name, len]), [['nxt_input_reserve', 32], ['nxt_input_submit', 32]]);
  engine.free();
});

/** The picture of layer 0 that a fresh real engine paints for these commands, with no tricks. */
async function referenceFrame(commands) {
  const engine = await Engine.load(wasm);
  commands(engine);
  const host = frameOf(engine).host;
  engine.free();
  return drawnOn(host, 0);
}

test('frames still work after memory has grown between calls', async () => {
  const setup = (engine) => {
    engine.resize(800, 400, 2);
    engine.setBars(walk(200), 3_600_000, 2);
  };
  const expected = await referenceFrame(setup);
  const engine = await Engine.load(wasm);
  // Test-only access to the private field: the exported memory of the engine's instance.
  const memory = engine.core.memory;
  setup(engine);
  const before = memory.buffer;
  memory.grow(1);
  assert.equal(before.byteLength, 0, 'growing detached the old buffer');
  assert.deepEqual(drawnOn(frameOf(engine).host, 0), expected);
  memory.grow(1);
  engine.invalidate();
  memory.grow(1);
  assert.deepEqual(drawnOn(frameOf(engine).host, 0), expected);
  engine.free();
});

test('frames still work when every call into the core grows memory', async () => {
  const setup = (engine) => {
    engine.resize(800, 400, 2);
    engine.setBars(walk(200), 3_600_000, 2);
  };
  const expected = await referenceFrame(setup);
  const engine = await Engine.load(wasm);
  let grown = 0;
  // Each call returns after memory has grown, as it does when the core allocates. A view
  // made before any of these calls is detached by the time the call returns.
  const real = wrapCore(engine, (name, fn) => (...args) => {
    const result = fn(...args);
    if (name !== 'nxt_engine_free') {
      real.memory.grow(1);
      grown++;
    }
    return result;
  });
  setup(engine);
  const frame = frameOf(engine);
  assert.deepEqual(drawnOn(frame.host, 0), expected);
  // Each render sends first (the bars, then the answers): reserve, submit, render and the two
  // calls for the events. The painted frame adds two calls for the display list.
  assert.equal(grown, 5 * frame.renders + 2);
  engine.free();
});

// ---- A scripted scene ----
//
// The exact frames of a scripted core whose picture depends on the size.

test('a second resize changes the frame, and of two waiting for the same frame the later counts', async () => {
  const { engine } = await scripted({ scene: true });
  engine.resize(800, 400, 2);
  assert.deepEqual(frameOf(engine).calls, [{ fill: SCENE_FILL, x: 200, y: 100, w: 400, h: 200 }]);
  engine.resize(400, 200, 1);
  assert.deepEqual(frameOf(engine).calls, [{ fill: SCENE_FILL, x: 100, y: 50, w: 200, h: 100 }]);
  engine.resize(800, 400, 2);
  engine.resize(200, 100, 1);
  assert.deepEqual(frameOf(engine).calls, [{ fill: SCENE_FILL, x: 50, y: 25, w: 100, h: 50 }]);
  engine.free();
});

test('a scripted frame repaints layer 0 and keeps layers 1 and 2', async () => {
  const { engine } = await scripted({ scene: true });
  engine.resize(800, 400, 1);
  const frame = frameOf(engine);
  assert.deepEqual(frame.host.log.slice(0, 4), clearing(200, 100, 0));
  assert.equal(frame.host.log.filter((entry) => entry.layer !== 0).length, 0);
  assert.deepEqual({ ops: frame.ops, renders: frame.renders, again: frame.again }, { ops: 4, renders: 1, again: false });
  engine.free();
});

// ---- Things that are not a core ----

test('bytes that are not WebAssembly are refused', async () => {
  await assert.rejects(Engine.load(new Uint8Array([1, 2, 3, 4, 5, 6, 7, 8])), /^Error: nxaiTick: .*not a WebAssembly module/);
  await assert.rejects(Engine.load(new Uint8Array(0)), /^Error: nxaiTick: /);
  await assert.rejects(Engine.load(new TextEncoder().encode('<!doctype html><title>404</title>')), /^Error: nxaiTick: /);
});

test('a WebAssembly module without the exports of a core is refused', async () => {
  const empty = Uint8Array.of(0x00, 0x61, 0x73, 0x6d, 0x01, 0x00, 0x00, 0x00);
  await assert.rejects(Engine.load(empty), /^Error: nxaiTick: .*not an nxaiTick core.*memory/);
});

for (const missing of Object.keys(ABI_FUNCTIONS)) {
  test(`a module without ${missing} is refused`, async () => {
    await assert.rejects(
      Engine.load(stubCore({ omit: [missing] })),
      new RegExp(`^Error: nxaiTick: .*not an nxaiTick core.*${missing}`),
    );
  });
}

test('a module without an exported memory is refused', async () => {
  await assert.rejects(Engine.load(stubCore({ memory: false })), /^Error: nxaiTick: .*not an nxaiTick core.*memory/);
});

test('a module that needs imports is refused, and the message names the import', async () => {
  await assert.rejects(Engine.load(stubCore({ imports: true })), /^Error: nxaiTick: .*imports.*env\.host_call/);
});

test('a core that speaks another protocol version is refused', async () => {
  await assert.rejects(
    Engine.load(stubCore({ returns: { nxt_abi_version: 7 } })),
    { message: 'nxaiTick: core speaks protocol 7, this host speaks 0' },
  );
});

test('the version is read as an unsigned number', async () => {
  await assert.rejects(
    Engine.load(stubCore({ returns: { nxt_abi_version: 0xffffffff } })),
    { message: 'nxaiTick: core speaks protocol 4294967295, this host speaks 0' },
  );
});

// ---- Cores that fail in ways the real one cannot be made to ----

test('a stub core with every export loads', async () => {
  const engine = await Engine.load(stubCore());
  engine.resize(800, 400, 1);
  const frame = frameOf(engine);
  assert.deepEqual({ ops: frame.ops, renders: frame.renders, calls: frame.calls }, { ops: 0, renders: 1, calls: [] });
  engine.free();
});

test('a core that cannot create an engine is reported', async () => {
  await assert.rejects(
    Engine.load(stubCore({ returns: { nxt_engine_new: 0 } })),
    /^Error: nxaiTick: .*could not create an engine/,
  );
});

test('a handle with the top bit set is passed back as it arrived', async () => {
  const engine = await Engine.load(stubCore({ returns: { nxt_engine_new: 0x80010001 } }));
  const calls = recordCalls(engine);
  engine.resize(800, 400, 1);
  engine.frame(fakeHost());
  engine.free();
  const handle = 0x80010001 | 0; // how WebAssembly hands an i32 to JavaScript
  assert.ok(handle < 0);
  assert.deepEqual(calls.map(([name, first]) => [name, first]), [
    ['nxt_input_reserve', handle],
    ['nxt_input_submit', handle],
    ['nxt_render', handle],
    ['nxt_events_len', handle],
    ['nxt_events_ptr', handle],
    ['nxt_display_len', handle],
    ['nxt_display_ptr', handle],
    ['nxt_engine_free', handle],
  ]);
});

test('a null input buffer is reported and nothing is submitted', async () => {
  const engine = await Engine.load(stubCore({ returns: { nxt_input_reserve: 0 } }));
  const calls = recordCalls(engine);
  engine.resize(800, 400, 1);
  assert.throws(() => engine.frame(fakeHost()), /^Error: nxaiTick: .*input buffer/);
  assert.deepEqual(calls.map(([name]) => name), ['nxt_input_reserve']);
  engine.free();
});

test('the commands are written inside the reserved bytes only', async () => {
  // The stub "reserves" at address 16 of a zero-filled memory.
  const engine = await Engine.load(stubCore({ returns: { nxt_input_reserve: 16 } }));
  engine.resize(800, 400, 2);
  engine.frame(fakeHost());
  const bytes = new Uint8Array(engine.core.memory.buffer);
  assert.deepEqual([...bytes.subarray(0, 16)], Array(16).fill(0));
  assert.deepEqual([...bytes.subarray(16, 40)], [
    0x01, 0x00, 0x00, 0x00, 0x10, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x48, 0x44,
    0x00, 0x00, 0xc8, 0x43,
    0x00, 0x00, 0x00, 0x40,
    0x00, 0x00, 0x00, 0x00,
  ]);
  assert.deepEqual([...bytes.subarray(40, 64)], Array(24).fill(0));
  engine.free();
});

for (const [status, text] of [
  [1, 'truncated'],
  [2, 'unknown tag'],
  [3, 'bad payload'],
  [4, 'bad engine'],
  [5, 'too large'],
  [6, 'unknown status 6'],
  [0xffffffff, 'unknown status 4294967295'],
]) {
  test(`render status ${status} throws "${text}" and nothing is read or painted`, async () => {
    const engine = await Engine.load(stubCore({ returns: { nxt_render: status, nxt_display_len: 16, nxt_events_len: 16 } }));
    const calls = recordCalls(engine);
    const host = fakeHost();
    assert.throws(() => engine.frame(host), { message: `nxaiTick: render failed (${text})` });
    assert.deepEqual(calls.map(([name]) => name), ['nxt_render'], 'neither buffer is read after a failure');
    assert.deepEqual(host.log, []);
    engine.free();
  });

  test(`submit status ${status} throws "${text}" and nothing is rendered`, async () => {
    const engine = await Engine.load(stubCore({ returns: { nxt_input_reserve: 16, nxt_input_submit: status } }));
    const calls = recordCalls(engine);
    engine.resize(800, 400, 1);
    engine.fit();
    assert.throws(() => engine.frame(fakeHost()), { message: `nxaiTick: commands rejected (${text}): Resize, Fit` });
    assert.deepEqual(calls.map(([name]) => name), SEND);
    engine.free();
  });
}

test('the frame is read where the core says it is', async () => {
  // Zero-filled memory at address 64: two messages with an unknown tag and no payload.
  // Both are read and skipped; then the frame ends without naming a layer.
  const engine = await Engine.load(stubCore({ returns: { nxt_display_len: 16, nxt_display_ptr: 64 } }));
  const host = fakeHost();
  assert.throws(() => engine.frame(host), { message: 'nxaiTick: malformed display list at offset 16 (layer 0 missing)' });
  assert.deepEqual(host.log, []);
  engine.free();
});

test('a malformed frame from the core is reported', async () => {
  const engine = await Engine.load(stubCore({ returns: { nxt_display_len: 12, nxt_display_ptr: 64 } }));
  assert.throws(() => engine.frame(fakeHost()), {
    message: 'nxaiTick: malformed display list at offset 8 (truncated)',
  });
  engine.free();
});

test('malformed events from the core are reported, and the frame is not painted', async () => {
  const engine = await Engine.load(
    stubCore({ returns: { nxt_events_len: 12, nxt_events_ptr: 64, nxt_display_len: 16, nxt_display_ptr: 64 } }),
  );
  const calls = recordCalls(engine);
  const host = fakeHost();
  assert.throws(() => engine.frame(host), { message: 'nxaiTick: malformed events at offset 8 (truncated)' });
  assert.deepEqual(calls.map(([name]) => name), ['nxt_render', 'nxt_events_len', 'nxt_events_ptr']);
  assert.deepEqual(host.log, []);
  engine.free();
});

test('a length with the top bit set is read as unsigned, not as an empty buffer', async () => {
  const display = await Engine.load(stubCore({ returns: { nxt_display_len: 0xfffffff8, nxt_display_ptr: 64 } }));
  assert.throws(() => display.frame(fakeHost()), /^Error: nxaiTick: display list at 64 of 4294967288 bytes/);
  display.free();
  const events = await Engine.load(stubCore({ returns: { nxt_events_len: 0xfffffff8, nxt_events_ptr: 64 } }));
  assert.throws(() => events.frame(fakeHost()), /^Error: nxaiTick: events at 64 of 4294967288 bytes/);
  events.free();
});

test('an address with the top bit set is read as unsigned', async () => {
  const display = await Engine.load(stubCore({ returns: { nxt_display_len: 8, nxt_display_ptr: 0x80000000 } }));
  assert.throws(() => display.frame(fakeHost()), /^Error: nxaiTick: display list at 2147483648 /);
  display.free();
  const events = await Engine.load(stubCore({ returns: { nxt_events_len: 8, nxt_events_ptr: 0x80000000 } }));
  assert.throws(() => events.frame(fakeHost()), /^Error: nxaiTick: events at 2147483648 /);
  events.free();
});

// ---- The command queue ----

test('the commands of a frame go to the core in one submit, in the order they were made', async () => {
  const { engine, core } = await scripted();
  engine.resize(800, 400, 2);
  engine.setTheme(THEME_LIGHT);
  engine.setBars(EXAMPLE_ROWS, 60_000, 2);
  engine.pointer(POINTER_DOWN, 7, 120.5, 80, 1, 9, 2);
  engine.wheel(10.5, 20, -1, 100, 2);
  engine.fit();
  engine.textMetrics(0, 11, 52.5, '46925.65');
  engine.invalidate();
  engine.frame(fakeHost());
  assert.deepEqual(core.calls, [...SEND, ...CALLS_OF_A_FRAME]);
  assert.equal(core.submits.length, 1);
  assert.deepEqual(decodeCommands(core.submits[0]), [
    { name: 'Resize', width: 800, height: 400, dpr: 2, reserved: 0, len: 24 },
    { name: 'SetTheme', theme: 1, reserved: 0, len: 16 },
    { name: 'SetBars', count: 2, precision: 2, interval: 60_000, bars: EXAMPLE_BARS, len: 120 },
    { name: 'Pointer', kind: 1, id: 7, x: 120.5, y: 80, buttons: 1, modifiers: 9, type: 2, reserved: 0, len: 40 },
    { name: 'Wheel', x: 10.5, y: 20, dx: -1, dy: 100, modifiers: 2, reserved: 0, len: 32 },
    { name: 'Fit', len: 8 },
    { name: 'TextMetrics', font: 0, size: 11, width: 52.5, text: '46925.65', len: 32 },
    { name: 'Invalidate', len: 8 },
  ]);
});

test('setBars takes both shapes, defaults to automatic precision, and copies the bars', async () => {
  const { engine, core } = await scripted();
  const columns = {
    time: Float64Array.of(1767225600000, 1767225660000),
    open: [100, 105.25],
    high: Float64Array.of(110.5, 106),
    low: [99.5, 104],
    close: [105.25, 104.5],
    volume: [1200, 800],
  };
  const rows = EXAMPLE_ROWS.map((bar) => ({ ...bar }));
  engine.setBars(columns, 60_000);
  engine.setBars(rows, 60_000, 0);
  // The caller changes its data before the frame: what was queued does not change.
  columns.time[0] = 5;
  columns.open[0] = -1;
  rows[1].close = -1;
  rows.pop();
  engine.frame(fakeHost());
  assert.deepEqual(decodeCommands(core.submits[0]), [
    { name: 'SetBars', count: 2, precision: 0xffffffff, interval: 60_000, bars: EXAMPLE_BARS, len: 120 },
    { name: 'SetBars', count: 2, precision: 0, interval: 60_000, bars: EXAMPLE_BARS, len: 120 },
  ]);
});

test('the queue is empty after a frame, and the next frame sends only what came since', async () => {
  const { engine, core } = await scripted();
  engine.resize(800, 400, 1);
  assert.equal(engine.pending, 24);
  engine.frame(fakeHost());
  assert.equal(engine.pending, 0);
  engine.frame(fakeHost());
  assert.equal(core.submits.length, 1, 'a frame with nothing to send submits nothing');
  engine.fit();
  engine.frame(fakeHost());
  assert.deepEqual(core.submits.map(commandNames), [['Resize'], ['Fit']]);
});

test('the queue grows as far as it must, whichever command makes it grow', async () => {
  // The queue starts with 1024 bytes. Each case fills it to 8 bytes short of that, so the
  // command that follows is the one that makes it grow.
  const cases = {
    Resize: (engine) => engine.resize(1, 2, 3),
    SetBars: (engine) => engine.setBars(EXAMPLE_ROWS, 60_000, 2),
    Pointer: (engine) => engine.pointer(POINTER_DOWN, 1, 2, 3, 4, 5, 2),
    Wheel: (engine) => engine.wheel(1, 2, 3, 4, 5),
    SetTheme: (engine) => engine.setTheme(1),
    TextMetrics: (engine) => engine.textMetrics(0, 11, 52.5, '46925.65'),
  };
  for (const [name, command] of Object.entries(cases)) {
    const { engine, core } = await scripted();
    for (let i = 0; i < 127; i++) engine.fit();
    assert.equal(engine.pending, 1016);
    command(engine);
    engine.invalidate();
    engine.frame(fakeHost());
    const commands = decodeCommands(core.submits[0]);
    assert.equal(commands.length, 129, name);
    assert.ok(commands.slice(0, 127).every((entry) => entry.name === 'Fit'), 'what was queued before is kept');
    assert.equal(commands[127].name, name);
    assert.equal(commands[128].name, 'Invalidate');
    // The command itself arrived whole: compare it with the same command sent on its own.
    const alone = await scripted();
    command(alone.engine);
    alone.engine.frame(fakeHost());
    assert.deepEqual(commands[127], decodeCommands(alone.core.submits[0])[0], name);
  }
});

test('a Fit or an Invalidate that makes the queue grow is written too', async () => {
  for (const method of ['fit', 'invalidate']) {
    const { engine, core } = await scripted();
    for (let i = 0; i < 128; i++) engine.setTheme(1); // 2048 bytes: the queue has grown once and is full
    engine[method]();
    engine.frame(fakeHost());
    const names = commandNames(core.submits[0]);
    assert.equal(names.length, 129);
    assert.equal(names[128], method === 'fit' ? 'Fit' : 'Invalidate');
  }
});

test('invalidate(true) sends an Invalidate whose header says text metrics changed', async () => {
  const { engine, core } = await scripted();
  engine.invalidate(true);
  engine.invalidate(false);
  engine.invalidate();
  engine.frame(fakeHost());
  assert.deepEqual(decodeCommands(core.submits[0]), [
    { name: 'Invalidate', flags: 1, len: 8 },
    { name: 'Invalidate', len: 8 },
    { name: 'Invalidate', len: 8 },
  ]);
  engine.free();
});

test('a rejected Invalidate for text is sent again with the next submit, then a plain Invalidate', async () => {
  const { engine, core } = await scripted({ submitStatus: [3, 3] });
  engine.invalidate(true);
  engine.fit();
  assert.throws(() => engine.frame(fakeHost()), { message: 'nxaiTick: commands rejected (bad payload): Invalidate, Fit' });
  // Rejected again: it is still not lost.
  assert.throws(() => engine.frame(fakeHost()), { message: 'nxaiTick: commands rejected (bad payload): Invalidate' });
  engine.frame(fakeHost());
  assert.deepEqual(decodeCommands(core.submits[2]), [
    { name: 'Invalidate', flags: 1, len: 8 },
    { name: 'Invalidate', len: 8 },
  ]);
  // Once accepted, it is not sent again.
  engine.fit();
  engine.frame(fakeHost());
  assert.deepEqual(commandNames(core.submits[3]), ['Fit']);
  engine.free();
});

test('a large queue is given back, and the engine works as before', async () => {
  const { engine, core } = await scripted();
  for (let i = 0; i < 3000; i++) engine.pointer(POINTER_DOWN, i, i, i, 1, 0, 0); // 120,000 bytes
  engine.frame(fakeHost());
  assert.equal(decodeCommands(core.submits[0]).length, 3000);
  assert.ok(engine.queue.length <= 65536, 'the buffer of the big queue is not kept');
  engine.fit();
  engine.resize(1, 2, 3);
  engine.frame(fakeHost());
  assert.deepEqual(commandNames(core.submits[1]), ['Fit', 'Resize']);
});

test('a queue longer than an input buffer goes in several submits of whole commands', async () => {
  const { engine, core } = await scripted();
  const count = 200_000;
  const columns = Object.fromEntries(['time', 'open', 'high', 'low', 'close'].map((key) => [key, new Float64Array(count)]));
  for (let i = 0; i < count; i++) columns.time[i] = i;
  const big = setBarsLength(count); // 9,600,024 bytes: two of them do not fit in 16 MiB
  engine.resize(800, 400, 1);
  engine.setBars(columns, 1);
  engine.fit();
  engine.setBars(columns, 2);
  engine.invalidate();
  engine.setBars(columns, 3);
  engine.wheel(1, 2, 3, 4, 0);
  assert.equal(engine.pending, 24 + 3 * big + 8 + 8 + 32);
  engine.frame(fakeHost());
  assert.deepEqual(core.calls, [...SEND, ...SEND, ...SEND, ...CALLS_OF_A_FRAME]);
  assert.deepEqual(core.submits.map((bytes) => bytes.length), [24 + big + 8, big + 8, big + 32]);
  assert.ok(core.submits.every((bytes) => bytes.length <= MAX_INPUT_LEN));
  const names = core.submits.map((bytes) => {
    // Too many bars to decode each: walk the headers.
    const view = new DataView(bytes.buffer);
    const tags = [];
    for (let at = 0; at < bytes.length; at += 8 + view.getUint32(at + 4, true)) tags.push(view.getUint16(at, true));
    return tags;
  });
  assert.deepEqual(names, [[1, 2, 7], [2, 9], [2, 5]]);
  // The interval tells the three SetBars apart: they arrived in order.
  assert.deepEqual(core.submits.map((bytes, i) => new DataView(bytes.buffer).getUint32((i === 0 ? 24 : 0) + 16, true)), [1, 2, 3]);
  assert.equal(engine.pending, 0);
});

test('a queue of exactly the limit goes in one submit, and one command more makes two', async () => {
  const columns = Object.fromEntries(['time', 'open', 'high', 'low', 'close'].map((key) => [key, new Float64Array(MAX_BARS)]));
  const big = setBarsLength(MAX_BARS);
  assert.equal(MAX_INPUT_LEN - big, 40);

  const exact = await scripted();
  exact.engine.setBars(columns, 1);
  for (let i = 0; i < 5; i++) exact.engine.fit();
  assert.equal(exact.engine.pending, MAX_INPUT_LEN);
  exact.engine.frame(fakeHost());
  assert.deepEqual(exact.core.submits.map((bytes) => bytes.length), [MAX_INPUT_LEN]);

  const over = await scripted();
  over.engine.setBars(columns, 1);
  for (let i = 0; i < 6; i++) over.engine.fit();
  over.engine.frame(fakeHost());
  assert.deepEqual(over.core.submits.map((bytes) => bytes.length), [MAX_INPUT_LEN, 8]);
});

test('if one of several submits is rejected, the ones after it are not sent', async () => {
  const { engine, core } = await scripted({ submitStatus: [0, 3] });
  const columns = Object.fromEntries(['time', 'open', 'high', 'low', 'close'].map((key) => [key, new Float64Array(200_000)]));
  engine.setBars(columns, 1);
  engine.setBars(columns, 2);
  engine.setBars(columns, 3);
  assert.throws(() => engine.frame(fakeHost()), { message: 'nxaiTick: commands rejected (bad payload): SetBars' });
  assert.deepEqual(core.calls, [...SEND, ...SEND]);
  assert.equal(engine.pending, 8, 'the rest of the queue is dropped; only the Invalidate of the failure waits');
});

test('more bars than one SetBars holds are refused, and the queue is left as it was', async () => {
  const { engine, core } = await scripted();
  engine.fit();
  const tooMany = { time: { length: MAX_BARS + 1 }, open: [], high: [], low: [], close: [] };
  assert.throws(() => engine.setBars(tooMany, 60_000), {
    message: 'nxaiTick: 349525 bars do not fit in one SetBars, which holds at most 349524',
  });
  assert.equal(engine.pending, 8);
  engine.frame(fakeHost());
  assert.deepEqual(core.submits.map(commandNames), [['Fit']]);
});

test('a single command longer than an input buffer is refused, and the queue is left as it was', async () => {
  const { engine, core } = await scripted();
  engine.fit();
  assert.throws(() => engine.textMetrics(0, 11, 5, new Uint8Array(MAX_INPUT_LEN)), {
    message: 'nxaiTick: a TextMetrics of 16777240 bytes does not fit in an input buffer (16777216 bytes)',
  });
  // The longest that fits is accepted.
  engine.textMetrics(0, 11, 5, new Uint8Array(MAX_INPUT_LEN - 24).fill(0x61));
  assert.equal(engine.pending, 8 + MAX_INPUT_LEN);
  engine.frame(fakeHost());
  assert.deepEqual(core.submits.map((bytes) => bytes.length), [8, MAX_INPUT_LEN]);
});

test('the queue is emptied even when the core rejects it', async () => {
  const { engine, core } = await scripted({ submitStatus: [3] });
  engine.resize(800, 400, 1);
  engine.fit();
  assert.throws(() => engine.frame(fakeHost()), { message: 'nxaiTick: commands rejected (bad payload): Resize, Fit' });
  assert.equal(core.renders, 0);
  // The rejected commands are not sent again. The next frame sends the Invalidate that the
  // failure queued, so that every layer is painted again.
  engine.frame(fakeHost());
  assert.deepEqual(core.submits.map(commandNames), [['Resize', 'Fit'], ['Invalidate']]);
});

test('a rejected submit names each kind of command in it once, and a tag it does not know as unknown', async () => {
  const { engine } = await scripted({ submitStatus: [2] });
  engine.pointer(POINTER_DOWN, 1, 0, 0, 1, 0, 0);
  engine.wheel(0, 0, 0, 1, 0);
  engine.pointer(POINTER_UP, 1, 0, 0, 0, 0, 0);
  engine.wheel(0, 0, 0, 1, 0);
  engine.invalidate();
  new DataView(engine.queue.buffer).setUint16(engine.pending - 8, 0x0010, true); // test-only: no command has tag 0x10
  assert.throws(() => engine.frame(fakeHost()), {
    message: 'nxaiTick: commands rejected (unknown tag): Pointer, Wheel, unknown',
  });
});

// ---- Pointer moves ----

/** Queues pointers given as `[kind, id, x]` and returns what one frame submits. */
async function pointersSent(steps) {
  const { engine, core } = await scripted();
  for (const step of steps) {
    if (step === 'wheel') engine.wheel(0, 0, 0, 1, 0);
    else if (step === 'fit') engine.fit();
    else engine.pointer(step[0], step[1], step[2], 0, 0, 0, 0);
  }
  engine.frame(fakeHost());
  return decodeCommands(core.submits[0]).map((command) =>
    command.name === 'Pointer' ? [command.kind, command.id, command.x] : command.name,
  );
}

test('moves of one pointer between two frames become one move, at the latest position', async () => {
  assert.deepEqual(await pointersSent([[2, 1, 10], [2, 1, 20], [2, 1, 30]]), [[2, 1, 30]]);
});

test('a replaced move carries the buttons, the modifiers and the type of the latest one', async () => {
  const { engine, core } = await scripted();
  engine.pointer(POINTER_MOVE, 5, 1, 2, 0, 0, 0);
  engine.pointer(POINTER_MOVE, 5, 3, 4, 1, 9, 2);
  engine.frame(fakeHost());
  assert.deepEqual(decodeCommands(core.submits[0]), [
    { name: 'Pointer', kind: 2, id: 5, x: 3, y: 4, buttons: 1, modifiers: 9, type: 2, reserved: 0, len: 40 },
  ]);
});

test('each pointer keeps its own move, where its first one was', async () => {
  // Two fingers that move in turn, as in a pinch.
  assert.deepEqual(
    await pointersSent([[2, 1, 10], [2, 2, 100], [2, 1, 11], [2, 2, 101], [2, 1, 12], [2, 2, 102]]),
    [[2, 1, 12], [2, 2, 102]],
  );
});

test('a down, an up, a cancel, a leave or a double click is never replaced or dropped', async () => {
  for (const kind of [1, 3, 4, 5, 6]) {
    assert.deepEqual(
      await pointersSent([[kind, 1, 10], [kind, 1, 20], [kind, 1, 30]]),
      [[kind, 1, 10], [kind, 1, 20], [kind, 1, 30]],
      `kind ${kind}`,
    );
  }
});

test('a move is not replaced across another command, of the same pointer or not', async () => {
  // Down, move, move, up: the two moves become one, and it stays between the down and the up.
  assert.deepEqual(
    await pointersSent([[1, 1, 0], [2, 1, 10], [2, 1, 20], [3, 1, 20], [2, 1, 30], [2, 1, 40]]),
    [[1, 1, 0], [2, 1, 20], [3, 1, 20], [2, 1, 40]],
  );
  // The down of another pointer.
  assert.deepEqual(
    await pointersSent([[2, 1, 10], [1, 2, 0], [2, 1, 20]]),
    [[2, 1, 10], [1, 2, 0], [2, 1, 20]],
  );
  // A wheel, and a command that is not input at all.
  assert.deepEqual(await pointersSent([[2, 1, 10], 'wheel', [2, 1, 20]]), [[2, 1, 10], 'Wheel', [2, 1, 20]]);
  assert.deepEqual(await pointersSent([[2, 1, 10], 'fit', [2, 1, 20], [2, 1, 30]]), [[2, 1, 10], 'Fit', [2, 1, 30]]);
  // And it holds for a second pointer whose move came before the other command.
  assert.deepEqual(
    await pointersSent([[2, 1, 10], [2, 2, 100], 'wheel', [2, 2, 200], [2, 1, 20]]),
    [[2, 1, 10], [2, 2, 100], 'Wheel', [2, 2, 200], [2, 1, 20]],
  );
});

test('every wheel is sent', async () => {
  assert.deepEqual(await pointersSent(['wheel', 'wheel', 'wheel']), ['Wheel', 'Wheel', 'Wheel']);
});

test('a move after a frame does not replace a move of the frame before', async () => {
  const { engine, core } = await scripted();
  engine.pointer(POINTER_MOVE, 1, 10, 0, 0, 0, 0);
  engine.frame(fakeHost());
  engine.fit();
  engine.pointer(POINTER_MOVE, 1, 20, 0, 0, 0, 0);
  engine.frame(fakeHost());
  assert.deepEqual(core.submits.map(commandNames), [['Pointer'], ['Fit', 'Pointer']]);
  assert.equal(decodeCommands(core.submits[1])[1].x, 20);
});

test('the first move after a frame is sent, with nothing else between them', async () => {
  // The move of the frame before is gone from the queue: the new one must not be written
  // where that one was.
  const { engine, core } = await scripted();
  engine.pointer(POINTER_MOVE, 1, 10, 0, 0, 0, 0);
  engine.frame(fakeHost());
  engine.pointer(POINTER_MOVE, 1, 20, 0, 0, 0, 0);
  assert.equal(engine.pending, 40);
  engine.pointer(POINTER_MOVE, 1, 30, 0, 0, 0, 0);
  assert.equal(engine.pending, 40);
  engine.frame(fakeHost());
  assert.deepEqual(core.submits.map((bytes) => decodeCommands(bytes).map((command) => command.x)), [[10], [30]]);
});

test('a pointer id is an unsigned 32-bit number, however the platform reports it', async () => {
  // -1 and 4294967295 are the same pointer.
  assert.deepEqual(
    await pointersSent([[2, -1, 10], [2, 0xffffffff, 20], [2, -2, 30]]),
    [[2, 0xffffffff, 20], [2, 0xfffffffe, 30]],
  );
});

// ---- The frame procedure ----

test('a render with no MeasureText is painted at once', async () => {
  const { engine, core } = await scripted({ frames: [{ display: colored(0x000001ff) }] });
  const host = fakeHost();
  assert.deepEqual(engine.frame(host), { ops: 4, renders: 1, again: false });
  assert.deepEqual(fills(host), ['#000001ff']);
  assert.deepEqual(host.measured, []);
  assert.deepEqual(core.calls, CALLS_OF_A_FRAME);
});

test('a MeasureText is measured and answered, and the frame is built again', async () => {
  const { engine, core } = await scripted({
    frames: [
      { display: colored(0x000001ff), events: measureTextEvent(0, 11, '46925.65') },
      { display: colored(0x000002ff) },
    ],
  });
  const host = fakeHost({ measure: () => 52.5 });
  assert.deepEqual(engine.frame(host), { ops: 4, renders: 2, again: false });
  assert.deepEqual(host.measured, [[0, 11, '46925.65']]);
  assert.deepEqual(fills(host), ['#000002ff'], 'the frame with the estimate is not painted');
  // Events are read after each render, and the answer is sent before the second one.
  assert.deepEqual(core.calls, [
    'nxt_render',
    'nxt_events_len',
    'nxt_events_ptr',
    ...SEND,
    ...CALLS_OF_A_FRAME,
  ]);
  // The answer is the TextMetrics example of the specification, byte for byte.
  assert.deepEqual(
    [...core.submits[0]],
    [
      0x08, 0x00, 0x00, 0x00, 0x18, 0x00, 0x00, 0x00,
      0x00, 0x00, 0x00, 0x00,
      0x00, 0x00, 0x30, 0x41,
      0x00, 0x00, 0x52, 0x42,
      0x08, 0x00, 0x00, 0x00,
      0x34, 0x36, 0x39, 0x32, 0x35, 0x2e, 0x36, 0x35,
    ],
  );
  assert.equal(engine.pending, 0);
});

test('a third render is the last, and it is painted', async () => {
  const { engine, core } = await scripted({
    frames: [
      { display: colored(0x000001ff), events: measureTextEvent(0, 11, 'a') },
      { display: colored(0x000002ff), events: measureTextEvent(0, 11, 'b') },
      { display: colored(0x000003ff) },
      { display: colored(0x000004ff) },
    ],
  });
  const host = fakeHost();
  assert.deepEqual(engine.frame(host), { ops: 4, renders: 3, again: false });
  assert.deepEqual(fills(host), ['#000003ff']);
  assert.deepEqual(host.measured, [[0, 11, 'a'], [0, 11, 'b']]);
  assert.deepEqual(core.submits.map((bytes) => decodeCommands(bytes).map((command) => command.text)), [['a'], ['b']]);
  assert.equal(core.renders, 3);
});

test('when the third render still asks, its frame is painted and the answers wait for the next frame', async () => {
  const { engine, core } = await scripted({
    frames: [
      { display: colored(0x000001ff), events: measureTextEvent(0, 11, 'a') },
      { display: colored(0x000002ff), events: measureTextEvent(0, 11, 'b') },
      { display: colored(0x000003ff), events: join(measureTextEvent(0, 11, 'c'), measureTextEvent(0, 12, 'dd')) },
      { display: colored(0x000004ff) },
    ],
  });
  const host = fakeHost();
  assert.deepEqual(engine.frame(host), { ops: 4, renders: 3, again: true });
  assert.equal(core.renders, 3, 'never a fourth render in one frame');
  assert.deepEqual(fills(host), ['#000003ff'], 'the third frame is painted, estimates and all');
  assert.equal(core.submits.length, 2);
  assert.equal(engine.pending, 32 + 32, 'the answers to the third render are kept');

  // The next display refresh: the answers go first, then one render that asks nothing.
  const next = fakeHost();
  assert.deepEqual(engine.frame(next), { ops: 4, renders: 1, again: false });
  assert.deepEqual(decodeCommands(core.submits[2]), [
    { name: 'TextMetrics', font: 0, size: 11, width: 6.5, text: 'c', len: 32 },
    { name: 'TextMetrics', font: 0, size: 12, width: 13, text: 'dd', len: 32 },
  ]);
  assert.deepEqual(fills(next), ['#000004ff']);
  assert.deepEqual(next.measured, []);
});

test('a core that asks in every render gets three renders per frame, never more', async () => {
  const asking = (n) => ({ display: colored(n), events: measureTextEvent(0, 11, `t${n}`) });
  const { engine, core } = await scripted({ frames: Array.from({ length: 7 }, (_, i) => asking(i + 1)) });
  assert.deepEqual(engine.frame(fakeHost()), { ops: 4, renders: 3, again: true });
  assert.deepEqual(engine.frame(fakeHost()), { ops: 4, renders: 3, again: true });
  assert.equal(core.renders, 6);
  assert.equal(core.submits.length, 5, 'two in the first frame; the kept answers and two more in the second');
});

test('every MeasureText of a render is answered in one submit, in order', async () => {
  const { engine, core } = await scripted({
    frames: [
      {
        events: join(
          measureTextEvent(0, 11, 'first'),
          cursorEvent(2),
          measureTextEvent(1, 13.5, 'second'),
          measureTextEvent(0, 11, ''),
        ),
      },
    ],
  });
  const host = fakeHost({ measure: (font, size, text) => font * 100 + size + text.length });
  assert.equal(engine.frame(host).renders, 2);
  assert.deepEqual(host.measured, [[0, 11, 'first'], [1, 13.5, 'second'], [0, 11, '']]);
  assert.equal(core.submits.length, 1);
  assert.deepEqual(decodeCommands(core.submits[0]), [
    { name: 'TextMetrics', font: 0, size: 11, width: 16, text: 'first', len: 32 },
    { name: 'TextMetrics', font: 1, size: 13.5, width: 119.5, text: 'second', len: 32 },
    { name: 'TextMetrics', font: 0, size: 11, width: 11, text: '', len: 24 },
  ]);
});

test('an answer carries the bytes of the string and of the size as they came', async () => {
  // A zero character, a leading U+FEFF, characters of two, three and four bytes.
  const text = '\ufeffa\u0000é€𝄞';
  const event = measureTextEvent(0xfffffffe, 0.1, text);
  const { engine, core } = await scripted({ frames: [{ events: event }] });
  const host = fakeHost({ measure: () => 7 });
  engine.frame(host);
  assert.deepEqual(host.measured, [[0xfffffffe, Math.fround(0.1), text]]);
  const answer = core.submits[0];
  // MeasureText: font, size, byte_len, reserved, string. TextMetrics: font, size, width, byte_len, string.
  assert.deepEqual(answer.subarray(8, 16), event.subarray(8, 16), 'font and size');
  assert.deepEqual(answer.subarray(20, 24), event.subarray(16, 20), 'byte_len');
  assert.deepEqual(answer.subarray(24), event.subarray(24), 'the string and its padding');
  assert.equal(answer.length, event.length);
});

test('a render that asked for no measurement is painted, whatever other events it had', async () => {
  // The rule of the specification: only a frame whose events hold a MeasureText may be
  // dropped. A Cursor event does not make a frame droppable.
  const { engine, core } = await scripted({
    frames: [{ display: colored(0x000001ff), events: cursorEvent(3) }, { display: colored(0x000002ff) }],
  });
  const host = fakeHost();
  assert.deepEqual(engine.frame(host), { ops: 4, renders: 1, again: false });
  assert.deepEqual(fills(host), ['#000001ff']);
  assert.equal(core.renders, 1);
});

test('a request with a size that a TextMetrics cannot carry is not answered', async () => {
  for (const size of [Number.NaN, -1, Number.POSITIVE_INFINITY, Number.NEGATIVE_INFINITY]) {
    const { engine, core } = await scripted({
      frames: [{ display: colored(0x000001ff), events: measureTextEvent(0, size, 'x') }, { display: colored(0x000002ff) }],
    });
    const host = fakeHost();
    assert.deepEqual(engine.frame(host), { ops: 4, renders: 1, again: false }, `size ${size}`);
    assert.deepEqual(host.measured, []);
    assert.deepEqual(core.submits, []);
    assert.deepEqual(fills(host), ['#000001ff']);
  }
  // A size of 0 is one a TextMetrics can carry.
  const { engine, core } = await scripted({ frames: [{ events: measureTextEvent(0, 0, 'x') }] });
  assert.equal(engine.frame(fakeHost()).renders, 2);
  assert.deepEqual(decodeCommands(core.submits[0])[0].size, 0);
});

test('a width of 0 is an answer', async () => {
  const { engine, core } = await scripted({ frames: [{ events: measureTextEvent(0, 11, '') }] });
  assert.equal(engine.frame(fakeHost({ measure: () => 0 })).renders, 2);
  assert.equal(decodeCommands(core.submits[0])[0].width, 0);
});

test('a measure that returns something that is not a width stops the frame', async () => {
  for (const width of [Number.NaN, -1, Number.POSITIVE_INFINITY, undefined, '12']) {
    const { engine, core } = await scripted({
      frames: [{ display: colored(0x000001ff), events: join(measureTextEvent(0, 11, 'ok'), measureTextEvent(0, 11, 'bad "one"')) }],
    });
    const host = fakeHost({ measure: (_font, _size, text) => (text === 'ok' ? 5 : width) });
    assert.throws(() => engine.frame(host), {
      message: `nxaiTick: measure returned ${width} for "bad \\"one\\"", which is not a width`,
    });
    assert.deepEqual(host.log, [], 'nothing is painted');
    assert.equal(core.renders, 1);
    // The answer to the first request is kept, and the failure adds an Invalidate.
    engine.frame(fakeHost());
    assert.deepEqual(commandNames(core.submits[0]), ['TextMetrics', 'Invalidate']);
  }
});

test('a Cursor event is reported, also from a render whose frame is not painted', async () => {
  const { engine } = await scripted({
    frames: [
      { events: join(cursorEvent(1), measureTextEvent(0, 11, 'a'), cursorEvent(3)) },
      { events: join(cursorEvent(2), measureTextEvent(0, 11, 'b')) },
      { events: cursorEvent(5) },
    ],
  });
  const host = fakeHost();
  assert.equal(engine.frame(host).renders, 3);
  assert.deepEqual(host.cursors, [1, 3, 2, 5]);
});

test('a host without a cursor callback is fine', async () => {
  const { engine } = await scripted({ frames: [{ display: colored(0x000001ff), events: cursorEvent(1) }] });
  const host = fakeHost();
  delete host.cursor;
  assert.equal(engine.frame(host).ops, 4);
});

test('an event tag the host does not know is skipped', async () => {
  const { engine } = await scripted({
    frames: [{ display: colored(0x000001ff), events: join(msg(0x02ff, new Uint8Array(8)), cursorEvent(4)) }],
  });
  const host = fakeHost();
  assert.equal(engine.frame(host).renders, 1);
  assert.deepEqual(host.cursors, [4]);
});

test('the frame is painted with the fonts of the host', async () => {
  const { engine } = await scripted({ frames: [{ display: baseFrame(textMsg({ size: 11, text: 'x' })) }] });
  const host = fakeHost();
  engine.frame(host);
  assert.equal(host.log.find((entry) => entry.op === 'fillText').font, '11px Inter');
});

test('each layer is painted on its own surface', async () => {
  const display = join(layerMsg(0, 0), layerMsg(1, 0), layerMsg(2, 1), rectsMsg(0x0000ffff, [[9, 9, 9, 9]]));
  const { engine } = await scripted({ frames: [{ display }] });
  const frame = frameOf(engine);
  assert.deepEqual(frame.calls, []);
  assert.deepEqual(frame.overlay, [{ fill: '#0000ffff', x: 9, y: 9, w: 9, h: 9 }]);
});

test('with a length of 0 neither pointer is used', async () => {
  // The scripted core answers a length of 0 with an address outside memory.
  const { engine, core } = await scripted({ frames: [{}] });
  const host = fakeHost();
  assert.deepEqual(engine.frame(host), { ops: 0, renders: 1, again: false });
  assert.deepEqual(host.log, []);
  assert.ok(core.calls.includes('nxt_display_ptr'));
});

test('the whole procedure works at odd addresses and when every call grows memory', async () => {
  for (const options of [{ odd: true }, { grow: true }, { odd: true, grow: true }]) {
    const { engine, core } = await scripted({
      ...options,
      frames: [
        { display: colored(0x000001ff), events: join(cursorEvent(1), measureTextEvent(0, 11, 'first')) },
        { display: colored(0x000002ff), events: measureTextEvent(0, 11, 'second') },
        { display: baseFrame(rectsMsg(0x000003ff, [[1, 2, 3, 4]]), textMsg({ text: 'text', size: 11 })) },
      ],
    });
    engine.resize(800, 400, 2);
    engine.setBars(EXAMPLE_ROWS, 60_000, 2);
    const host = fakeHost();
    assert.deepEqual(engine.frame(host), { ops: 5, renders: 3, again: false });
    assert.deepEqual(fills(host), ['#000003ff']);
    assert.deepEqual(host.measured, [[0, 11, 'first'], [0, 11, 'second']]);
    assert.deepEqual(host.cursors, [1]);
    assert.equal(host.log.at(-1).text, 'text');
    assert.deepEqual(core.submits.map(commandNames), [['Resize', 'SetBars'], ['TextMetrics'], ['TextMetrics']]);
    assert.deepEqual(decodeCommands(core.submits[0])[1].bars, EXAMPLE_BARS);
    assert.equal(decodeCommands(core.submits[2])[0].text, 'second');
  }
});

// ---- Failures in the middle of a frame ----

test('after a failure at any step, the next frame asks for every layer again', async () => {
  const failure = new Error('context lost');
  const steps = {
    'the core has no input buffer': {
      prepare: ({ engine, core }) => {
        engine.fit();
        core.reserveNull = true;
      },
      error: /input buffer/,
    },
    'the core rejects the commands': { script: { submitStatus: [1] }, prepare: ({ engine }) => engine.fit(), error: /commands rejected \(truncated\): Fit/ },
    'the first render fails': { script: { frames: [{ status: 5 }] }, error: /render failed \(too large\)/ },
    'the second render fails': {
      script: { frames: [{ events: measureTextEvent(0, 11, 'a') }, { status: 3 }] },
      error: /render failed \(bad payload\)/,
    },
    'the answers are rejected': {
      script: { frames: [{ events: measureTextEvent(0, 11, 'a') }], submitStatus: [3] },
      error: /commands rejected \(bad payload\): TextMetrics/,
    },
    'the events are malformed': {
      script: { frames: [{ display: colored(1), events: cursorEvent(9) }] },
      error: /malformed events at offset 0 \(bad payload\)/,
    },
    'the frame is malformed': {
      script: { frames: [{ display: join(layerMsg(0, 1), msg(0x0101)) }] },
      error: /malformed display list at offset 16 \(bad payload\)/,
    },
    'the surface throws': {
      script: { frames: [{ display: colored(1) }] },
      host: (host) => {
        host.surfaces[0].fillRect = () => {
          throw failure;
        };
      },
      error: (thrown) => thrown === failure,
    },
    'the cursor callback throws': {
      script: { frames: [{ display: colored(1), events: cursorEvent(1) }] },
      host: (host) => {
        host.cursor = () => {
          throw failure;
        };
      },
      error: (thrown) => thrown === failure,
    },
  };
  for (const [name, step] of Object.entries(steps)) {
    const { engine, core } = await scripted(step.script);
    step.prepare?.({ engine, core });
    const host = fakeHost();
    step.host?.(host);
    assert.throws(() => engine.frame(host), step.error, name);
    core.reserveNull = false;
    core.submits.length = 0;
    core.frames.length = 0;
    core.frames.push({ display: colored(0x0000aaff) });
    // The engine is not stuck: the next frame runs, and it starts with an Invalidate.
    const next = fakeHost();
    assert.deepEqual(engine.frame(next), { ops: 4, renders: 1, again: false }, name);
    assert.deepEqual(commandNames(core.submits[0]).at(-1), 'Invalidate', name);
    assert.deepEqual(fills(next), ['#0000aaff'], name);
    // And one Invalidate is enough: the frame after it sends nothing.
    engine.frame(fakeHost());
    assert.equal(core.submits.length, 1, name);
  }
});

test('frame cannot be called from inside a frame', async () => {
  const { engine, core } = await scripted({
    frames: [{ display: colored(1), events: measureTextEvent(0, 11, 'a') }, { display: colored(2) }, { display: colored(3) }],
  });
  const host = fakeHost({
    measure: () => {
      engine.frame(fakeHost());
      return 1;
    },
  });
  assert.throws(() => engine.frame(host), { message: 'nxaiTick: frame called from inside a frame' });
  assert.equal(core.renders, 1, 'the inner frame did not reach the core');
  // Afterwards the engine takes a frame again.
  assert.equal(engine.frame(fakeHost()).renders, 1);
});

test('the engine cannot be freed from inside a frame', async () => {
  const { engine, core } = await scripted({ frames: [{ display: colored(1), events: cursorEvent(1) }] });
  const host = fakeHost();
  host.cursor = () => engine.free();
  assert.throws(() => engine.frame(host), { message: 'nxaiTick: engine freed from inside a frame' });
  assert.ok(!core.calls.includes('nxt_engine_free'));
  engine.free();
  assert.equal(core.calls.at(-1), 'nxt_engine_free');
});

test('a command made from inside a callback waits in the queue like any other', async () => {
  const { engine, core } = await scripted({
    frames: [{ events: join(cursorEvent(1), measureTextEvent(0, 11, 'a')) }],
  });
  const host = fakeHost();
  host.cursor = () => engine.fit();
  assert.equal(engine.frame(host).renders, 2);
  assert.deepEqual(core.submits.map(commandNames), [['Fit', 'TextMetrics']]);
});

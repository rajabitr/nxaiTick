// Worker mode, `createChart(el, { worker: true })`, in a fake browser: a stand-in Worker runs
// dist/chart-worker.js on this thread (messages still arrive later, as they would), and the
// layers become stand-in OffscreenCanvases. On the real core, a chart in worker mode paints
// every layer exactly as a chart on the page's thread does, and reports the same events and
// values. Without Worker or OffscreenCanvas the chart runs on the page's thread. Screenshots
// compose every layer in both modes.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { CURSOR_NAMES, Engine, LAYER_COUNT, createChart } from '../dist/index.js';
import { serve } from '../dist/chart-worker.js';
import { cursorEvent, decodeCommands, fakeBrowser, fakeSurface, interceptLoad, join, measureTextEvent, msg, scriptCore, stubCore } from './helpers.mjs';
import { bars, fixture, flush } from './fakes.mjs';

const wasm = await readFile(new URL('../dist/nxt.wasm', import.meta.url));
const BTC = fixture('binance-spot-klines-1h-btcusdt-500.json').map(([time, o, h, l, c, v]) => ({ time, open: +o, high: +h, low: +l, close: +c, volume: +v }));

const settle = async () => {
  for (let i = 0; i < 6; i++) await new Promise((resolve) => setTimeout(resolve, 1));
  for (let i = 0; i < 4; i++) await flush();
};

/** A canvas handed to a worker: its size and a context that logs to `log` as layer `layer`. */
class FakeOffscreen {
  constructor(width, height, log = [], layer = 'shot') {
    this.log = log;
    this.layer = layer;
    this.w = width;
    this.h = height;
    this.ctx = fakeSurface({ log, layer, canvas: this });
    this.ctx.drawImage = (image, x, y, w, h) => log.push({ layer, op: 'drawImage', from: image.layer, x, y, w, h });
  }
  get width() {
    return this.w;
  }
  set width(value) {
    this.w = value;
    this.ctx.reset();
    this.log.push({ layer: this.layer, op: 'reset', attribute: 'width' });
  }
  get height() {
    return this.h;
  }
  set height(value) {
    this.h = value;
    this.ctx.reset();
    this.log.push({ layer: this.layer, op: 'reset', attribute: 'height' });
  }
  getContext(kind) {
    return kind === '2d' ? this.ctx : null;
  }
  async convertToBlob({ type }) {
    return { type, width: this.w, height: this.h, drawn: this.log.filter((entry) => entry.layer === this.layer && entry.op === 'drawImage') };
  }
}

/** Installs Worker, OffscreenCanvas and HTMLCanvasElement for one test; `workers` lists the workers made. */
function workerGlobals(t, { leaveOut } = {}) {
  const workers = [];
  class FakeWorker {
    constructor(url, options) {
      this.url = String(url);
      this.options = options;
      this.terminated = false;
      this.received = [];
      this.scope = {
        onmessage: null,
        postMessage: (message) => setTimeout(() => !this.terminated && this.onmessage?.({ data: message })),
      };
      serve(this.scope);
      workers.push(this);
    }
    postMessage(message) {
      this.received.push(message.op);
      setTimeout(() => !this.terminated && this.scope.onmessage({ data: message }));
    }
    terminate() {
      this.terminated = true;
    }
  }
  const names = ['Worker', 'OffscreenCanvas', 'HTMLCanvasElement'];
  const saved = names.map((name) => Object.getOwnPropertyDescriptor(globalThis, name));
  const install = (name, value) => Object.defineProperty(globalThis, name, { value, configurable: true, writable: true });
  if (leaveOut !== 'Worker') install('Worker', FakeWorker);
  else delete globalThis.Worker;
  if (leaveOut !== 'OffscreenCanvas') install('OffscreenCanvas', FakeOffscreen);
  else delete globalThis.OffscreenCanvas;
  function HTMLCanvasElement() {}
  if (leaveOut !== 'transferControlToOffscreen') HTMLCanvasElement.prototype.transferControlToOffscreen = function () {};
  install('HTMLCanvasElement', HTMLCanvasElement);
  t.after(() =>
    names.forEach((name, i) => {
      if (saved[i]) Object.defineProperty(globalThis, name, saved[i]);
      else delete globalThis[name];
    }),
  );
  return workers;
}

/** A chart on the real core with the recorded bars, in worker mode or not. */
async function mount(t, { worker, offscreen = worker, leaveOut, dpr = 1, ...options } = {}) {
  const fake = fakeBrowser({ width: 800, height: 400, dpr });
  const workers = offscreen ? workerGlobals(t, { leaveOut }) : [];
  const chart = createChart(fake.container, { wasm, worker, ...options });
  t.after(() => {
    chart.destroy();
    fake.restore();
  });
  // The page's canvases hand themselves over as stand-ins that log to the same log, by layer.
  fake.canvases.forEach((canvas, layer) => {
    canvas.transferControlToOffscreen = () => {
      canvas.transferred = true;
      return new FakeOffscreen(canvas.width, canvas.height, fake.log, layer);
    };
  });
  const events = [];
  const errors = [];
  chart.on('error', (error) => errors.push(error));
  chart.on('crosshair', (value) => events.push(['crosshair', value]));
  chart.on('range', (value) => events.push(['range', value]));
  chart.setData(BTC, { interval: '1h' });
  await chart.ready;
  const step = async () => {
    for (let i = 0; i < 4; i++) {
      await settle();
      fake.refresh();
    }
    await settle();
  };
  await step();
  const answer = async (promise) => {
    await step();
    return promise;
  };
  return { fake, chart, workers, events, errors, step, answer };
}

/** What was drawn on each layer, in order: the log without the calls that only the page's thread makes. */
const byLayer = (log) => {
  const layers = Array.from({ length: LAYER_COUNT }, () => []);
  for (const entry of log) if (typeof entry.layer === 'number' && entry.op !== 'getContext') layers[entry.layer].push(entry);
  return layers;
};

/** The same session on a chart: an indicator, a chart type, the pointer, the wheel. */
async function session({ chart, fake, step, answer }) {
  chart.addIndicator('ema', { length: 20 });
  chart.setType('renko', { box: 250 });
  await step();
  fake.wrapper.dispatch('pointermove', { pointerId: 1, pointerType: 'mouse', clientX: 420, clientY: 180, buttons: 0 });
  await step();
  fake.wrapper.dispatch('wheel', { clientX: 400, clientY: 200, deltaX: 0, deltaY: -120, deltaMode: 0 });
  await step();
  // Fit and Invalidate are headers only, each the last command of its frame.
  chart.fit();
  await step();
  chart.redraw();
  await step();
  // A new size and ratio: every layer is sized again and painted again.
  fake.env.width = 640;
  fake.env.dpr = 2;
  for (const observer of fake.observers) observer.notify();
  await step();
  return answer(chart.values());
}

for (const leaveOut of ['Worker', 'OffscreenCanvas', 'transferControlToOffscreen']) {
  test(`without ${leaveOut}, worker: true runs the chart on the page’s thread`, async (t) => {
    const { fake, chart, errors, answer, workers } = await mount(t, { worker: true, leaveOut });
    assert.equal(workers.length, 0);
    assert.equal(fake.count('getContext'), LAYER_COUNT);
    assert.ok(fake.canvases.every((canvas) => !canvas.transferred));
    assert.ok(byLayer(fake.log)[0].some((entry) => entry.op === 'fillRect'));
    assert.equal((await answer(chart.values()))[0].length, 500);
    assert.deepEqual(errors, []);
  });
}

test('worker must be true or false', (t) => {
  const fake = fakeBrowser();
  t.after(() => fake.restore());
  assert.throws(() => createChart(fake.container, { wasm, worker: 'yes' }), { message: 'nxaiTick: worker "yes" is not true or false' });
});

test('in worker mode the layers go to the worker, which paints exactly what the page’s thread paints, with the same events and values', async (t) => {
  const page = await mount(t, { worker: false });
  const pageValues = await session(page);
  const off = await mount(t, { worker: true });
  const offValues = await session(off);

  assert.equal(off.workers.length, 1);
  assert.match(off.workers[0].url, /\/dist\/chart-worker\.js$/);
  assert.deepEqual(off.workers[0].options, { type: 'module' });
  assert.equal(off.fake.count('getContext'), 0, 'the page never asks a layer for a context');
  assert.ok(off.fake.canvases.every((canvas) => canvas.transferred));

  const want = byLayer(page.fake.log);
  const got = byLayer(off.fake.log);
  for (let layer = 0; layer < LAYER_COUNT; layer++) {
    assert.ok(want[layer].length > 0, `layer ${layer} is painted`);
    assert.deepEqual(got[layer], want[layer], `layer ${layer}`);
  }
  assert.deepEqual(offValues, pageValues);
  assert.ok(offValues[0].length > 1 && offValues[0].length !== 500, 'renko elements');
  assert.deepEqual(off.events, page.events);
  assert.ok(off.events.some(([name]) => name === 'crosshair'));
  assert.deepEqual(off.events.filter(([name]) => name === 'range').at(-1)[1].firstIndex, 0, 'fit shows the first element');
  assert.deepEqual(off.errors, []);
  assert.deepEqual(page.errors, []);
});

test('in worker mode a new size reaches the worker, which sizes the layers and sets their transform', async (t) => {
  const { fake, step } = await mount(t, { worker: true });
  fake.log.length = 0;
  fake.env.width = 640;
  fake.env.dpr = 2;
  for (const observer of fake.observers) observer.notify();
  await step();
  const layers = byLayer(fake.log);
  for (const layer of layers) {
    assert.deepEqual(layer.slice(0, 3).map((entry) => entry.op), ['reset', 'reset', 'setTransform']);
    assert.deepEqual(layer[2].m, [2, 0, 0, 2, 0, 0]);
  }
  assert.ok(layers[0].some((entry) => entry.op === 'fillRect'));
});

test('onFrame reports the time of each frame the worker painted', async (t) => {
  const times = [];
  const { chart, step } = await mount(t, { worker: true, onFrame: (ms) => times.push(ms) });
  const before = times.length;
  assert.ok(before > 0);
  chart.redraw();
  await step();
  assert.ok(times.length > before);
  assert.ok(times.every((ms) => typeof ms === 'number' && ms >= 0));
});

test('a core that cannot load in the worker rejects ready and fires on("error")', async (t) => {
  const fake = fakeBrowser();
  workerGlobals(t);
  t.after(() => fake.restore());
  const chart = createChart(fake.container, { wasm: new Uint8Array([1, 2, 3]), worker: true });
  const errors = [];
  chart.on('error', (error) => errors.push(error));
  fake.canvases.forEach((canvas) => {
    canvas.transferControlToOffscreen = () => new FakeOffscreen(300, 150);
  });
  await assert.rejects(chart.ready, /^Error: nxaiTick: not a WebAssembly module, so not nxt\.wasm/);
  assert.equal(errors.length, 1);
});

test('destroy ends the worker', async (t) => {
  const { chart, workers } = await mount(t, { worker: true });
  chart.destroy();
  assert.equal(workers[0].terminated, true);
  await assert.rejects(chart.screenshot(), /^Error: nxaiTick: the chart was destroyed$/);
});

test('in worker mode a screenshot composes every layer in the worker, at the device pixel ratio or the scale asked for', async (t) => {
  const { chart, fake } = await mount(t, { worker: true, dpr: 2 });
  fake.log.length = 0;
  const blob = await chart.screenshot();
  assert.deepEqual({ ...blob, drawn: blob.drawn.map((entry) => entry.from) }, { type: 'image/png', width: 1600, height: 800, drawn: [0, 1, 2] });
  const jpeg = await chart.screenshot({ type: 'image/jpeg', scale: 0.5 });
  assert.deepEqual([jpeg.type, jpeg.width, jpeg.height], ['image/jpeg', 400, 200]);
  assert.deepEqual(jpeg.drawn.at(-1), { layer: 'shot', op: 'drawImage', from: 2, x: 0, y: 0, w: 400, h: 200 });
});

test('on the page’s thread a screenshot composes the layers on a new canvas', async (t) => {
  const { chart, fake } = await mount(t, { worker: false, offscreen: false });
  const made = [];
  const create = globalThis.document.createElement;
  globalThis.document.createElement = (tag) => {
    const element = create(tag);
    if (tag === 'canvas') {
      const drawn = [];
      element.getContext = () => ({ drawImage: (image, x, y, w, h) => drawn.push([fake.canvases.indexOf(image), x, y, w, h]) });
      element.toBlob = (callback, type) => setTimeout(() => callback(type === 'image/webp' ? { type: 'image/png' } : { type, width: element.width, height: element.height, drawn }));
      made.push(element);
    }
    return element;
  };
  const blob = await chart.screenshot({ scale: 2 });
  assert.deepEqual(blob, { type: 'image/png', width: 1600, height: 800, drawn: [0, 1, 2].map((layer) => [layer, 0, 0, 1600, 800]) });
  // A type the browser cannot encode: toBlob gives nothing, or a PNG.
  await assert.rejects(chart.screenshot({ type: 'image/webp' }), /^Error: nxaiTick: the browser could not encode the screenshot as image\/webp$/);
  for (const [options, error] of [
    [{ type: 'image/bmp' }, /^RangeError: nxaiTick: screenshot type "image\/bmp" is not one of image\/png, image\/jpeg, image\/webp$/],
    [{ scale: 0 }, /^RangeError: nxaiTick: screenshot scale 0 is not above 0 and at most 16$/],
    [{ scale: 17 }, /^RangeError: nxaiTick: screenshot scale 17/],
    [{ scale: Number.NaN }, /^TypeError: nxaiTick: screenshot scale NaN is not a finite number$/],
    [{ type: 5 }, /^TypeError: nxaiTick: screenshot type 5/],
  ]) {
    await assert.rejects(chart.screenshot(options), error);
  }
  assert.equal(made.length, 2);
});

test('in worker mode the events of every render reach the page: cursor, range, history wanted, after a measurement', async (t) => {
  const fake = fakeBrowser({ width: 800, height: 400 });
  workerGlobals(t);
  t.after(() => fake.restore());
  let core;
  interceptLoad(t, Engine, (engine) => {
    core = scriptCore(engine);
  });
  const requests = [];
  const feed = {
    resolveSymbol: async (symbol) => ({ name: symbol, baseIntervals: ['1m'] }),
    getBars: async (request) => {
      requests.push(request.before);
      return { bars: request.before === undefined ? bars(1_797_760_020_000, 30) : [], noMore: request.before !== undefined };
    },
    subscribe: () => () => {},
  };
  const chart = createChart(fake.container, { wasm: stubCore(), worker: true, feed, symbol: 'X', interval: '1m' });
  t.after(() => chart.destroy());
  fake.canvases.forEach((canvas, layer) => {
    canvas.transferControlToOffscreen = () => new FakeOffscreen(300, 150, fake.log, layer);
  });
  const ranges = [];
  const errors = [];
  chart.on('range', (range) => ranges.push(range));
  chart.on('error', (error) => errors.push(error));
  await chart.ready;
  const step = async () => {
    for (let i = 0; i < 4; i++) {
      await settle();
      fake.refresh();
    }
  };
  await step();
  assert.deepEqual(requests, [undefined]);
  // The first render asks for a width; the second is the one painted. Both have events.
  const payload = new DataView(new ArrayBuffer(40));
  payload.setBigInt64(0, 1_797_760_000_000n, true);
  payload.setUint32(8, 500, true);
  const range = new DataView(new ArrayBuffer(24));
  range.setBigInt64(0, 1_797_760_020_000n, true);
  range.setBigInt64(8, 1_797_761_760_000n, true);
  range.setInt32(16, 0, true);
  range.setInt32(20, 29, true);
  core.frames.push(
    { events: join(cursorEvent(2), msg(0x0204, new Uint8Array(range.buffer)), measureTextEvent(0, 11, 'a')) },
    { events: join(msg(0x0203, new Uint8Array(payload.buffer, 0, 16)), cursorEvent(3)) },
  );
  chart.redraw();
  await step();
  assert.equal(fake.wrapper.style.cursor, CURSOR_NAMES[3]);
  assert.deepEqual(ranges.at(-1), { from: 1_797_760_020_000, to: 1_797_761_760_000, firstIndex: 0, lastIndex: 29 });
  // The controller asks for the bars before the first one it has.
  assert.deepEqual(requests, [undefined, 1_797_760_020_000]);
  assert.deepEqual(errors, []);
  // The worker answered the measurement itself: a TextMetrics went to the core, not to the page.
  assert.ok(core.submits.flatMap(decodeCommands).some((command) => command.name === 'TextMetrics'));
  // A new size: the worker sizes the layers, which lose their picture, so an Invalidate follows the Resize, as on the page.
  core.submits.length = 0;
  fake.env.height = 300;
  for (const observer of fake.observers) observer.notify();
  await step();
  assert.deepEqual(core.submits.flatMap(decodeCommands).map((command) => command.name).filter((name) => name !== 'TextMetrics'), ['Resize', 'Invalidate']);
});

import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { DEFAULT_FONT_FAMILY, Engine, MAX_BARS, createChart } from '../dist/index.js';
import {
  baseFrame,
  clearing,
  commandNames,
  cursorEvent,
  decodeCommands,
  fakeBrowser,
  interceptLoad,
  join,
  layerMsg,
  measureTextEvent,
  recordSubmits,
  rectsMsg,
  sceneRect,
  scriptCore,
  stubCore,
  textMsg,
} from './helpers.mjs';

const wasm = await readFile(new URL('../dist/nxt.wasm', import.meta.url));

/** Waits until the chart's core is loaded and its first frame painted, and returns the chart. */
async function mount(chart) {
  await chart.ready;
  return chart;
}

/** Installs a fake browser for one test and removes it afterwards. */
function browser(t, options) {
  const fake = fakeBrowser(options);
  t.after(() => fake.restore());
  return fake;
}

/** Counts calls to `Engine.prototype.free` for one test. */
function countFrees(t) {
  const original = Engine.prototype.free;
  const counter = { frees: 0 };
  Engine.prototype.free = function free() {
    counter.frees++;
    return original.call(this);
  };
  t.after(() => {
    Engine.prototype.free = original;
  });
  return counter;
}

/**
 * A chart on the real core in a fake browser, with a record of what it submits.
 * `sent()` returns the names of the commands submitted since it was last called.
 */
async function realChart(t, browserOptions, chartOptions) {
  const fake = browser(t, browserOptions);
  let submits = [];
  interceptLoad(t, Engine, (engine) => {
    submits = recordSubmits(engine);
  });
  const chart = await mount(createChart(fake.container, { wasm, ...chartOptions }));
  const sent = () => submits.splice(0).flatMap(commandNames);
  return { fake, chart, sent };
}

/**
 * A chart on a scripted core in a fake browser. `sent()` returns the commands submitted
 * since it was last called, decoded; `names()` only their names.
 */
async function scriptedChart(t, { script, ...browserOptions } = {}, chartOptions) {
  const fake = browser(t, browserOptions);
  let core;
  interceptLoad(t, Engine, (engine) => {
    core = scriptCore(engine, script);
  });
  const chart = await mount(createChart(fake.container, { wasm: stubCore(), ...chartOptions }));
  const sent = () => core.submits.splice(0).flatMap(decodeCommands);
  const names = () => sent().map((command) => command.name);
  return { fake, chart, core, sent, names };
}

/**
 * A chart on a scripted core whose picture depends on the size (see `sceneFrame`), so that
 * a test can see what was painted at which size. Returns what `scriptedChart` returns.
 */
const sceneChart = (t, browserOptions, chartOptions) =>
  scriptedChart(t, { ...browserOptions, script: { scene: true } }, chartOptions);

/** What sizing the three canvases logs: each attribute resets the context, then the transform is set. */
const sizing = (dpr, attributes = ['width', 'height']) =>
  [0, 1, 2].flatMap((layer) => [
    ...attributes.map((attribute) => ({ layer, op: 'reset', attribute })),
    { layer, op: 'setTransform', m: [dpr, 0, 0, dpr, 0, 0] },
  ]);

const css = (element) => element.style.cssText.replaceAll(' ', '');

const BARS = [
  { time: 1767225600000, open: 100, high: 110.5, low: 99.5, close: 105.25, volume: 1200 },
  { time: 1767225660000, open: 105.25, high: 106, low: 104, close: 104.5, volume: 800 },
];
const BARS_DECODED = [
  [1767225600000, 100, 110.5, 99.5, 105.25, 1200],
  [1767225660000, 105.25, 106, 104, 104.5, 800],
];

// ---- Mounting ----

test('createChart puts one element in the container, with a canvas per layer, sized by the container', async (t) => {
  const fake = browser(t);
  const chart = await mount(createChart(fake.container, { wasm }));
  assert.deepEqual(fake.container.children, [fake.wrapper]);
  assert.equal(fake.wrapper.tagName, 'DIV');
  assert.deepEqual(fake.wrapper.children, fake.canvases);
  assert.equal(fake.canvases.length, 3);
  for (const element of [fake.wrapper, ...fake.canvases]) {
    assert.match(css(element), /display:block/);
    assert.match(css(element), /width:100%/);
    assert.match(css(element), /height:100%/);
  }
  // The wrapper's size never depends on what is in it, and the canvases are stacked in it.
  assert.match(css(fake.wrapper), /contain:size/);
  assert.match(css(fake.wrapper), /position:relative/);
  for (const canvas of fake.canvases) assert.match(css(canvas), /position:absolute;left:0;top:0/);
  // Digits of one width where the browser applies this to canvas text.
  for (const canvas of fake.canvases) assert.match(css(canvas), /font-variant-numeric:tabular-nums/);
  chart.destroy();
});

test('the chart keeps touch gestures, text selection and the default cursor to itself', async (t) => {
  const fake = browser(t);
  const chart = await mount(createChart(fake.container, { wasm }));
  assert.match(css(fake.wrapper), /touch-action:none/);
  assert.match(css(fake.wrapper), /(^|;)user-select:none/);
  assert.match(css(fake.wrapper), /-webkit-user-select:none/);
  assert.match(css(fake.wrapper), /cursor:default/);
  chart.destroy();
});

test('destroy removes the element, every listener and the observer, and frees the engine', async (t) => {
  const fake = browser(t);
  const counter = countFrees(t);
  const chart = await mount(createChart(fake.container, { wasm }));
  const [observer] = fake.observers;
  assert.deepEqual(observer.targets, [fake.wrapper]);
  assert.equal(fake.armedQueries.length, 1);
  assert.deepEqual(
    fake.wrapper.listeners.map((entry) => entry.type).sort(),
    ['contextmenu', 'dblclick', 'pointercancel', 'pointerdown', 'pointerleave', 'pointermove', 'pointerup', 'wheel'],
  );

  chart.destroy();
  assert.deepEqual(fake.container.children, []);
  assert.equal(fake.wrapper.parent, null);
  assert.deepEqual(fake.wrapper.listeners, [], 'no listener is left on the element');
  assert.equal(observer.disconnected, true);
  assert.equal(fake.armedQueries.length, 0, 'no media query listener is left');
  assert.equal(counter.frees, 1);
});

test('destroy leaves the container as it found it', async (t) => {
  const fake = browser(t);
  const before = { tagName: 'P' };
  fake.container.children.push(before);
  const chart = await mount(createChart(fake.container, { wasm }));
  assert.equal(fake.container.children.length, 2);
  chart.destroy();
  assert.deepEqual(fake.container.children, [before]);
});

test('destroy can be called twice', async (t) => {
  const fake = browser(t);
  const counter = countFrees(t);
  const chart = await mount(createChart(fake.container, { wasm }));
  chart.destroy();
  chart.destroy();
  assert.equal(counter.frees, 1);
  assert.deepEqual(fake.container.children, []);
});

test('destroy cancels the frame that was asked for', async (t) => {
  const { fake, chart, core } = await scriptedChart(t);
  chart.fit();
  assert.equal(fake.waiting, 1);
  chart.destroy();
  assert.equal(fake.waiting, 0);
  assert.equal(fake.animation.cancels, 1);
  const calls = core.calls.length;
  fake.refresh();
  assert.equal(core.calls.length, calls);
});

// ---- The first frame ----
//
// The tests that compare what is painted call by call use a scripted core (`sceneChart`),
// whose frames do not change when the scene of the real core does. The real core is
// exercised in "The real core" at the end of this file.

for (const [dpr, backingWidth, backingHeight] of [
  [1, 800, 400],
  [1.5, 1200, 600],
  [2, 1600, 800],
]) {
  test(`at device pixel ratio ${dpr} each backing store is ${backingWidth} by ${backingHeight}`, async (t) => {
    const { fake, chart, names } = await sceneChart(t, { width: 800, height: 400, dpr });
    for (const canvas of fake.canvases) {
      assert.equal(canvas.width, backingWidth);
      assert.equal(canvas.height, backingHeight);
      assert.deepEqual(canvas.ctx.transform, [dpr, 0, 0, dpr, 0, 0]);
    }
    // The canvases are sized first, because that resets their contexts. Then the frame:
    // the painter clears layer 0 in device pixels and paints in CSS pixels.
    assert.deepEqual(fake.log, [
      { layer: 0, op: 'getContext', kind: '2d' },
      { layer: 1, op: 'getContext', kind: '2d' },
      { layer: 2, op: 'getContext', kind: '2d' },
      ...sizing(dpr),
      ...clearing(backingWidth, backingHeight, 0),
      sceneRect(800, 400),
    ]);
    // Sizing a canvas loses its picture, so the Resize goes with an Invalidate.
    assert.deepEqual(names(), ['Resize', 'Invalidate']);
    assert.equal(fake.waiting, 0, 'the first frame is painted at once, and nothing else is asked for');
    chart.destroy();
  });
}

test('the core is told the size in CSS pixels and the device pixel ratio', async (t) => {
  const { chart, sent } = await scriptedChart(t, { width: 300.5, height: 150.25, dpr: 1.5 });
  assert.deepEqual(sent(), [
    { name: 'Resize', width: 300.5, height: 150.25, dpr: 1.5, reserved: 0, len: 24 },
    { name: 'Invalidate', len: 8 },
  ]);
  chart.destroy();
});

test('a fractional layout size is given to the core as it is and rounded for the backing store', async (t) => {
  const { fake, chart } = await sceneChart(t, { width: 300.5, height: 150.25, dpr: 1.5 });
  for (const canvas of fake.canvases) {
    assert.equal(canvas.width, 451); // 450.75
    assert.equal(canvas.height, 225); // 225.375
  }
  assert.deepEqual(fake.log.at(-1), sceneRect(300.5, 150.25));
  chart.destroy();
});

test('canvases that are already the right size are not sized again, and no Invalidate is sent', async (t) => {
  // 300 by 150 is the backing store every canvas starts with.
  const { fake, chart, names } = await sceneChart(t, { width: 300, height: 150, dpr: 1 });
  assert.equal(fake.count('reset'), 0);
  assert.deepEqual(fake.log.slice(3), [...sizing(1, []), ...clearing(300, 150, 0), sceneRect(300, 150)]);
  assert.deepEqual(names(), ['Resize']);
  chart.destroy();
});

test('a container with no size gives an empty chart', async (t) => {
  const { fake, chart } = await sceneChart(t, { width: 0, height: 0, dpr: 2 });
  for (const canvas of fake.canvases) {
    assert.equal(canvas.width, 0);
    assert.equal(canvas.height, 0);
  }
  assert.equal(fake.count('fillRect'), 0);
  assert.equal(fake.count('clearRect'), 0, 'an empty frame clears nothing');

  // It starts drawing as soon as it is given a size.
  fake.env.width = 800;
  fake.env.height = 400;
  fake.observers[0].notify();
  assert.equal(fake.canvas.width, 1600);
  assert.deepEqual(fake.log.at(-1), sceneRect(800, 400));
  chart.destroy();
});

test('a container with a width and no height gives an empty chart', async (t) => {
  const { fake, chart } = await sceneChart(t, { width: 800, height: 0, dpr: 1 });
  assert.equal(fake.canvas.width, 800);
  assert.equal(fake.canvas.height, 0);
  assert.equal(fake.count('fillRect'), 0);
  chart.destroy();
});

// ---- Options ----

test('the dark theme is the one a new engine has, so it is not sent', async (t) => {
  let core;
  interceptLoad(t, Engine, (engine) => {
    core = scriptCore(engine);
  });
  // A theme or a font family of null or undefined is one that was not given.
  for (const options of [{}, { theme: 'dark' }, { theme: undefined }, { theme: null }, { fontFamily: null }]) {
    const fake = fakeBrowser();
    try {
      const chart = await mount(createChart(fake.container, { wasm: stubCore(), ...options }));
      assert.deepEqual(core.submits.flatMap(commandNames), ['Resize', 'Invalidate']);
      chart.destroy();
    } finally {
      fake.restore();
    }
  }
});

test('the light theme is sent in the first frame, after the Resize', async (t) => {
  const { chart, sent, core } = await scriptedChart(t, {}, { theme: 'light' });
  assert.equal(core.submits.length, 1, 'one submit for the first frame');
  assert.deepEqual(sent(), [
    { name: 'Resize', width: 800, height: 400, dpr: 1, reserved: 0, len: 24 },
    { name: 'Invalidate', len: 8 },
    { name: 'SetTheme', theme: 1, reserved: 0, len: 16 },
  ]);
  chart.destroy();
});

test('a theme that is neither dark nor light is refused before anything is created', async (t) => {
  for (const theme of ['blue', 'Dark', '', 1, {}]) {
    const fake = fakeBrowser();
    try {
      assert.throws(() => createChart(fake.container, { wasm, theme }), /^(Type|Range)Error: nxaiTick: theme .* is not 'dark' or 'light'$/);
      assert.equal(fake.canvases.length, 0);
      assert.deepEqual(fake.container.children, []);
    } finally {
      fake.restore();
    }
  }
  assert.throws(
    () => {
      const fake = browser(t);
      return createChart(fake.container, { wasm, theme: 'blue' });
    },
    { message: `nxaiTick: theme "blue" is not 'dark' or 'light'` },
  );
});

test('a font family that is not one is refused before anything is created', async (t) => {
  const fake = browser(t);
  for (const fontFamily of ['', '   ', 5, {}]) {
    assert.throws(() => createChart(fake.container, { wasm, fontFamily }), /^(Type|Range)Error: nxaiTick: fontFamily .* is not a CSS font family$/);
  }
  assert.equal(fake.canvases.length, 0);
});

// ---- Resizing and redrawing ----

test('redraw asks for every layer and paints at once, without sizing the canvases again', async (t) => {
  const { fake, chart, names } = await sceneChart(t, { width: 800, height: 400, dpr: 2 });
  assert.equal(fake.count('reset'), 6);
  names();
  fake.log.length = 0;
  chart.redraw();
  assert.deepEqual(fake.log, [...clearing(1600, 800, 0), sceneRect(800, 400)]);
  assert.deepEqual(names(), ['Invalidate']);
  assert.equal(fake.waiting, 0);
  chart.destroy();
});

test('repeated redraws at device pixel ratio 2 do not grow the canvases', async (t) => {
  const { fake, chart } = await sceneChart(t, { width: 800, height: 400, dpr: 2 });
  for (let i = 0; i < 20; i++) {
    chart.redraw();
    fake.observers[0].notify();
  }
  assert.equal(fake.canvas.width, 1600);
  assert.equal(fake.canvas.height, 800);
  assert.deepEqual(fake.wrapper.getBoundingClientRect(), { left: 0, top: 0, width: 800, height: 400 });
  assert.equal(fake.count('reset'), 6, 'each backing store was sized once');
  chart.destroy();
});

test('a notification with a new size paints at once, with a Resize and an Invalidate', async (t) => {
  const { fake, chart, names } = await sceneChart(t, { width: 800, height: 400, dpr: 1 });
  names();
  fake.log.length = 0;
  fake.env.width = 400;
  fake.env.height = 200;
  fake.observers[0].notify();
  for (const canvas of fake.canvases) {
    assert.equal(canvas.width, 400);
    assert.equal(canvas.height, 200);
  }
  assert.deepEqual(fake.log, [...sizing(1), ...clearing(400, 200, 0), sceneRect(400, 200)]);
  assert.deepEqual(names(), ['Resize', 'Invalidate']);
  assert.equal(fake.animation.requests, 0, 'it did not wait for an animation frame');
  chart.destroy();
});

test('a notification where only the height changed sizes only the height', async (t) => {
  const { fake, chart } = await sceneChart(t, { width: 800, height: 400, dpr: 1 });
  fake.log.length = 0;
  fake.env.height = 300;
  fake.observers[0].notify();
  assert.deepEqual(fake.log.filter((entry) => entry.op === 'reset'), [
    { layer: 0, op: 'reset', attribute: 'height' },
    { layer: 1, op: 'reset', attribute: 'height' },
    { layer: 2, op: 'reset', attribute: 'height' },
  ]);
  assert.deepEqual(fake.log.at(-1), sceneRect(800, 300));
  chart.destroy();
});

test('a notification with the same size does nothing at all', async (t) => {
  const { fake, chart, sent, core } = await scriptedChart(t, { width: 800, height: 400, dpr: 2 });
  sent();
  fake.log.length = 0;
  const calls = core.calls.length;
  fake.observers[0].notify(); // a ResizeObserver always reports once when it starts observing
  fake.observers[0].notify();
  assert.deepEqual(fake.log, []);
  assert.equal(core.calls.length, calls, 'the core is not called');
  assert.equal(fake.waiting, 0);
  chart.destroy();
});

test('a change smaller than a device pixel is told to the core, and no canvas is sized', async (t) => {
  const { fake, chart, names } = await sceneChart(t, { width: 800, height: 400, dpr: 1 });
  names();
  fake.log.length = 0;
  fake.env.width = 800.25;
  fake.observers[0].notify();
  assert.equal(fake.count('reset'), 0, 'the backing stores keep their size');
  assert.deepEqual(fake.log.at(-1), sceneRect(800.25, 400));
  // No canvas lost its picture, so there is no Invalidate: a Resize repaints every layer by itself.
  assert.deepEqual(names(), ['Resize']);
  chart.destroy();
});

test('a change of device pixel ratio alone repaints', async (t) => {
  const { fake, chart, names } = await sceneChart(t, { width: 800, height: 400, dpr: 1 });
  assert.deepEqual(fake.armedQueries.map((list) => list.media), ['(resolution: 1dppx)']);
  names();
  fake.log.length = 0;

  fake.changeDpr(2);
  assert.equal(fake.canvas.width, 1600);
  assert.equal(fake.canvas.height, 800);
  assert.deepEqual(fake.log, [...sizing(2), ...clearing(1600, 800, 0), sceneRect(800, 400)]);
  assert.deepEqual(names(), ['Resize', 'Invalidate']);
  // It listens for the next change, from the new ratio, and has let go of the old query.
  assert.deepEqual(fake.armedQueries.map((list) => list.media), ['(resolution: 2dppx)']);

  fake.changeDpr(1.5);
  assert.equal(fake.canvas.width, 1200);
  for (const canvas of fake.canvases) assert.deepEqual(canvas.ctx.transform, [1.5, 0, 0, 1.5, 0, 0]);
  assert.deepEqual(fake.armedQueries.map((list) => list.media), ['(resolution: 1.5dppx)']);
  chart.destroy();
  assert.equal(fake.armedQueries.length, 0);
});

test('a notification after the device pixel ratio changed repaints even if the size did not', async (t) => {
  const { fake, chart } = await sceneChart(t, { width: 800, height: 400, dpr: 1 });
  fake.env.dpr = 2; // no media query event: the observer gets there first
  fake.observers[0].notify();
  assert.equal(fake.canvases[1].width, 1600);
  assert.deepEqual(fake.ctx.transform, [2, 0, 0, 2, 0, 0]);
  chart.destroy();
});

test('a missing or meaningless device pixel ratio counts as 1', async () => {
  for (const dpr of [undefined, 0, Number.NaN, -1, Number.POSITIVE_INFINITY]) {
    const fake = fakeBrowser({ width: 800, height: 400 });
    fake.env.dpr = dpr;
    try {
      const chart = await mount(createChart(fake.container, { wasm }));
      assert.equal(fake.canvas.width, 800, `dpr ${dpr}`);
      assert.deepEqual(fake.ctx.transform, [1, 0, 0, 1, 0, 0]);
      chart.destroy();
    } finally {
      fake.restore();
    }
  }
});

test('the chart works where matchMedia does not exist', async (t) => {
  const fake = browser(t, { width: 800, height: 400, dpr: 2 });
  delete globalThis.matchMedia;
  const chart = await mount(createChart(fake.container, { wasm }));
  assert.equal(fake.canvas.width, 1600);
  chart.redraw();
  chart.destroy();
});

test('a new size takes the place of the frame that was asked for, and sends what was waiting', async (t) => {
  const { fake, chart, names, core } = await scriptedChart(t);
  names();
  chart.fit();
  assert.equal(fake.waiting, 1);
  fake.env.width = 400;
  fake.observers[0].notify();
  assert.deepEqual(names(), ['Fit', 'Resize', 'Invalidate']);
  assert.equal(fake.waiting, 0, 'the animation frame is called off');
  const renders = core.renders;
  fake.refresh();
  assert.equal(core.renders, renders);
  chart.destroy();
});

// ---- After destroy ----

test('after destroy no method does anything, and none throws', async (t) => {
  const { fake, chart, core } = await scriptedChart(t);
  chart.destroy();
  fake.log.length = 0;
  const calls = core.calls.length;
  chart.redraw();
  chart.fit();
  chart.setTheme('light');
  chart.setData(BARS);
  chart.setData('not bars at all');
  assert.deepEqual(fake.log, []);
  assert.equal(core.calls.length, calls);
  assert.equal(fake.waiting, 0);
});

test('a late notification or a late event after destroy does nothing', async (t) => {
  const { fake, chart, core } = await scriptedChart(t, { width: 800, height: 400, dpr: 1 });
  const [observer] = fake.observers;
  const [query] = fake.armedQueries;
  const lateQueryListeners = [...query.listeners];
  const lateListeners = [...fake.wrapper.listeners];
  chart.destroy();
  fake.log.length = 0;
  const calls = core.calls.length;
  fake.env.width = 400;
  fake.env.dpr = 2;
  observer.notify();
  for (const listener of lateQueryListeners) listener({ media: query.media, matches: false });
  // Events that were already on their way when the listeners were removed.
  for (const { type, listener } of lateListeners) {
    if (type === 'contextmenu') continue;
    listener({ type, clientX: 1, clientY: 1, buttons: 0, pointerId: 1, pointerType: 'mouse', deltaX: 0, deltaY: 1, deltaMode: 0, preventDefault() {} });
  }
  assert.deepEqual(fake.log, []);
  assert.equal(fake.canvas.width, 800);
  assert.equal(core.calls.length, calls);
  assert.equal(fake.waiting, 0);
  assert.equal(fake.armedQueries.length, 0, 'a late event does not listen again');
});

// ---- Failures ----

test('a size that is none stops the frame before a canvas is touched, and the next one recovers', async (t) => {
  const { fake, chart } = await sceneChart(t, { width: 800, height: 400, dpr: 2 });
  fake.log.length = 0;

  for (const [width, height] of [[Number.NaN, 400], [800, Number.NaN], [-1, 400], [800, Number.POSITIVE_INFINITY]]) {
    fake.env.width = width;
    fake.env.height = height;
    assert.throws(() => chart.redraw(), {
      message: `nxaiTick: the chart measures ${width} by ${height} CSS pixels, which is not a size`,
    });
    assert.deepEqual(fake.log, [], 'no canvas was sized, cleared or painted');
    assert.equal(fake.canvas.width, 1600);
    assert.equal(fake.canvas.height, 800);
  }

  fake.env.width = 400;
  fake.env.height = 400;
  fake.observers[0].notify();
  assert.equal(fake.canvas.width, 800);
  assert.deepEqual(fake.log.at(-1), sceneRect(400, 400));
  chart.destroy();
});

test('if the first frame fails, the chart cleans up and ready rejects', async (t) => {
  const fake = browser(t, { width: Number.NaN, height: 400, dpr: 1 });
  const counter = countFrees(t);
  await assert.rejects(createChart(fake.container, { wasm }).ready, {
    message: 'nxaiTick: the chart measures NaN by 400 CSS pixels, which is not a size',
  });
  assert.deepEqual(fake.container.children, [], 'the element is removed');
  assert.equal(fake.wrapper.parent, null);
  assert.deepEqual(fake.wrapper.listeners, []);
  assert.equal(counter.frees, 1, 'the engine is freed');
  assert.ok(fake.observers.every((observer) => observer.targets.length === 0), 'nothing is observed');
  assert.equal(fake.armedQueries.length, 0, 'no media query listener is left');
  assert.equal(fake.waiting, 0);
});

test('if the core rejects the first frame, the chart cleans up and ready rejects', async (t) => {
  const fake = browser(t);
  const counter = countFrees(t);
  interceptLoad(t, Engine, (engine) => scriptCore(engine, { submitStatus: [3] }));
  await assert.rejects(createChart(fake.container, { wasm: stubCore(), theme: 'light' }).ready, {
    message: 'nxaiTick: commands rejected (bad payload): Resize, Invalidate, SetTheme',
  });
  assert.deepEqual(fake.container.children, []);
  assert.equal(counter.frees, 1);
});

test('if painting the first frame throws, the chart cleans up and ready rejects with the same error', async (t) => {
  const fake = browser(t);
  const counter = countFrees(t);
  const failure = new Error('context lost');
  // The canvases exist once the core is loaded, and nothing is painted before that.
  interceptLoad(t, Engine, () => {
    fake.ctx.clearRect = () => {
      throw failure;
    };
  });
  await assert.rejects(createChart(fake.container, { wasm }).ready, (error) => error === failure);
  assert.deepEqual(fake.container.children, []);
  assert.equal(counter.frees, 1);
  assert.ok(fake.observers.every((observer) => observer.targets.length === 0));
  assert.equal(fake.armedQueries.length, 0);
  assert.equal(fake.ctx.depth, 0, 'the context is left with no saved state');
});

test('a frame that fails later throws where it ran, and the next frame tells the core everything again', async (t) => {
  const { fake, chart, core, names } = await scriptedChart(t);
  names();
  // In an animation frame.
  core.submitStatus.push(3);
  chart.fit();
  assert.throws(() => fake.refresh(), { message: 'nxaiTick: commands rejected (bad payload): Fit' });
  names();
  assert.equal(fake.waiting, 0, 'a failed frame is not tried again by itself');
  // The next frame sends the size again, in case the failed submit held it, and asks for every layer.
  chart.fit();
  fake.refresh();
  assert.deepEqual(names(), ['Invalidate', 'Fit', 'Resize']);
  // In a resize notification.
  core.frames.push({ status: 5 });
  fake.env.width = 500;
  assert.throws(() => fake.observers[0].notify(), { message: 'nxaiTick: render failed (too large)' });
  names();
  fake.observers[0].notify();
  assert.deepEqual(names(), ['Invalidate', 'Resize']);
  chart.destroy();
});

test('with no 2D context createChart fails before it loads the core', async (t) => {
  const fake = browser(t, { context: false });
  const load = Engine.load;
  let loads = 0;
  Engine.load = (...args) => {
    loads++;
    return load.apply(Engine, args);
  };
  t.after(() => {
    Engine.load = load;
  });
  assert.throws(() => createChart(fake.container, { wasm }), { message: 'nxaiTick: 2D canvas is not available' });
  assert.equal(loads, 0);
  assert.deepEqual(fake.container.children, []);
  assert.equal(fake.observers.length, 0);
});

test('if the core cannot be loaded, nothing is left in the container', async (t) => {
  const fake = browser(t);
  await assert.rejects(createChart(fake.container, { wasm: new Uint8Array([1, 2, 3]) }).ready, /^Error: nxaiTick: /);
  assert.deepEqual(fake.container.children, []);
  assert.ok(fake.observers.every((observer) => observer.targets.length === 0));
  assert.equal(fake.armedQueries.length, 0);
});

test('a core of another protocol version is refused and nothing is left behind', async (t) => {
  const fake = browser(t);
  await assert.rejects(
    createChart(fake.container, { wasm: stubCore({ returns: { nxt_abi_version: 1 } }) }).ready,
    { message: 'nxaiTick: core speaks protocol 1, this host speaks 0' },
  );
  assert.deepEqual(fake.container.children, []);
});

// ---- Outside a browser ----

test('outside a browser the package imports, and only createChart fails', async () => {
  assert.equal(typeof globalThis.document, 'undefined');
  assert.equal(typeof globalThis.ResizeObserver, 'undefined');
  assert.throws(() => createChart({}, { wasm }), /^(Type|Range)Error: nxaiTick: .*browser/);
});

for (const missing of ['document', 'ResizeObserver', 'requestAnimationFrame']) {
  test(`without ${missing} createChart fails with a clear message`, async (t) => {
    const fake = browser(t);
    delete globalThis[missing];
    assert.throws(() => createChart(fake.container, { wasm }), new RegExp(`^(Type|Range)Error: nxaiTick: .*${missing}`));
    assert.deepEqual(fake.container.children, []);
  });
}

test('a container that is not an element is refused', async (t) => {
  browser(t);
  assert.throws(() => createChart(null, { wasm }), /^(Type|Range)Error: nxaiTick: .*container/);
  assert.throws(() => createChart({}, { wasm }), /^(Type|Range)Error: nxaiTick: .*container/);
});

// ---- Scheduling ----

test('an API call or an input event asks for one animation frame, and nothing reaches the core before it', async (t) => {
  const { fake, chart, core, names } = await scriptedChart(t);
  names();
  const calls = core.calls.length;
  chart.fit();
  fake.wrapper.dispatch('pointermove', { pointerId: 1, pointerType: 'mouse', clientX: 5, clientY: 5 });
  chart.setTheme('light');
  fake.wrapper.dispatch('wheel', { deltaX: 0, deltaY: 10, deltaMode: 0 });
  chart.setData(BARS);
  assert.equal(fake.animation.requests, 1, 'one request for all of them');
  assert.equal(fake.waiting, 1);
  assert.equal(core.calls.length, calls, 'the core has not been called');

  assert.equal(fake.refresh(), 1);
  assert.deepEqual(names(), ['Fit', 'Pointer', 'SetTheme', 'Wheel', 'SetBars']);
  assert.equal(core.submits.length, 0);
  assert.equal(core.renders, 2, 'one render for the first frame and one for this one');
  chart.destroy();
});

test('nothing runs when nothing changed', async (t) => {
  const { fake, chart, core } = await scriptedChart(t);
  assert.equal(fake.waiting, 0);
  const calls = core.calls.length;
  assert.equal(fake.refresh(), 0);
  assert.equal(fake.refresh(), 0);
  assert.equal(core.calls.length, calls);
  // After a frame there is no frame waiting either.
  chart.fit();
  fake.refresh();
  assert.equal(fake.waiting, 0);
  assert.equal(fake.animation.requests, 1);
  chart.destroy();
});

test('each animation frame with something to send is one frame of the core', async (t) => {
  const { fake, chart, core, names } = await scriptedChart(t);
  names();
  for (let frame = 0; frame < 3; frame++) {
    for (let i = 0; i < 5; i++) fake.wrapper.dispatch('wheel', { deltaX: 0, deltaY: i, deltaMode: 0 });
    assert.equal(fake.waiting, 1);
    fake.refresh();
  }
  assert.equal(fake.animation.requests, 3);
  assert.equal(core.renders, 1 + 3);
  assert.equal(names().length, 15);
  chart.destroy();
});

test('a frame that still has estimated widths in it asks for the next animation frame by itself', async (t) => {
  const asking = (text) => ({ events: measureTextEvent(0, 11, text) });
  const { fake, chart, core } = await scriptedChart(t, {
    // The first frame of the chart takes three renders and still asks; so does the second.
    script: { frames: ['a', 'b', 'c', 'd', 'e', 'f', 'g'].map(asking) },
  });
  assert.equal(core.renders, 3);
  assert.equal(fake.waiting, 1, 'asked for by the chart, not by the test');
  fake.refresh();
  assert.equal(core.renders, 6);
  assert.equal(fake.waiting, 1);
  fake.refresh();
  assert.equal(core.renders, 8, 'the seventh render asks, the eighth does not');
  assert.equal(fake.waiting, 0);
  assert.deepEqual(
    core.submits.flatMap(decodeCommands).filter((command) => command.name === 'TextMetrics').map((command) => command.text),
    ['a', 'b', 'c', 'd', 'e', 'f', 'g'],
  );
  chart.destroy();
});

test('pointer moves between two frames are coalesced per pointer; downs, ups and wheels never are', async (t) => {
  const { fake, chart, sent } = await scriptedChart(t);
  sent();
  const mouse = (clientX) => ({ pointerId: 1, pointerType: 'mouse', clientX, clientY: 0 });
  fake.wrapper.dispatch('pointermove', mouse(10));
  fake.wrapper.dispatch('pointermove', mouse(20));
  fake.wrapper.dispatch('pointerdown', mouse(20));
  fake.wrapper.dispatch('pointermove', mouse(30));
  fake.wrapper.dispatch('pointermove', mouse(40));
  fake.wrapper.dispatch('pointermove', mouse(50));
  fake.wrapper.dispatch('pointerup', mouse(50));
  fake.wrapper.dispatch('pointerdown', mouse(50));
  fake.wrapper.dispatch('pointerup', mouse(50));
  fake.wrapper.dispatch('wheel', { deltaX: 0, deltaY: 1, deltaMode: 0 });
  fake.wrapper.dispatch('wheel', { deltaX: 0, deltaY: 2, deltaMode: 0 });
  fake.wrapper.dispatch('pointermove', mouse(60));
  fake.wrapper.dispatch('pointermove', mouse(70));
  fake.refresh();
  assert.deepEqual(
    sent().map((command) => (command.name === 'Pointer' ? [command.kind, command.x] : [command.name, command.dy])),
    [[2, 20], [1, 20], [2, 50], [3, 50], [1, 50], [3, 50], ['Wheel', 1], ['Wheel', 2], [2, 70]],
  );
  chart.destroy();
});

// ---- Input ----

test('a pointer event becomes a Pointer with the position relative to the chart', async (t) => {
  // The chart is 100 from the left and 50 from the top of the viewport.
  const { fake, chart, sent } = await scriptedChart(t, { left: 100, top: 50 });
  sent();
  fake.wrapper.dispatch('pointerdown', {
    pointerId: 7,
    pointerType: 'pen',
    clientX: 220.5,
    clientY: 130,
    buttons: 4,
    shiftKey: true,
    metaKey: true,
  });
  fake.refresh();
  assert.deepEqual(sent(), [
    { name: 'Pointer', kind: 1, id: 7, x: 120.5, y: 80, buttons: 4, modifiers: 9, type: 2, reserved: 0, len: 40 },
  ]);
  chart.destroy();
});

for (const [type, kind] of [
  ['pointerdown', 1],
  ['pointermove', 2],
  ['pointerup', 3],
  ['pointercancel', 4],
  ['pointerleave', 5],
]) {
  test(`${type} is sent as pointer kind ${kind}`, async (t) => {
    const { fake, chart, sent } = await scriptedChart(t);
    sent();
    fake.wrapper.dispatch(type, { pointerId: 3, pointerType: 'touch', clientX: 10, clientY: 20, buttons: 1 });
    fake.refresh();
    assert.deepEqual(sent(), [
      { name: 'Pointer', kind, id: 3, x: 10, y: 20, buttons: 1, modifiers: 0, type: 1, reserved: 0, len: 40 },
    ]);
    chart.destroy();
  });
}

test('a pointer that goes down is captured, and only then', async (t) => {
  const { fake, chart } = await scriptedChart(t);
  fake.wrapper.dispatch('pointermove', { pointerId: 4, pointerType: 'mouse' });
  assert.deepEqual(fake.wrapper.captured, []);
  fake.wrapper.dispatch('pointerdown', { pointerId: 4, pointerType: 'mouse', buttons: 1 });
  fake.wrapper.dispatch('pointermove', { pointerId: 4, pointerType: 'mouse', buttons: 1 });
  fake.wrapper.dispatch('pointerup', { pointerId: 4, pointerType: 'mouse' });
  fake.wrapper.dispatch('pointerdown', { pointerId: 9, pointerType: 'touch', buttons: 1 });
  assert.deepEqual(fake.wrapper.captured, [4, 9]);
  chart.destroy();
});

test('a pointer that cannot be captured is still sent', async (t) => {
  const { fake, chart, sent } = await scriptedChart(t);
  sent();
  fake.env.captureThrows = true;
  fake.wrapper.dispatch('pointerdown', { pointerId: 4, pointerType: 'mouse', buttons: 1 });
  fake.refresh();
  assert.deepEqual(sent().map((command) => [command.name, command.kind, command.id]), [['Pointer', 1, 4]]);
  chart.destroy();
});

test('a captured pointer that is dragged outside the chart reports where it is', async (t) => {
  const { fake, chart, sent } = await scriptedChart(t, { left: 100, top: 50, width: 800, height: 400 });
  sent();
  fake.wrapper.dispatch('pointerdown', { pointerId: 1, pointerType: 'mouse', clientX: 150, clientY: 60, buttons: 1 });
  fake.wrapper.dispatch('pointermove', { pointerId: 1, pointerType: 'mouse', clientX: 20, clientY: 10.5, buttons: 1 });
  fake.wrapper.dispatch('pointerup', { pointerId: 1, pointerType: 'mouse', clientX: 2000, clientY: 900 });
  fake.refresh();
  assert.deepEqual(sent().map((command) => [command.kind, command.x, command.y]), [
    [1, 50, 10],
    [2, -80, -39.5],
    [3, 1900, 850],
  ]);
  chart.destroy();
});

test('the position follows the chart when the page scrolls between two events', async (t) => {
  const { fake, chart, sent } = await scriptedChart(t, { left: 100, top: 50 });
  sent();
  fake.wrapper.dispatch('pointerdown', { pointerId: 1, pointerType: 'mouse', clientX: 300, clientY: 200 });
  // The page scrolls 120 down and 30 right: the chart is now elsewhere in the viewport.
  fake.env.left = 70;
  fake.env.top = -70;
  fake.wrapper.dispatch('pointerup', { pointerId: 1, pointerType: 'mouse', clientX: 300, clientY: 200 });
  fake.wrapper.dispatch('wheel', { clientX: 300, clientY: 200, deltaX: 0, deltaY: 1, deltaMode: 0 });
  fake.wrapper.dispatch('dblclick', { clientX: 300, clientY: 200 });
  fake.refresh();
  assert.deepEqual(sent().map((command) => [command.name, command.x, command.y]), [
    ['Pointer', 200, 150],
    ['Pointer', 230, 270],
    ['Wheel', 230, 270],
    ['Pointer', 230, 270],
  ]);
  chart.destroy();
});

test('each modifier key has its bit, in a Pointer and in a Wheel', async (t) => {
  const { fake, chart, sent } = await scriptedChart(t);
  sent();
  const cases = [
    [{}, 0],
    [{ shiftKey: true }, 1],
    [{ ctrlKey: true }, 2],
    [{ altKey: true }, 4],
    [{ metaKey: true }, 8],
    [{ shiftKey: true, ctrlKey: true }, 3],
    [{ ctrlKey: true, altKey: true, metaKey: true }, 14],
    [{ shiftKey: true, ctrlKey: true, altKey: true, metaKey: true }, 15],
  ];
  for (const [keys] of cases) {
    fake.wrapper.dispatch('pointerdown', { pointerId: 1, pointerType: 'mouse', ...keys });
    fake.wrapper.dispatch('wheel', { deltaX: 0, deltaY: 1, deltaMode: 0, ...keys });
  }
  fake.refresh();
  const modifiers = sent().map((command) => command.modifiers);
  assert.deepEqual(modifiers, cases.flatMap(([, bits]) => [bits, bits]));
  chart.destroy();
});

test('the buttons are passed on as the browser reports them', async (t) => {
  const { fake, chart, sent } = await scriptedChart(t);
  sent();
  for (const buttons of [0, 1, 2, 4, 3, 5, 7, 16, 31]) {
    fake.wrapper.dispatch('pointerdown', { pointerId: 1, pointerType: 'mouse', buttons });
  }
  fake.refresh();
  assert.deepEqual(sent().map((command) => command.buttons), [0, 1, 2, 4, 3, 5, 7, 16, 31]);
  chart.destroy();
});

test('the pointer type is 0 for a mouse, 1 for touch, 2 for a pen, and 0 for anything else', async (t) => {
  const { fake, chart, sent } = await scriptedChart(t);
  sent();
  for (const pointerType of ['mouse', 'touch', 'pen', '', 'eraser', undefined]) {
    fake.wrapper.dispatch('pointerdown', { pointerId: 1, pointerType });
  }
  fake.refresh();
  assert.deepEqual(sent().map((command) => command.type), [0, 1, 2, 0, 0, 0]);
  chart.destroy();
});

test('a double click is sent as its own pointer kind, for the pointer that went down last', async (t) => {
  const { fake, chart, sent } = await scriptedChart(t, { left: 10, top: 20 });
  sent();
  // Before any pointer went down: the mouse.
  fake.wrapper.dispatch('dblclick', { clientX: 110, clientY: 120 });
  fake.wrapper.dispatch('pointerdown', { pointerId: 42, pointerType: 'pen', clientX: 110, clientY: 120, buttons: 1 });
  fake.wrapper.dispatch('pointerup', { pointerId: 42, pointerType: 'pen', clientX: 110, clientY: 120 });
  fake.wrapper.dispatch('pointermove', { pointerId: 1, pointerType: 'mouse', clientX: 0, clientY: 0 });
  fake.wrapper.dispatch('dblclick', { clientX: 111, clientY: 122, ctrlKey: true });
  fake.refresh();
  const commands = sent();
  assert.deepEqual(commands.map((command) => command.kind), [6, 1, 3, 2, 6]);
  assert.deepEqual(commands[0], { name: 'Pointer', kind: 6, id: 1, x: 100, y: 100, buttons: 0, modifiers: 0, type: 0, reserved: 0, len: 40 });
  assert.deepEqual(commands[4], { name: 'Pointer', kind: 6, id: 42, x: 101, y: 102, buttons: 0, modifiers: 2, type: 2, reserved: 0, len: 40 });
  chart.destroy();
});

test('a wheel event becomes a Wheel, and the page does not scroll', async (t) => {
  const { fake, chart, sent } = await scriptedChart(t, { left: 100, top: 50 });
  sent();
  const listener = fake.wrapper.listeners.find((entry) => entry.type === 'wheel');
  assert.deepEqual(listener.options, { passive: false }, 'a passive listener could not prevent the scroll');
  const event = fake.wrapper.dispatch('wheel', { clientX: 110.5, clientY: 70, deltaX: -1, deltaY: 100, deltaMode: 0, ctrlKey: true });
  assert.equal(event.defaultPrevented, true);
  fake.refresh();
  assert.deepEqual(sent(), [{ name: 'Wheel', x: 10.5, y: 20, dx: -1, dy: 100, modifiers: 2, reserved: 0, len: 32 }]);
  chart.destroy();
});

test('wheel deltas in lines and in pages are converted to pixels', async (t) => {
  const { fake, chart, sent } = await scriptedChart(t, { width: 800, height: 400 });
  sent();
  fake.wrapper.dispatch('wheel', { deltaX: 2, deltaY: -3, deltaMode: 0 });
  fake.wrapper.dispatch('wheel', { deltaX: 2, deltaY: -3, deltaMode: 1 });
  fake.wrapper.dispatch('wheel', { deltaX: 0.5, deltaY: -1, deltaMode: 2 });
  fake.wrapper.dispatch('wheel', { deltaX: 2, deltaY: -3, deltaMode: 3 }); // no such mode: taken as pixels
  fake.refresh();
  assert.deepEqual(sent().map((command) => [command.dx, command.dy]), [
    [2, -3],
    [32, -48], // 16 pixels a line
    [400, -400], // a page is the size of the chart: 800 wide, 400 high
    [2, -3],
  ]);
  chart.destroy();
});

test('the wheel deltas are read before the delta mode', async (t) => {
  // Firefox reports pixels when the deltas are read first, and lines when the mode is.
  const { fake, chart } = await scriptedChart(t);
  const order = [];
  const event = { clientX: 0, clientY: 0, preventDefault() {} };
  for (const [name, value] of [['deltaX', 0], ['deltaY', 1], ['deltaMode', 0]]) {
    Object.defineProperty(event, name, {
      get() {
        order.push(name);
        return value;
      },
    });
  }
  fake.wrapper.listeners.find((entry) => entry.type === 'wheel').listener(event);
  assert.equal(order.at(-1), 'deltaMode');
  assert.deepEqual(order.slice().sort(), ['deltaMode', 'deltaX', 'deltaY']);
  chart.destroy();
});

test('the browser’s context menu is not opened over the chart', async (t) => {
  const { fake, chart, core } = await scriptedChart(t);
  const calls = core.calls.length;
  assert.equal(fake.wrapper.dispatch('contextmenu').defaultPrevented, true);
  assert.equal(fake.waiting, 0, 'it is not input for the core');
  assert.equal(core.calls.length, calls);
  // The other events are left to the browser, apart from the wheel.
  for (const type of ['pointerdown', 'pointermove', 'pointerup', 'pointercancel', 'pointerleave', 'dblclick']) {
    assert.equal(fake.wrapper.dispatch(type, { pointerId: 1, pointerType: 'mouse' }).defaultPrevented, false, type);
  }
  chart.destroy();
});

// ---- Cursor ----

test('a Cursor event sets the cursor of the chart', async (t) => {
  const { fake, chart, core } = await scriptedChart(t);
  assert.equal(fake.wrapper.style.cursor, undefined, 'until the first event it is the default of the style sheet');
  const names = ['default', 'crosshair', 'grab', 'grabbing', 'ns-resize', 'ew-resize'];
  for (const cursor of [1, 2, 3, 4, 5, 0]) {
    core.frames.push({ events: cursorEvent(cursor) });
    chart.fit();
    fake.refresh();
    assert.equal(fake.wrapper.style.cursor, names[cursor]);
  }
  // A frame without the event leaves it alone.
  core.frames.push({ events: cursorEvent(2) }, {});
  chart.fit();
  fake.refresh();
  chart.fit();
  fake.refresh();
  assert.equal(fake.wrapper.style.cursor, 'grab');
  chart.destroy();
});

// ---- Text ----

test('text is measured with the font it is painted with, and the answer is sent', async (t) => {
  const { fake, chart, core, sent } = await scriptedChart(
    t,
    {
      script: {
        frames: [
          { events: measureTextEvent(0, 11, '46925.65') },
          { display: baseFrame(textMsg({ size: 11, text: '46925.65' })) },
        ],
      },
    },
    { fontFamily: 'Inter, sans-serif' },
  );
  assert.equal(core.renders, 2);
  // The fake context says half the font size per character: 8 * 11 / 2.
  assert.deepEqual(sent().at(-1), { name: 'TextMetrics', font: 0, size: 11, width: 44, text: '46925.65', len: 32 });
  const measured = fake.log.find((entry) => entry.op === 'measureText');
  const drawn = fake.log.find((entry) => entry.op === 'fillText');
  assert.deepEqual(measured, { layer: 0, op: 'measureText', font: '11px Inter, sans-serif', kerning: 'none', text: '46925.65' });
  assert.equal(drawn.font, measured.font);
  assert.equal(drawn.kerning, 'none', 'drawn as measured: kerning off');
  assert.equal(drawn.text, '46925.65');
  chart.destroy();
});

test('without a font family the chart uses a system interface font', async (t) => {
  const { fake, chart } = await scriptedChart(t, {
    script: { frames: [{ events: measureTextEvent(0, 12, 'x') }, { display: baseFrame(textMsg({ size: 12, text: 'x' })) }] },
  });
  assert.match(DEFAULT_FONT_FAMILY, /^system-ui, .*sans-serif$/);
  assert.equal(fake.log.find((entry) => entry.op === 'measureText').font, `12px ${DEFAULT_FONT_FAMILY}`);
  assert.equal(fake.log.find((entry) => entry.op === 'fillText').font, `12px ${DEFAULT_FONT_FAMILY}`);
  chart.destroy();
});

test('a width is measured once per font string and text, and answered every time', async (t) => {
  const { fake, chart, core, sent } = await scriptedChart(t);
  sent();
  const ask = (...events) => {
    core.frames.push({ events: join(...events) });
    chart.fit();
    fake.refresh();
    return sent().filter((command) => command.name === 'TextMetrics').map((command) => [command.size, command.text, command.width]);
  };
  const measurements = () => fake.log.filter((entry) => entry.op === 'measureText').map((entry) => [entry.font, entry.text]);
  const family = DEFAULT_FONT_FAMILY;

  assert.deepEqual(ask(measureTextEvent(0, 10, 'abcd')), [[10, 'abcd', 20]]);
  assert.deepEqual(measurements(), [[`10px ${family}`, 'abcd']]);
  // The core forgot and asks again: the chart answers from what it measured.
  assert.deepEqual(ask(measureTextEvent(0, 10, 'abcd'), measureTextEvent(0, 10, 'abcd')), [[10, 'abcd', 20], [10, 'abcd', 20]]);
  assert.equal(measurements().length, 1);
  // Another size is another font string, and another text is another entry.
  assert.deepEqual(ask(measureTextEvent(0, 20, 'abcd'), measureTextEvent(0, 10, 'ab')), [[20, 'abcd', 40], [10, 'ab', 10]]);
  assert.deepEqual(measurements().slice(1), [[`20px ${family}`, 'abcd'], [`10px ${family}`, 'ab']]);
  assert.deepEqual(ask(measureTextEvent(0, 20, 'abcd'), measureTextEvent(0, 10, 'ab')), [[20, 'abcd', 40], [10, 'ab', 10]]);
  assert.equal(measurements().length, 3);
  chart.destroy();
});

test('the chart forgets its widths when it holds 8,192, and measures again', async (t) => {
  const { fake, chart, core } = await scriptedChart(t);
  const count = () => fake.count('measureText');
  const ask = (...texts) => {
    core.frames.push({ events: join(...texts.map((text) => measureTextEvent(0, 10, text))) });
    chart.fit();
    fake.refresh();
  };
  ask(...Array.from({ length: 8192 }, (_, i) => `s${i}`));
  assert.equal(count(), 8192);
  ask('s0', 's8191');
  assert.equal(count(), 8192, 'still known');
  ask('one more');
  assert.equal(count(), 8193);
  ask('s0', 'one more');
  assert.equal(count(), 8194, 's0 was forgotten; the newest was kept');
  chart.destroy();
});

// ---- setTheme and fit ----

test('setTheme sends the theme, once', async (t) => {
  const { fake, chart, sent } = await scriptedChart(t);
  sent();
  chart.setTheme('dark');
  assert.equal(fake.waiting, 0, 'it is dark already: nothing changed');
  chart.setTheme('light');
  chart.setTheme('light');
  fake.refresh();
  assert.deepEqual(sent(), [{ name: 'SetTheme', theme: 1, reserved: 0, len: 16 }]);
  chart.setTheme('dark');
  fake.refresh();
  assert.deepEqual(sent(), [{ name: 'SetTheme', theme: 0, reserved: 0, len: 16 }]);
  chart.destroy();
});

test('a chart that started light does not send light again', async (t) => {
  const { fake, chart, names } = await scriptedChart(t, {}, { theme: 'light' });
  names();
  chart.setTheme('light');
  assert.equal(fake.waiting, 0);
  chart.setTheme('dark');
  fake.refresh();
  assert.deepEqual(names(), ['SetTheme']);
  chart.destroy();
});

test('setTheme refuses a theme it does not know and changes nothing', async (t) => {
  const { fake, chart } = await scriptedChart(t);
  for (const theme of ['blue', 'LIGHT', undefined, 1]) {
    assert.throws(() => chart.setTheme(theme), /^(Type|Range)Error: nxaiTick: theme .* is not 'dark' or 'light'$/);
  }
  assert.equal(fake.waiting, 0);
  chart.destroy();
});

test('fit sends a Fit each time it is called', async (t) => {
  const { fake, chart, sent } = await scriptedChart(t);
  sent();
  chart.fit();
  chart.fit();
  fake.refresh();
  assert.deepEqual(sent(), [{ name: 'Fit', len: 8 }, { name: 'Fit', len: 8 }]);
  chart.destroy();
});

// ---- setData ----

/** What one call to `setData` sends. */
async function dataSent(t, bars, options) {
  const { fake, chart, sent } = await scriptedChart(t);
  sent();
  chart.setData(bars, options);
  fake.refresh();
  const commands = sent();
  chart.destroy();
  fake.restore();
  assert.equal(commands.length, 1);
  return commands[0];
}

test('setData sends an array of bars as one SetBars', async (t) => {
  assert.deepEqual(await dataSent(t, BARS, { interval: '1m', pricePrecision: 2 }), {
    name: 'SetBars',
    count: 2,
    precision: 2,
    interval: 60_000,
    bars: BARS_DECODED,
    len: 120,
  });
});

test('setData sends columns as the same SetBars, typed arrays or plain ones', async (t) => {
  const plain = {
    time: BARS.map((bar) => bar.time),
    open: BARS.map((bar) => bar.open),
    high: BARS.map((bar) => bar.high),
    low: BARS.map((bar) => bar.low),
    close: BARS.map((bar) => bar.close),
    volume: BARS.map((bar) => bar.volume),
  };
  const typed = Object.fromEntries(Object.entries(plain).map(([key, values]) => [key, Float64Array.from(values)]));
  const expected = await dataSent(t, BARS, { interval: '1m', pricePrecision: 2 });
  assert.deepEqual(await dataSent(t, plain, { interval: 60_000, pricePrecision: 2 }), expected);
  assert.deepEqual(await dataSent(t, typed, { interval: '60s', pricePrecision: 2 }), expected);
});

test('volume may be left out, of a bar or as a column: it is 0', async (t) => {
  const rows = BARS.map(({ volume, ...bar }) => bar);
  rows[1].volume = null;
  const zeroed = BARS_DECODED.map((bar) => [...bar.slice(0, 5), 0]);
  assert.deepEqual((await dataSent(t, rows)).bars, zeroed);
  const columns = { time: [1, 2], open: [100, 105.25], high: [110.5, 106], low: [99.5, 104], close: [105.25, 104.5] };
  assert.deepEqual((await dataSent(t, columns)).bars.map((bar) => bar[5]), [0, 0]);
  assert.deepEqual((await dataSent(t, { ...columns, volume: null })).bars.map((bar) => bar[5]), [0, 0]);
});

test('setData with no bars clears the series', async (t) => {
  assert.deepEqual(await dataSent(t, []), { name: 'SetBars', count: 0, precision: 0xffffffff, interval: 60_000, bars: [], len: 24 });
  const columns = { time: new Float64Array(0), open: [], high: [], low: [], close: [] };
  assert.equal((await dataSent(t, columns)).count, 0);
});

test('the bars are copied: changing them after setData changes nothing', async (t) => {
  const { fake, chart, sent } = await scriptedChart(t);
  sent();
  const rows = BARS.map((bar) => ({ ...bar }));
  chart.setData(rows, { interval: '1m' });
  rows[0].open = -1;
  rows.length = 0;
  fake.refresh();
  assert.deepEqual(sent()[0].bars, BARS_DECODED);
  chart.destroy();
});

test('an interval is milliseconds, or a count and a unit', async (t) => {
  for (const [interval, ms] of [
    ['1s', 1000],
    ['30s', 30_000],
    ['1m', 60_000],
    ['15m', 900_000],
    ['90m', 5_400_000],
    ['4h', 14_400_000],
    ['1d', 86_400_000],
    ['1w', 604_800_000],
    ['2w', 1_209_600_000],
    ['1000w', 604_800_000_000],
    [1, 1],
    [60_000, 60_000],
    [Number.MAX_SAFE_INTEGER, Number.MAX_SAFE_INTEGER],
  ]) {
    assert.equal((await dataSent(t, BARS, { interval })).interval, ms, `interval ${interval}`);
  }
});

test('anything else as an interval is refused with a message that says what is accepted', async (t) => {
  const { fake, chart } = await scriptedChart(t);
  for (const interval of [
    '1y', '1ms', '0m', '00m', '01m', '', 'm', '1', '1.5h', '-1m', '+1m', ' 1m', '1m ', '1 m', '1H', '1mm', '1m1m',
    '1e3s', '9007199254740993s', '99999999999999999999w',
    0, -1, -60_000, 1.5, Number.NaN, Number.POSITIVE_INFINITY, 2 ** 53,
    null, true, {}, ['1m'],
  ]) {
    assert.throws(
      () => chart.setData(BARS, { interval }),
      /^(Type|Range)Error: nxaiTick: interval .* is not a whole number of milliseconds above 0, nor a count and a unit \(s, m, h, d, w, M\) such as '1s', '15m', '4h', '1d', '1w' or '1M'$/,
      `interval ${String(interval)}`,
    );
  }
  assert.throws(() => chart.setData(BARS, { interval: '1y' }), /interval "1y" is not/);
  assert.throws(() => chart.setData(BARS, { interval: 0 }), /interval 0 is not/);
  assert.equal(fake.waiting, 0, 'nothing was queued');
  chart.destroy();
});

test('without an interval it is the median gap between consecutive bars', async (t) => {
  const bars = (times) => times.map((time) => ({ time, open: 1, high: 1, low: 1, close: 1 }));
  for (const [times, expected, why] of [
    [[], 60_000, 'no bars: one minute'],
    [[1_000_000], 60_000, 'one bar: one minute'],
    [[0, 5000], 5000, 'two bars: their gap'],
    [[0, 1000, 3000], 1000, 'two gaps: the lower one'],
    [[0, 1000, 3000, 6000], 2000, 'three gaps: the middle one'],
    [[0, 10, 20, 30, 40, 1000], 10, 'one long gap does not count'],
    [[0, 1000, 1001, 2001, 2002, 2003], 1, 'gaps 1000, 1, 1000, 1, 1: the third of five'],
    [[0, 900, 901, 1801, 1802], 1, 'gaps 900, 1, 900, 1: the lower of the two in the middle'],
    // Daily bars for three weeks, without the weekends.
    [[0, 1, 2, 3, 4, 7, 8, 9, 10, 11, 14, 15, 16, 17, 18].map((day) => day * 86_400_000), 86_400_000, 'weekends do not count'],
    [[-3000, -2000, -1000, 0, 1000], 1000, 'times before 1970'],
  ]) {
    assert.equal((await dataSent(t, bars(times))).interval, expected, why);
    const columns = { time: Float64Array.from(times), open: times, high: times, low: times, close: times };
    assert.equal((await dataSent(t, columns)).interval, expected, `${why}, as columns`);
  }
});

test('the price precision is 0 to 12 decimal places, or left to the core', async (t) => {
  for (const [pricePrecision, sent] of [[undefined, 0xffffffff], [0, 0], [2, 2], [12, 12]]) {
    assert.equal((await dataSent(t, BARS, { pricePrecision })).precision, sent);
  }
  const { fake, chart } = await scriptedChart(t);
  for (const pricePrecision of [-1, 13, 1.5, Number.NaN, Number.POSITIVE_INFINITY, '2', null, 0xffffffff]) {
    assert.throws(
      () => chart.setData(BARS, { pricePrecision }),
      /^(Type|Range)Error: nxaiTick: pricePrecision .* is not a whole number from 0 to 12$/,
      `pricePrecision ${String(pricePrecision)}`,
    );
  }
  assert.throws(() => chart.setData(BARS, { pricePrecision: '2' }), /pricePrecision "2" is not/);
  assert.equal(fake.waiting, 0);
  chart.destroy();
});

/** Checks that `setData(bars)` throws exactly `message`, for the chart of one test, and queues nothing. */
function refusesData(context, bars, message) {
  assert.throws(() => context.chart.setData(bars), { message: `nxaiTick: ${message}` });
  assert.equal(context.fake.waiting, 0, 'nothing was queued');
}

const bar = (time, fields = {}) => ({ time, open: 1, high: 2, low: 0.5, close: 1.5, volume: 10, ...fields });
/** The same bars as columns. A field missing from a bar is `undefined` in its column. */
const columnsOf = (rows, names = ['time', 'open', 'high', 'low', 'close', 'volume']) =>
  Object.fromEntries(names.map((name) => [name, rows.map((row) => row[name])]));

test('a value that is not a finite number is refused, and the message names the bar and the field', async (t) => {
  const context = await scriptedChart(t);
  for (const field of ['open', 'high', 'low', 'close', 'volume']) {
    for (const [value, shown] of [
      [Number.NaN, 'NaN'],
      [Number.POSITIVE_INFINITY, 'Infinity'],
      [Number.NEGATIVE_INFINITY, '-Infinity'],
      ['5', '"5"'],
      [true, 'true'],
    ]) {
      const rows = [bar(1), bar(2), bar(3, { [field]: value }), bar(4)];
      const message = `bar 2 has ${field} ${shown}, which is not a finite number`;
      refusesData(context, rows, message);
      refusesData(context, columnsOf(rows), message);
    }
  }
  // A value that is missing altogether. Volume is the one that may be.
  for (const field of ['open', 'high', 'low', 'close']) {
    const rows = [bar(1), bar(2, { [field]: undefined })];
    refusesData(context, rows, `bar 1 has ${field} undefined, which is not a finite number`);
    refusesData(context, columnsOf(rows), `bar 1 has ${field} undefined, which is not a finite number`);
    refusesData(context, [bar(1, { [field]: null })], `bar 0 has ${field} null, which is not a finite number`);
  }
  context.chart.destroy();
});

test('a time that is not a finite number, or not a whole number of milliseconds, is refused', async (t) => {
  const context = await scriptedChart(t);
  for (const [time, message] of [
    [Number.NaN, 'bar 1 has time NaN, which is not a finite number'],
    [Number.POSITIVE_INFINITY, 'bar 1 has time Infinity, which is not a finite number'],
    [undefined, 'bar 1 has time undefined, which is not a finite number'],
    ['1767225600000', 'bar 1 has time "1767225600000", which is not a finite number'],
    [1767225600000.5, 'bar 1 has time 1767225600000.5, which is not a whole number of milliseconds'],
    [1767225600.123, 'bar 1 has time 1767225600.123, which is not a whole number of milliseconds'],
    [2 ** 53, 'bar 1 has time 9007199254740992, which is not a whole number of milliseconds'],
  ]) {
    const rows = [bar(0), bar(time), bar(1767225600001)];
    refusesData(context, rows, message);
    refusesData(context, columnsOf(rows), message);
  }
  context.chart.destroy();
});

test('a time that does not increase is refused, and the message names both bars', async (t) => {
  const context = await scriptedChart(t);
  for (const [times, message] of [
    [[10, 20, 20, 30], 'bar 2 has time 20, which is not after the time of bar 1 (20)'],
    [[10, 20, 15, 30], 'bar 2 has time 15, which is not after the time of bar 1 (20)'],
    [[10, 5], 'bar 1 has time 5, which is not after the time of bar 0 (10)'],
    [[-5, -10], 'bar 1 has time -10, which is not after the time of bar 0 (-5)'],
    [[0, 0], 'bar 1 has time 0, which is not after the time of bar 0 (0)'],
  ]) {
    const rows = times.map((time) => bar(time));
    refusesData(context, rows, message);
    refusesData(context, columnsOf(rows), message);
  }
  // The first bar may have any time, also one below zero.
  context.chart.setData([bar(-10), bar(-5), bar(0)]);
  assert.equal(context.fake.waiting, 1);
  context.chart.destroy();
});

test('of several bad bars the first is named, and of several bad fields the first', async (t) => {
  const context = await scriptedChart(t);
  const rows = [bar(1), bar(2, { low: Number.NaN, close: Number.NaN }), bar(2), bar(4, { open: Number.NaN })];
  refusesData(context, rows, 'bar 1 has low NaN, which is not a finite number');
  refusesData(context, columnsOf(rows), 'bar 1 has low NaN, which is not a finite number');
  // The time of a bar is looked at before its prices.
  refusesData(context, [bar(5), bar(5, { open: Number.NaN })], 'bar 1 has time 5, which is not after the time of bar 0 (5)');
  context.chart.destroy();
});

test('an entry that is not a bar is refused', async (t) => {
  const context = await scriptedChart(t);
  refusesData(context, [bar(1), null], 'bar 1 is null, not a bar');
  refusesData(context, [bar(1), bar(2), undefined], 'bar 2 is undefined, not a bar');
  refusesData(context, [5], 'bar 0 is 5, not a bar');
  refusesData(context, ['x'], 'bar 0 is "x", not a bar');
  context.chart.destroy();
});

test('columns that are missing or differ in length are refused', async (t) => {
  const context = await scriptedChart(t);
  const good = columnsOf([bar(1), bar(2)]);
  for (const name of ['time', 'open', 'high', 'low', 'close']) {
    const { [name]: _removed, ...rest } = good;
    refusesData(context, rest, `the ${name} column is missing`);
    refusesData(context, { ...good, [name]: 5 }, `the ${name} column is missing`);
    refusesData(context, { ...good, [name]: null }, `the ${name} column is missing`);
  }
  for (const name of ['open', 'high', 'low', 'close', 'volume']) {
    refusesData(context, { ...good, [name]: [1] }, `the ${name} column has 1 values and the time column has 2`);
    refusesData(context, { ...good, [name]: new Float64Array(3) }, `the ${name} column has 3 values and the time column has 2`);
  }
  context.chart.destroy();
});

test('something that is neither an array of bars nor columns is refused', async (t) => {
  const context = await scriptedChart(t);
  for (const bars of [null, undefined, 5, 'bars', true]) {
    refusesData(context, bars, 'setData needs an array of bars, or columns { time, open, high, low, close, volume }');
  }
  context.chart.destroy();
});

test('more bars than one message holds are refused for now', async (t) => {
  const context = await scriptedChart(t);
  const tooMany = MAX_BARS + 1;
  // The check comes before any bar is read, so the columns need no content.
  const column = { length: tooMany };
  refusesData(
    context,
    { time: column, open: column, high: column, low: column, close: column },
    `349525 bars are more than one call to setData takes (349524)`,
  );
  refusesData(context, new Array(tooMany), `349525 bars are more than one call to setData takes (349524)`);
  context.chart.destroy();
});

test('exactly as many bars as one message holds are taken', async (t) => {
  const { fake, chart, core } = await scriptedChart(t);
  const columns = Object.fromEntries(['time', 'open', 'high', 'low', 'close'].map((key) => [key, new Float64Array(MAX_BARS)]));
  for (let i = 0; i < MAX_BARS; i++) columns.time[i] = i * 1000;
  core.submits.length = 0;
  chart.setData(columns);
  fake.refresh();
  assert.equal(core.submits.length, 1);
  const view = new DataView(core.submits[0].buffer);
  assert.equal(view.getUint32(8, true), MAX_BARS);
  assert.equal(Number(view.getBigInt64(16, true)), 1000);
  chart.destroy();
});

test('a setData that is refused leaves the series and the queue as they were', async (t) => {
  const { fake, chart, names } = await scriptedChart(t);
  names();
  chart.fit();
  assert.throws(() => chart.setData([bar(2), bar(1)]), /not after/);
  assert.throws(() => chart.setData(BARS, { interval: 'x' }), /interval/);
  fake.refresh();
  assert.deepEqual(names(), ['Fit']);
  chart.destroy();
});

test('the real core accepts what setData sends', async (t) => {
  const { fake, chart, sent } = await realChart(t);
  sent();
  chart.setData(BARS, { interval: '1m', pricePrecision: 2 });
  chart.setData(columnsOf([bar(-5), bar(0), bar(86_400_000)]));
  chart.setData([]);
  chart.setTheme('light');
  chart.fit();
  fake.wrapper.dispatch('pointerdown', { pointerId: -1, pointerType: 'touch', clientX: 5, clientY: 5, buttons: 1, shiftKey: true });
  fake.wrapper.dispatch('wheel', { deltaX: 1, deltaY: -1, deltaMode: 1, ctrlKey: true });
  fake.wrapper.dispatch('dblclick', { clientX: 5, clientY: 5 });
  fake.refresh();
  assert.deepEqual(sent(), ['SetBars', 'SetBars', 'SetBars', 'SetTheme', 'Fit', 'Pointer', 'Wheel', 'Pointer']);
  chart.destroy();
});

// ---- Layers ----

test('each layer of a frame is painted on its own canvas', async (t) => {
  const display = join(
    layerMsg(0, 1),
    rectsMsg(0x101010ff, [[0, 0, 800, 400]]),
    layerMsg(1, 1),
    rectsMsg(0x00ff00ff, [[5, 5, 5, 5]]),
    layerMsg(2, 1),
    rectsMsg(0xffffff80, [[10, 0, 1, 400]]),
  );
  const { fake, chart, core } = await scriptedChart(t, { dpr: 2, script: { frames: [{ display }] } });
  assert.deepEqual(fake.log.slice(-15), [
    ...clearing(1600, 800, 0),
    { layer: 0, op: 'fillRect', fill: '#101010ff', x: 0, y: 0, w: 800, h: 400 },
    ...clearing(1600, 800, 1),
    { layer: 1, op: 'fillRect', fill: '#00ff00ff', x: 5, y: 5, w: 5, h: 5 },
    ...clearing(1600, 800, 2),
    { layer: 2, op: 'fillRect', fill: '#ffffff80', x: 10, y: 0, w: 1, h: 400 },
  ]);
  // A crosshair move: layers 0 and 1 are kept, and the chart does not touch their canvases.
  fake.log.length = 0;
  core.frames.push({
    display: join(layerMsg(0, 0), layerMsg(1, 0), layerMsg(2, 1), rectsMsg(0xffffff80, [[20, 0, 1, 400]])),
  });
  fake.wrapper.dispatch('pointermove', { pointerId: 1, pointerType: 'mouse', clientX: 20, clientY: 5 });
  fake.refresh();
  assert.deepEqual(fake.log, [
    ...clearing(1600, 800, 2),
    { layer: 2, op: 'fillRect', fill: '#ffffff80', x: 20, y: 0, w: 1, h: 400 },
  ]);
  for (const canvas of fake.canvases) assert.deepEqual(canvas.ctx.transform, [2, 0, 0, 2, 0, 0]);
  chart.destroy();
});

// ---- Fonts that load late ----

test('when fonts finish loading, the chart forgets its widths, tells the core, and paints again', async (t) => {
  const { fake, chart, core, sent } = await scriptedChart(t, {
    script: { frames: [{ events: measureTextEvent(0, 11, '7') }] },
  });
  assert.equal(fake.count('measureText'), 1);
  assert.equal(fake.fonts.listeners.length, 1);
  sent();
  fake.fontsLoaded();
  assert.equal(fake.waiting, 1, 'a frame is asked for');
  core.frames.push({ events: measureTextEvent(0, 11, '7') });
  fake.refresh();
  const commands = sent();
  assert.deepEqual(commands[0], { name: 'Invalidate', flags: 1, len: 8 });
  // The width is measured again, not answered from what the chart knew before.
  assert.equal(fake.count('measureText'), 2);
  assert.equal(commands.at(-1).name, 'TextMetrics');
  chart.destroy();
});

test('destroy stops listening for fonts, and a late fonts event does nothing', async (t) => {
  const { fake, chart, core } = await scriptedChart(t);
  const [{ listener }] = fake.fonts.listeners;
  chart.destroy();
  assert.deepEqual(fake.fonts.listeners, []);
  const calls = core.calls.length;
  listener({ type: 'loadingdone' });
  assert.equal(fake.waiting, 0);
  assert.equal(core.calls.length, calls);
});

test('a document without fonts is fine', async (t) => {
  const { fake, chart, names } = await scriptedChart(t, { fonts: false });
  assert.equal('fonts' in globalThis.document, false);
  chart.fit();
  fake.refresh();
  assert.deepEqual(names(), ['Resize', 'Invalidate', 'Fit']);
  chart.destroy();
});

test('a lone space is measured and answered with its width', async (t) => {
  const { chart, sent } = await scriptedChart(t, { script: { frames: [{ events: measureTextEvent(0, 12, ' ') }] } });
  // The fake context says half the font size per character.
  assert.deepEqual(sent().at(-1), { name: 'TextMetrics', font: 0, size: 12, width: 6, text: ' ', len: 32 });
  chart.destroy();
});

// ---- onFrame ----

test('onFrame is called after each painted frame with the time it took', async (t) => {
  const times = [];
  const { fake, chart } = await scriptedChart(t, {}, { onFrame: (ms) => times.push(ms) });
  assert.equal(times.length, 1, 'the first frame');
  fake.refresh();
  assert.equal(times.length, 1, 'no frame, no call');
  chart.fit();
  fake.refresh();
  chart.redraw();
  assert.equal(times.length, 3);
  for (const ms of times) assert.ok(typeof ms === 'number' && ms >= 0 && ms < 1000, String(ms));
  chart.destroy();
});

test('an onFrame that is not a function is refused before anything is created', async (t) => {
  const fake = browser(t);
  for (const onFrame of [5, 'x', {}]) {
    assert.throws(() => createChart(fake.container, { wasm, onFrame }), /^(Type|Range)Error: nxaiTick: onFrame .* is not a function$/);
  }
  assert.equal(fake.canvases.length, 0);
});

// ---- The real core ----
//
// Smoke tests on dist/nxt.wasm through the chart. They look at the structure of what is
// painted, not at the picture, which belongs to the core.

/** The layers cleared in `log`. */
const clearedLayers = (log) => [...new Set(log.filter((entry) => entry.op === 'clearRect').map((entry) => entry.layer))].sort();

test('on the real core, data repaints every layer, and a pointer move repaints only the overlay', async (t) => {
  const { fake, chart } = await realChart(t, { width: 800, height: 400, dpr: 2 });
  const bars = Array.from({ length: 300 }, (_, i) => ({
    time: 1_767_225_600_000 + i * 3_600_000,
    open: 100 + (i % 7),
    high: 104 + (i % 7),
    low: 98 + (i % 5),
    close: 101 + (i % 5),
    volume: 1000 + i,
  }));
  fake.log.length = 0;
  chart.setData(bars, { interval: '1h', pricePrecision: 2 });
  fake.refresh();
  assert.deepEqual(clearedLayers(fake.log), [0, 1, 2]);
  assert.ok(fake.count('fillText') > 0 && fake.count('fillRect') > 0);
  assert.ok(fake.count('measureText') > 0);
  assert.ok(fake.log.filter((entry) => entry.op === 'fillText').every((entry) => entry.kerning === 'none'));
  assert.equal(fake.waiting, 0, 'the measurements ended within the frame');

  fake.log.length = 0;
  fake.wrapper.dispatch('pointermove', { pointerId: 1, pointerType: 'mouse', clientX: 300, clientY: 200 });
  fake.refresh();
  assert.deepEqual(clearedLayers(fake.log), [2]);
  assert.equal(fake.wrapper.style.cursor, 'crosshair');
  chart.destroy();
});

// Renko, Kagi, Line Break and Point & Figure through `chart.setType`: the 24-byte SetChartType
// on a scripted core, checked byte for byte against the specification's example and refused at
// once when a parameter breaks a rule; then on the real core in dist/ with recorded Binance
// bars: each type is painted, follows live data, steps in a replay, and the crosshair reports
// elements, not bars.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { readFileSync } from 'node:fs';
import { Engine, createChart } from '../dist/index.js';
import { decodeCommands, fakeBrowser, interceptLoad, recordSubmits, scriptCore, stubCore } from './helpers.mjs';
import { bars, fixture, flush } from './fakes.mjs';

const wasm = await readFile(new URL('../dist/nxt.wasm', import.meta.url));
const SPEC = readFileSync(new URL('../../../docs/reference/protocol.md', import.meta.url), 'utf8');
const BTC = fixture('binance-spot-klines-1h-btcusdt-500.json').map(([time, o, h, l, c, v]) => ({ time, open: +o, high: +h, low: +l, close: +c, volume: +v }));
const HOUR = 3_600_000;

const settle = async () => {
  for (let i = 0; i < 4; i++) await new Promise((resolve) => setTimeout(resolve, 1));
  for (let i = 0; i < 4; i++) await flush();
};

function browser(t, options) {
  const fake = fakeBrowser(options);
  const charts = [];
  fake.track = (chart) => charts.push(chart);
  t.after(() => {
    for (const chart of charts) chart.destroy();
    fake.restore();
  });
  return fake;
}

/** The byte examples under a heading of the specification, in order. */
function examples(heading) {
  const out = [];
  let current = '';
  let bytes;
  for (const line of SPEC.split('\n')) {
    if (bytes) {
      if (line === '```') {
        if (current === heading) out.push(bytes);
        bytes = undefined;
      } else bytes.push(...line.split('   ')[0].split(/\s+/).filter(Boolean).map((token) => parseInt(token, 16)));
    } else if (line === '```') bytes = [];
    else if (line.startsWith('#')) current = line.replace(/^#+/, '').trim();
  }
  return out;
}

async function scripted(t) {
  const fake = browser(t);
  let core;
  interceptLoad(t, Engine, (engine) => {
    core = scriptCore(engine);
  });
  const chart = createChart(fake.container, { wasm: stubCore() });
  fake.track(chart);
  chart.setData(bars(1_797_760_020_000, 30));
  await chart.ready;
  core.submits.splice(0);
  const raw = async () => {
    await settle();
    fake.refresh();
    return core.submits.splice(0);
  };
  const frame = async () => (await raw()).flatMap(decodeCommands);
  return { chart, frame, raw };
}

test('setType sends the 24-byte SetChartType of the derived types, with the defaults the specification gives', async (t) => {
  const { chart, frame } = await scripted(t);
  const calls = [
    ['renko', undefined, [10, 1, 0, 14, 0]],
    ['renko', { box: 250, wicks: true }, [10, 0, 250, 0, 1]],
    ['renko', { box: { atr: 20 }, wicks: false }, [10, 1, 0, 20, 0]],
    ['kagi', {}, [11, 1, 0, 14, 0]],
    ['kagi', { reversal: 100 }, [11, 0, 100, 0, 0]],
    ['kagi', { reversal: { percent: 1.5 } }, [11, 2, 1.5, 0, 0]],
    ['kagi', { reversal: { atr: 7 } }, [11, 1, 0, 7, 0]],
    ['line-break', undefined, [12, 0, 0, 3, 0]],
    ['line-break', { lines: 10 }, [12, 0, 0, 10, 0]],
    ['point-figure', undefined, [13, 0, 1, 3, 0]],
    ['point-figure', { box: 50, reversal: 2 }, [13, 0, 50, 2, 0]],
    ['candles', undefined, [0]],
    ['heikin-ashi', {}, [9]],
  ];
  for (const [type, options] of calls) chart.setType(type, options);
  const sent = await frame();
  assert.deepEqual(
    sent.map((c) => (c.len === 32 ? [c.type, c.mode, c.value, c.count, c.flags] : [c.type])),
    calls.map(([, , want]) => want),
  );
  assert.deepEqual(sent.map((c) => c.len), calls.map(([, , want]) => (want.length > 1 ? 32 : 16)));
});

test('setType("renko", { box: 0.5, wicks: true }) is the example of the specification, byte for byte', async (t) => {
  const { chart, raw } = await scripted(t);
  const [heikinAshi, renko] = examples('`0x0010` SetChartType');
  chart.setType('heikin-ashi');
  chart.setType('renko', { box: 0.5, wicks: true });
  assert.deepEqual((await raw()).map((bytes) => [...bytes]), [[...heikinAshi, ...renko]]);
});

test('parameters that break a rule of the specification throw at once and send nothing', async (t) => {
  const { chart, frame } = await scripted(t);
  const wrong = [
    ['renko', { box: 0 }, 'renko box 0 is not a number above 0, finite'],
    ['renko', { box: -1 }, 'renko box -1 is not a number above 0, finite'],
    ['renko', { box: Number.NaN }, 'renko box NaN is not a number above 0, finite'],
    ['renko', { box: Infinity }, 'renko box Infinity is not a number above 0, finite'],
    ['renko', { box: '5' }, 'renko box "5" is not a number above 0, finite'],
    ['renko', { box: null }, 'renko box null is not a number above 0, finite'],
    ['renko', { box: { atr: 0 } }, 'renko box.atr 0 is not a whole number from 1 to 500'],
    ['renko', { box: { atr: 501 } }, 'renko box.atr 501 is not a whole number from 1 to 500'],
    ['renko', { box: { atr: 1.5 } }, 'renko box.atr 1.5 is not a whole number from 1 to 500'],
    // Renko has no percent box (mode 2 is Kagi's only).
    ['renko', { box: { percent: 2 } }, 'renko box [object Object] is not a price or { atr: length }'],
    ['kagi', { reversal: { percent: 0 } }, 'kagi reversal.percent 0 is not a number above 0 and at most 100'],
    ['kagi', { reversal: { percent: 100.5 } }, 'kagi reversal.percent 100.5 is not a number above 0 and at most 100'],
    ['kagi', { reversal: { ticks: 3 } }, 'kagi reversal [object Object] is not a price or { atr: length } or { percent }'],
    ['line-break', { lines: 0 }, 'line-break lines 0 is not a whole number from 1 to 10'],
    ['line-break', { lines: 11 }, 'line-break lines 11 is not a whole number from 1 to 10'],
    ['line-break', { lines: 2.5 }, 'line-break lines 2.5 is not a whole number from 1 to 10'],
    ['point-figure', { box: 0 }, 'point-figure box 0 is not a number above 0, finite'],
    ['point-figure', { reversal: 0 }, 'point-figure reversal 0 is not a whole number from 1 to 10'],
    ['point-figure', { reversal: 11 }, 'point-figure reversal 11 is not a whole number from 1 to 10'],
    ['renko', { lines: 3 }, 'renko option "lines" is not one of: box,wicks'],
    ['candles', { box: 1 }, 'candles option "box" is not one of: '],
  ];
  for (const [type, options, message] of wrong) {
    assert.throws(() => chart.setType(type, options), { message: `nxaiTick: ${message}` }, `${type} ${JSON.stringify(options)}`);
  }
  assert.deepEqual(await frame(), []);
});

// ---- The real core ----

/** A feed of the recorded bars but the last, and a way to send live data. */
function recordedFeed() {
  const live = [];
  const feed = {
    resolveSymbol: async (symbol) => ({ name: symbol, baseIntervals: ['1h'], pricePrecision: 2 }),
    getBars: async ({ before }) => ({ bars: before === undefined ? BTC.slice(0, 499) : [], noMore: true }),
    subscribe(request, onData) {
      live.push(onData);
      return () => {};
    },
  };
  return { feed, send: (data) => live.at(-1)(data) };
}

async function real(t) {
  const fake = browser(t, { width: 800, height: 400 });
  let submits;
  interceptLoad(t, Engine, (engine) => {
    submits = recordSubmits(engine);
  });
  const { feed, send } = recordedFeed();
  const chart = createChart(fake.container, { wasm, feed, symbol: 'BTCUSDT', interval: '1h' });
  fake.track(chart);
  const errors = [];
  const crosshairs = [];
  chart.on('error', (error) => errors.push(error));
  chart.on('crosshair', (bar) => crosshairs.push(bar));
  await chart.ready;
  const step = async () => {
    for (let i = 0; i < 3; i++) {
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
  /** Log entries painted on `layer` since the last call. */
  const painted = (layer) => fake.log.splice(0).filter((entry) => entry.layer === layer && entry.op !== 'getContext');
  return { fake, chart, errors, crosshairs, step, answer, send, painted, submits: () => submits };
}

const DERIVED = [
  ['renko', { box: 250 }],
  ['renko', { box: { atr: 14 }, wicks: true }],
  ['kagi', { reversal: { percent: 1 } }],
  ['line-break', { lines: 3 }],
  ['point-figure', { box: 100, reversal: 3 }],
];

for (const [type, options] of DERIVED) {
  test(`on the real core, ${type} ${JSON.stringify(options)} is painted, takes a live tick, steps in a replay, and the crosshair reports its elements`, async (t) => {
    const { fake, chart, errors, crosshairs, step, answer, send, painted } = await real(t);
    const candles = await answer(chart.values());
    assert.equal(candles[0].length, 499);

    painted(0);
    chart.setType(type, options);
    await step();
    assert.ok(painted(0).length > 0, 'the base layer is painted again');
    const elements = await answer(chart.values());
    const n = elements[0].length;
    assert.ok(n > 1 && n !== 499, `elements, not bars: ${n}`);
    for (let i = 0; i < n; i++) {
      const [open, high, low, close] = elements.slice(0, 4).map((plot) => plot[i]);
      assert.ok(low <= Math.min(open, close) && high >= Math.max(open, close), `element ${i} is a bar`);
    }
    if (type === 'renko' && typeof options.box === 'number') {
      for (let i = 0; i < n; i++) assert.equal(Math.abs(elements[3][i] - elements[0][i]), 250, `brick ${i}`);
    }

    // A live tick that moves the price far: the last bar is read again, new elements follow.
    const last = BTC[498];
    send({ time: last.time + HOUR - 1000, price: last.close * 1.05, size: 1 });
    await step();
    const after = await answer(chart.values());
    // The last element grows (a bar makes one line break or extends a line) or new ones follow.
    assert.ok(after[0].length > n || after[3][n - 1] > elements[3][n - 1], `${after[0].length} elements after the tick, ${n} before`);
    assert.deepEqual(after.map((plot) => plot.slice(0, n - 1)), elements.map((plot) => plot.slice(0, n - 1)), 'elements before the last stay');
    assert.ok(painted(0).length > 0);

    // The crosshair names an element and its time: a bar's time, or a few ms after it.
    fake.wrapper.dispatch('pointermove', { pointerId: 1, pointerType: 'mouse', clientX: 400, clientY: 200, buttons: 0 });
    await step();
    const bar = crosshairs.at(-1);
    assert.ok(bar && bar.index >= 0 && bar.index < after[0].length, JSON.stringify(bar));
    const made = BTC.findLast((b) => b.time <= bar.time);
    assert.ok(made && bar.time - made.time < 1000, `time ${bar.time} is ${made && bar.time - made.time} ms after a bar`);

    // A replay shows the elements of the bars up to its cursor, and a step adds a bar.
    chart.replay.start({ at: BTC[300].time });
    await step();
    const at300 = (await answer(chart.values()))[0].length;
    assert.ok(at300 > 0 && at300 < after[0].length, `${at300} elements at bar 300`);
    chart.replay.step(50);
    await step();
    const at350 = (await answer(chart.values()))[0].length;
    assert.ok(at350 >= at300, `${at350} elements at bar 350, ${at300} at 300`);
    chart.replay.back(50);
    await step();
    assert.equal((await answer(chart.values()))[0].length, at300, 'a step back builds the same elements again');
    chart.replay.stop();
    await step();
    assert.equal((await answer(chart.values()))[0].length, after[0].length);
    assert.deepEqual(errors, []);
  });
}

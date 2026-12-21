// Replay and values (M6) on the host side: the writers of QueryValues and the replay commands
// and the readers of Crosshair, Values, ReplayState and NeedSubBars against the byte examples
// of the specification; `chart.replay`, `chart.values`, `handle.values` and the crosshair and
// replay events on a scripted core; and the real core in dist/ end to end.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { readFileSync } from 'node:fs';
import { Engine, createChart } from '../dist/index.js';
import { readCrosshair } from '../dist/protocol.js';
import * as rp from '../dist/replay.js';
import { fakeBrowser, interceptLoad, join, msg, recordSubmits, scriptCore, stubCore } from './helpers.mjs';
import { fixture, flush } from './fakes.mjs';

const wasm = await readFile(new URL('../dist/nxt.wasm', import.meta.url));
const SPEC = readFileSync(new URL('../../../docs/reference/protocol.md', import.meta.url), 'utf8');

/** The byte example of the specification under `heading`. */
function example(heading) {
  let current = '';
  let bytes;
  let other = false;
  for (const line of SPEC.split('\n')) {
    if (bytes) {
      if (line === '```') {
        if (current === heading) return Uint8Array.from(bytes);
        bytes = undefined;
      } else for (const token of line.split('   ')[0].split(/\s+/).filter(Boolean)) bytes.push(parseInt(token, 16));
    } else if (other) {
      if (line === '```') other = false;
    } else if (line === '```') bytes = [];
    else if (line.startsWith('```')) other = true;
    else if (line.startsWith('#')) current = line.replace(/^#+/, '').trim();
  }
  assert.fail(`the specification has an example under ${heading}`);
}

/** What a writer writes at `offset` into a buffer filled with 0xEE, so that a byte it misses or overruns shows. */
function written(len, write, offset = 0) {
  const bytes = new Uint8Array(offset + len + 8).fill(0xee);
  assert.equal(write(new DataView(bytes.buffer), offset), len, 'the writer returns what it wrote');
  assert.ok(bytes.subarray(0, offset).every((b) => b === 0xee), 'nothing before');
  assert.ok(bytes.subarray(offset + len).every((b) => b === 0xee), 'nothing after');
  return bytes.subarray(offset, offset + len);
}

const T0 = 1_767_225_600_000;
const T1 = 1_767_229_200_000;
const SUB_BAR = [{ time: T0, open: 100, high: 101, low: 99.5, close: 100.5, volume: 12 }];

const WRITERS = [
  ['`0x001D` QueryValues', rp.QUERY_VALUES_LEN, (v, o) => rp.writeQueryValues(v, o, 4, 2, 100, 50)],
  ['`0x0040` ReplayStart', rp.REPLAY_START_LEN, (v, o) => rp.writeReplayStart(v, o, T0, 60_000)],
  ['`0x0041` ReplayStop', rp.REPLAY_EMPTY_LEN, (v, o) => rp.writeReplayEmpty(v, o, rp.CMD_REPLAY_STOP)],
  ['`0x0042` ReplayPlay', rp.REPLAY_8_LEN, (v, o) => rp.writeReplayF64(v, o, rp.CMD_REPLAY_PLAY, 10)],
  ['`0x0043` ReplayPause', rp.REPLAY_EMPTY_LEN, (v, o) => rp.writeReplayEmpty(v, o, rp.CMD_REPLAY_PAUSE)],
  ['`0x0044` ReplayStep', rp.REPLAY_8_LEN, (v, o) => rp.writeReplayStep(v, o, -1)],
  ['`0x0045` ReplaySeek', rp.REPLAY_8_LEN, (v, o) => rp.writeReplaySeek(v, o, T1)],
  ['`0x0046` Advance', rp.REPLAY_8_LEN, (v, o) => rp.writeReplayF64(v, o, rp.CMD_ADVANCE, 16.5)],
  ['`0x0047` SetSubBars', rp.setSubBarsLength(1), (v, o) => rp.writeSetSubBars(v, o, 60_000, SUB_BAR)],
  ['`0x0048` ReplayPick', rp.REPLAY_8_LEN, (v, o) => rp.writeReplayPick(v, o, true)],
];

test('every M6 command example of the specification is what the writers write, at any offset', () => {
  for (const [heading, len, write] of WRITERS) {
    for (const offset of [0, 8, 13]) assert.deepEqual([...written(len, write, offset)], [...example(heading)], `${heading} at ${offset}`);
  }
  // Columns are written as rows are.
  const columns = { time: [T0], open: [100], high: [101], low: [99.5], close: [100.5], volume: Float64Array.of(12) };
  assert.deepEqual([...written(rp.setSubBarsLength(1), (v, o) => rp.writeSetSubBars(v, o, 60_000, columns))], [...example('`0x0047` SetSubBars')]);
  // Every command of the Replay section has an example, and each is covered here.
  const headings = SPEC.split('\n').filter((line) => /^### `0x004[0-9A-F]`/.test(line)).map((line) => line.slice(4));
  assert.deepEqual(headings, WRITERS.slice(1).map(([heading]) => heading));
});

/** Reads `bytes` (one event) with the reader of its tag. */
function readOne(bytes) {
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  const tag = view.getUint16(0, true);
  const len = view.getUint32(4, true);
  if (tag === 0x0206) return [['crosshair', readCrosshair(view, 8, len, 0)]];
  const out = [];
  const known = rp.readReplayEvent(tag, view, 8, len, 0, {
    values: (values) => out.push(['values', values]),
    state: (state) => out.push(['state', state]),
    needSubBars: (...args) => out.push(['need', ...args]),
  });
  assert.ok(known, `tag ${tag} is a replay event`);
  return out;
}

test('every M6 event example of the specification is read as it says', () => {
  assert.deepEqual(readOne(example('`0x0206` Crosshair')), [['crosshair', { time: 1_767_225_660_000, index: 1, pane: 0 }]]);
  assert.deepEqual(readOne(example('`0x0207` Values')), [['values', { requestId: 4, sourceId: 2, from: 100, values: [[101.5, 102.25], [99, NaN]] }]]);
  assert.deepEqual(readOne(example('`0x0230` ReplayState')), [['state', { mode: 1, flags: 1, cursor: T0, speed: 10, index: 499 }]]);
  assert.deepEqual(readOne(example('`0x0231` NeedSubBars')), [['need', T0, T1, 60_000]]);
  // No bar under the crosshair.
  const none = new DataView(new ArrayBuffer(16));
  none.setInt32(8, -1, true);
  none.setUint32(12, 0xffffffff, true);
  assert.deepEqual(readCrosshair(none, 0, 16, 0), { time: null, index: -1, pane: null });
  // A tag that is not a replay event is left to the caller.
  for (const tag of [0x0206, 0x0208, 0x0222, 0x0232]) assert.equal(rp.readReplayEvent(tag, none, 0, 16, 0, {}), false);
});

test('an M6 event that breaks a rule is a bad payload', () => {
  const bad = /^nxaiTick: malformed events at offset 0 \(bad payload\)$/;
  const change = (heading, edit) => {
    const bytes = example(heading).slice();
    edit(new DataView(bytes.buffer, 8), new DataView(bytes.buffer));
    return bytes;
  };
  const cases = [
    ['a Crosshair of index −2', change('`0x0206` Crosshair', (v) => v.setInt32(8, -2, true))],
    ['a Crosshair of 8 bytes', msg(0x0206, new Uint8Array(8))],
    ['a Values of 65 plots', change('`0x0207` Values', (v) => v.setUint32(12, 65, true))],
    ['a Values of more bars than it holds', change('`0x0207` Values', (v) => v.setUint32(16, 3, true))],
    ['a Values with a reserved field', change('`0x0207` Values', (v) => v.setUint32(20, 1, true))],
    ['a Values of 16 bytes', msg(0x0207, new Uint8Array(16))],
    ['a ReplayState of mode 4', change('`0x0230` ReplayState', (v) => v.setUint32(0, 4, true))],
    ['a ReplayState with flag bit 2', change('`0x0230` ReplayState', (v) => v.setUint32(4, 5, true))],
    ['a ReplayState of index −2', change('`0x0230` ReplayState', (v) => v.setInt32(24, -2, true))],
    ['a ReplayState with a reserved field', change('`0x0230` ReplayState', (v) => v.setUint32(28, 1, true))],
    ['a ReplayState of 24 bytes', msg(0x0230, new Uint8Array(24))],
    ['a NeedSubBars that ends where it starts', change('`0x0231` NeedSubBars', (v) => v.setBigInt64(8, BigInt(T0), true))],
    ['a NeedSubBars of interval 0', change('`0x0231` NeedSubBars', (v) => v.setBigInt64(16, 0n, true))],
    ['a NeedSubBars of 32 bytes', msg(0x0231, new Uint8Array(32))],
  ];
  for (const [what, bytes] of cases) assert.throws(() => readOne(bytes), { message: bad }, what);
});

// ---- On a scripted core ----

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

/** The clock the chart reads, moved by the test. */
function clock(t) {
  const c = { now: 1000 };
  t.mock.method(performance, 'now', () => c.now);
  return c;
}

/** The commands of a buffer, as `[tag, payload bytes]`. */
function commands(bytes) {
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  const out = [];
  for (let at = 0; at < bytes.length; at += 8 + view.getUint32(at + 4, true)) {
    out.push([view.getUint16(at, true), bytes.subarray(at, at + 8 + view.getUint32(at + 4, true))]);
  }
  return out;
}

const HOUR = 3_600_000;
const BARS = Array.from({ length: 20 }, (_, i) => ({ time: T0 + i * HOUR, open: 100 + i, high: 102 + i, low: 99 + i, close: 101 + i, volume: 5 }));

async function scripted(t) {
  const fake = browser(t);
  let core;
  interceptLoad(t, Engine, (engine) => {
    core = scriptCore(engine);
  });
  const chart = createChart(fake.container, { wasm: stubCore() });
  const errors = [];
  chart.on('error', (error) => errors.push(error));
  chart.setData(BARS, { interval: '1h' });
  await chart.ready;
  fake.track(chart);
  core.submits.splice(0);
  /** Runs a display refresh, after letting the module load, and returns the commands sent. */
  const frame = async (events) => {
    if (events) core.frames.push({ events });
    await settle();
    // The frame asked for, or one now when none is.
    if (fake.waiting) fake.refresh();
    else chart.redraw();
    await settle();
    return commands(join(...core.submits.splice(0))).filter(([tag]) => tag !== 0x0009);
  };
  return { fake, core, chart, errors, frame };
}

const stateEvent = (mode, flags, cursor, speed, index) => {
  const view = new DataView(new ArrayBuffer(32));
  view.setUint32(0, mode, true);
  view.setUint32(4, flags, true);
  view.setBigInt64(8, BigInt(cursor), true);
  view.setFloat64(16, speed, true);
  view.setInt32(24, index, true);
  return msg(0x0230, new Uint8Array(view.buffer));
};

test('chart.replay sends the examples of the specification, in the order of the calls', async (t) => {
  const { chart, frame, errors } = await scripted(t);
  assert.deepEqual(chart.replay.state, { mode: 'off', cursor: null, index: -1, speed: 1, subBars: false, picking: false });
  chart.replay.start({ at: new Date(T0), subInterval: '1m' });
  chart.replay.play({ speed: 10 });
  chart.replay.pause();
  chart.replay.back();
  chart.replay.seek(T1);
  chart.replay.pick();
  chart.replay.stop();
  const sent = await frame();
  assert.deepEqual(errors, []);
  assert.deepEqual(
    sent.map(([, bytes]) => [...bytes]),
    ['`0x0040` ReplayStart', '`0x0042` ReplayPlay', '`0x0043` ReplayPause', '`0x0044` ReplayStep', '`0x0045` ReplaySeek', '`0x0048` ReplayPick', '`0x0041` ReplayStop'].map((h) => [...example(h)]),
  );
  // start(time) and start({ at }) are the same; a number of ms is a sub-interval too, and so is 0 for none.
  chart.replay.start(T1);
  chart.replay.start({ at: T1, subInterval: 300_000 });
  chart.replay.start({ at: T1, subInterval: 0 });
  chart.replay.step(3);
  chart.replay.pick(false);
  const more = await frame();
  const view = (bytes) => new DataView(bytes.buffer, bytes.byteOffset);
  assert.deepEqual(
    more.map(([tag, bytes]) => [tag, ...(tag === 0x40 ? [Number(view(bytes).getBigInt64(8, true)), Number(view(bytes).getBigInt64(16, true))] : [view(bytes).getInt32(8, true)])]),
    [[0x40, T1, 0], [0x40, T1, 300_000], [0x40, T1, 0], [0x44, 3], [0x48, 0]],
  );
});

const needSubBars = (from, to, interval) => {
  const view = new DataView(new ArrayBuffer(24));
  view.setBigInt64(0, BigInt(from), true);
  view.setBigInt64(8, BigInt(to), true);
  view.setBigInt64(16, BigInt(interval), true);
  return msg(0x0231, new Uint8Array(view.buffer));
};

test('NeedSubBars is answered only for the sub-interval asked for, and not once the replay has moved on', async (t) => {
  const { chart, frame, errors } = await scripted(t);
  const asked = [];
  let answer;
  const subBars = (from, to, ms) => {
    asked.push([from, to, ms]);
    return new Promise((resolve) => { answer = resolve; });
  };
  chart.replay.start({ at: T0, subInterval: '5m', subBars });
  await frame();
  // Another interval than the replay's: not this replay's question.
  await frame(needSubBars(T1, T1 + HOUR, 60_000));
  assert.deepEqual(asked, []);
  await frame(needSubBars(T1, T1 + HOUR, 300_000));
  assert.deepEqual(asked, [[T1, T1 + HOUR, 300_000]]);
  // The replay stops before the sub-bars come: they are dropped.
  chart.replay.stop();
  await frame();
  answer([{ ...SUB_BAR[0], time: T1 }]);
  assert.deepEqual((await frame()).map(([tag]) => tag), []);
  // A new replay's question is answered.
  chart.replay.start({ at: T0, subInterval: '5m', subBars });
  await frame();
  await frame(needSubBars(T1, T1 + HOUR, 300_000));
  answer([{ ...SUB_BAR[0], time: T1 }]);
  assert.deepEqual((await frame()).map(([tag]) => tag), [0x47]);
  assert.deepEqual(errors, []);
});

test('mistakes are reported through on("error") and send nothing, and the calls after them still go', async (t) => {
  const { chart, frame, errors } = await scripted(t);
  chart.replay.start({ at: 'yesterday' });
  chart.replay.start({ at: T0, subInterval: '1h' });
  chart.replay.start({ at: T0, subInterval: '2x' });
  chart.replay.start({ at: T0, subBars: 'feed' });
  chart.replay.play({ speed: 0.05 });
  chart.replay.play({ speed: NaN });
  chart.replay.play({ speed: 1001 });
  chart.replay.step(1.5);
  chart.replay.back(-0x80000000);
  chart.replay.seek(undefined);
  const values = chart.values({ count: 65_537 }).then(() => 'resolved', (error) => error.message);
  chart.replay.step(2);
  const sent = await frame();
  assert.deepEqual(sent.map(([tag]) => tag), [0x44]);
  assert.equal(await values, 'nxaiTick: values count 65537 is not a whole number from 0 to 65536');
  assert.deepEqual(
    errors.map((e) => e.message),
    [
      'nxaiTick: replay start "yesterday" is not a time in milliseconds or a Date',
      "nxaiTick: sub-bars of 3600000 ms are not shorter than the chart's bars (3600000 ms)",
      `nxaiTick: subInterval "2x" is not an interval such as '1m' or '5m', nor milliseconds above 0`,
      'nxaiTick: subBars is not a function',
      'nxaiTick: replay speed 0.05 is not a number of steps per second from 0.1 to 1000, or 0',
      'nxaiTick: replay speed NaN is not a number of steps per second from 0.1 to 1000, or 0',
      'nxaiTick: replay speed 1001 is not a number of steps per second from 0.1 to 1000, or 0',
      'nxaiTick: replay step 1.5 is not a whole number from -2147483648 to 2147483647',
      'nxaiTick: replay back -2147483648 is not a whole number from -2147483647 to 2147483647',
      'nxaiTick: replay seek undefined is not a time in milliseconds or a Date',
    ],
  );
});

test('a replay needs bars: without them nothing is sent, since the core would refuse the whole buffer', async (t) => {
  const fake = browser(t);
  let core;
  interceptLoad(t, Engine, (engine) => {
    core = scriptCore(engine);
  });
  const chart = createChart(fake.container, { wasm: stubCore() });
  fake.track(chart);
  const errors = [];
  chart.on('error', (error) => errors.push(error.message));
  chart.replay.start(T0);
  chart.fit();
  await chart.ready;
  await settle();
  fake.refresh();
  assert.deepEqual(errors, ['nxaiTick: a replay needs bars on the chart']);
  assert.deepEqual(commands(join(...core.submits)).map(([tag]) => tag).filter((tag) => tag >= 0x40), []);
});

test('the host owns the clock: an Advance per frame while playing, none once paused or ended', async (t) => {
  const c = clock(t);
  const { chart, frame, fake } = await scripted(t);
  const states = [];
  chart.on('replay', (state) => states.push(state));
  chart.replay.start(T0 + 5 * HOUR);
  chart.replay.play({ speed: 4 });
  await settle();
  c.now += 20;
  let sent = await frame(stateEvent(2, 0, T0 + 5 * HOUR, 4, 5));
  assert.deepEqual(sent.map(([tag]) => tag), [0x40, 0x42, 0x46]);
  assert.equal(new DataView(sent[2][1].buffer, sent[2][1].byteOffset).getFloat64(8, true), 20, 'the time since play');
  assert.deepEqual(states, [{ mode: 'playing', cursor: T0 + 5 * HOUR, index: 5, speed: 4, subBars: false, picking: false }]);
  assert.deepEqual(chart.replay.state, states[0]);
  // One Advance per frame, with the time since the one before; a long gap counts 1000 ms.
  for (const [dt, wanted] of [[16.5, 16.5], [0, 0], [5000, 1000]]) {
    c.now += dt;
    assert.equal(fake.waiting, 1, 'the next frame is asked for');
    sent = await frame();
    assert.deepEqual(sent.map(([tag]) => tag), [0x46]);
    assert.equal(new DataView(sent[0][1].buffer, sent[0][1].byteOffset).getFloat64(8, true), wanted);
  }
  // The core says it ended: no Advance after the frame that reported it, and no frame is asked for.
  c.now += 16;
  sent = await frame(stateEvent(3, 0, T0 + 19 * HOUR, 4, 19));
  assert.deepEqual(sent.map(([tag]) => tag), [0x46]);
  assert.equal(states.at(-1).mode, 'ended');
  // The frame asked for before the news came is the last one, and sends nothing.
  assert.equal(fake.waiting, 1);
  c.now += 16;
  assert.deepEqual(await frame(), []);
  assert.equal(fake.waiting, 0);
  // Playing again from the start of a replay, then paused by the API.
  chart.replay.seek(T0);
  chart.replay.play();
  await settle();
  c.now += 10;
  sent = await frame(stateEvent(2, 0, T0, 4, 0));
  assert.deepEqual(sent.map(([tag]) => tag), [0x45, 0x42, 0x46]);
  assert.equal(new DataView(sent[1][1].buffer, sent[1][1].byteOffset).getFloat64(8, true), 4, 'play() keeps the speed');
  chart.replay.pause();
  sent = await frame(stateEvent(1, 0, T0, 4, 0));
  assert.deepEqual(sent.map(([tag]) => tag), [0x43]);
  assert.equal(fake.waiting, 0);
});

test('while the page is hidden a timer drives the clock', async (t) => {
  const c = clock(t);
  const { chart, frame, fake, core } = await scripted(t);
  chart.replay.start(T0);
  chart.replay.play({ speed: 0 });
  await frame(stateEvent(2, 0, T0, 0, 0));
  document.hidden = true;
  c.now += 250;
  await frame();
  assert.equal(fake.waiting, 0, 'no animation frame while hidden');
  await new Promise((resolve) => setTimeout(resolve, 400));
  const sent = commands(join(...core.submits.splice(0))).map(([tag]) => tag);
  assert.ok(sent.includes(0x46), 'an Advance came from the timer');
  chart.replay.stop();
  await frame(stateEvent(0, 0, 0, 0, -1));
  delete document.hidden;
});

test('values are asked for with the next frame, after the sources’ data, and answered by request id', async (t) => {
  const { chart, frame } = await scripted(t);
  const main = chart.values();
  const ema = chart.addIndicator('ema', { length: 3 });
  const some = ema.values({ from: -5, count: 2 });
  const sent = await frame();
  const queries = sent.filter(([tag]) => tag === 0x1d).map(([, bytes]) => [...new Uint32Array(bytes.slice(8).buffer)]);
  assert.deepEqual(queries, [[1, 0, 0, 65_536], [2, ema.id, 0, 2]]);
  assert.ok(sent.findIndex(([tag]) => tag === 0x15) < sent.findIndex(([tag]) => tag === 0x1d), 'the AddIndicator first');
  const values = (request, source, plots) => {
    const view = new DataView(new ArrayBuffer(24 + 8 * plots.length * plots[0].length));
    view.setUint32(0, request, true);
    view.setUint32(4, source, true);
    view.setUint32(12, plots.length, true);
    view.setUint32(16, plots[0].length, true);
    plots.flat().forEach((value, i) => view.setFloat64(24 + 8 * i, value, true));
    return msg(0x0207, new Uint8Array(view.buffer));
  };
  // Answers in any order; one for a request nobody made is dropped.
  await frame(join(values(9, 0, [[1]]), values(2, ema.id, [[NaN, 7]]), values(1, 0, [[1], [2], [0.5], [1.5], [3]])));
  assert.deepEqual(await some, [[NaN, 7]]);
  assert.deepEqual(await main, [[1], [2], [0.5], [1.5], [3]]);
  // Destroyed, a request that waits is refused.
  const late = chart.values();
  await frame();
  chart.destroy();
  await assert.rejects(late, /destroyed before the values came/);
});

test('the crosshair event reports the bar, then no bar', async (t) => {
  const { chart, frame } = await scripted(t);
  const seen = [];
  chart.on('crosshair', (bar) => seen.push(bar));
  const at = (time, index, pane) => {
    const view = new DataView(new ArrayBuffer(16));
    view.setBigInt64(0, BigInt(time), true);
    view.setInt32(8, index, true);
    view.setUint32(12, pane, true);
    return msg(0x0206, new Uint8Array(view.buffer));
  };
  await frame(join(at(T1, 1, 0), at(T0, 0, 3), at(0, -1, 0xffffffff)));
  assert.deepEqual(seen, [
    { time: T1, index: 1, pane: 0 },
    { time: T0, index: 0, pane: 3 },
    { time: null, index: -1, pane: null },
  ]);
});

// ---- The real core, end to end ----

const BTC = fixture('binance-spot-klines-1h-btcusdt-500.json').map(([time, o, h, l, c, v]) => ({ time, open: +o, high: +h, low: +l, close: +c, volume: +v }));
const FIVE = 300_000;

/** Twelve five-minute bars for each one-hour bar, from its open to its close. */
function fiveMinutes(before, limit) {
  const out = [];
  for (const bar of BTC) {
    for (let k = 0; k < 12; k++) {
      const time = bar.time + k * FIVE;
      if (time >= before) break;
      const a = bar.open + ((bar.close - bar.open) * k) / 12;
      const b = bar.open + ((bar.close - bar.open) * (k + 1)) / 12;
      out.push({ time, open: a, high: Math.max(a, b), low: Math.min(a, b), close: b, volume: bar.volume / 12 });
    }
  }
  return out.slice(-limit);
}

async function real(t, { feed } = {}) {
  const fake = browser(t, { width: 800, height: 400 });
  let engine;
  let submits;
  interceptLoad(t, Engine, (e) => {
    engine = e;
    submits = recordSubmits(e);
  });
  const chart = createChart(fake.container, feed ? { wasm, feed, symbol: 'BTCUSDT', interval: '1h' } : { wasm });
  fake.track(chart);
  const events = [];
  const errors = [];
  chart.on('error', (error) => errors.push(error));
  for (const name of ['replay', 'crosshair', 'alert']) chart.on(name, (value) => events.push([name, value]));
  if (!feed) chart.setData(BTC, { interval: '1h' });
  await chart.ready;
  const step = async () => {
    for (let i = 0; i < 3; i++) {
      await settle();
      fake.refresh();
    }
    await settle();
  };
  await step();
  const take = (name) => {
    const out = events.filter(([n]) => n === name).map(([, value]) => value);
    events.splice(0, events.length, ...events.filter(([n]) => n !== name));
    return out;
  };
  const pointer = (type, x, y, buttons = 0) => fake.wrapper.dispatch(type, { pointerId: 1, pointerType: 'mouse', clientX: x, clientY: y, buttons });
  /** Resolves `promise` while frames run. */
  const answer = async (promise) => {
    await step();
    return promise;
  };
  return { fake, chart, errors, step, take, pointer, answer, engine: () => engine, submits: () => submits };
}

test('on the real core, start, step, back and seek move the cursor, and values stop at it', async (t) => {
  const { chart, step, take, answer, errors } = await real(t);
  const ema = chart.addIndicator('ema', { length: 20 });
  const full = await answer(ema.values());
  const bars = await answer(chart.values());
  assert.equal(full[0].length, 500);
  assert.deepEqual(bars.map((plot) => plot[123]), [BTC[123].open, BTC[123].high, BTC[123].low, BTC[123].close, BTC[123].volume]);

  chart.replay.start({ at: BTC[400].time + 1 });
  await step();
  assert.deepEqual(take('replay'), [{ mode: 'paused', cursor: BTC[400].time, index: 400, speed: 1, subBars: false, picking: false }]);
  // Nothing after the cursor can be read, and what can be read is what a live load gives.
  const shown = await answer(ema.values());
  assert.equal(shown[0].length, 401);
  assert.deepEqual(shown[0], full[0].slice(0, 401));
  assert.deepEqual(await answer(chart.values({ from: 450, count: 10 })), [[], [], [], [], []]);
  assert.deepEqual((await answer(chart.values({ from: 399 })))[3], [BTC[399].close, BTC[400].close]);

  chart.replay.step(2);
  await step();
  chart.replay.back();
  await step();
  chart.replay.seek(BTC[450].time);
  await step();
  chart.replay.seek(0);
  await step();
  assert.deepEqual(take('replay').map((s) => [s.index, s.cursor]), [[402, BTC[402].time], [401, BTC[401].time], [450, BTC[450].time], [0, BTC[0].time]]);
  // Values after a step forward equal those of the live path.
  chart.replay.seek(BTC[300].time);
  chart.replay.step(5);
  await step();
  assert.deepEqual((await answer(ema.values({ from: 300 })))[0], full[0].slice(300, 306));

  chart.replay.stop();
  await step();
  assert.deepEqual(take('replay').map((s) => s.mode), ['paused', 'off']);
  assert.equal((await answer(chart.values()))[0].length, 500);
  assert.deepEqual(errors, []);
});

test('on the real core, play advances by the host’s clock, pauses, and ends at the last bar', async (t) => {
  const c = clock(t);
  const { chart, fake, step, take, errors } = await real(t);
  chart.replay.start(BTC[480].time);
  await step();
  chart.replay.play({ speed: 10 });
  // 100 ms per frame at 10 steps a second: a step per frame.
  for (let i = 0; i < 5; i++) {
    await settle();
    c.now += 100;
    fake.refresh();
  }
  await settle();
  const states = take('replay');
  assert.equal(states[0].mode, 'paused');
  assert.equal(states.at(-1).mode, 'playing');
  assert.equal(states.at(-1).speed, 10);
  const reached = states.at(-1).index;
  assert.ok(reached >= 484 && reached <= 485, `one step per frame: ${reached}`);
  chart.replay.pause();
  c.now += 10_000;
  await step();
  assert.deepEqual(take('replay').map((s) => [s.mode, s.index]), [['paused', reached]]);
  assert.equal(fake.waiting, 0, 'the clock stopped');
  // At 1000 steps a second a second is more than the rest: it ends, paused at the last bar.
  chart.replay.play({ speed: 1000 });
  await settle();
  c.now += 1000;
  fake.refresh();
  await step();
  const end = take('replay').at(-1);
  assert.deepEqual([end.mode, end.index, end.cursor], ['ended', 499, BTC[499].time]);
  assert.equal(fake.waiting, 0);
  assert.deepEqual(errors, []);
});

test('on the real core, play at the end does nothing; a step back leaves the end and play goes on', async (t) => {
  const c = clock(t);
  const { chart, fake, step, take, errors } = await real(t);
  chart.replay.start(BTC[498].time);
  await step();
  chart.replay.step(5);
  await step();
  assert.equal(take('replay').at(-1).mode, 'ended');
  chart.replay.play({ speed: 10 });
  assert.equal(chart.replay.state.mode, 'ended', 'play at the end is not sent');
  c.now += 500;
  await step();
  assert.deepEqual(take('replay'), [], 'the core was not asked to play');
  assert.equal(fake.waiting, 0, 'no clock runs');
  chart.replay.back();
  assert.equal(chart.replay.state.mode, 'paused', 'a step back leaves the end at once');
  chart.replay.play({ speed: 10 });
  assert.deepEqual([chart.replay.state.mode, chart.replay.state.speed], ['playing', 10], 'mode and speed change at once');
  await step();
  assert.equal(take('replay').at(-1).mode, 'playing');
  chart.replay.pause();
  assert.equal(chart.replay.state.mode, 'paused');
  chart.replay.stop();
  assert.deepEqual([chart.replay.state.mode, chart.replay.state.cursor], ['off', null]);
  chart.replay.start(BTC[100].time);
  assert.deepEqual([chart.replay.state.mode, chart.replay.state.cursor], ['paused', BTC[100].time], 'a start sets the cursor to its time');
  await step();
  assert.deepEqual(errors, []);
});

test('values on a chart without bars are five empty plots; with no replay module to answer, values rejects', async (t) => {
  const fake = browser(t);
  interceptLoad(t, Engine, (engine) => scriptCore(engine));
  const chart = createChart(fake.container, { wasm: stubCore() });
  fake.track(chart);
  await chart.ready;
  const empty = chart.values();
  await settle();
  chart.redraw();
  assert.deepEqual(await empty, [[], [], [], [], []]);
  // Where the replay module is not there to answer, values rejects instead of waiting for ever.
  const gone = createChart(fake.container, { wasm: stubCore() });
  fake.track(gone);
  await gone.ready;
  gone.setData(BARS, { interval: '1h' });
  gone.destroy();
  await assert.rejects(gone.values(), /the chart was destroyed before the values came/);
});

test('on the real core, picking starts a replay at the bar under the pointer, and the crosshair never passes the cursor', async (t) => {
  const { chart, step, take, pointer, errors } = await real(t);
  pointer('pointermove', 300, 200);
  await step();
  const [under] = take('crosshair');
  assert.equal(under.pane, 0);
  assert.equal(under.time, BTC[under.index].time);
  pointer('pointerleave', 300, 200);
  await step();
  assert.deepEqual(take('crosshair'), [{ time: null, index: -1, pane: null }]);

  chart.replay.pick();
  await step();
  assert.deepEqual(take('replay'), [{ mode: 'off', cursor: null, index: -1, speed: 1, subBars: false, picking: true }]);
  pointer('pointermove', 300, 200);
  pointer('pointerdown', 300, 200, 1);
  pointer('pointerup', 300, 200);
  await step();
  const started = take('replay').at(-1);
  assert.deepEqual(started, { mode: 'paused', cursor: BTC[under.index].time, index: under.index, speed: 1, subBars: false, picking: false });
  // Right of the cursor the crosshair stays on the cursor's bar.
  pointer('pointermove', 600, 200);
  await step();
  const right = take('crosshair').at(-1);
  assert.ok(right.index <= under.index, `${right.index} ≤ ${under.index}`);
  assert.deepEqual(errors, []);
});

test('on the real core, a step forward is live data: an alert fires, flagged as replayed', async (t) => {
  const { chart, step, take, errors } = await real(t);
  // A level the close crosses between two bars, and a start before it.
  let k = 420;
  while (Math.abs(BTC[k + 1].close - BTC[k].close) < 50) k++;
  const level = (BTC[k].close + BTC[k + 1].close) / 2;
  const line = chart.drawings.add('horizontal_line', [{ time: BTC[k].time, price: level }]);
  line.setAlert({ repeat: 'every' });
  // A start is a load: the first price after it only learns the side.
  chart.replay.start(BTC[k - 1].time);
  await step();
  chart.replay.step();
  await step();
  assert.deepEqual(take('alert'), [], 'nothing fires on a load or on the price that learns the side');
  chart.replay.step();
  await step();
  const fired = take('alert');
  assert.ok(fired.length >= 1);
  assert.deepEqual(fired.map((a) => [a.time, a.replayed]), fired.map(() => [BTC[k + 1].time, true]));
  assert.deepEqual(errors, []);
});

test('on the real core, NeedSubBars is answered from the chart’s feed, and a bar forms from its sub-bars', async (t) => {
  const calls = [];
  const feed = {
    resolveSymbol: async () => ({ name: 'BTCUSDT', baseIntervals: ['1h', '5m'], pricePrecision: 2 }),
    getBars: async (request) => {
      calls.push({ interval: request.interval, before: request.before, limit: request.limit });
      if (request.interval === '1h') return { bars: BTC.filter((b) => request.before === undefined || b.time < request.before).slice(-request.limit), noMore: true };
      return { bars: fiveMinutes(request.before, request.limit), noMore: false };
    },
    subscribe: () => () => undefined,
  };
  const { chart, step, take, submits, errors } = await real(t, { feed });
  await step();
  chart.replay.start({ at: BTC[400].time, subInterval: '5m' });
  await step();
  await step();
  const asked = calls.filter((call) => call.interval === '5m');
  assert.ok(asked.length >= 1, 'the feed was asked for five-minute bars');
  assert.ok(asked.every((call) => call.limit <= 1000));
  const sent = commands(join(...submits())).filter(([tag]) => tag === 0x47);
  assert.ok(sent.length >= 1, 'SetSubBars went to the core');
  const view = new DataView(sent[0][1].buffer, sent[0][1].byteOffset);
  assert.equal(Number(view.getBigInt64(16, true)), FIVE);
  assert.equal(Number(view.getBigInt64(24, true)), BTC[401].time, 'from the next bar on');
  const first = take('replay').at(-1);
  assert.deepEqual([first.mode, first.subBars, first.index], ['paused', true, 400]);
  // Bar 401 now takes twelve steps; after two it is forming, its cursor a sub-bar's time.
  chart.replay.step();
  await step();
  chart.replay.step();
  await step();
  const forming = take('replay').at(-1);
  assert.deepEqual([forming.index, forming.cursor], [401, BTC[401].time + FIVE]);
  const [open, high, low, close] = (await (async () => {
    const values = chart.values({ from: 401 });
    await step();
    return values;
  })()).map((plot) => plot[0]);
  const subs = fiveMinutes(BTC[401].time + 2 * FIVE, 2);
  assert.deepEqual([open, high, low, close], [subs[0].open, Math.max(subs[0].high, subs[1].high), Math.min(subs[0].low, subs[1].low), subs[1].close]);
  // Ten more steps: the bar as the history has it.
  chart.replay.step(10);
  await step();
  const whole = await (async () => {
    const values = chart.values({ from: 401 });
    await step();
    return values;
  })();
  assert.deepEqual(whole.map((plot) => plot[0]), [BTC[401].open, BTC[401].high, BTC[401].low, BTC[401].close, BTC[401].volume]);
  assert.deepEqual(errors, []);
});

test('on the real core, a chart without a feed takes sub-bars from subBars, and without either a bar appears whole', async (t) => {
  const { chart, step, take, errors } = await real(t);
  const asked = [];
  chart.replay.start({
    at: BTC[400].time,
    subInterval: '5m',
    subBars: async (from, to, ms) => {
      asked.push([from, to, ms]);
      return fiveMinutes(to, 100_000).filter((bar) => bar.time >= from);
    },
  });
  await step();
  await step();
  assert.equal(asked.length, 1);
  assert.deepEqual([asked[0][0], asked[0][2]], [BTC[401].time, FIVE]);
  chart.replay.step(2);
  await step();
  assert.equal(take('replay').at(-1).cursor, BTC[401].time + FIVE);
  // Sub-bars asked for with no feed and no subBars: no answer, so a step is a whole bar.
  chart.replay.start({ at: BTC[300].time, subInterval: '15m' });
  await step();
  chart.replay.step();
  await step();
  const state = take('replay').at(-1);
  assert.deepEqual([state.subBars, state.index, state.cursor], [true, 301, BTC[301].time]);
  chart.replay.step();
  await step();
  assert.equal(take('replay').at(-1).index, 302);
  assert.deepEqual(errors, []);
});

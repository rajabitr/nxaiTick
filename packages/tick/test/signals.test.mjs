// Signals, alerts and pattern detection (M5) on the host side: the writers of the commands
// 0x0030 to 0x0035 and the readers of the events 0x0220 to 0x0222 against the byte examples
// of the specification, `chart.signals`, `chart.detect` and alerts on a scripted core, and the
// real core in dist/ end to end. Also the host-side fixes of the drawings found while writing
// the M4 guides: ids after an import, `update` by tool, `toStyle`, the dead arrow keys.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { readFileSync } from 'node:fs';
import { Engine, createChart, readEvents } from '../dist/index.js';
import * as dp from '../dist/drawing-protocol.js';
import * as sp from '../dist/signal-protocol.js';
import { toStyle } from '../dist/drawings.js';
import { signalsOf, templatesOf } from '../dist/signals.js';
import { Detector, detectRunLength, writeDetectRun } from '../dist/detect.js';
import { decodeCommands, fakeBrowser, interceptLoad, join, msg, recordSubmits, scriptCore, stubCore } from './helpers.mjs';
import { fixture, flush } from './fakes.mjs';

const wasm = await readFile(new URL('../dist/nxt.wasm', import.meta.url));
const detectWasm = await readFile(new URL('../dist/nxt-detect.wasm', import.meta.url));
const SPEC = readFileSync(new URL('../../../docs/reference/protocol.md', import.meta.url), 'utf8');
const DETECT_SPEC = readFileSync(new URL('../../../docs/reference/detect-protocol.md', import.meta.url), 'utf8');

/** Every byte example of the specification under `heading`, as bytes. */
function example(heading, n = 0, spec = SPEC) {
  const found = [];
  let current = '';
  let bytes;
  let other = false;
  for (const line of spec.split('\n')) {
    if (bytes) {
      if (line === '```') {
        if (current === heading) found.push(Uint8Array.from(bytes));
        bytes = undefined;
      } else for (const token of line.split('   ')[0].split(/\s+/).filter(Boolean)) bytes.push(parseInt(token, 16));
    } else if (other) {
      if (line === '```') other = false;
    } else if (line === '```') bytes = [];
    else if (line.startsWith('```')) other = true;
    else if (line.startsWith('#')) current = line.replace(/^#+/, '').trim();
  }
  assert.ok(found[n], `the specification has example ${n} under ${heading}`);
  return found[n];
}

/** What a writer writes into a buffer of `len` bytes filled with 0xEE, so that a byte it misses shows. */
function written(len, write, offset = 0) {
  const bytes = new Uint8Array(offset + len + 8).fill(0xee);
  assert.equal(write(new DataView(bytes.buffer), offset), len, 'the writer returns what it wrote');
  assert.ok(bytes.subarray(0, offset).every((b) => b === 0xee), 'nothing before');
  assert.ok(bytes.subarray(offset + len).every((b) => b === 0xee), 'nothing after');
  return bytes.subarray(offset, offset + len);
}

const T0 = 1_767_225_600_000;
const T1 = 1_767_229_200_000;
const utf8 = (text) => new TextEncoder().encode(text);
const u32s = (...values) => new Uint8Array(new Uint32Array(values).buffer);

const BREAKOUT_MAP = [{ tool: 10, flags: 0, direction: 0, anchors: [{ point: 0, source: 0, offset: 0 }, { point: 1, source: 1, offset: 0 }], properties: [[1, 0xf59e0bff]] }];
const B1 = {
  id: 1,
  direction: 1,
  points: [{ time: T0, price: 100 }, { time: T1, price: 102 }],
  entry: 101.5,
  stop: 99,
  targets: [105],
  type: utf8('breakout'),
  label: utf8('B1'),
};

const WRITERS = [
  ['`0x0030` SetSignalMap', () => sp.setSignalMapLength(utf8('breakout'), BREAKOUT_MAP), (v, o) => sp.writeSetSignalMap(v, o, utf8('breakout'), BREAKOUT_MAP)],
  ['`0x0031` SetSignals', () => sp.setSignalsLength([B1]), (v, o) => sp.writeSetSignals(v, o, sp.SIGNALS_REPLACE, [B1])],
  ['`0x0032` ClearSignals', () => sp.clearSignalsLength(utf8('breakout')), (v, o) => sp.writeClearSignals(v, o, sp.CLEAR_TYPE, 0, utf8('breakout'))],
  ['`0x0033` SetAlert', () => sp.setAlertLength(0), (v, o) => sp.writeSetAlert(v, o, 3, 9, 0, 1, 0, new Uint8Array(0))],
  ['`0x0034` RemoveAlert', () => sp.REMOVE_ALERT_LEN, (v, o) => sp.writeRemoveAlert(v, o, 3)],
  ['`0x0035` Detect', () => sp.DETECT_LEN, (v, o) => sp.writeDetect(v, o, 5, 0x1f, T0, 1_767_312_000_000, 0.5)],
];

test('every signal, alert and Detect example of the specification is what the writers write, at any offset', () => {
  for (const [heading, len, write] of WRITERS) {
    for (const offset of [0, 8, 13]) assert.deepEqual([...written(len(), write, offset)], [...example(heading)], `${heading} at ${offset}`);
  }
});

test('the limits and codes of the host are those of the specification', () => {
  assert.match(SPEC, /up to 16 `points`.*up to 8 `targets`.*a `label` \(at most 256 bytes\)/);
  assert.match(SPEC, /at most 10,000 signals and 256 types/);
  assert.match(SPEC, /\| 4 \| `template_count` \| u32 \| At most 32 \|/);
  assert.deepEqual([sp.MAX_POINTS, sp.MAX_TARGETS, sp.MAX_LABEL, sp.MAX_SIGNALS, sp.MAX_TEMPLATES, sp.MAX_TYPE], [16, 8, 256, 10_000, 32, 64]);
  assert.deepEqual([sp.SOURCE_ENTRY, sp.SOURCE_STOP, sp.SOURCE_TARGET, sp.LEVELS_PRESET], [0x100, 0x101, 0x200, 0xffffffff]);
  assert.match(SPEC, /`0x100` entry; `0x101` stop; `0x200 \+ k`/);
});

test('a template with levels, a text and several anchors is laid out as the specification says', () => {
  const template = { tool: 50, flags: 1, direction: 2, anchors: [{ point: 3, source: 0x203, offset: -2 }], properties: [[11, 'x'], [5, 0x112233ff]] };
  const len = sp.setSignalMapLength(utf8('t'), [template, { ...template, tool: sp.LEVELS_PRESET, properties: [] }]);
  const bytes = written(len, (v, o) => sp.writeSetSignalMap(v, o, utf8('t'), [template, { ...template, tool: sp.LEVELS_PRESET, properties: [] }]));
  const [command] = decodeCommands(bytes);
  assert.equal(command.type, 't');
  assert.deepEqual(command.templates.map((t) => [t.tool, t.templateFlags, t.direction, t.propertiesLen, t.reserved, t.anchors]), [
    [50, 1, 2, dp.propertyListLength(template.properties), 0, [[3, 0x203, -2, 0]]],
    [0xffffffff, 1, 2, 8, 0, [[3, 0x203, -2, 0]]],
  ]);
  assert.deepEqual(command.templates[0].blocks, [[5, 'x']]);
});

test('a template names the pane of its drawing: the bytes at offset 20, 0 when it names none', () => {
  const [main, other, byHandle] = templatesOf([
    { tool: 'trend_line', anchors: [0, 1] },
    { tool: 'horizontal_line', anchors: [0], pane: 3 },
    { preset: 'levels', pane: { pane: 2 } },
  ]);
  assert.equal(main.pane, undefined);
  assert.deepEqual([other.pane, byHandle.pane], [3, 2]);
  const templates = [main, other, byHandle];
  const bytes = written(sp.setSignalMapLength(utf8('t'), templates), (v, o) => sp.writeSetSignalMap(v, o, utf8('t'), templates));
  // `reserved` is the field of the decoder helper at offset 20 of a template: the pane.
  assert.deepEqual(decodeCommands(bytes)[0].templates.map((t) => t.reserved), [0, 3, 2]);
  // The bytes of a template with no pane are the specification's example.
  const plain = written(sp.setSignalMapLength(utf8('breakout'), BREAKOUT_MAP), (v, o) => sp.writeSetSignalMap(v, o, utf8('breakout'), BREAKOUT_MAP));
  assert.deepEqual([...plain], [...example('`0x0030` SetSignalMap')]);
  for (const bad of [-1, 1.5, 0xffffffff, 'main', { pane: undefined }]) {
    assert.throws(() => templatesOf([{ tool: 'trend_line', anchors: [0, 1], pane: bad }]), /pane/, String(bad));
  }
  assert.match(SPEC, /\| 20 \| `pane` \| u32 \|/);
});

// ---- Readers ----

/** Reads the events in `bytes` through `readEvents` and `readSignalEvent`, and returns what was reported. */
function signalEvents(bytes) {
  const seen = [];
  const sink = {
    alert: (fired) => seen.push(['alert', fired]),
    detected: (request, candidates) => seen.push(['detected', request, candidates]),
    clicked: (id) => seen.push(['clicked', id]),
  };
  const memory = new Uint8Array(bytes.length + 16);
  memory.set(bytes, 8);
  readEvents(memory.buffer, 8, bytes.length, {
    cursor: () => assert.fail('no cursor'),
    measureText: () => assert.fail('no measurement'),
    other: (tag, view, payload, payloadLen, at) => assert.ok(sp.readSignalEvent(tag, view, payload, payloadLen, at, sink)),
  });
  return seen;
}

const LEVEL_RECORD = { id: 0, tool: 13, pane: 0, flags: 0, z: 0, anchors: [{ time: T0, price: 105.25 }], properties: [] };

test('every signal event example of the specification is read as it says', () => {
  assert.deepEqual(signalEvents(example('`0x0220` AlertFired')), [
    ['alert', { alertId: 3, drawingId: 9, time: T1, price: 105.5, linePrice: 105.25, direction: 1, replayed: false, label: '' }],
  ]);
  assert.deepEqual(signalEvents(example('`0x0221` Detected')), [
    ['detected', 5, [{ score: 0.75, kind: 16, pivots: [T0, T1], label: 'resistance', record: LEVEL_RECORD }]],
  ]);
  assert.deepEqual(signalEvents(example('`0x0222` SignalClicked')), [['clicked', 1]]);
});

/** A Detected of `candidates`, each `[score, kind, pivots, label, record bytes]`. */
function detected(request, candidates) {
  const parts = [u32s(request, candidates.length)];
  for (const [score, kind, pivots, label, record] of candidates) {
    const text = utf8(label);
    const head = new DataView(new ArrayBuffer(24));
    head.setFloat64(0, score, true);
    head.setUint32(8, kind, true);
    head.setUint32(12, pivots.length, true);
    head.setUint32(16, text.length, true);
    head.setUint32(20, record.length, true);
    parts.push(new Uint8Array(head.buffer), new Uint8Array(new BigInt64Array(pivots.map(BigInt)).buffer), text, new Uint8Array((8 - (text.length % 8)) % 8), record);
  }
  return msg(0x0221, join(...parts));
}

/** The payload of an AddDrawing of `record`, as a candidate carries it. */
const recordBytes = (record) => written(dp.addDrawingLength(record), (v, o) => dp.writeAddDrawing(v, o, record)).slice(8);

test('a Detected of several candidates, a long label and a labelled alert are read; none is the same as the empty list', () => {
  const channel = { id: 0, tool: 20, pane: 0, flags: 0, z: 0, anchors: [{ time: T0, price: 1 }, { time: T1, price: 2 }, { time: T0, price: 0.5 }], properties: [] };
  const label = 'ascending channel ünïcode';
  assert.deepEqual(signalEvents(detected(7, [[1, 2, [T0, T1, T0 + 1], label, recordBytes(channel)], [0, 1, [], '', recordBytes({ ...channel, tool: 10, anchors: channel.anchors.slice(0, 2) })]])), [
    [
      'detected',
      7,
      [
        { score: 1, kind: 2, pivots: [T0, T1, T0 + 1], label, record: channel },
        { score: 0, kind: 1, pivots: [], label: '', record: { ...channel, tool: 10, anchors: channel.anchors.slice(0, 2) } },
      ],
    ],
  ]);
  assert.deepEqual(signalEvents(detected(8, [])), [['detected', 8, []]]);
  const fired = new DataView(new ArrayBuffer(48));
  fired.setUint32(0, 4, true);
  fired.setUint32(4, 0x80000001, true);
  fired.setBigInt64(8, -1n, true);
  fired.setFloat64(16, -2.5, true);
  fired.setFloat64(24, -2, true);
  fired.setUint32(32, 2, true);
  fired.setUint32(36, 3, true);
  new Uint8Array(fired.buffer).set(utf8('TP1'), 40);
  assert.deepEqual(signalEvents(msg(0x0220, new Uint8Array(fired.buffer))), [
    ['alert', { alertId: 4, drawingId: 0x80000001, time: -1, price: -2.5, linePrice: -2, direction: 2, replayed: false, label: 'TP1' }],
  ]);
  // Bytes 32 to 35 are one u32: the direction in the low byte, the flags above it; bit 0 is replayed.
  fired.setUint32(32, 0x101, true);
  assert.deepEqual(signalEvents(msg(0x0220, new Uint8Array(fired.buffer))), [
    ['alert', { alertId: 4, drawingId: 0x80000001, time: -1, price: -2.5, linePrice: -2, direction: 1, replayed: true, label: 'TP1' }],
  ]);
});

const BAD = { message: /^nxaiTick: malformed events at offset 0 \(bad payload\)$/ };

test('a signal event that breaks a rule is a bad payload', () => {
  const alert = (change) => {
    const bytes = example('`0x0220` AlertFired').slice();
    change(new DataView(bytes.buffer, 8));
    return bytes;
  };
  const record = recordBytes({ ...LEVEL_RECORD });
  const withId = record.slice();
  new DataView(withId.buffer).setUint32(0, 5, true);
  const cases = [
    ['a click on signal 0', msg(0x0222, u32s(0, 0))],
    ['a click with a reserved field', msg(0x0222, u32s(1, 1))],
    ['a click of 16 bytes', msg(0x0222, u32s(1, 0, 0, 0))],
    ['an alert of direction 0', alert((v) => v.setUint32(32, 0, true))],
    ['an alert of direction 3', alert((v) => v.setUint32(32, 3, true))],
    ['an alert of direction 0 replayed', alert((v) => v.setUint32(32, 0x100, true))],
    ['an alert with flag bit 1', alert((v) => v.setUint32(32, 0x201, true))],
    ['an alert with flag bit 23', alert((v) => v.setUint32(32, 0x80000001, true))],
    ['an alert whose label runs past it', alert((v) => v.setUint32(36, 1, true))],
    ['an alert of 32 bytes', msg(0x0220, new Uint8Array(32))],
    ['a candidate of score 1.5', detected(1, [[1.5, 16, [], '', record]])],
    ['a candidate of score NaN', detected(1, [[NaN, 16, [], '', record]])],
    ['a candidate of kind 3', detected(1, [[0.5, 3, [], '', record]])],
    ['a candidate of kind 32', detected(1, [[0.5, 32, [], '', record]])],
    ['a candidate record with an id', detected(1, [[0.5, 16, [], '', withId]])],
    ['a candidate record cut short', detected(1, [[0.5, 16, [], '', record.slice(0, 24)]])],
    ['a candidate label that is not UTF-8', detected(1, [[0.5, 16, [], '\u0000', record]]).map((b, i, all) => (i === 8 + 8 + 24 ? 0xc0 : b))],
    ['a count above the candidates', (() => {
      const bytes = detected(1, [[0.5, 16, [], '', record]]);
      new DataView(bytes.buffer).setUint32(12, 2, true);
      return bytes;
    })()],
    ['bytes after the last candidate', msg(0x0221, join(detected(1, [[0.5, 16, [], '', record]]).subarray(8), new Uint8Array(8)))],
  ];
  for (const [what, bytes] of cases) assert.throws(() => signalEvents(bytes), BAD, what);
});

test('a tag that is not a signal event is left to the caller', () => {
  const view = new DataView(new ArrayBuffer(16));
  for (const tag of [0x0216, 0x021f, 0x0223]) assert.equal(sp.readSignalEvent(tag, view, 8, 8, 0, {}), false);
});

// ---- The API → the wire ----

test('templates and signals of the API are the wire values of the specification', () => {
  assert.deepEqual(templatesOf([{ tool: 'trend_line', anchors: [0, 1], style: { lineColor: '#f59e0b' } }]), BREAKOUT_MAP);
  assert.deepEqual(
    templatesOf([
      { preset: 'levels' },
      { preset: 'levels', anchors: [{ point: 1, offset: -3 }, { point: 2, offset: 40 }], direction: 'short', style: { stopColor: '#ef4444' } },
      { tool: 'text', anchors: [{ point: 2, price: 'target8', offset: 1 }], labelText: true, direction: 'long' },
      { tool: 70, anchors: [{ price: 'entry' }, { price: 'stop' }, { point: 4, price: 15 }, {}] },
    ]),
    [
      { tool: 0xffffffff, flags: 0, direction: 0, anchors: [{ point: 0, source: 0, offset: 0 }, { point: 0, source: 0, offset: 20 }], properties: [] },
      { tool: 0xffffffff, flags: 0, direction: 2, anchors: [{ point: 1, source: 1, offset: -3 }, { point: 2, source: 2, offset: 40 }], properties: [[19, 0xef4444ff]] },
      { tool: 50, flags: 1, direction: 1, anchors: [{ point: 2, source: 0x207, offset: 1 }], properties: [] },
      {
        tool: 70,
        flags: 0,
        direction: 0,
        anchors: [{ point: 0, source: 0x100, offset: 0 }, { point: 1, source: 0x101, offset: 0 }, { point: 4, source: 15, offset: 0 }, { point: 3, source: 3, offset: 0 }],
        properties: [],
      },
    ],
  );
  const [wire] = signalsOf([{ id: 1, type: 'breakout', direction: 'long', points: [{ time: T0, price: 100 }, { time: T1, price: 102 }], entry: 101.5, stop: 99, targets: [105], label: 'B1' }]);
  assert.deepEqual(wire, B1);
  const [bare] = signalsOf([{ id: 0xffffffff, type: 'x', points: [] }]);
  assert.deepEqual(bare, { id: 0xffffffff, direction: 0, points: [], entry: undefined, stop: undefined, targets: [], type: utf8('x'), label: new Uint8Array(0) });
  // A level that is absent is all zero bits, and its flag is clear.
  const [command] = decodeCommands(written(sp.setSignalsLength([bare]), (v, o) => sp.writeSetSignals(v, o, 1, [bare])));
  assert.deepEqual([command.mode, command.signals[0].signalFlags, command.signals[0].entry, command.signals[0].stop], [1, 0, 0, 0]);
  assert.equal(Object.is(command.signals[0].entry, 0), true);
});

// ---- On a scripted core ----

/** Lets dynamic imports and promise callbacks run. */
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

async function scripted(t, options = {}) {
  const fake = browser(t);
  let core;
  interceptLoad(t, Engine, (engine) => {
    core = scriptCore(engine);
  });
  const chart = createChart(fake.container, { wasm: stubCore(), detectWasm, ...options });
  const errors = [];
  chart.on('error', (error) => errors.push(error));
  await chart.ready;
  fake.track(chart);
  const sent = () => core.submits.splice(0).flatMap(decodeCommands);
  sent();
  const frame = async () => {
    await settle();
    fake.refresh();
    await settle();
    return sent().filter((command) => command.name !== 'Invalidate');
  };
  const bytes = async () => {
    await settle();
    chart.redraw();
    return join(...core.submits.splice(0));
  };
  return { fake, core, chart, errors, sent, frame, bytes };
}

/** Whether `wanted` is somewhere in `bytes`. */
const contains = (bytes, wanted) => bytes.some((_, i) => wanted.every((b, k) => bytes[i + k] === b));

test('chart.signals, setAlert and removeAlert send the examples of the specification; detect sends nothing to the core', async (t) => {
  const { chart, bytes, errors } = await scripted(t);
  chart.signals.setMap('breakout', [{ tool: 'trend_line', anchors: [0, 1], style: { lineColor: '#f59e0b' } }]);
  chart.signals.set([{ id: 1, type: 'breakout', direction: 'long', points: [{ time: T0, price: 100 }, { time: T1, price: 102 }], entry: 101.5, stop: 99, targets: [105], label: 'B1' }]);
  chart.signals.clear({ type: 'breakout' });
  assert.equal(chart.drawings.get(9).setAlert({ when: 'cross-up', repeat: 'once', id: 3 }), 3);
  chart.drawings.removeAlert(3);
  const found = chart.detect({ from: T0, to: 1_767_312_000_000, sensitivity: 0.5 });
  const sent = await bytes();
  for (const heading of ['`0x0030` SetSignalMap', '`0x0031` SetSignals', '`0x0032` ClearSignals', '`0x0033` SetAlert', '`0x0034` RemoveAlert']) {
    assert.ok(contains(sent, example(heading)), heading);
  }
  // The detector is nxt-detect.wasm: the chart core gets no Detect, and a chart without bars has no candidates.
  assert.ok(!contains(sent, example('`0x0035` Detect').subarray(0, 8)), 'no Detect');
  assert.deepEqual(await found, []);
  assert.deepEqual(errors, []);
});

test('every method sends its command in the order of the calls, with names mapped to the wire', async (t) => {
  const { chart, frame, errors } = await scripted(t);
  const line = chart.drawings.add('horizontal_line', [{ time: T0, price: 1 }]);
  chart.signals.setMap({
    a: [{ preset: 'levels', direction: 'long' }],
    b: [],
  });
  chart.signals.set([{ id: 2, type: 'a', direction: 'short', points: [{ time: T0 + 0.4, price: 1 }], targets: [1, 2, 3, 4, 5, 6, 7, 8] }], { merge: true });
  chart.signals.clear();
  chart.signals.clear({ id: 2 });
  assert.equal(line.setAlert(), 1);
  assert.equal(line.setAlert({ when: 'cross-down', repeat: 'every', edge: 2, label: 'down' }), 2);
  assert.equal(line.setAlert({ id: 10, repeat: 'once-per-bar' }), 10);
  assert.equal(line.setAlert({ when: 'cross' }), 11, 'alert ids go on from the highest given');
  chart.drawings.removeAlert('all');
  const commands = (await frame()).map(({ len, ...rest }) => rest);
  assert.deepEqual(errors, []);
  assert.deepEqual(commands.map((c) => c.name), ['AddDrawing', 'SetSignalMap', 'SetSignalMap', 'SetSignals', 'ClearSignals', 'ClearSignals', 'SetAlert', 'SetAlert', 'SetAlert', 'SetAlert', 'RemoveAlert']);
  const [, a, b, set, all, one, ...rest] = commands;
  assert.deepEqual([a.type, a.templates.map((t) => [t.tool, t.direction, t.anchors])], ['a', [[0xffffffff, 1, [[0, 0, 0, 0], [0, 0, 20, 0]]]]]);
  assert.deepEqual([b.type, b.templates], ['b', []]);
  assert.equal(set.mode, 1);
  assert.deepEqual(set.signals[0].points, [[T0, 1]], 'times are rounded to milliseconds');
  assert.deepEqual([set.signals[0].direction, set.signals[0].targets.length, set.signals[0].label], [2, 8, '']);
  assert.deepEqual([all.scope, all.id, all.type, one.scope, one.id, one.type], [0, 0, '', 1, 2, '']);
  assert.deepEqual(rest.slice(0, 4).map((c) => [c.alert, c.drawing, c.edge, c.condition, c.repeat, c.label]), [
    [1, line.id, 0, 3, 0, ''],
    [2, line.id, 2, 2, 2, 'down'],
    [10, line.id, 0, 3, 1, ''],
    [11, line.id, 0, 3, 0, ''],
  ]);
  assert.deepEqual([rest[4].alert, rest[4].reserved], [0xffffffff, 0]);
});

test('a mistake is reported through on("error") before anything is sent, and the calls after it still go', async (t) => {
  const { chart, frame, errors } = await scripted(t);
  const point = { time: T0, price: 1 };
  const signal = (change) => ({ id: 1, type: 'x', points: [point], ...change });
  const calls = [
    [() => chart.signals.setMap('', []), /signal type "" is not a string of 1 to 64 bytes/],
    [() => chart.signals.setMap('x'.repeat(65), []), /signal type/],
    [() => chart.signals.setMap('x', Array(33).fill({ preset: 'levels' })), /the templates is not a list of at most 32/],
    [() => chart.signals.setMap('x', [{ tool: 'lasso', anchors: [] }]), /there is no drawing tool "lasso"/],
    [() => chart.signals.setMap('x', [{ preset: 'bands' }]), /preset "bands"; the presets are levels/],
    [() => chart.signals.setMap('x', [{ tool: 'ray', anchors: [16] }]), /template 0 anchor 0 point 16 is not a whole number from 0 to 15/],
    [() => chart.signals.setMap('x', [{ tool: 'ray', anchors: [{ price: 'target9' }] }]), /price "target9" is not 'entry', 'stop'/],
    [() => chart.signals.setMap('x', [{ tool: 'ray', anchors: [{ offset: 0.5 }] }]), /offset 0.5 is not a whole number/],
    [() => chart.signals.setMap('x', [{ tool: 'ray', anchors: Array(17).fill(0) }]), /the anchors is not a list of at most 16/],
    [() => chart.signals.setMap('x', [{ tool: 'ray', anchors: [0, 1], direction: 'up' }]), /direction "up" is not one of any, long, short/],
    [() => chart.signals.setMap('x', [{ tool: 'ray', anchors: [0, 1], style: { lineWidth: 0 } }]), /lineWidth 0/],
    [() => chart.signals.set(Array(10_001).fill(signal({}))), /the signals is not a list of at most 10000/],
    [() => chart.signals.set([signal({ id: 0 })]), /signal 0 id 0 is not a whole number from 1 to 4294967295/],
    [() => chart.signals.set([signal({ type: '' })]), /signal 0 type/],
    [() => chart.signals.set([signal({ points: Array(17).fill(point) })]), /the points is not a list of at most 16/],
    [() => chart.signals.set([signal({ points: [{ time: '1', price: 1 }] })]), /point 0 has time "1", not milliseconds/],
    [() => chart.signals.set([signal({ points: [{ time: T0, price: Infinity }] })]), /point 0 price Infinity is not a finite number/],
    [() => chart.signals.set([signal({ targets: Array(9).fill(1) })]), /the targets is not a list of at most 8/],
    [() => chart.signals.set([signal({ entry: NaN })]), /entry NaN is not a finite number/],
    [() => chart.signals.set([signal({ label: 'é'.repeat(129) })]), /label .* is not a string of 0 to 256 bytes/],
    [() => chart.signals.clear({ id: 1, type: 'x' }), /takes an id or a type, not both/],
    [() => chart.signals.clear({ id: -1 }), /signal id -1/],
    [() => chart.drawings.get(1).setAlert({ when: 'touch' }), /alert when "touch" is not one of cross-up, cross-down, cross/],
    [() => chart.drawings.get(1).setAlert({ repeat: 'twice' }), /alert repeat "twice"/],
    [() => chart.drawings.get(1).setAlert({ edge: 3 }), /alert edge 3 is not a whole number from 0 to 2/],
    [() => chart.drawings.get(1).setAlert({ id: 0xffffffff }), /alert id 4294967295 is not a whole number from 1 to 4294967294/],
    [() => chart.drawings.get(1).setAlert({ label: 'x'.repeat(257) }), /alert label/],
    [() => chart.drawings.get(0).setAlert(), /drawing id 0/],
    [() => chart.drawings.removeAlert(0), /alert id 0/],
    [() => chart.drawings.add('trend_line', [point, point], { arrowStart: true }), /there is no drawing property "arrowStart"/],
  ];
  for (const [call] of calls) call();
  chart.signals.clear(); // still sent
  const refused = [
    chart.detect({ kinds: [] }),
    chart.detect({ kinds: ['wedge'] }),
    chart.detect({ from: 1.5 }),
    chart.detect({ from: T1, to: T0 }),
    chart.detect({ sensitivity: 2 }),
  ];
  const reasons = await Promise.all(refused.map((promise) => promise.then(() => assert.fail('resolved'), (error) => error.message)));
  const commands = await frame();
  assert.deepEqual(
    reasons.map((reason) => reason.replace(/^nxaiTick: /, '')),
    [
      'detect needs at least one kind of trend_line, channel, compression, swing, level',
      'detect kind "wedge" is not one of trend_line, channel, compression, swing, level',
      'detect from 1.5 is not a time in milliseconds',
      `detect to ${T0} is before from ${T1}`,
      'sensitivity 2 is not a number from 0 to 1',
    ],
  );
  assert.equal(errors.length, calls.length);
  calls.forEach(([, pattern], i) => assert.match(errors[i].message, pattern));
  assert.deepEqual(commands.map((c) => c.name), ['ClearSignals']);
});

test('the signal events reach chart.on, and a candidate of detect is added with the host’s id', async (t) => {
  const { chart, core, frame, errors } = await scripted(t);
  const seen = [];
  for (const name of ['alert', 'signal:click', 'drawing:rejected']) chart.on(name, (value) => seen.push([name, value]));
  chart.drawings.add('ray', [{ time: T0, price: 1 }, { time: T1, price: 2 }], {}, { id: 4 });
  chart.setData(BTC, { interval: '1h' });
  const found = chart.detect({ kinds: ['level', 'swing'] });
  await frame();
  core.frames.push({
    events: join(
      example('`0x0220` AlertFired'),
      example('`0x0222` SignalClicked'),
      // A Detected from the core is ignored: the web core has no detector.
      detected(1, [[0.75, 16, [T0, T1], 'resistance', recordBytes(LEVEL_RECORD)]]),
      msg(0x0216, u32s(3, 9)),
      msg(0x0216, u32s(0, 8)),
    ),
  });
  chart.redraw();
  const candidates = await found;
  await settle();
  assert.deepEqual(seen, [
    ['alert', { alertId: 3, drawingId: 9, time: T1, price: 105.5, linePrice: 105.25, direction: 'up', replayed: false, label: '' }],
    ['signal:click', { id: 1 }],
    ['drawing:rejected', { id: 3, code: 9, reason: 'no-alert' }],
    ['drawing:rejected', { id: 0, code: 8, reason: 'too-many' }],
  ]);
  // The candidates are what nxt-detect.wasm gives for the chart's bars.
  const direct = (await Detector.load(detectWasm)).run(BTC, 24, -8.64e15, 8.64e15, 0.5);
  assert.ok(direct.length > 0);
  const KINDS = { 8: 'swing', 16: 'level' };
  assert.deepEqual(
    candidates.map((c) => [c.score, c.kind, c.label, c.pivots, c.anchors]),
    direct.map((c) => [c.score, KINDS[c.kind], c.label, c.pivots, c.record.anchors.map(({ time, price }) => ({ time, price }))]),
  );
  // Added, a candidate is its record with the host's next id: 5.
  const [candidate] = candidates;
  const handle = candidate.add();
  const [second, third] = chart.drawings.addDetected([candidate, candidate], (c) => ({ lineColor: c.kind === 'level' ? '#ff0000' : '#000000' }));
  assert.deepEqual([handle.id, second.id, third.id], [5, 6, 7]);
  const commands = await frame();
  const record = { ...direct[0].record, id: 5 };
  const wanted = new Uint8Array(dp.addDrawingLength(record));
  dp.writeAddDrawing(new DataView(wanted.buffer), 0, record);
  assert.deepEqual(commands[0], decodeCommands(wanted)[0]);
  const color = candidate.kind === 'level' ? 0xff0000ff : 0x000000ff;
  assert.deepEqual(commands.slice(1).map((c) => [c.id, c.entries]), [[6, [[1, 1, color]]], [7, [[1, 1, color]]]]);
  assert.deepEqual(errors, []);
});

test('detect reads the bars up to the replay’s cursor', async (t) => {
  const { chart, frame } = await scripted(t);
  chart.setData(BTC, { interval: '1h' });
  chart.replay.start(BTC[299].time);
  await frame();
  const atCursor = await chart.detect({ sensitivity: 1 });
  const detector = await Detector.load(detectWasm);
  const direct = detector.run(BTC.slice(0, 300), 31, -8.64e15, 8.64e15, 1);
  assert.ok(direct.length > 0);
  assert.notDeepEqual(direct.map((c) => c.score), detector.run(BTC, 31, -8.64e15, 8.64e15, 1).map((c) => c.score), 'the cursor matters');
  assert.deepEqual(atCursor.map((c) => [c.score, c.pivots]), direct.map((c) => [c.score, c.pivots]));
  assert.ok(atCursor.every((c) => c.pivots.every((time) => time <= BTC[299].time)), 'nothing after the cursor');
});

test('a detector that does not load rejects the detection', async (t) => {
  const { chart } = await scripted(t, { detectWasm: new Uint8Array([0, 1, 2]) });
  await assert.rejects(chart.detect(), /nxt-detect.wasm is not a WebAssembly module/);
});

test('destroy refuses a detection that waits', async (t) => {
  const { chart, frame } = await scripted(t, { detectWasm: new Promise(() => {}) });
  const found = chart.detect();
  await frame();
  chart.destroy();
  await assert.rejects(found, /destroyed before the detection came/);
});

// ---- The drawings fixes ----

test('ids handed out by add go on past those of an import and of drawings the core reports', async (t) => {
  const { chart, core, frame } = await scripted(t);
  chart.drawings.import({ version: 1, drawings: [{ id: 40, tool: 'ray' }, { id: 0x80000004, tool: 'ray' }, { id: 'x' }] });
  chart.drawings.import('{"version":1,');
  assert.equal(chart.drawings.add('ray', []).id, 41);
  await frame();
  const created = example('`0x0210` DrawingCreated').slice();
  new DataView(created.buffer).setUint32(8, 77, true);
  core.frames.push({ events: created });
  chart.redraw();
  await settle();
  assert.equal(chart.drawings.add('ray', []).id, 78);
});

test('update reads anchors as the drawing’s tool takes them, once the chart knows the tool', async (t) => {
  const { chart, core, frame, errors } = await scripted(t);
  const line = chart.drawings.add('trend_line', [{ time: T0, price: 1 }, { time: T1, price: 2 }]);
  const pinned = chart.drawings.add('anchored_text', [{ x: 0.1, y: 0.2 }], { text: 'a' });
  line.update([{ x: 0.5, y: 0.5 }, { x: 0.6, y: 0.6 }]); // not a screen tool: refused
  pinned.update([{ x: 0.5, y: 0.25 }]);
  // A drawing the user made (made screen-anchored here) is known from its DrawingCreated.
  const before = await frame();
  const record = { id: 0x80000001, tool: 53, pane: 0, flags: 0, z: 0, anchors: [{ time: 100_000, price: 0.5 }], properties: [] };
  const bytes = written(dp.addDrawingLength(record), (v, o) => dp.writeAddDrawing(v, o, record)).slice();
  new DataView(bytes.buffer).setUint16(0, 0x0210, true);
  core.frames.push({ events: bytes });
  chart.redraw();
  await settle();
  chart.drawings.get(0x80000001).update([{ time: T0, price: 1 }]); // screen tool: refused
  chart.drawings.get(0x80000001).update([{ x: 1, y: 1 }]);
  const commands = [...before, ...(await frame())].filter((c) => c.name === 'UpdateDrawing');
  assert.equal(errors.length, 2);
  assert.match(errors[0].message, /anchor 0 is .*not \{ time, price \}/);
  assert.match(errors[1].message, /anchor 0 is not \{ x, y \}/);
  assert.deepEqual(commands.map((c) => [c.id, c.anchors]), [
    [pinned.id, [[500_000, 0.25]]],
    [0x80000001, [[1_000_000, 1]]],
  ]);
});

test('toStyle turns the style of the exported JSON into a DrawingStyle', () => {
  assert.deepEqual(
    toStyle({
      line_color: '#22c55eff',
      line_width: 3,
      line_dash: 1,
      text_align: 2,
      levels: [{ ratio: 0.5, color: '#f59e0bff', visible: true }],
      scale_ratio: 25,
      arrow_start: true,
      unknown_key: 1,
    }),
    { lineColor: '#22c55eff', lineWidth: 3, lineDash: 'dashed', textAlign: 'right', levels: [{ ratio: 0.5, color: '#f59e0bff', visible: true }], scaleRatio: 25 },
  );
  assert.deepEqual(toStyle({}), {});
});

// ---- The real core, end to end ----

const BTC = fixture('binance-spot-klines-1h-btcusdt-500.json').map(([time, o, h, l, c, v]) => ({ time, open: +o, high: +h, low: +l, close: +c, volume: +v }));
const HOUR = 3_600_000;

async function real(t) {
  const fake = browser(t, { width: 800, height: 400 });
  let engine;
  interceptLoad(t, Engine, (e) => {
    engine = e;
    recordSubmits(e);
  });
  const chart = createChart(fake.container, { wasm, detectWasm });
  fake.track(chart);
  const events = [];
  const errors = [];
  chart.on('error', (error) => errors.push(error));
  for (const name of ['drawing:created', 'drawing:changed', 'drawing:removed', 'drawing:rejected', 'alert', 'signal:click']) {
    chart.on(name, (value) => events.push([name, value]));
  }
  chart.setData(BTC, { interval: '1h' });
  await chart.ready;
  const step = async () => {
    for (let i = 0; i < 3; i++) {
      await settle();
      fake.refresh();
    }
    await settle();
  };
  await step();
  /** The values of the events called `name` since the last take of it; every event without a name. */
  const take = (name) => {
    const out = events.filter(([n]) => !name || n === name).map(([, value]) => value);
    events.splice(0, events.length, ...events.filter(([n]) => name && n !== name));
    return out;
  };
  const click = (x, y) => {
    for (const [kind, buttons] of [['pointerdown', 1], ['pointerup', 0]]) fake.wrapper.dispatch(kind, { pointerId: 1, pointerType: 'mouse', clientX: x, clientY: y, buttons });
  };
  return { fake, chart, events, errors, step, take, click, engine: () => engine };
}

test('on the real core, a signal is drawn through its type’s templates, clicked, merged and cleared', async (t) => {
  const { chart, fake, step, take, click, errors } = await real(t);
  const a = BTC[430];
  const b = BTC[470];
  chart.signals.setMap('breakout', [
    { tool: 'trend_line', anchors: [0, 1], style: { lineColor: '#f59e0b', lineWidth: 3 } },
    { tool: 'text', anchors: [{ point: 1, offset: 2 }], labelText: true, style: { textColor: '#e2e8f0' } },
    { preset: 'levels', anchors: [{ point: 1 }, { point: 1, offset: 15 }], direction: 'long' },
  ]);
  chart.signals.set([{ id: 7, type: 'breakout', direction: 'long', points: [{ time: a.time, price: a.low }, { time: b.time, price: b.high }], entry: b.close, stop: b.close * 0.995, targets: [b.close * 1.005, b.close * 1.01], label: 'B7' }]);
  fake.log.length = 0;
  await step();
  assert.deepEqual(errors, []);
  assert.deepEqual(take('drawing:created'), [], 'signal drawings are not the user’s drawings');
  const layer1 = fake.log.filter((entry) => entry.layer === 1);
  const texts = layer1.filter((entry) => entry.op === 'fillText').map((entry) => entry.text);
  for (const text of ['B7', 'Entry', 'Stop', 'TP1', 'TP2']) assert.ok(texts.includes(text), `${text} in ${texts}`);
  const line = layer1.find((entry) => entry.op === 'stroke' && entry.stroke === '#f59e0bff' && entry.width === 3);
  assert.ok(line, 'the trend line of the template');
  const [x0, y0, x1, y1] = line.segments[0];
  click((x0 + x1) / 2, (y0 + y1) / 2);
  await step();
  assert.deepEqual(take('signal:click'), [{ id: 7 }]);
  // A short signal: the levels template is for long ones only, so no Entry is written.
  chart.signals.set([{ id: 7, type: 'breakout', direction: 'short', points: [{ time: a.time, price: a.high }, { time: b.time, price: b.low }], entry: b.close, label: 'S7' }], { merge: true });
  fake.log.length = 0;
  await step();
  const after = fake.log.filter((entry) => entry.layer === 1 && entry.op === 'fillText').map((entry) => entry.text);
  assert.ok(after.includes('S7') && !after.includes('Entry') && !after.includes('B7'), `${after}`);
  chart.signals.clear({ type: 'breakout' });
  fake.log.length = 0;
  await step();
  assert.ok(!fake.log.some((entry) => entry.layer === 1 && entry.op === 'fillText' && entry.text === 'S7'), 'cleared');
  // A template the core cannot draw is refused whole, with id 0.
  chart.signals.setMap('bad', [{ tool: 'ray', anchors: [0] }]);
  chart.signals.setMap('bad', [{ tool: 'ray', anchors: [0, 1], labelText: true }]);
  chart.signals.setMap('bad', [{ tool: 'cursor', anchors: [] }]);
  await step();
  assert.deepEqual(take('drawing:rejected'), [
    { id: 0, code: 2, reason: 'anchor-count' },
    { id: 0, code: 3, reason: 'bad-property' },
    { id: 0, code: 1, reason: 'unknown-tool' },
  ]);
});

test('on the real core, an alert on a horizontal line fires on the bars that cross it, and is refused where it cannot be', async (t) => {
  const { chart, step, take, engine, errors } = await real(t);
  const last = BTC.at(-1);
  const level = last.close * 1.01;
  const line = chart.drawings.add('horizontal_line', [{ time: last.time, price: level }]);
  const box = chart.drawings.add('rectangle', [{ time: BTC[400].time, price: 1 }, { time: last.time, price: 2 }]);
  const up = line.setAlert({ when: 'cross-up', repeat: 'every', label: 'above' });
  const either = line.setAlert({ when: 'cross', repeat: 'once' });
  const none = box.setAlert();
  chart.drawings.removeAlert(99);
  await step();
  take('drawing:created');
  assert.deepEqual(take('drawing:rejected'), [
    { id: none, code: 9, reason: 'no-alert' },
    { id: 99, code: 10, reason: 'unknown-alert' },
  ]);
  const bar = (i, close) => ({ time: last.time + i * HOUR, open: close, high: close, low: close, close, volume: 1 });
  // Below (learns the side), above (crosses up), below (crosses down), above again.
  for (const [i, close] of [level * 0.99, level * 1.01, level * 0.98, level * 1.02].entries()) {
    engine().updateBars([bar(i + 1, close)]);
    chart.redraw();
    await step();
  }
  const fired = take('alert');
  assert.deepEqual(errors, []);
  assert.deepEqual(fired.map((a) => [a.alertId, a.direction, a.label, a.time]), [
    [up, 'up', 'above', last.time + 2 * HOUR],
    [either, 'up', '', last.time + 2 * HOUR],
    [up, 'up', 'above', last.time + 4 * HOUR],
  ]);
  for (const a of fired) {
    assert.equal(a.drawingId, line.id);
    assert.ok(Math.abs(a.linePrice - level) < 1e-6 * level, 'the line’s price');
    assert.ok(a.price > a.linePrice);
  }
  chart.drawings.removeAlert('all');
  engine().updateBars([bar(5, level * 0.9), bar(6, level * 1.1)]);
  chart.redraw();
  await step();
  assert.deepEqual(take('alert'), [], 'no alert is left');
});

test('on the real core, detect finds patterns in the recorded bars, and a candidate is added as its tool', async (t) => {
  const { chart, step, take, errors } = await real(t);
  const pending = chart.detect({ sensitivity: 0.6 });
  await step();
  const found = await pending;
  assert.ok(found.length > 0, 'something is found in 500 bars of BTCUSDT');
  const TOOLS = { trend_line: 'trend_line', channel: 'parallel_channel', compression: 'triangle_pattern', swing: 'fib_retracement', level: 'horizontal_line' };
  for (const c of found) {
    assert.equal(c.tool, TOOLS[c.kind], `${c.kind} is drawn as ${c.tool}`);
    assert.ok(c.score >= 0 && c.score <= 1);
    assert.ok(typeof c.label === 'string' && c.label.length > 0);
    assert.ok(c.anchors.every((a) => a.time >= BTC[0].time && a.time <= BTC.at(-1).time + 100 * HOUR));
  }
  assert.deepEqual(found.map((c) => c.score), [...found.map((c) => c.score)].sort((x, y) => y - x), 'best first');
  // Only the kinds asked for, and nothing outside the range asked for.
  const from = BTC[300].time;
  const levels = chart.detect({ kinds: ['level'], from });
  await step();
  for (const c of await levels) {
    assert.equal(c.kind, 'level');
    assert.ok(c.pivots.every((time) => time >= from));
  }
  const best = found[0];
  const handle = best.add({ lineColor: '#22c55e' });
  await step();
  const [made] = take('drawing:created');
  assert.equal(made.id, handle.id);
  assert.equal(made.tool, best.tool);
  assert.deepEqual(made.anchors, best.anchors);
  assert.equal(made.style.lineColor, '#22c55eff');
  assert.deepEqual(errors, []);
});

test('on the real core, an import then an add does not collide, and toStyle reads an exported style back', async (t) => {
  const { chart, step, take, errors } = await real(t);
  const doc = {
    version: 1,
    drawings: [
      { id: 1, tool: 'trend_line', anchors: [{ time: BTC[400].time, price: 1 }, { time: BTC[450].time, price: 2 }], style: { line_color: '#22c55eff', line_dash: 1 } },
      { id: 2, tool: 'horizontal_line', anchors: [{ time: BTC[400].time, price: 1 }] },
    ],
  };
  chart.drawings.import(doc);
  await step();
  take();
  const added = chart.drawings.add('ray', [{ time: BTC[400].time, price: 1 }, { time: BTC[410].time, price: 2 }]);
  await step();
  assert.deepEqual(take('drawing:rejected'), []);
  assert.deepEqual(take('drawing:created').map((d) => d.id), [3]);
  assert.equal(added.id, 3);
  const exported = await new Promise((resolve) => {
    void chart.drawings.export().then(resolve);
    void step();
  });
  const style = toStyle(exported.drawings.find((d) => d.id === 1).style);
  assert.equal(style.lineDash, 'dashed');
  chart.drawings.add('trend_line', doc.drawings[0].anchors, style);
  await step();
  const [copy] = take('drawing:created');
  assert.equal(copy.style.lineColor, '#22c55eff');
  assert.equal(copy.style.lineDash, 'dashed');
  assert.deepEqual(errors, []);
});

test('the detector module: DetectRun is the example of detect-protocol.md, and its answer is the example Detected', async () => {
  const bars = [
    { time: 1767225600000, open: 100, high: 110.5, low: 99.5, close: 105.25, volume: 1200 },
    { time: 1767225660000, open: 105.25, high: 106, low: 104, close: 104.5, volume: 800 },
  ];
  const wanted = example('`0x0070` DetectRun', 0, DETECT_SPEC);
  const bytes = new Uint8Array(detectRunLength(2) + 8).fill(0xee);
  // A JavaScript number cannot be 2^63 - 1: the host writes the latest time it can, so the
  // example's to_ms is compared apart.
  const to = 2 ** 63 - 1024;
  assert.equal(writeDetectRun(new DataView(bytes.buffer), 0, 5, 0x1f, -(2 ** 63), to, 0.5, bars), wanted.length);
  assert.ok(bytes.subarray(wanted.length).every((b) => b === 0xee), 'nothing after');
  const toBytes = new Uint8Array(new BigInt64Array([BigInt(to)]).buffer);
  assert.deepEqual(bytes.subarray(24, 32), toBytes);
  assert.deepEqual([...bytes.subarray(0, 24), ...bytes.subarray(32, wanted.length)], [...wanted.subarray(0, 24), ...wanted.subarray(32)]);
  // The answer: two bars are too few, so no candidates.
  const detector = await Detector.load(detectWasm);
  assert.deepEqual(detector.run(bars, 0x1f, -(2 ** 63), to, 0.5), []);
  assert.deepEqual(example('`0x0070` DetectRun', 1, DETECT_SPEC), Uint8Array.of(0x21, 0x02, 0, 0, 8, 0, 0, 0, 5, 0, 0, 0, 0, 0, 0, 0));
  detector.free();
});


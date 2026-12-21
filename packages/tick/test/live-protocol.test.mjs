// The commands and events of live data (M2): byte layouts, worked out by hand, and how the
// engine queues them.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import {
  Engine,
  FEED_RECONNECTING,
  MAX_BARS,
  UNIT_HOUR,
  barsUpdateLength,
  readEvents,
  setSymbolLength,
  setTimeZoneLength,
  writeBarsUpdate,
  writeSetFeedState,
  writeSetInterval,
  writeSetSymbol,
  writeSetTimeZone,
  writeTick,
} from '../dist/index.js';
import { decodeCommands, join, msg, scriptCore, stubCore } from './helpers.mjs';

const hex = (text) => Uint8Array.from(text.match(/[0-9a-f]{2}/gi).map((pair) => Number.parseInt(pair, 16)));

/** Runs a writer on a buffer of 0xaa at `offset`, and checks that it wrote `expected` and nothing else. */
function written(expected, write, offset = 8) {
  const bytes = new Uint8Array(offset + expected.length + 8).fill(0xaa);
  const result = write(new DataView(bytes.buffer), offset);
  assert.equal(result, expected.length, 'the writer returns the number of bytes it wrote');
  assert.deepEqual(bytes.subarray(offset, offset + expected.length), expected);
  assert.deepEqual(bytes.subarray(0, offset), new Uint8Array(offset).fill(0xaa), 'nothing before the command');
  assert.deepEqual(bytes.subarray(offset + expected.length), new Uint8Array(8).fill(0xaa), 'nothing after it');
}

const BAR = { time: 1000, open: 1, high: 2, low: 0.5, close: 1.5, volume: 0 };
const BAR_BYTES = `
  e8 03 00 00 00 00 00 00   00 00 00 00 00 00 f0 3f
  00 00 00 00 00 00 00 40   00 00 00 00 00 00 e0 3f
  00 00 00 00 00 00 f8 3f   00 00 00 00 00 00 00 00`;

// ---- Commands ----

test('an UpdateBars of one bar is its 16 fixed bytes and the bar as in SetBars', () => {
  const expected = hex(`03 00 00 00 38 00 00 00   01 00 00 00 00 00 00 00 ${BAR_BYTES}`);
  written(expected, (view, at) => writeBarsUpdate(view, at, [BAR]));
  written(expected, (view, at) => writeBarsUpdate(view, at, { time: [1000], open: [1], high: [2], low: [0.5], close: [1.5] }));
  // At an offset that is not a multiple of 8 the bytes are the same.
  written(expected, (view, at) => writeBarsUpdate(view, at, [BAR]), 5);
  assert.equal(barsUpdateLength(1), 64);
});

test('a PrependBars carries "no more" in bit 0 of its flags word, and may have no bars', () => {
  written(hex(`0a 00 00 00 38 00 00 00   01 00 00 00 00 00 00 00 ${BAR_BYTES}`), (view, at) => writeBarsUpdate(view, at, [BAR], false));
  written(hex(`0a 00 00 00 38 00 00 00   01 00 00 00 01 00 00 00 ${BAR_BYTES}`), (view, at) => writeBarsUpdate(view, at, [BAR], true));
  written(hex('0a 00 00 00 08 00 00 00   00 00 00 00 01 00 00 00'), (view, at) => writeBarsUpdate(view, at, [], true));
  written(hex('03 00 00 00 08 00 00 00   00 00 00 00 00 00 00 00'), (view, at) => writeBarsUpdate(view, at, []));
});

test('a Tick is time i64, price f64 and size f64', () => {
  written(
    hex('0b 00 00 00 18 00 00 00   20 ee d8 92 a2 01 00 00   00 00 00 00 10 b6 e6 40   00 00 00 00 00 00 d0 3f'),
    (view, at) => writeTick(view, at, 1_797_760_020_000, 46_512.5, 0.25),
  );
  // A time before 1970 is negative.
  written(
    hex('0b 00 00 00 18 00 00 00   18 fc ff ff ff ff ff ff   00 00 00 00 00 00 f0 3f   00 00 00 00 00 00 00 00'),
    (view, at) => writeTick(view, at, -1000, 1, 0),
  );
});

test('a SetInterval is unit and count', () => {
  written(hex('0c 00 00 00 08 00 00 00   03 00 00 00 04 00 00 00'), (view, at) => writeSetInterval(view, at, UNIT_HOUR, 4));
});

test('a SetFeedState is the state and a reserved word', () => {
  written(hex('0e 00 00 00 08 00 00 00   02 00 00 00 00 00 00 00'), (view, at) => writeSetFeedState(view, at, FEED_RECONNECTING));
});

test('a SetTimeZone is a count, a reserved word, and 16 bytes per entry', () => {
  written(
    hex(`0d 00 00 00 28 00 00 00   02 00 00 00 00 00 00 00
         00 00 00 00 00 00 00 00   10 0e 00 00 00 00 00 00
         e8 03 00 00 00 00 00 00   f0 f1 ff ff 00 00 00 00`),
    (view, at) => writeSetTimeZone(view, at, [0, 3600, 1000, -3600]),
  );
  written(hex('0d 00 00 00 08 00 00 00   00 00 00 00 00 00 00 00'), (view, at) => writeSetTimeZone(view, at, []));
  assert.equal(setTimeZoneLength(2), 48);
});

test('a SetSymbol pads its name and its description each to a multiple of 8', () => {
  const utf8 = (text) => new TextEncoder().encode(text);
  written(
    hex(`0f 00 00 00 28 00 00 00   02 00 00 00 10 0e 00 00
         03 00 00 00 0e 00 00 00   42 54 43 00 00 00 00 00
         42 69 74 63 6f 69 6e 20   2f 20 55 53 44 54 00 00`),
    (view, at) => writeSetSymbol(view, at, 2, 3600, utf8('BTC'), utf8('Bitcoin / USDT')),
  );
  // Empty strings take no room; a name of exactly 8 bytes takes 8.
  written(hex('0f 00 00 00 10 00 00 00   ff ff ff ff 00 00 00 00   00 00 00 00 00 00 00 00'), (view, at) =>
    writeSetSymbol(view, at, 0xffffffff, 0, utf8(''), utf8('')),
  );
  written(hex('0f 00 00 00 18 00 00 00   00 00 00 00 00 00 00 00   08 00 00 00 00 00 00 00   41 42 43 44 45 46 47 48'), (view, at) =>
    writeSetSymbol(view, at, 0, 0, utf8('ABCDEFGH'), utf8('')),
  );
  assert.equal(setSymbolLength(3, 14), 48);
});

// ---- Events ----

function eventsOf(bytes) {
  const memory = new Uint8Array(bytes.length + 16);
  memory.set(bytes);
  const seen = [];
  const count = readEvents(memory.buffer, 0, bytes.length, {
    cursor: (cursor) => seen.push({ cursor }),
    measureText: () => seen.push('measure'),
    needHistory: (before, count) => seen.push({ needHistory: [before, count] }),
    rangeChanged: (from, to, first, last) => seen.push({ range: [from, to, first, last] }),
  });
  return { seen, count };
}

const needHistory = (payload) => msg(0x0203, hex(payload));
const rangeChanged = (payload) => msg(0x0204, hex(payload));

test('a NeedHistory is read as the time before which bars are wanted, and how many', () => {
  const bytes = needHistory('20 ee d8 92 a2 01 00 00   2c 01 00 00 00 00 00 00');
  assert.deepEqual(eventsOf(bytes), { count: 1, seen: [{ needHistory: [1_797_760_020_000, 300] }] });
  assert.deepEqual(eventsOf(needHistory('18 fc ff ff ff ff ff ff   01 00 00 00 00 00 00 00')).seen, [{ needHistory: [-1000, 1] }]);
});

test('a RangeChanged is read as two times and two indexes', () => {
  const bytes = rangeChanged(`e8 03 00 00 00 00 00 00   d0 07 00 00 00 00 00 00
                              05 00 00 00 09 00 00 00`);
  assert.deepEqual(eventsOf(bytes), { count: 1, seen: [{ range: [1000, 2000, 5, 9] }] });
  // One bar on screen: the ends may be equal.
  assert.deepEqual(eventsOf(rangeChanged('e8 03 00 00 00 00 00 00 e8 03 00 00 00 00 00 00 00 00 00 00 00 00 00 00')).seen, [{ range: [1000, 1000, 0, 0] }]);
});

test('a host that does not listen for NeedHistory or RangeChanged still reads past them', () => {
  const bytes = join(needHistory('00 00 00 00 00 00 00 00 01 00 00 00 00 00 00 00'), msg(0x0202, hex('01 00 00 00 00 00 00 00')));
  const seen = [];
  const memory = new Uint8Array(bytes.length);
  memory.set(bytes);
  assert.equal(readEvents(memory.buffer, 0, bytes.length, { cursor: (c) => seen.push(c), measureText() {} }), 2);
  assert.deepEqual(seen, [1]);
});

test('a NeedHistory or a RangeChanged that breaks a rule is a bad payload', () => {
  const bad = [
    needHistory('00 00 00 00 00 00 00 00'),
    needHistory('00 00 00 00 00 00 00 00 01 00 00 00 01 00 00 00'),
    needHistory('00 00 00 00 00 00 00 00 01 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00'),
    rangeChanged('d0 07 00 00 00 00 00 00 e8 03 00 00 00 00 00 00 00 00 00 00 00 00 00 00'),
    rangeChanged('e8 03 00 00 00 00 00 00 d0 07 00 00 00 00 00 00 05 00 00 00 04 00 00 00'),
    rangeChanged('e8 03 00 00 00 00 00 00 d0 07 00 00 00 00 00 00 ff ff ff ff 04 00 00 00'),
    rangeChanged('e8 03 00 00 00 00 00 00 d0 07 00 00 00 00 00 00'),
  ];
  for (const bytes of bad) assert.throws(() => eventsOf(bytes), { message: 'nxaiTick: malformed events at offset 0 (bad payload)' });
});

// ---- The engine ----

async function scripted(script) {
  const engine = await Engine.load(stubCore());
  const core = scriptCore(engine, script);
  return { engine, core };
}

const host = (events = {}) => ({
  surfaces: [],
  fonts: ['x'],
  measure: () => 1,
  ...events,
});

test('the engine queues each live-data command, in order, in one submit', async () => {
  const { engine, core } = await scripted();
  engine.setSymbol(2, 0, 'BTC', 'Bitcoin');
  engine.setTimeZone([0, 3600]);
  engine.setInterval(UNIT_HOUR, 4);
  engine.updateBars([BAR]);
  engine.prependBars([], true);
  engine.tick(2000, 3, 0.5);
  engine.setFeedState(FEED_RECONNECTING);
  engine.frame(host());
  assert.deepEqual(decodeCommands(core.submits[0]), [
    { name: 'SetSymbol', precision: 2, session: 0, symbol: 'BTC', description: 'Bitcoin', len: 40 },
    { name: 'SetTimeZone', reserved: 0, entries: [[0, 3600, 0]], len: 32 },
    { name: 'SetInterval', unit: 3, count: 4, len: 16 },
    { name: 'UpdateBars', count: 1, reserved: 0, bars: [[1000, 1, 2, 0.5, 1.5, 0]], len: 64 },
    { name: 'PrependBars', count: 0, noMore: 1, bars: [], len: 16 },
    { name: 'Tick', time: 2000, price: 3, size: 0.5, len: 32 },
    { name: 'SetFeedState', state: 2, reserved: 0, len: 16 },
  ]);
  engine.free();
});

test('a SetSymbol counts UTF-8 bytes', async () => {
  const { engine, core } = await scripted();
  engine.setSymbol(0xffffffff, 0, 'ÄÖ€', '');
  engine.frame(host());
  assert.deepEqual(decodeCommands(core.submits[0]), [{ name: 'SetSymbol', precision: 0xffffffff, session: 0, symbol: 'ÄÖ€', description: '', len: 32 }]);
  engine.free();
});

test('too many bars for one UpdateBars or PrependBars throws and queues nothing', async () => {
  const { engine, core } = await scripted();
  const columns = { time: { length: MAX_BARS + 1 }, open: [], high: [], low: [], close: [] };
  assert.throws(() => engine.updateBars(columns), { message: `nxaiTick: ${MAX_BARS + 1} bars do not fit in one UpdateBars, which holds at most ${MAX_BARS}` });
  assert.throws(() => engine.prependBars(columns, false), /do not fit in one PrependBars/);
  engine.frame(host());
  assert.equal(core.submits.length, 0);
  engine.free();
});

test('a rejected submit names the live-data commands in it', async () => {
  const { engine } = await scripted({ submitStatus: [3] });
  engine.setInterval(UNIT_HOUR, 1);
  engine.tick(0, 1, 0);
  engine.updateBars([BAR]);
  engine.prependBars([], true);
  engine.setFeedState(0);
  engine.setSymbol(0, 0, '', '');
  engine.setTimeZone([]);
  assert.throws(() => engine.frame(host()), {
    message: 'nxaiTick: commands rejected (bad payload): SetInterval, Tick, UpdateBars, PrependBars, SetFeedState, SetSymbol, SetTimeZone',
  });
  engine.free();
});

test('NeedHistory and RangeChanged go to the frame host', async () => {
  const events = join(
    needHistory('e8 03 00 00 00 00 00 00 64 00 00 00 00 00 00 00'),
    rangeChanged('e8 03 00 00 00 00 00 00 d0 07 00 00 00 00 00 00 00 00 00 00 01 00 00 00'),
  );
  const { engine } = await scripted({ frames: [{ events }, { events }] });
  const seen = [];
  engine.frame(host({ needHistory: (...args) => seen.push(['need', ...args]), rangeChanged: (...args) => seen.push(['range', ...args]) }));
  assert.deepEqual(seen, [
    ['need', 1000, 100],
    ['range', 1000, 2000, 0, 1],
  ]);
  // A host without the handlers ignores them.
  engine.frame(host());
  engine.free();
});

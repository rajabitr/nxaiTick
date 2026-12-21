import { test } from 'node:test';
import assert from 'node:assert/strict';
import { fileURLToPath } from 'node:url';
import * as api from '../dist/index.js';
import {
  barCount,
  pad8,
  readEvents,
  setBarsLength,
  statusName,
  textMetricsLength,
  writeFit,
  writeInvalidate,
  writePointer,
  writeResize,
  writeSetBars,
  writeSetTheme,
  writeTextMetrics,
  writeWheel,
} from '../dist/index.js';
import { cursorEvent, header, join, measureTextEvent, msg, padded } from './helpers.mjs';

/** Bytes from a string of hex pairs. Anything that is not a hex digit separates. */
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

// ---- Resize ----

test('a Resize for 800 by 400 at 2 is the bytes printed in the specification', () => {
  // docs/reference/protocol.md, "0x0001 Resize", Example.
  const expected = Uint8Array.of(
    0x01, 0x00, 0x00, 0x00, 0x10, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x48, 0x44,
    0x00, 0x00, 0xc8, 0x43,
    0x00, 0x00, 0x00, 0x40,
    0x00, 0x00, 0x00, 0x00,
  );
  const bytes = new Uint8Array(24).fill(0xaa); // not zero, so every byte has to be written
  assert.equal(writeResize(new DataView(bytes.buffer), 0, 800, 400, 2), 24);
  assert.deepEqual(bytes, expected);
});

test('writeResize writes at the offset it is given and nowhere else', () => {
  const bytes = new Uint8Array(40).fill(0xaa);
  writeResize(new DataView(bytes.buffer), 8, 800, 400, 2);
  assert.deepEqual(bytes.subarray(0, 8), new Uint8Array(8).fill(0xaa));
  assert.deepEqual(bytes.subarray(32), new Uint8Array(8).fill(0xaa));
  assert.equal(new DataView(bytes.buffer).getFloat32(16, true), 800);
});

// ---- SetBars ----

// docs/reference/protocol.md, "0x0002 SetBars", Example.
const SET_BARS_EXAMPLE = hex(`
  02 00  00 00  70 00 00 00
  02 00 00 00
  02 00 00 00
  60 EA 00 00 00 00 00 00
  00 A8 DA 76 9B 01 00 00
  00 00 00 00 00 00 59 40
  00 00 00 00 00 A0 5B 40
  00 00 00 00 00 E0 58 40
  00 00 00 00 00 50 5A 40
  00 00 00 00 00 C0 92 40
  60 92 DB 76 9B 01 00 00
  00 00 00 00 00 50 5A 40
  00 00 00 00 00 80 5A 40
  00 00 00 00 00 00 5A 40
  00 00 00 00 00 20 5A 40
  00 00 00 00 00 00 89 40
`);
const EXAMPLE_ROWS = [
  { time: 1767225600000, open: 100, high: 110.5, low: 99.5, close: 105.25, volume: 1200 },
  { time: 1767225660000, open: 105.25, high: 106, low: 104, close: 104.5, volume: 800 },
];
const EXAMPLE_COLUMNS = {
  time: [1767225600000, 1767225660000],
  open: [100, 105.25],
  high: [110.5, 106],
  low: [99.5, 104],
  close: [105.25, 104.5],
  volume: [1200, 800],
};
const typed = (columns) => Object.fromEntries(Object.entries(columns).map(([key, values]) => [key, Float64Array.from(values)]));

test('the SetBars example of the specification is 120 bytes', () => {
  assert.equal(SET_BARS_EXAMPLE.length, 120);
  assert.equal(setBarsLength(2), 120);
});

for (const [shape, bars] of [
  ['an array of bars', EXAMPLE_ROWS],
  ['columns of plain arrays', EXAMPLE_COLUMNS],
  ['columns of Float64Array', typed(EXAMPLE_COLUMNS)],
]) {
  // Offset 8 of a fresh buffer is a multiple of 8, where the bars go through typed arrays.
  // Offsets 4 and 13 are not, and there they go through the DataView.
  for (const offset of [8, 0, 4, 13]) {
    test(`a SetBars from ${shape} at offset ${offset} is the bytes printed in the specification`, () => {
      written(SET_BARS_EXAMPLE, (view, at) => writeSetBars(view, at, bars, 60_000, 2), offset);
    });
  }
}

test('a SetBars is the same bytes through a view that does not start at the buffer start', () => {
  for (const byteOffset of [8, 16, 3, 12]) {
    const bytes = new Uint8Array(byteOffset + 120 + 8).fill(0xaa);
    const view = new DataView(bytes.buffer, byteOffset);
    assert.equal(writeSetBars(view, 0, EXAMPLE_ROWS, 60_000, 2), 120);
    assert.deepEqual(bytes.subarray(byteOffset, byteOffset + 120), SET_BARS_EXAMPLE, `byteOffset ${byteOffset}`);
    assert.deepEqual(bytes.subarray(0, byteOffset), new Uint8Array(byteOffset).fill(0xaa));
    assert.deepEqual(bytes.subarray(byteOffset + 120), new Uint8Array(8).fill(0xaa));
  }
});

test('a SetBars with no bars is its 24 fixed bytes, with automatic precision unless one is given', () => {
  written(hex('02 00 00 00 10 00 00 00  00 00 00 00  ff ff ff ff  00 ba db 00 00 00 00 00'), (view, at) =>
    writeSetBars(view, at, [], 14_400_000),
  );
  written(hex('02 00 00 00 10 00 00 00  00 00 00 00  0c 00 00 00  01 00 00 00 00 00 00 00'), (view, at) =>
    writeSetBars(view, at, { time: [], open: [], high: [], low: [], close: [] }, 1, 12),
  );
});

test('volume left out is written as 0, for a bar and for a column', () => {
  const expected = hex(`
    02 00 00 00 40 00 00 00  01 00 00 00  ff ff ff ff  e8 03 00 00 00 00 00 00
    05 00 00 00 00 00 00 00
    00 00 00 00 00 00 f0 3f
    00 00 00 00 00 00 00 40
    00 00 00 00 00 00 08 40
    00 00 00 00 00 00 10 40
    00 00 00 00 00 00 00 00
  `);
  for (const offset of [8, 4]) {
    written(expected, (view, at) => writeSetBars(view, at, [{ time: 5, open: 1, high: 2, low: 3, close: 4 }], 1000), offset);
    written(expected, (view, at) => writeSetBars(view, at, [{ time: 5, open: 1, high: 2, low: 3, close: 4, volume: null }], 1000), offset);
    written(
      expected,
      (view, at) => writeSetBars(view, at, { time: [5], open: [1], high: [2], low: [3], close: [4] }, 1000),
      offset,
    );
  }
});

test('times and the interval are written as signed 64-bit integers', () => {
  // [value, its eight bytes], worked out by hand.
  const cases = [
    [0, '00 00 00 00 00 00 00 00'],
    [1, '01 00 00 00 00 00 00 00'],
    [-1, 'ff ff ff ff ff ff ff ff'],
    [4294967295, 'ff ff ff ff 00 00 00 00'],
    [4294967296, '00 00 00 00 01 00 00 00'],
    [-4294967296, '00 00 00 00 ff ff ff ff'],
    [-4294967297, 'ff ff ff ff fe ff ff ff'],
    [2147483648, '00 00 00 80 00 00 00 00'],
    [-2147483648, '00 00 00 80 ff ff ff ff'],
    [Number.MAX_SAFE_INTEGER, 'ff ff ff ff ff ff 1f 00'],
    [Number.MIN_SAFE_INTEGER, '01 00 00 00 00 00 e0 ff'],
    [-86_400_000, '00 a4 d9 fa ff ff ff ff'], // one day before 1970
  ];
  for (const [value, bytes] of cases) {
    for (const offset of [8, 4]) {
      const out = new Uint8Array(offset + 72);
      writeSetBars(new DataView(out.buffer), offset, [{ time: value, open: 0, high: 0, low: 0, close: 0 }], value);
      assert.deepEqual(out.subarray(offset + 16, offset + 24), hex(bytes), `interval ${value} at offset ${offset}`);
      assert.deepEqual(out.subarray(offset + 24, offset + 32), hex(bytes), `time ${value} at offset ${offset}`);
    }
  }
});

test('both ways of writing bars give the same bytes for any bars', () => {
  // A small generator with a fixed seed, so a failure can be repeated.
  let seed = 12345;
  const random = () => (seed = (seed * 1103515245 + 12345) % 2147483648) / 2147483648;
  const count = 257;
  const columns = { time: [], open: [], high: [], low: [], close: [], volume: [] };
  let time = -40_000_000_000_000;
  for (let i = 0; i < count; i++) {
    time += 1 + Math.floor(random() * 700_000_000_000);
    columns.time.push(time);
    for (const key of ['open', 'high', 'low', 'close', 'volume']) columns[key].push((random() - 0.5) * 10 ** (random() * 12));
  }
  const rows = columns.time.map((_, i) => Object.fromEntries(Object.keys(columns).map((key) => [key, columns[key][i]])));
  const len = setBarsLength(count);
  const write = (bars, offset) => {
    const out = new Uint8Array(offset + len);
    assert.equal(writeSetBars(new DataView(out.buffer), offset, bars, 3_600_000, 7), len);
    return out.subarray(offset);
  };
  const reference = write(rows, 0);
  // Decoded on its own: every value comes back.
  const view = new DataView(reference.buffer);
  for (const i of [0, 1, 100, count - 1]) {
    assert.equal(Number(view.getBigInt64(24 + 48 * i, true)), columns.time[i]);
    assert.equal(view.getFloat64(24 + 48 * i + 8, true), columns.open[i]);
    assert.equal(view.getFloat64(24 + 48 * i + 40, true), columns.volume[i]);
  }
  for (const bars of [rows, columns, typed(columns)]) {
    for (const offset of [0, 8, 1, 4]) assert.deepEqual(write(bars, offset), reference, `offset ${offset}`);
  }
});

test('barCount is the number of bars in either shape', () => {
  assert.equal(barCount([]), 0);
  assert.equal(barCount(EXAMPLE_ROWS), 2);
  assert.equal(barCount(EXAMPLE_COLUMNS), 2);
  assert.equal(barCount({ time: new Float64Array(7), open: [], high: [], low: [], close: [] }), 7);
});

// ---- Pointer ----

test('a Pointer is the bytes printed in the specification', () => {
  // docs/reference/protocol.md, "0x0004 Pointer", Example: a pen with id 7 lifts at
  // (120.5, 80) while shift and meta are held and the middle button is still down.
  written(
    hex(`
      04 00  00 00  20 00 00 00
      03 00 00 00
      07 00 00 00
      00 00 F1 42
      00 00 A0 42
      04 00 00 00
      09 00 00 00
      02 00 00 00
      00 00 00 00
    `),
    (view, at) => writePointer(view, at, api.POINTER_UP, 7, 120.5, 80, 4, api.MOD_SHIFT | api.MOD_META, api.POINTER_TYPE_PEN),
  );
});

test('every field of a Pointer is where the specification puts it', () => {
  written(
    hex(`
      04 00 00 00 20 00 00 00
      06 00 00 00
      ef be ad de
      00 00 80 bf
      00 00 20 c1
      07 00 00 00
      0f 00 00 00
      01 00 00 00
      00 00 00 00
    `),
    (view, at) => writePointer(view, at, 6, 0xdeadbeef, -1, -10, 7, 15, 1),
  );
});

// ---- Wheel ----

test('a Wheel is the bytes worked out by hand', () => {
  written(
    hex(`
      05 00 00 00 18 00 00 00
      00 00 28 41
      00 00 a0 41
      00 00 80 bf
      00 00 c8 42
      02 00 00 00
      00 00 00 00
    `),
    (view, at) => writeWheel(view, at, 10.5, 20, -1, 100, api.MOD_CONTROL),
  );
});

// ---- SetTheme, Fit, Invalidate ----

test('a SetTheme is the bytes worked out by hand', () => {
  written(hex('06 00 00 00 08 00 00 00  01 00 00 00  00 00 00 00'), (view, at) => writeSetTheme(view, at, api.THEME_LIGHT));
  written(hex('06 00 00 00 08 00 00 00  00 00 00 00  00 00 00 00'), (view, at) => writeSetTheme(view, at, api.THEME_DARK));
});

test('a Fit and an Invalidate are a header and nothing else', () => {
  written(hex('07 00 00 00 00 00 00 00'), (view, at) => writeFit(view, at));
  written(hex('09 00 00 00 00 00 00 00'), (view, at) => writeInvalidate(view, at));
});

test('an Invalidate for changed text metrics carries bit 0 in the flags of its header', () => {
  assert.equal(api.INVALIDATE_TEXT, 1);
  written(hex('09 00 01 00 00 00 00 00'), (view, at) => writeInvalidate(view, at, api.INVALIDATE_TEXT));
  written(hex('09 00 00 00 00 00 00 00'), (view, at) => writeInvalidate(view, at, 0));
});

// ---- TextMetrics ----

// docs/reference/protocol.md, "0x0008 TextMetrics", Example.
const TEXT_METRICS_EXAMPLE = hex(`
  08 00  00 00  18 00 00 00
  00 00 00 00
  00 00 30 41
  00 00 52 42
  08 00 00 00
  34 36 39 32 35 2E 36 35
`);
// docs/reference/protocol.md, "0x0201 MeasureText", Example.
const MEASURE_TEXT_EXAMPLE = hex(`
  01 02  00 00  18 00 00 00
  00 00 00 00
  00 00 30 41
  08 00 00 00
  00 00 00 00
  34 36 39 32 35 2E 36 35
`);
// docs/reference/protocol.md, "0x0202 Cursor", Example.
const CURSOR_EXAMPLE = hex(`
  02 02  00 00  08 00 00 00
  01 00 00 00
  00 00 00 00
`);
const utf8 = (text) => new TextEncoder().encode(text);

test('a TextMetrics is the bytes printed in the specification', () => {
  written(TEXT_METRICS_EXAMPLE, (view, at) => writeTextMetrics(view, at, 0, 11, 52.5, utf8('46925.65')));
});

test('a TextMetrics pads its string with zero bytes to a multiple of 8', () => {
  // 5 bytes and 3 of padding, written over 0xaa.
  written(
    hex('08 00 00 00 18 00 00 00  02 00 00 00  00 00 40 41  00 00 f0 41  05 00 00 00  30 39 3a 33 30 00 00 00'),
    (view, at) => writeTextMetrics(view, at, 2, 12, 30, utf8('09:30')),
  );
  // Nothing at all.
  written(hex('08 00 00 00 10 00 00 00  00 00 00 00  00 00 40 41  00 00 00 00  00 00 00 00'), (view, at) =>
    writeTextMetrics(view, at, 0, 12, 0, utf8('')),
  );
  // 9 bytes and 7 of padding.
  written(
    hex(`08 00 00 00 20 00 00 00  00 00 00 00  00 00 40 41  00 00 80 3f  09 00 00 00
         31 32 33 34 35 36 37 38  39 00 00 00 00 00 00 00`),
    (view, at) => writeTextMetrics(view, at, 0, 12, 1, utf8('123456789')),
  );
});

test('a TextMetrics counts bytes, not characters, and keeps a zero character', () => {
  // "€" is 3 bytes, U+0000 is 1, "𝄞" is 4: 8 in all.
  const text = utf8('€\u0000𝄞');
  assert.equal(text.length, 8);
  written(
    hex('08 00 00 00 18 00 00 00  00 00 00 00  00 00 40 41  00 00 80 3f  08 00 00 00  e2 82 ac 00 f0 9d 84 9e'),
    (view, at) => writeTextMetrics(view, at, 0, 12, 1, text),
  );
});

test('the answer to the MeasureText example is the TextMetrics example', () => {
  assert.equal(MEASURE_TEXT_EXAMPLE.length, 32);
  const memory = MEASURE_TEXT_EXAMPLE.slice().buffer;
  const out = new Uint8Array(32).fill(0xaa);
  readEvents(memory, 0, 32, {
    cursor: () => assert.fail('there is no Cursor'),
    measureText: (font, size, _text, bytes) => writeTextMetrics(new DataView(out.buffer), 0, font, size, 52.5, bytes),
  });
  assert.deepEqual(out, TEXT_METRICS_EXAMPLE);
});

// ---- Lengths and constants ----

test('the lengths of the commands are those of the specification', () => {
  assert.equal(api.RESIZE_LEN, 24);
  assert.equal(api.POINTER_LEN, 40);
  assert.equal(api.WHEEL_LEN, 32);
  assert.equal(api.SET_THEME_LEN, 16);
  assert.equal(api.FIT_LEN, 8);
  assert.equal(api.INVALIDATE_LEN, 8);
  assert.deepEqual([0, 1, 2, 1000].map(setBarsLength), [24, 72, 120, 48024]);
  assert.deepEqual([0, 1, 5, 8, 9, 16, 17].map(textMetricsLength), [24, 32, 32, 32, 40, 40, 48]);
});

test('pad8 rounds up to a multiple of 8, also past 32 bits', () => {
  assert.deepEqual([0, 1, 7, 8, 9, 15, 16].map(pad8), [0, 8, 8, 8, 16, 16, 16]);
  assert.equal(pad8(0xffffffff), 4294967296);
  assert.equal(pad8(0xfffffff9), 4294967296);
  assert.equal(pad8(0xfffffff8), 4294967288);
});

test('one SetBars holds 349,524 bars and not one more', () => {
  assert.equal(api.MAX_BARS, 349_524);
  assert.ok(setBarsLength(api.MAX_BARS) <= api.MAX_INPUT_LEN);
  assert.ok(setBarsLength(api.MAX_BARS + 1) > api.MAX_INPUT_LEN);
});

test('the constants are the ones in the specification', () => {
  assert.equal(api.PROTOCOL_VERSION, 0);
  assert.equal(api.HEADER_LEN, 8);
  assert.equal(api.MAX_INPUT_LEN, 16_777_216);
  assert.deepEqual(
    [api.CMD_RESIZE, api.CMD_SET_BARS, api.CMD_POINTER, api.CMD_WHEEL, api.CMD_SET_THEME, api.CMD_FIT, api.CMD_TEXT_METRICS, api.CMD_INVALIDATE],
    [0x0001, 0x0002, 0x0004, 0x0005, 0x0006, 0x0007, 0x0008, 0x0009],
  );
  assert.deepEqual(
    [api.DRAW_RECT_BATCH, api.DRAW_LINES, api.DRAW_LAYER, api.DRAW_TEXT, api.DRAW_CLIP_SET, api.DRAW_CLIP_CLEAR],
    [0x0101, 0x0102, 0x0103, 0x0104, 0x0105, 0x0106],
  );
  assert.deepEqual([api.EVENT_MEASURE_TEXT, api.EVENT_CURSOR], [0x0201, 0x0202]);
  assert.deepEqual(
    [api.POINTER_DOWN, api.POINTER_MOVE, api.POINTER_UP, api.POINTER_CANCEL, api.POINTER_LEAVE, api.POINTER_DOUBLE_CLICK],
    [1, 2, 3, 4, 5, 6],
  );
  assert.deepEqual([api.POINTER_TYPE_MOUSE, api.POINTER_TYPE_TOUCH, api.POINTER_TYPE_PEN], [0, 1, 2]);
  assert.deepEqual([api.MOD_SHIFT, api.MOD_CONTROL, api.MOD_ALT, api.MOD_META], [1, 2, 4, 8]);
  assert.deepEqual([api.THEME_DARK, api.THEME_LIGHT], [0, 1]);
  assert.equal(api.PRICE_PRECISION_AUTO, 0xffffffff);
  assert.deepEqual([api.DASH_SOLID, api.DASH_DASHED, api.DASH_DOTTED], [0, 1, 2]);
  assert.deepEqual(
    [api.LAYER_BASE, api.LAYER_DRAWINGS, api.LAYER_OVERLAY, api.LAYER_COUNT, api.LAYER_REPAINT],
    [0, 1, 2, 3, 1],
  );
  assert.deepEqual([api.ALIGN_LEFT, api.ALIGN_CENTER, api.ALIGN_RIGHT], [0, 1, 2]);
  assert.deepEqual([api.BASELINE_ALPHABETIC, api.BASELINE_MIDDLE, api.BASELINE_TOP, api.BASELINE_BOTTOM], [0, 1, 2, 3]);
  assert.deepEqual(
    [...api.CURSOR_NAMES],
    ['default', 'crosshair', 'grab', 'grabbing', 'ns-resize', 'ew-resize', 'pointer', 'zoom-in', 'none'],
  );
});

test('every status code has its name', () => {
  assert.deepEqual([...api.STATUS_NAMES], ['ok', 'truncated', 'unknown tag', 'bad payload', 'bad engine', 'too large']);
  assert.deepEqual(
    [0, 1, 2, 3, 4, 5].map(statusName),
    ['ok', 'truncated', 'unknown tag', 'bad payload', 'bad engine', 'too large'],
  );
});

test('a status code this host does not know still gets a name that says so', () => {
  assert.equal(statusName(6), 'unknown status 6');
  assert.equal(statusName(0xffffffff), 'unknown status 4294967295');
});

// ---- Events ----

const TRUNCATED = (at) => ({ message: `nxaiTick: malformed events at offset ${at} (truncated)` });
const BAD_PAYLOAD = (at) => ({ message: `nxaiTick: malformed events at offset ${at} (bad payload)` });

/** Reads `bytes` as an events buffer and returns what was reported, in order. */
function eventsOf(bytes, { ptr = 0, len = bytes.length } = {}) {
  const memory = new Uint8Array(ptr + bytes.length + 16);
  memory.set(bytes, ptr);
  const seen = [];
  const count = readEvents(memory.buffer, ptr, len, {
    cursor: (cursor) => seen.push({ cursor }),
    measureText: (font, size, text, raw) => seen.push({ font, size, text, bytes: [...raw] }),
  });
  return { seen, count };
}

/** Reads `bytes`, expects `error`, and returns what was reported before it. */
function rejected(bytes, error, options) {
  const memory = new Uint8Array(bytes.length + 16);
  memory.set(bytes);
  const seen = [];
  assert.throws(
    () =>
      readEvents(memory.buffer, 0, options?.len ?? bytes.length, {
        cursor: (cursor) => seen.push({ cursor }),
        measureText: (font, size, text) => seen.push({ font, size, text }),
      }),
    error,
  );
  return seen;
}

test('the MeasureText example of the specification is read', () => {
  assert.deepEqual(eventsOf(MEASURE_TEXT_EXAMPLE), {
    count: 1,
    seen: [{ font: 0, size: 11, text: '46925.65', bytes: [...utf8('46925.65')] }],
  });
});

test('the Cursor example of the specification is read', () => {
  assert.deepEqual(eventsOf(CURSOR_EXAMPLE), { count: 1, seen: [{ cursor: 1 }] });
});

test('every cursor value is reported as it is', () => {
  for (let cursor = 0; cursor <= 5; cursor++) assert.deepEqual(eventsOf(cursorEvent(cursor)).seen, [{ cursor }]);
});

test('events are reported in buffer order', () => {
  const bytes = join(cursorEvent(2), measureTextEvent(1, 10.5, 'a'), cursorEvent(3), measureTextEvent(0, 9, 'bc'));
  assert.deepEqual(eventsOf(bytes), {
    count: 4,
    seen: [
      { cursor: 2 },
      { font: 1, size: 10.5, text: 'a', bytes: [0x61] },
      { cursor: 3 },
      { font: 0, size: 9, text: 'bc', bytes: [0x62, 0x63] },
    ],
  });
});

test('an empty events buffer has no events, and its pointer is not looked at', () => {
  const sink = { cursor: () => assert.fail(), measureText: () => assert.fail() };
  assert.equal(readEvents(new ArrayBuffer(8), 0, 0, sink), 0);
  assert.equal(readEvents(new ArrayBuffer(8), 4096, 0, sink), 0);
});

test('events are read from an odd address inside memory', () => {
  const bytes = join(measureTextEvent(0, 11, 'odd'), cursorEvent(4));
  assert.deepEqual(eventsOf(bytes, { ptr: 13 }).seen, [
    { font: 0, size: 11, text: 'odd', bytes: [0x6f, 0x64, 0x64] },
    { cursor: 4 },
  ]);
});

test('the bytes of a MeasureText are handed over in place', () => {
  const memory = new Uint8Array(64);
  memory.set(measureTextEvent(0, 11, 'in place'), 21);
  let handed;
  readEvents(memory.buffer, 21, 32, { cursor: () => {}, measureText: (_f, _s, _t, bytes) => (handed = bytes) });
  assert.equal(handed.buffer, memory.buffer);
  assert.equal(handed.byteOffset, 21 + 24);
  assert.equal(handed.length, 8);
});

test('an event with a tag this host does not know is skipped and counted', () => {
  const bytes = join(
    msg(0x02ff, new Uint8Array(16).fill(0xff)),
    cursorEvent(5),
    msg(0x0000, new Uint8Array(8)),
    msg(0x0101, new Uint8Array(0)),
    msg(0x02fe, new Uint8Array(8).fill(1)),
    measureTextEvent(0, 12, 'x'),
  );
  assert.deepEqual(eventsOf(bytes), {
    count: 6,
    seen: [{ cursor: 5 }, { font: 0, size: 12, text: 'x', bytes: [0x78] }],
  });
});

test('the flags of an event are ignored', () => {
  const cursor = cursorEvent(3);
  const measure = measureTextEvent(0, 12, 'f');
  header(new DataView(cursor.buffer), 0, 0x0202, 0xffff, 8);
  header(new DataView(measure.buffer), 0, 0x0201, 0x0001, 24);
  assert.deepEqual(eventsOf(join(cursor, measure)).seen, [{ cursor: 3 }, { font: 0, size: 12, text: 'f', bytes: [0x66] }]);
});

test('a MeasureText string may be empty, hold a zero character, or start with U+FEFF', () => {
  assert.deepEqual(eventsOf(measureTextEvent(0, 12, '')), {
    count: 1,
    seen: [{ font: 0, size: 12, text: '', bytes: [] }],
  });
  assert.equal(measureTextEvent(0, 12, '').length, 24);
  const [zero] = eventsOf(measureTextEvent(0, 12, 'a\u0000b')).seen;
  assert.equal(zero.text, 'a\u0000b');
  assert.deepEqual(zero.bytes, [0x61, 0x00, 0x62]);
  const [bom] = eventsOf(measureTextEvent(0, 12, '\ufeffx')).seen;
  assert.equal(bom.text, '\ufeffx', 'the first character is kept');
  assert.deepEqual(bom.bytes, [0xef, 0xbb, 0xbf, 0x78]);
  const [wide] = eventsOf(measureTextEvent(0, 12, '€𝄞')).seen;
  assert.equal(wide.text, '€𝄞');
  assert.equal(wide.bytes.length, 7);
});

test('the size of a MeasureText is not validated', () => {
  for (const size of [Number.NaN, -1, Number.POSITIVE_INFINITY, 0]) {
    const [event] = eventsOf(measureTextEvent(0, size, 'x')).seen;
    assert.ok(Object.is(event.size, size), `size ${size}`);
  }
});

test('a font role is read as an unsigned 32-bit number', () => {
  assert.equal(eventsOf(measureTextEvent(0xfffffffe, 12, 'x')).seen[0].font, 0xfffffffe);
});

test('fewer than 8 bytes for a header are truncated events', () => {
  for (const len of [1, 4, 7]) assert.deepEqual(rejected(CURSOR_EXAMPLE, TRUNCATED(0), { len }), []);
  for (const extra of [1, 4, 7]) {
    const bytes = join(CURSOR_EXAMPLE, new Uint8Array(extra));
    assert.deepEqual(rejected(bytes, TRUNCATED(16)), [{ cursor: 1 }], 'the event before it was reported');
  }
});

test('a payload length that is not a multiple of 8 is a bad payload, before anything else', () => {
  for (const payloadLen of [1, 4, 12, 20]) {
    const bytes = join(CURSOR_EXAMPLE, new Uint8Array(32));
    header(new DataView(bytes.buffer), 16, 0x02ff, 0, payloadLen);
    assert.deepEqual(rejected(bytes, BAD_PAYLOAD(16)), [{ cursor: 1 }]);
  }
  // With no payload at all it is still a bad payload, not truncated.
  const bare = new Uint8Array(8);
  header(new DataView(bare.buffer), 0, 0x0202, 0, 4);
  rejected(bare, BAD_PAYLOAD(0));
});

test('a payload that runs past the end is truncated, for a known tag and for an unknown one', () => {
  for (const tag of [0x0201, 0x0202, 0x02ff]) {
    const bytes = join(CURSOR_EXAMPLE, new Uint8Array(16));
    header(new DataView(bytes.buffer), 16, tag, 0, 16);
    assert.deepEqual(rejected(bytes, TRUNCATED(16)), [{ cursor: 1 }], `tag ${tag}`);
  }
  const huge = join(CURSOR_EXAMPLE, new Uint8Array(8));
  header(new DataView(huge.buffer), 16, 0x0202, 0, 0xfffffff8);
  rejected(huge, TRUNCATED(16));
});

test('a Cursor that breaks a rule is a bad payload', () => {
  // Another payload_len.
  rejected(msg(0x0202), BAD_PAYLOAD(0));
  rejected(msg(0x0202, new Uint8Array(16)), BAD_PAYLOAD(0));
  // A cursor above 8.
  for (const cursor of [9, 10, 0x80000000, 0xffffffff]) rejected(cursorEvent(cursor), BAD_PAYLOAD(0));
  // A reserved field that is not 0.
  for (const at of [12, 13, 14, 15]) {
    const bytes = cursorEvent(1);
    bytes[at] = 1;
    assert.deepEqual(rejected(bytes, BAD_PAYLOAD(0)), [], `byte ${at}`);
  }
});

test('a MeasureText that breaks a rule is a bad payload', () => {
  // Shorter than its 16 fixed bytes.
  rejected(msg(0x0201), BAD_PAYLOAD(0));
  rejected(msg(0x0201, new Uint8Array(8)), BAD_PAYLOAD(0));
  // A reserved field that is not 0.
  for (const at of [20, 21, 22, 23]) {
    const bytes = measureTextEvent(0, 11, '46925.65');
    bytes[at] = 1;
    assert.deepEqual(rejected(bytes, BAD_PAYLOAD(0)), [], `byte ${at}`);
  }
  // A byte_len that disagrees with payload_len: [byte_len, bytes of string and padding].
  for (const [byteLen, room] of [[0, 8], [1, 0], [8, 0], [9, 8], [8, 16], [17, 16], [0xffffffff, 8], [0xfffffff9, 0]]) {
    const payload = new Uint8Array(16 + room);
    new DataView(payload.buffer).setUint32(8, byteLen, true);
    assert.deepEqual(rejected(msg(0x0201, payload), BAD_PAYLOAD(0)), [], `byte_len ${byteLen} in ${room} bytes`);
  }
});

test('a MeasureText with a padding byte that is not 0 is a bad payload', () => {
  // "09:30" is 5 bytes, so bytes 29, 30 and 31 of the message are padding.
  for (const at of [29, 30, 31]) {
    const bytes = measureTextEvent(0, 11, '09:30');
    assert.equal(bytes.length, 32);
    bytes[at] = 0x20;
    assert.deepEqual(rejected(bytes, BAD_PAYLOAD(0)), [], `byte ${at}`);
  }
});

test('a MeasureText whose string is not UTF-8 is a bad payload', () => {
  for (const [what, invalid] of [
    ['a byte that never occurs', [0xff]],
    ['a continuation byte alone', [0x80]],
    ['a sequence cut short', [0xe2, 0x82]],
    ['a sequence cut short by the end', [0x61, 0xf0, 0x9d, 0x84]],
    ['an overlong encoding', [0xc0, 0xaf]],
    ['a surrogate', [0xed, 0xa0, 0x80]],
    ['a code point past U+10FFFF', [0xf4, 0x90, 0x80, 0x80]],
  ]) {
    assert.deepEqual(rejected(measureTextEvent(0, 11, Uint8Array.from(invalid)), BAD_PAYLOAD(0)), [], what);
  }
});

test('events before an invalid one are reported, and none after it', () => {
  const bad = cursorEvent(9);
  const bytes = join(cursorEvent(1), measureTextEvent(0, 11, 'ok'), bad, cursorEvent(2));
  assert.deepEqual(rejected(bytes, BAD_PAYLOAD(16 + 32)), [{ cursor: 1 }, { font: 0, size: 11, text: 'ok' }]);
});

test('the offset in an events error is relative to the start of the buffer', () => {
  const memory = new Uint8Array(128);
  memory.set(join(cursorEvent(1), cursorEvent(9)), 40);
  assert.throws(
    () => readEvents(memory.buffer, 40, 32, { cursor: () => {}, measureText: () => {} }),
    BAD_PAYLOAD(16),
  );
});

test('an events buffer that does not fit in memory is refused', () => {
  const sink = { cursor: () => assert.fail(), measureText: () => assert.fail() };
  assert.throws(() => readEvents(new ArrayBuffer(64), 32, 64, sink), /^Error: nxaiTick: events .*outside memory/);
  assert.throws(() => readEvents(new ArrayBuffer(64), 128, 8, sink), /^Error: nxaiTick: events .*128/);
});

test('padded strings in the helpers are what the specification describes', () => {
  // A check of the test's own helper, since so many tests lean on it.
  assert.deepEqual([...padded('09:30')], [0x30, 0x39, 0x3a, 0x33, 0x30, 0, 0, 0]);
  assert.equal(padded('').length, 0);
  assert.equal(padded('12345678').length, 8);
  assert.deepEqual(measureTextEvent(0, 11, '46925.65'), MEASURE_TEXT_EXAMPLE);
  assert.deepEqual(cursorEvent(1), CURSOR_EXAMPLE);
});

// ---- The package ----

test('the package can be imported by its name, and so can the core', async () => {
  const byName = await import('@nxai/tick');
  const byPath = await import('../dist/index.js');
  assert.equal(byName.createChart, byPath.createChart);
  assert.equal(
    fileURLToPath(import.meta.resolve('@nxai/tick/nxt.wasm')),
    fileURLToPath(new URL('../dist/nxt.wasm', import.meta.url)),
  );
});

test('the public API is exactly what the package documents', () => {
  assert.deepEqual(Object.keys(api).sort(), [
    'ALIGN_CENTER',
    'ALIGN_LEFT',
    'ALIGN_RIGHT',
    'BASELINE_ALPHABETIC',
    'BASELINE_BOTTOM',
    'BASELINE_MIDDLE',
    'BASELINE_TOP',
    'CMD_FIT',
    'CMD_INVALIDATE',
    'CMD_POINTER',
    'CMD_PREPEND_BARS',
    'CMD_RESIZE',
    'CMD_SET_BARS',
    'CMD_SET_CALENDAR',
    'CMD_SET_CROSSHAIR',
    'CMD_SET_CROSSHAIR_MODE',
    'CMD_SET_FEED_STATE',
    'CMD_SET_INTERVAL',
    'CMD_SET_PRICE_AXIS_SIDE',
    'CMD_SET_PRICE_PRECISION',
    'CMD_SET_PRICE_RANGE',
    'CMD_SET_SYMBOL',
    'CMD_SET_THEME',
    'CMD_SET_TIME_ZONE',
    'CMD_SET_VISIBLE_RANGE',
    'CMD_TEXT_METRICS',
    'CMD_TICK',
    'CMD_UPDATE_BARS',
    'CMD_WHEEL',
    'CURSOR_NAMES',
    'DASH_DASHED',
    'DASH_DOTTED',
    'DASH_SOLID',
    'DEFAULT_FONT_FAMILY',
    'DRAW_CLIP_CLEAR',
    'DRAW_CLIP_SET',
    'DRAW_LAYER',
    'DRAW_LINES',
    'DRAW_RECT_BATCH',
    'DRAW_TEXT',
    'EVENT_CROSSHAIR',
    'EVENT_CURSOR',
    'EVENT_MEASURE_TEXT',
    'EVENT_NEED_HISTORY',
    'EVENT_PANES_CHANGED',
    'EVENT_RANGE_CHANGED',
    'Engine',
    'FEED_ENDED',
    'FEED_LIVE',
    'FEED_RECONNECTING',
    'FEED_STALE',
    'FIT_LEN',
    'HEADER_LEN',
    'INVALIDATE_LEN',
    'INVALIDATE_TEXT',
    'LAYER_BASE',
    'LAYER_COUNT',
    'LAYER_DRAWINGS',
    'LAYER_OVERLAY',
    'LAYER_REPAINT',
    'MAX_BARS',
    'MAX_INPUT_LEN',
    'MOD_ALT',
    'MOD_CONTROL',
    'MOD_META',
    'MOD_SHIFT',
    'POINTER_CANCEL',
    'POINTER_DOUBLE_CLICK',
    'POINTER_DOWN',
    'POINTER_LEAVE',
    'POINTER_LEN',
    'POINTER_MOVE',
    'POINTER_TYPE_MOUSE',
    'POINTER_TYPE_PEN',
    'POINTER_TYPE_TOUCH',
    'POINTER_UP',
    'PREPEND_NO_MORE',
    'PRICE_PRECISION_AUTO',
    'PROTOCOL_VERSION',
    'RESIZE_LEN',
    'SET_FEED_STATE_LEN',
    'SET_INTERVAL_LEN',
    'SET_THEME_LEN',
    'STATUS_NAMES',
    'THEME_DARK',
    'THEME_LIGHT',
    'TICK_LEN',
    'UNIT_DAY',
    'UNIT_HOUR',
    'UNIT_MINUTE',
    'UNIT_MONTH',
    'UNIT_SECOND',
    'UNIT_WEEK',
    'WHEEL_LEN',
    'barCount',
    'barsUpdateLength',
    'chooseBase',
    'createChart',
    'divides',
    'fontString',
    'intervalMs',
    'intervalName',
    'offsetAt',
    'pad8',
    'paint',
    'parseInterval',
    'readCrosshair',
    'readEvents',
    'readPanes',
    'registerIndicator',
    'resolveTimeZone',
    'setBarsLength',
    'setSymbolLength',
    'setTimeZoneLength',
    'statusName',
    'textMetricsLength',
    'viewLength',
    'writeBarsUpdate',
    'writeFit',
    'writeInvalidate',
    'writePointer',
    'writeResize',
    'writeSetBars',
    'writeSetFeedState',
    'writeSetInterval',
    'writeSetSymbol',
    'writeSetTheme',
    'writeSetTimeZone',
    'writeTextMetrics',
    'writeTick',
    'writeView',
    'writeWheel',
    'zoneTable',
  ]);
});

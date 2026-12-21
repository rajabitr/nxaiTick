// The drawings (M4) on the host side: the writers of the commands 0x0020 to 0x002C, the
// readers of the events 0x0210 to 0x0216, the Path draw operation, `chart.drawings` on a
// scripted core, and the real core in dist/ end to end: every tool made by code and by the
// pointer, export and import, undo and redo, keys, refusals. The byte examples are read from
// the specification itself.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { readFileSync } from 'node:fs';
import { Engine, createChart, paint, readEvents } from '../dist/index.js';
import * as dp from '../dist/drawing-protocol.js';
import { anchorsOf, drawingOf, propertiesOf, styleOf } from '../dist/drawings.js';
import { extraOps } from '../dist/painter.js';
import {
  decodeCommands,
  fakeBrowser,
  fakeSurface,
  interceptLoad,
  join,
  layerMsg,
  msg,
  recordSubmits,
  scriptCore,
  stubCore,
} from './helpers.mjs';
import { fixture, flush } from './fakes.mjs';

const wasm = await readFile(new URL('../dist/nxt.wasm', import.meta.url));
const SPEC = readFileSync(new URL('../../../docs/reference/protocol.md', import.meta.url), 'utf8');

/** Every byte example of the specification, with the nearest heading above it, in order. */
function examples() {
  const out = [];
  let heading = '';
  let bytes;
  let other = false;
  for (const line of SPEC.split('\n')) {
    if (bytes) {
      if (line === '```') {
        out.push([heading, Uint8Array.from(bytes)]);
        bytes = undefined;
      } else {
        for (const token of line.split('   ')[0].split(/\s+/).filter(Boolean)) {
          assert.match(token, /^[0-9A-F]{2}$/, `not a byte: ${token} in ${line}`);
          bytes.push(parseInt(token, 16));
        }
      }
    } else if (other) {
      if (line === '```') other = false;
    } else if (line === '```') bytes = [];
    else if (line.startsWith('```')) other = true;
    else if (line.startsWith('#')) heading = line.replace(/^#+/, '').trim();
  }
  return out;
}

const EXAMPLES = examples();
const example = (heading, n = 0) => {
  const found = EXAMPLES.filter(([h]) => h === heading);
  assert.ok(found[n], `the specification has example ${n} under ${heading}`);
  return found[n][1];
};

/** The table of the core's tools: number, name, the anchors it takes (0 for a cursor tool), data or screen, its property keys. */
function toolTable() {
  const start = SPEC.indexOf('| Number | Name | Anchors | Kind | Properties |');
  assert.ok(start > 0, 'the specification has the table of tools');
  const rows = [];
  for (const line of SPEC.slice(start).split('\n').slice(2)) {
    if (!line.startsWith('|')) break;
    const [number, name, anchors, kind, properties] = line.split('|').slice(1, -1).map((cell) => cell.trim());
    rows.push({
      number: +number,
      name: name.replaceAll('`', ''),
      anchors: anchors === '–' ? 0 : parseInt(anchors, 10),
      more: anchors.includes('or more'),
      screen: kind === 'screen',
      cursor: kind.startsWith('cursor'),
      keys: properties === '–' ? [] : properties.split(',').map(Number),
    });
  }
  return rows;
}
const TOOL_TABLE = toolTable();

/** What a writer writes into a buffer of `len` bytes filled with 0xEE, so that a byte it misses shows. */
function written(len, write) {
  const bytes = new Uint8Array(len).fill(0xee);
  const n = write(new DataView(bytes.buffer), 0);
  assert.equal(n, len, 'the writer returns what it wrote');
  return bytes;
}

const T0 = 1_767_225_600_000;
const T1 = 1_767_229_200_000;
const LINE = [
  { time: T0, price: 100 },
  { time: T1, price: 110.5 },
];
const utf8 = (text) => new TextEncoder().encode(text);
const FIB_LEVELS = [
  { ratio: 0, rgba: 0x787b86ff, visible: true },
  { ratio: 0.618, rgba: 0xf59e0bff, visible: true, label: 'golden' },
];

// ---- Tables ----

test('the tools and property keys of the host are the tables of the specification', () => {
  assert.deepEqual(
    dp.TOOLS,
    TOOL_TABLE.map((row) => [row.number, row.name]),
  );
  assert.deepEqual(
    dp.SCREEN_TOOLS,
    TOOL_TABLE.filter((row) => row.screen).map((row) => row.number),
  );
  const start = SPEC.indexOf('| `key` | Name | Kind | Range |');
  const kinds = { color: 1, number: 2, integer: 3, boolean: 4, string: 5, levels: 6 };
  const keys = SPEC.slice(start)
    .split('\n')
    .slice(2, 27)
    .map((line) => line.split('|').slice(1, -1).map((cell) => cell.trim()));
  assert.deepEqual(dp.PROPERTY_NAMES, keys.map(([, name]) => name.replaceAll('`', '')));
  assert.deepEqual(dp.PROPERTY_KINDS, keys.map(([, , kind]) => kinds[kind]));
  assert.deepEqual(dp.REJECT_NAMES.slice(1), [
    'unknown-tool',
    'anchor-count',
    'bad-property',
    'unknown-pane',
    'unknown-drawing',
    'id-in-use',
    'bad-json',
    'too-many',
    'no-alert',
    'unknown-alert',
  ]);
  assert.equal(SPEC.match(/^\| 10 \| unknown-alert \|/m)?.length, 1, 'code 10 is the last of the table');
});

// ---- Writers ----

const COMMANDS = [
  ['`0x0020` SetTool', 0, () => written(dp.SET_TOOL_LEN, (v, o) => dp.writeSetTool(v, o, 10, dp.TOOL_STAYS))],
  [
    '`0x0021` AddDrawing',
    0,
    () => {
      const record = { id: 7, tool: 10, pane: 0, flags: 0, z: 0, anchors: LINE, properties: [[1, 0x3b82f6ff]] };
      return written(dp.addDrawingLength(record), (v, o) => dp.writeAddDrawing(v, o, record));
    },
  ],
  [
    '`0x0021` AddDrawing',
    1,
    () => {
      const record = { id: 8, tool: 70, pane: 0, flags: 0, z: 0, anchors: LINE, properties: [[10, FIB_LEVELS]] };
      return written(dp.addDrawingLength(record), (v, o) => dp.writeAddDrawing(v, o, record));
    },
  ],
  [
    '`0x0022` UpdateDrawing',
    0,
    () => written(dp.updateDrawingLength(0, [[2, 2]]), (v, o) => dp.writeUpdateDrawing(v, o, 7, dp.KEEP_PANE, [], [[2, 2]])),
  ],
  ['`0x0023` RemoveDrawing', 0, () => written(dp.REMOVE_DRAWING_LEN, (v, o) => dp.writeRemoveDrawing(v, o, 7))],
  ['`0x0024` SetDrawingFlags', 0, () => written(dp.SET_DRAWING_FLAGS_LEN, (v, o) => dp.writeSetDrawingFlags(v, o, 7, 3, 1))],
  ['`0x0025` ReorderDrawing', 0, () => written(dp.REORDER_DRAWING_LEN, (v, o) => dp.writeReorderDrawing(v, o, 7, dp.REORDER_FRONT))],
  ['`0x0026` Key', 0, () => written(dp.KEY_LEN, (v, o) => dp.writeKey(v, o, dp.KEY_DELETE, 0))],
  ['`0x0027` SetMagnet', 0, () => written(dp.SET_MAGNET_LEN, (v, o) => dp.writeSetMagnet(v, o, dp.MAGNET_WEAK))],
  ['`0x0028` Undo', 0, () => written(dp.UNDO_LEN, dp.writeUndo)],
  ['`0x0029` Redo', 0, () => written(dp.REDO_LEN, dp.writeRedo)],
  [
    '`0x002A` ImportDrawings',
    0,
    () => {
      const json = utf8('{"version":1,"drawings":[]}');
      return written(dp.importDrawingsLength(json.length), (v, o) => dp.writeImportDrawings(v, o, dp.IMPORT_REPLACE, json));
    },
  ],
  ['`0x002B` ExportDrawings', 0, () => written(dp.EXPORT_DRAWINGS_LEN, (v, o) => dp.writeExportDrawings(v, o, 1))],
  [
    '`0x002C` SetToolDefaults',
    0,
    () => {
      const properties = [
        [1, 0xf59e0bff],
        [3, 1],
      ];
      return written(dp.setToolDefaultsLength(properties), (v, o) => dp.writeSetToolDefaults(v, o, 13, properties));
    },
  ],
];

test('every drawing command example of the specification is what the writers write, byte for byte', () => {
  for (const [heading, n, write] of COMMANDS) assert.deepEqual([...write()], [...example(heading, n)], `${heading} #${n}`);
});

test('the writers write at an offset, also an odd one, and touch nothing around the command', () => {
  for (const [heading, n, write] of COMMANDS) {
    const bytes = write();
    for (const offset of [8, 13]) {
      const buffer = new Uint8Array(offset + bytes.length + 8).fill(0xee);
      const view = new DataView(buffer.buffer);
      const record = { id: 7, tool: 10, pane: 0, flags: 0, z: 0, anchors: LINE, properties: [[1, 0x3b82f6ff]] };
      // Every writer again, at `offset`.
      const again = {
        '`0x0020` SetTool': () => dp.writeSetTool(view, offset, 10, 1),
        '`0x0021` AddDrawing': () =>
          dp.writeAddDrawing(view, offset, n === 0 ? record : { ...record, id: 8, tool: 70, properties: [[10, FIB_LEVELS]] }),
        '`0x0022` UpdateDrawing': () => dp.writeUpdateDrawing(view, offset, 7, dp.KEEP_PANE, [], [[2, 2]]),
        '`0x0023` RemoveDrawing': () => dp.writeRemoveDrawing(view, offset, 7),
        '`0x0024` SetDrawingFlags': () => dp.writeSetDrawingFlags(view, offset, 7, 3, 1),
        '`0x0025` ReorderDrawing': () => dp.writeReorderDrawing(view, offset, 7, 0),
        '`0x0026` Key': () => dp.writeKey(view, offset, 1, 0),
        '`0x0027` SetMagnet': () => dp.writeSetMagnet(view, offset, 1),
        '`0x0028` Undo': () => dp.writeUndo(view, offset),
        '`0x0029` Redo': () => dp.writeRedo(view, offset),
        '`0x002A` ImportDrawings': () => dp.writeImportDrawings(view, offset, 1, utf8('{"version":1,"drawings":[]}')),
        '`0x002B` ExportDrawings': () => dp.writeExportDrawings(view, offset, 1),
        '`0x002C` SetToolDefaults': () =>
          dp.writeSetToolDefaults(view, offset, 13, [
            [1, 0xf59e0bff],
            [3, 1],
          ]),
      }[heading];
      assert.equal(again(), bytes.length);
      assert.deepEqual([...buffer.subarray(offset, offset + bytes.length)], [...bytes], `${heading} at ${offset}`);
      assert.ok(buffer.subarray(0, offset).every((b) => b === 0xee), `${heading}: nothing before`);
      assert.ok(buffer.subarray(offset + bytes.length).every((b) => b === 0xee), `${heading}: nothing after`);
    }
  }
});

test('a property list of every key is read back as it was written', () => {
  const values = {
    1: 0x11223344,
    2: 0.5,
    3: 2,
    4: 0,
    5: 0xffffffff,
    6: 96,
    7: true,
    8: false,
    9: true,
    10: FIB_LEVELS,
    11: 'Höhe\nzwei Zeilen',
    12: 1,
    13: 0x01020304,
    14: 0x05060708,
    15: true,
    16: false,
    17: 255,
    18: 0x22c55eff,
    19: 0xef4444ff,
    20: true,
    21: false,
    22: true,
    23: false,
    24: 100,
    25: 1e-9,
  };
  const properties = Object.entries(values).map(([key, value]) => [+key, value]);
  const len = dp.propertyListLength(properties);
  const bytes = written(len, (v, o) => dp.writePropertyList(v, o, properties));
  assert.deepEqual(dp.readPropertyList(new DataView(bytes.buffer), 0, len), properties);
  // An empty list is 8 bytes of counts.
  assert.deepEqual([...written(8, (v, o) => dp.writePropertyList(v, o, []))], [0, 0, 0, 0, 0, 0, 0, 0]);
});

test('a level table with no label and a string block are laid out in the order of the entries', () => {
  // A text, then levels whose second has a label: blocks 0 text, 1 label, 2 table.
  const properties = [
    [11, 'a'],
    [10, FIB_LEVELS],
  ];
  const len = dp.propertyListLength(properties);
  const view = new DataView(written(len, (v, o) => dp.writePropertyList(v, o, properties)).buffer);
  assert.equal(view.getUint32(4, true), 3, 'three blocks');
  assert.deepEqual([view.getUint32(16, true), view.getUint32(32, true)], [0, 2], 'the entries name blocks 0 and 2');
  const blockAt = 8 + 32;
  assert.deepEqual([view.getUint32(blockAt, true), view.getUint32(blockAt + 16, true), view.getUint32(blockAt + 32, true)], [5, 5, 6]);
});

// ---- Readers ----

/** Reads the events in `bytes` through `readEvents` and `readDrawingEvent`, and returns what was reported. */
function drawingEvents(bytes) {
  const seen = [];
  const sink = {
    drawing: (record, created) => seen.push([created ? 'created' : 'changed', record]),
    removed: (id) => seen.push(['removed', id]),
    selection: (id) => seen.push(['selection', id]),
    tool: (tool, flags) => seen.push(['tool', tool, flags]),
    exported: (request, json) => seen.push(['exported', request, json]),
    rejected: (id, code) => seen.push(['rejected', id, code]),
  };
  const memory = new Uint8Array(bytes.length + 16);
  memory.set(bytes, 8);
  readEvents(memory.buffer, 8, bytes.length, {
    cursor: () => assert.fail('no cursor'),
    measureText: () => assert.fail('no measurement'),
    other: (tag, view, payload, payloadLen, at) => assert.ok(dp.readDrawingEvent(tag, view, payload, payloadLen, at, sink)),
  });
  return seen;
}

const HLINE = { id: 9, tool: 13, pane: 0, flags: 0, z: 1, anchors: [{ time: T0, price: 105.25 }], properties: [[1, 0xf59e0bff]] };

test('every drawing event example of the specification is read as it says', () => {
  assert.deepEqual(drawingEvents(example('`0x0210` DrawingCreated')), [['created', HLINE]]);
  assert.deepEqual(drawingEvents(example('`0x0211` DrawingChanged')), [
    ['changed', { ...HLINE, flags: 1, anchors: [{ time: T0, price: 106 }] }],
  ]);
  assert.deepEqual(drawingEvents(example('`0x0212` DrawingRemoved')), [['removed', 7]]);
  assert.deepEqual(drawingEvents(example('`0x0213` SelectionChanged')), [['selection', 7]]);
  assert.deepEqual(drawingEvents(example('`0x0214` ToolChanged')), [['tool', 10, 0]]);
  assert.deepEqual(drawingEvents(example('`0x0215` Exported')), [['exported', 1, '{"version":1,"drawings":[]}']]);
  assert.deepEqual(drawingEvents(example('`0x0216` DrawingRejected')), [['rejected', 12, 1]]);
});

test('a record written by AddDrawing is read back by a DrawingCreated', () => {
  const record = { id: 0x80000001, tool: 70, pane: 3, flags: 7, z: -5, anchors: LINE, properties: [[10, FIB_LEVELS], [9, true]] };
  const command = written(dp.addDrawingLength(record), (v, o) => dp.writeAddDrawing(v, o, record));
  const event = command.slice();
  new DataView(event.buffer).setUint16(0, dp.EVENT_DRAWING_CREATED, true);
  assert.deepEqual(drawingEvents(event), [['created', record]]);
  // A negative time survives too.
  const early = { ...HLINE, anchors: [{ time: -86_400_000, price: 1 }] };
  const bytes = written(dp.addDrawingLength(early), (v, o) => dp.writeAddDrawing(v, o, early));
  new DataView(bytes.buffer).setUint16(0, dp.EVENT_DRAWING_CHANGED, true);
  assert.deepEqual(drawingEvents(bytes), [['changed', early]]);
});

const BAD = { message: /^nxaiTick: malformed events at offset 0 \(bad payload\)$/ };

/** The DrawingCreated example with `change` applied to its payload (a DataView at the payload). */
function created(change) {
  const bytes = example('`0x0210` DrawingCreated').slice();
  change(new DataView(bytes.buffer, 8), bytes);
  return bytes;
}

test('a drawing record that breaks a rule is a bad payload', () => {
  const cases = {
    'id 0': (v) => v.setUint32(0, 0, true),
    'id 0xFFFFFFFF': (v) => v.setUint32(0, 0xffffffff, true),
    'pane 0xFFFFFFFF': (v) => v.setUint32(8, 0xffffffff, true),
    'a flag bit above 32': (v) => v.setUint32(12, 64, true),
    'more anchors than bytes': (v) => v.setUint32(20, 2, true),
    'an infinite price': (v) => v.setFloat64(32, Infinity, true),
    'a NaN price': (v) => v.setFloat64(32, Number.NaN, true),
    'a property count past the end': (v) => v.setUint32(40, 2, true),
    'a block count past the end': (v) => v.setUint32(44, 1, true),
    'a key that is not in the table': (v) => v.setUint32(48, 25, true),
    'key 0': (v) => v.setUint32(48, 0, true),
    'a kind that is not the key’s': (v) => v.setUint32(52, 2, true),
    'a color with upper bytes': (v) => v.setUint32(60, 1, true),
  };
  for (const [what, change] of Object.entries(cases)) assert.throws(() => drawingEvents(created(change)), BAD, what);
  // A payload shorter than the fixed fields.
  assert.throws(() => drawingEvents(msg(0x0210, new Uint8Array(16))), BAD);
  // 4096 anchors is the most; 4097 is too many, even with the bytes for them.
  const anchors = (count) => {
    const record = { ...HLINE, anchors: Array.from({ length: count }, (_, i) => ({ time: T0 + i, price: 1 })) };
    const bytes = written(dp.addDrawingLength(record), (v, o) => dp.writeAddDrawing(v, o, record));
    new DataView(bytes.buffer).setUint16(0, dp.EVENT_DRAWING_CREATED, true);
    return bytes;
  };
  assert.equal(drawingEvents(anchors(4096))[0][1].anchors.length, 4096);
  assert.throws(() => drawingEvents(anchors(4097)), BAD);
});

/** A DrawingCreated of HLINE with `properties` (given as wire bytes of a list). */
function createdWithList(list) {
  const head = written(24 + 16, (v, o) => {
    v.setUint32(o, 9, true);
    v.setUint32(o + 4, 13, true);
    v.setUint32(o + 8, 0, true);
    v.setUint32(o + 12, 0, true);
    v.setInt32(o + 16, 0, true);
    v.setUint32(o + 20, 1, true);
    v.setBigInt64(o + 24, BigInt(T0), true);
    v.setFloat64(o + 32, 1, true);
    return 40;
  });
  return msg(0x0210, join(head, list));
}

/** Wire bytes of a property list from raw parts: entries `[key, kind, low, high]` and blocks `[kind, bytes, padding]`. */
function rawList(entries, blocks = []) {
  const parts = [new Uint8Array(new Uint32Array([entries.length, blocks.length]).buffer)];
  for (const [key, kind, low, high = 0] of entries) parts.push(new Uint8Array(new Uint32Array([key, kind, low, high]).buffer));
  for (const [kind, bytes, padding] of blocks) {
    parts.push(new Uint8Array(new Uint32Array([kind, bytes.length]).buffer), bytes);
    const pad = padding ?? new Uint8Array((8 - (bytes.length % 8)) % 8);
    parts.push(pad);
  }
  return join(...parts);
}
const f64 = (value) => new Uint32Array(new Float64Array([value]).buffer);
const level = (ratio, flags = 1, label = 0xffffffff, reserved = 0) =>
  new Uint8Array(join(new Uint8Array(new Float64Array([ratio]).buffer), new Uint8Array(new Uint32Array([0xff, flags, label, reserved]).buffer)));

test('a property list that breaks a rule is a bad payload, and a good one in any block order is read', () => {
  const good = rawList(
    [
      [10, 6, 1],
      [11, 5, 0],
    ],
    [
      [5, utf8('x')],
      [6, level(0.5, 1, 0)],
    ],
  );
  assert.deepEqual(drawingEvents(createdWithList(good))[0][1].properties, [
    [10, [{ ratio: 0.5, rgba: 0xff, visible: true, label: 'x' }]],
    [11, 'x'],
  ]);
  const cases = {
    'a key twice': rawList([
      [7, 4, 1],
      [7, 4, 0],
    ]),
    'a boolean of 2': rawList([[7, 4, 2]]),
    'a line width of 0': rawList([[2, 2, ...f64(0)]]),
    'a line width above 16': rawList([[2, 2, ...f64(16.5)]]),
    'a font size of 3': rawList([[6, 2, ...f64(3)]]),
    'a NaN number': rawList([[6, 2, ...f64(Number.NaN)]]),
    'a dash of 3': rawList([[3, 3, 3]]),
    'a negative alignment': rawList([[12, 3, 0xffffffff, 0xffffffff]]),
    'an icon of 256': rawList([[17, 3, 256]]),
    'a stop ratio of 0': rawList([[24, 2, ...f64(0)]]),
    'a string that names no block': rawList([[11, 5, 0]]),
    'a string that names a level table': rawList([[11, 5, 0]], [[6, level(1)]]),
    'levels that name a string': rawList([[10, 6, 0]], [[5, utf8('x')]]),
    'a block of kind 4': rawList([], [[4, utf8('x')]]),
    'a padding byte that is not 0': rawList([[11, 5, 0]], [[5, utf8('x'), Uint8Array.of(0, 0, 0, 0, 0, 0, 1)]]),
    'a level table of 25 bytes': rawList([[10, 6, 0]], [[6, new Uint8Array(25)]]),
    '33 levels': rawList([[10, 6, 0]], [[6, join(...Array.from({ length: 33 }, () => level(1)))]]),
    'a level flag of 2': rawList([[10, 6, 0]], [[6, level(1, 2)]]),
    'a level with a reserved field': rawList([[10, 6, 0]], [[6, level(1, 1, 0xffffffff, 1)]]),
    'a level label that names no block': rawList([[10, 6, 0]], [[6, level(1, 1, 5)]]),
    'an infinite ratio': rawList([[10, 6, 0]], [[6, level(Infinity)]]),
    'a string of 4097 bytes': rawList([[11, 5, 0]], [[5, new Uint8Array(4097).fill(0x61)]]),
    'a string that is not UTF-8': rawList([[11, 5, 0]], [[5, Uint8Array.of(0xff)]]),
    '65 entries': rawList(Array.from({ length: 65 }, () => [7, 4, 0])),
    '65 blocks': rawList([], Array.from({ length: 65 }, () => [5, utf8('x')])),
    'a padding byte in a block that no entry names': rawList([], [[5, utf8('x'), Uint8Array.of(0, 0, 0, 1, 0, 0, 0)]]),
  };
  for (const [what, list] of Object.entries(cases)) assert.throws(() => drawingEvents(createdWithList(list)), BAD, what);
  // Bytes after the last block.
  assert.throws(() => drawingEvents(createdWithList(join(rawList([[7, 4, 1]]), new Uint8Array(8)))), BAD, 'trailing bytes');
});

test('the short drawing events that break a rule are bad payloads', () => {
  const u32s = (...values) => new Uint8Array(new Uint32Array(values).buffer);
  const cases = [
    ['a Removed of id 0', msg(0x0212, u32s(0, 0))],
    ['a Removed with a reserved field', msg(0x0212, u32s(7, 1))],
    ['a Removed of 16 bytes', msg(0x0212, u32s(7, 0, 0, 0))],
    ['a Selection with a reserved field', msg(0x0213, u32s(7, 1))],
    ['a Selection of 0 bytes', msg(0x0213)],
    ['a ToolChanged with flag 2', msg(0x0214, u32s(10, 2))],
    ['a Rejected of code 0', msg(0x0216, u32s(12, 0))],
    ['a Rejected of code 11', msg(0x0216, u32s(12, 11))],
    ['an Exported longer than its payload', msg(0x0215, u32s(1, 9))],
    ['an Exported that is not UTF-8', msg(0x0215, join(u32s(1, 1), Uint8Array.of(0xc0, 0, 0, 0, 0, 0, 0, 0)))],
  ];
  for (const [what, bytes] of cases) assert.throws(() => drawingEvents(bytes), BAD, what);
  // Selection 0 is "none", and a code of 10 is the last.
  assert.deepEqual(drawingEvents(join(msg(0x0213, u32s(0, 0)), msg(0x0216, u32s(3, 10)))), [
    ['selection', 0],
    ['rejected', 3, 10],
  ]);
});

test('a tag that is not a drawing event is left to the caller', () => {
  const view = new DataView(new ArrayBuffer(16));
  for (const tag of [0x0201, 0x0205, 0x020f, 0x0217]) assert.equal(dp.readDrawingEvent(tag, view, 8, 8, 0, {}), false);
});

// ---- Path ----

/** Three surfaces as a chart's three layers, sharing one log. */
function layers() {
  const log = [];
  return { log, surfaces: [0, 1, 2].map((layer) => fakeSurface({ width: 200, height: 100, log, layer })) };
}

/** Paints `ops` on layer 1 of a frame. Returns what was drawn. */
function paintedPath(...ops) {
  const bytes = join(layerMsg(0, 0), layerMsg(1, 1), ...ops, layerMsg(2, 0));
  const { log, surfaces } = layers();
  const count = paint(surfaces, bytes.buffer, 0, bytes.length);
  return { count, drawn: log.filter((entry) => entry.op === 'fill' || entry.op === 'stroke'), surfaces };
}

/** A Path message. */
function pathMsg({ fill = 0, stroke = 0x000000ff, width = 1, dash = 0, verbs = [], points = [], padding }) {
  const room = Math.ceil(verbs.length / 8) * 8;
  const payload = new Uint8Array(24 + room + 8 * points.length);
  const view = new DataView(payload.buffer);
  view.setUint32(0, fill, true);
  view.setUint32(4, stroke, true);
  view.setFloat32(8, width, true);
  view.setUint32(12, dash, true);
  view.setUint32(16, verbs.length, true);
  view.setUint32(20, points.length, true);
  payload.set(verbs, 24);
  if (padding) payload.set(padding, 24 + verbs.length);
  points.forEach(([x, y], i) => {
    view.setFloat32(24 + room + 8 * i, x, true);
    view.setFloat32(28 + room + 8 * i, y, true);
  });
  return msg(0x0109, payload);
}

test('the Path example of the specification is filled by the non-zero rule, then stroked dashed with round joins', () => {
  extraOps[dp.DRAW_PATH] = dp.paintPath;
  const bytes = example('`0x0109` Path');
  assert.deepEqual([...bytes], [...pathMsg({ fill: 0x3b82f633, stroke: 0x3b82f6ff, width: 1.5, dash: 1, verbs: [0, 2, 4], points: [[0, 0], [5, 10], [10, 0]] })]);
  const { count, drawn, surfaces } = paintedPath(bytes);
  assert.equal(count, 4);
  const shape = [[0, 0, ['Q', 5, 10, 10, 0]]];
  assert.deepEqual(drawn, [
    { layer: 1, op: 'fill', fill: '#3b82f633', rule: 'nonzero', closed: true, segments: shape },
    { layer: 1, op: 'stroke', stroke: '#3b82f6ff', width: 1.5, cap: 'butt', join: 'round', dash: [4, 4], dashOffset: 0, segments: shape },
  ]);
  assert.equal(surfaces[1].depth, 0);
});

test('a Path takes cubic curves and several figures, and an alpha of 0 paints no fill or no stroke', () => {
  extraOps[dp.DRAW_PATH] = dp.paintPath;
  const cubic = pathMsg({ fill: 0xff000000, stroke: 0x00ff00ff, width: 2, dash: 2, verbs: [0, 3, 0, 1, 4], points: [[0, 0], [1, 2], [3, 4], [5, 6], [9, 9], [8, 8]] });
  assert.deepEqual(paintedPath(cubic).drawn, [
    { layer: 1, op: 'stroke', stroke: '#00ff00ff', width: 2, cap: 'butt', join: 'round', dash: [1, 3], dashOffset: 0, segments: [[0, 0, ['C', 1, 2, 3, 4, 5, 6]], [9, 9, 8, 8]] },
  ]);
  const fillOnly = pathMsg({ fill: 0x123456ff, stroke: 0xffffff00, verbs: [0, 1, 1], points: [[0, 0], [1, 0], [1, 1]] });
  assert.deepEqual(
    paintedPath(fillOnly).drawn.map((entry) => entry.op),
    ['fill'],
  );
  // No verb: nothing at all.
  assert.deepEqual(paintedPath(pathMsg({ verbs: [] })).drawn, []);
});

test('a Path that breaks a rule is a bad payload, and a kept layer refuses it', () => {
  extraOps[dp.DRAW_PATH] = dp.paintPath;
  const bad = (bytes, what) =>
    assert.throws(() => paintedPath(bytes), { message: /malformed display list at offset 32 \(bad payload\)/ }, what);
  bad(pathMsg({ verbs: [1, 1], points: [[0, 0], [1, 1]] }), 'the first verb is not M');
  bad(pathMsg({ verbs: [0, 5], points: [[0, 0]] }), 'a verb above 4');
  bad(pathMsg({ verbs: [0], points: [[0, 0], [1, 1]] }), 'more points than the verbs take');
  bad(pathMsg({ verbs: [0, 2], points: [[0, 0], [1, 1]] }), 'fewer points than the verbs take');
  bad(pathMsg({ verbs: [0], points: [[0, 0]], dash: 3 }), 'a dash of 3');
  bad(pathMsg({ verbs: [0], points: [[0, 0]], padding: Uint8Array.of(0, 0, 1) }), 'a padding byte');
  const short = pathMsg({ verbs: [0], points: [[0, 0]] });
  bad(msg(0x0109, short.subarray(8, 8 + 24)), 'a payload shorter than its counts');
  bad(msg(0x0109, new Uint8Array(16)), 'a payload shorter than the fields');
  const many = pathMsg({ verbs: [0], points: [[0, 0]] });
  new DataView(many.buffer).setUint32(8 + 16, 65537, true);
  bad(many, 'more than 65,536 verbs');
  // After a kept layer, a Path is an operation like any other.
  const kept = join(layerMsg(0, 0), pathMsg({ verbs: [0], points: [[0, 0]] }), layerMsg(1, 0), layerMsg(2, 0));
  assert.throws(() => paint(layers().surfaces, kept.buffer, 0, kept.length), /operation in a kept layer/);
});

// ---- Conversions of the API ----

test('a style in camelCase is the property list of the core, and back', () => {
  const style = {
    lineColor: '#3b82f6',
    lineWidth: 2,
    lineDash: 'dotted',
    fillColor: 'rgba(255, 0, 0, 0.5)',
    textAlign: 'right',
    text: 'note',
    levels: [{ ratio: 0.5, color: '#fff' }, { ratio: 1, color: 0x00000000, visible: false, label: 'top' }],
    icon: 7,
    stopRatio: 0.5,
    showPrice: false,
  };
  const properties = propertiesOf(style);
  assert.deepEqual(properties, [
    [1, 0x3b82f6ff],
    [2, 2],
    [3, 2],
    [4, 0xff000080],
    [12, 2],
    [11, 'note'],
    [10, [{ ratio: 0.5, rgba: 0xffffffff, visible: true }, { ratio: 1, rgba: 0, visible: false, label: 'top' }]],
    [17, 7],
    [24, 0.5],
    [22, false],
  ]);
  assert.deepEqual(styleOf(properties), {
    lineColor: '#3b82f6ff',
    lineWidth: 2,
    lineDash: 'dotted',
    fillColor: '#ff000080',
    textAlign: 'right',
    text: 'note',
    levels: [{ ratio: 0.5, color: '#ffffffff', visible: true }, { ratio: 1, color: '#00000000', visible: false, label: 'top' }],
    icon: 7,
    stopRatio: 0.5,
    showPrice: false,
  });
  assert.deepEqual(propertiesOf(undefined), []);
  assert.deepEqual(propertiesOf({ lineColor: undefined }), []);
});

test('a style the core would refuse is refused before it is sent, with the name of what is wrong', () => {
  for (const [style, pattern] of [
    [{ colour: 'red' }, /there is no drawing property "colour"/],
    [{ lineWidth: 0 }, /lineWidth 0 is not a number above 0 and at most 16/],
    [{ lineWidth: 17 }, /lineWidth 17/],
    [{ fontSize: 3 }, /fontSize 3 is not a number from 4 to 96/],
    [{ stopRatio: Number.NaN }, /stopRatio/],
    [{ scaleRatio: 0 }, /scaleRatio 0 is not a number above 0$/],
    [{ scaleRatio: -1 }, /scaleRatio -1 is not a number above 0$/],
    [{ lineDash: 'wavy' }, /lineDash \(solid, dashed, dotted\)/],
    [{ icon: 1.5 }, /icon 1.5 is not a whole number from 0 to 255/],
    [{ extendLeft: 1 }, /extendLeft 1 is not true or false/],
    [{ text: 'x'.repeat(4097) }, /text is not a string of at most 4096 bytes/],
    [{ lineColor: 'nope' }, /lineColor/],
    [{ levels: {} }, /levels is not a list/],
    [{ levels: Array.from({ length: 33 }, () => ({ ratio: 1, color: '#fff' })) }, /at most 32 levels/],
    [{ levels: [{ ratio: Infinity, color: '#fff' }] }, /level 0 has ratio Infinity/],
    [{ levels: [null] }, /level 0 is not an object/],
    ['red', /the style "red" is not an object/],
  ]) {
    assert.throws(() => propertiesOf(style), { message: pattern }, JSON.stringify(style));
  }
});

test('anchors are times and prices, or places on the plot for a screen tool', () => {
  assert.deepEqual(anchorsOf([{ time: T0 + 0.4, price: 1 }], 10), [{ time: T0, price: 1 }]);
  assert.deepEqual(anchorsOf([{ x: 0.25, y: 1 }], 51), [{ time: 250_000, price: 1 }]);
  assert.throws(() => anchorsOf([{ x: 0.25, y: 1 }], 10), /anchor 0 is .* not \{ time, price \}/);
  assert.throws(() => anchorsOf([{ time: T0, price: 1 }], 53), /anchor 0 is not \{ x, y \}/);
  assert.throws(() => anchorsOf([{ x: 1.5, y: 0 }], 51), /fractions of the plot/);
  assert.throws(() => anchorsOf([{ time: T0, price: Infinity }], 10), /finite price/);
  assert.throws(() => anchorsOf('x', 10), /not a list/);
  assert.deepEqual(drawingOf({ id: 3, tool: 51, pane: 0, flags: 6, z: 2, anchors: [{ time: 500_000, price: 0.25 }], properties: [] }), {
    id: 3,
    tool: 'anchored_text',
    pane: 0,
    z: 2,
    locked: false,
    hidden: true,
    selected: true,
    selectable: true,
    excludeFromExport: false,
    excludeFromUndo: false,
    anchors: [{ x: 0.5, y: 0.25 }],
    style: {},
  });
  assert.equal(drawingOf({ ...HLINE, tool: 999 }).tool, 999, 'a tool this version does not name keeps its number');
});

// ---- chart.drawings on a scripted core ----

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

/** A chart on a scripted core. `frame()` settles, paints, and returns the commands sent, decoded. */
async function scripted(t) {
  const fake = browser(t);
  let core;
  interceptLoad(t, Engine, (engine) => {
    core = scriptCore(engine);
  });
  const chart = createChart(fake.container, { wasm: stubCore() });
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
  return { fake, core, chart, errors, sent, frame };
}

test('every method of chart.drawings and of a handle sends its command, in the order of the calls', async (t) => {
  const { chart, frame, errors } = await scripted(t);
  const d = chart.drawings;
  d.setTool('trend_line', { stay: true });
  const line = d.add('trend_line', LINE, { lineColor: '#3b82f6' });
  const fib = d.add('fib_retracement', LINE, { levels: [{ ratio: 0.618, color: '#f59e0b', label: 'golden' }] }, { pane: 2, locked: true, hidden: true, z: -1 });
  assert.deepEqual([line.id, fib.id], [1, 2]);
  line.update(null, { lineWidth: 2 });
  line.update([{ time: T0, price: 1 }, { time: T1, price: 2 }]);
  line.lock();
  line.lock(false);
  line.hide(true);
  line.select();
  line.toFront();
  line.toBack();
  line.remove();
  d.remove(2);
  d.clear();
  d.undo();
  d.redo();
  d.setMagnet('strong');
  d.import({ version: 1, drawings: [] }, { replace: true });
  d.import('{"version":1,"drawings":[]}');
  d.setDefaults('horizontal_line', { lineColor: '#f59e0b', lineDash: 'dashed' });
  d.get(0x80000003).select();
  d.get(5).select(false); // select takes no argument: it always selects
  const commands = await frame();
  assert.deepEqual(errors, []);
  const strip = ({ len, ...rest }) => rest;
  assert.deepEqual(commands.map(strip), [
    { name: 'SetTool', tool: 10, flags: 1 },
    { name: 'AddDrawing', id: 1, tool: 10, pane: 0, drawingFlags: 0, z: 0, anchors: [[T0, 100], [T1, 110.5]], entries: [[1, 1, 0x3b82f6ff]], blocks: [] },
    {
      name: 'AddDrawing',
      id: 2,
      tool: 70,
      pane: 2,
      drawingFlags: 3,
      z: -1,
      anchors: [[T0, 100], [T1, 110.5]],
      entries: [[10, 6, 1]],
      blocks: [[5, 'golden'], [6, [...level(0.618, 1, 0).map((b, i) => (i >= 8 && i < 12 ? [0xff, 0x0b, 0x9e, 0xf5][i - 8] : b))]]],
    },
    { name: 'UpdateDrawing', id: 1, pane: 0xffffffff, anchors: [], reserved: 0, entries: [[2, 2, 2]], blocks: [] },
    { name: 'UpdateDrawing', id: 1, pane: 0xffffffff, anchors: [[T0, 1], [T1, 2]], reserved: 0, entries: [], blocks: [] },
    { name: 'SetDrawingFlags', id: 1, mask: 1, values: 1, reserved: 0 },
    { name: 'SetDrawingFlags', id: 1, mask: 1, values: 0, reserved: 0 },
    { name: 'SetDrawingFlags', id: 1, mask: 2, values: 2, reserved: 0 },
    { name: 'SetDrawingFlags', id: 1, mask: 4, values: 4, reserved: 0 },
    { name: 'ReorderDrawing', id: 1, op: 0 },
    { name: 'ReorderDrawing', id: 1, op: 1 },
    { name: 'RemoveDrawing', id: 1, reserved: 0 },
    { name: 'RemoveDrawing', id: 2, reserved: 0 },
    { name: 'RemoveDrawing', id: 0xffffffff, reserved: 0 },
    { name: 'Undo' },
    { name: 'Redo' },
    { name: 'SetMagnet', mode: 2, reserved: 0 },
    { name: 'ImportDrawings', importFlags: 1, json: '{"version":1,"drawings":[]}' },
    { name: 'ImportDrawings', importFlags: 0, json: '{"version":1,"drawings":[]}' },
    { name: 'SetToolDefaults', tool: 13, reserved: 0, entries: [[1, 1, 0xf59e0bff], [3, 3, 1]], blocks: [] },
    { name: 'SetDrawingFlags', id: 0x80000003, mask: 4, values: 4, reserved: 0 },
    { name: 'SetDrawingFlags', id: 5, mask: 4, values: 4, reserved: 0 },
  ]);
});

test('the AddDrawing of the specification’s example is what chart.drawings.add sends', async (t) => {
  const { chart, core } = await scripted(t);
  core.submits.length = 0;
  chart.drawings.add('trend_line', LINE, { lineColor: 0x3b82f6ff }, { id: 7 });
  await settle();
  chart.redraw();
  const bytes = join(...core.submits);
  const wanted = example('`0x0021` AddDrawing');
  const at = bytes.findIndex((_, i) => wanted.every((b, k) => bytes[i + k] === b));
  assert.ok(at >= 0, 'the example is in what was submitted');
  // Ids go on from the highest one given.
  assert.equal(chart.drawings.add('ray', LINE).id, 8);
});

test('a mistake in a call is reported through on("error"), and the calls after it still go', async (t) => {
  const { chart, frame, errors } = await scripted(t);
  const d = chart.drawings;
  d.setTool('lasso');
  d.add('trend_line', [{ time: T0 }]);
  d.add('trend_line', LINE, { lineWidth: 99 });
  d.add('trend_line', LINE, {}, { id: 0 });
  d.add('trend_line', LINE, {}, { pane: -1 });
  d.setMagnet('sticky');
  d.import(42);
  d.get(0).remove();
  d.setTool('cursor');
  const commands = await frame();
  const patterns = [
    /^nxaiTick: there is no drawing tool "lasso"; the tools are cursor, dot,/,
    /anchor 0 is .*not \{ time, price \}/,
    /lineWidth 99/,
    /drawing id 0 is not a whole number from 1 to 2147483647/,
    /pane -1 is not a pane id/,
    /magnet "sticky" is not one of off, weak, strong/,
    /import needs the document that export gave/,
    /drawing id 0 is not a whole number/,
  ];
  assert.equal(errors.length, patterns.length);
  patterns.forEach((pattern, i) => assert.match(errors[i].message, pattern));
  assert.deepEqual(commands.map((command) => command.name), ['SetTool']);
});

test('calls made before the chart is ready wait for it, in order', async (t) => {
  const fake = browser(t);
  let core;
  interceptLoad(t, Engine, (engine) => {
    core = scriptCore(engine);
  });
  const chart = createChart(fake.container, { wasm: stubCore() });
  fake.track(chart);
  chart.drawings.setMagnet('weak');
  const handle = chart.drawings.add('horizontal_line', [{ time: T0, price: 1 }]);
  handle.lock();
  await chart.ready;
  await settle();
  fake.refresh();
  const names = core.submits.flatMap(decodeCommands).map((command) => command.name);
  assert.deepEqual(names.filter((name) => ['SetMagnet', 'AddDrawing', 'SetDrawingFlags'].includes(name)), ['SetMagnet', 'AddDrawing', 'SetDrawingFlags']);
});

test('the events of the drawings engine reach chart.on as drawings, ids, tools and refusals', async (t) => {
  const { chart, core, frame, errors } = await scripted(t);
  const seen = [];
  for (const name of ['drawing:created', 'drawing:changed', 'drawing:removed', 'selection', 'tool', 'drawing:rejected']) {
    chart.on(name, (value) => seen.push([name, value]));
  }
  chart.drawings.setMagnet('off'); // loads the module
  await frame();
  const u32s = (...values) => new Uint8Array(new Uint32Array(values).buffer);
  core.frames.push({
    events: join(
      example('`0x0214` ToolChanged'),
      example('`0x0210` DrawingCreated'),
      example('`0x0211` DrawingChanged'),
      example('`0x0213` SelectionChanged'),
      msg(0x0213, u32s(0, 0)),
      example('`0x0212` DrawingRemoved'),
      example('`0x0216` DrawingRejected'),
      msg(0x0214, u32s(999, 1)),
    ),
  });
  chart.redraw();
  await settle();
  const hline = { id: 9, tool: 'horizontal_line', pane: 0, z: 1, locked: false, hidden: false, selected: false, selectable: true, excludeFromExport: false, excludeFromUndo: false, anchors: [{ time: T0, price: 105.25 }], style: { lineColor: '#f59e0bff' } };
  assert.deepEqual(seen, [
    ['tool', { tool: 'trend_line', stay: false }],
    ['drawing:created', hline],
    ['drawing:changed', { ...hline, locked: true, anchors: [{ time: T0, price: 106 }] }],
    ['selection', { id: 7 }],
    ['selection', { id: null }],
    ['drawing:removed', { id: 7 }],
    ['drawing:rejected', { id: 12, code: 1, reason: 'unknown-tool' }],
    ['tool', { tool: 999, stay: true }],
  ]);
  assert.deepEqual(errors, []);
});

test('a refusal with no drawing:rejected handler goes to on("error")', async (t) => {
  const { chart, core, frame, errors } = await scripted(t);
  chart.drawings.undo();
  await frame();
  core.frames.push({ events: example('`0x0216` DrawingRejected') });
  chart.redraw();
  await settle();
  assert.equal(errors.length, 1);
  assert.equal(errors[0].message, 'nxaiTick: drawing 12 was refused: unknown-tool');
  assert.deepEqual([errors[0].id, errors[0].code, errors[0].reason], [12, 1, 'unknown-tool']);
});

test('export resolves with the parsed document of the Exported that answers it, and destroy refuses one that waits', async (t) => {
  const { chart, core, frame, sent } = await scripted(t);
  const first = chart.drawings.export();
  const second = chart.drawings.export();
  const commands = await frame();
  assert.deepEqual(commands.map((c) => [c.name, c.request]), [['ExportDrawings', 1], ['ExportDrawings', 2]]);
  const json = utf8('{"version":1,"drawings":[{"id":1}]}');
  const exported = (request) => msg(0x0215, join(new Uint8Array(new Uint32Array([request, json.length]).buffer), json, new Uint8Array((8 - (json.length % 8)) % 8)));
  core.frames.push({ events: join(exported(2), exported(1), exported(99)) });
  chart.redraw();
  assert.deepEqual(await second, { version: 1, drawings: [{ id: 1 }] });
  assert.deepEqual(await first, { version: 1, drawings: [{ id: 1 }] });
  const late = chart.drawings.export();
  await settle();
  sent();
  chart.destroy();
  await assert.rejects(late, /destroyed before the export came/);
});

test('with the chart focused, the keys of the drawings are forwarded as Key commands, and the others are not', async (t) => {
  const { chart, fake, frame } = await scripted(t);
  chart.drawings.setMagnet('off');
  await frame();
  assert.equal(fake.wrapper.tabIndex, 0, 'the chart can take the focus');
  const keys = [
    ['Delete', {}, 1, 0, true],
    ['Backspace', {}, 1, 0, true],
    ['Escape', {}, 2, 0, true],
    ['Enter', {}, 3, 0, true],
    ['z', { metaKey: true }, 4, 8, true],
    ['Z', { metaKey: true, shiftKey: true }, 5, 9, true],
    ['z', { ctrlKey: true }, 4, 2, true],
    ['d', { ctrlKey: true }, 6, 2, true],
    ['Shift', { shiftKey: true }, 0, 1, false],
    ['a', {}, -1],
    ['d', {}, -1],
    ['ArrowLeft', {}, -1],
  ];
  const prevented = [];
  for (const [key, mods] of keys) prevented.push(fake.wrapper.dispatch('keydown', { key, ...mods }).defaultPrevented);
  // A key that is let go says nothing, except a modifier.
  fake.wrapper.dispatch('keyup', { key: 'Delete' });
  fake.wrapper.dispatch('keyup', { key: 'Shift' });
  const commands = await frame();
  assert.deepEqual(
    commands.map((c) => [c.key, c.modifiers]),
    [...keys.filter(([, , key]) => key >= 0).map(([, , key, modifiers]) => [key, modifiers]), [0, 0]],
  );
  assert.deepEqual(prevented, keys.map(([, , , , prevent]) => !!prevent));
  // Destroyed, the chart lets the keys go.
  chart.destroy();
  assert.equal(fake.wrapper.listeners.filter((entry) => entry.type.startsWith('key')).length, 0);
});

test('a chart that never uses chart.drawings never loads the module and paints no Path', async (t) => {
  // The module is shared by every chart of the page, so this only checks the gate: no key listener.
  const { fake } = await scripted(t);
  await settle();
  assert.equal(fake.wrapper.listeners.filter((entry) => entry.type.startsWith('key')).length, 0);
});

// ---- The real core, end to end ----

const BTC = fixture('binance-spot-klines-1h-btcusdt-500.json').map(([time, o, h, l, c, v]) => ({ time, open: +o, high: +h, low: +l, close: +c, volume: +v }));

/** A chart on the real core with 500 recorded bars. `step()` lets everything happen; `events` holds what chart.on reported. */
async function real(t, size = { width: 800, height: 400 }) {
  const fake = browser(t, size);
  let submits = [];
  interceptLoad(t, Engine, (engine) => {
    submits = recordSubmits(engine);
  });
  const chart = createChart(fake.container, { wasm });
  fake.track(chart);
  const events = [];
  const errors = [];
  chart.on('error', (error) => errors.push(error));
  for (const name of ['drawing:created', 'drawing:changed', 'drawing:removed', 'selection', 'tool', 'drawing:rejected']) {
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
  /** The values of the events called `name` since the last take, or every event as `[name, value]`; forgets them all. */
  const take = (name) => {
    const out = name ? events.filter(([n]) => n === name).map(([, value]) => value) : [...events];
    events.length = 0;
    return out;
  };
  /** An export, with the frames that answer it. */
  const exported = async () => {
    const answer = chart.drawings.export();
    await step();
    return answer;
  };
  const press = (kind, x, y, buttons) =>
    fake.wrapper.dispatch(kind, { pointerId: 1, pointerType: 'mouse', clientX: x, clientY: y, buttons });
  const click = (x, y) => {
    press('pointerdown', x, y, 1);
    press('pointerup', x, y, 0);
  };
  return { fake, chart, events, errors, step, take, exported, press, click, submits: () => submits };
}

/** Anchors for `count` points of a data tool, on the recorded bars. */
const dataAnchors = (count) =>
  Array.from({ length: count }, (_, i) => ({ time: BTC[380 + 15 * i].time, price: BTC[380 + 15 * i].close * (1 + 0.002 * (i % 2)) }));
/** A value for a property key that each tool takes. */
const SAMPLE = { 1: '#22c55e', 2: 2, 3: 'dashed', 4: 'rgba(34,197,94,0.2)', 5: '#ffffff', 6: 14, 7: true, 8: true, 9: true, 10: [{ ratio: 0.5, color: '#f59e0b' }], 11: 'hello', 12: 'center', 13: '#111827', 14: '#374151', 17: 3, 18: '#22c55e', 19: '#ef4444', 20: true, 21: true, 22: true, 23: true, 24: 0.5, 25: 25 };
const camel = (key) => dp.PROPERTY_NAMES[key - 1].replace(/_(.)/g, (_, c) => c.toUpperCase());

test('on the real core, every tool of the table is made by code with every property it has, and painted on layer 1', async (t) => {
  const { chart, fake, step, take, errors } = await real(t);
  const tools = TOOL_TABLE.filter((row) => !row.cursor);
  assert.equal(tools.length, 86, 'the 91 tools of the catalog less the 5 cursor tools');
  for (const row of tools) {
    const anchors = row.screen ? [{ x: 0.3, y: 0.4 }] : dataAnchors(row.anchors);
    const style = Object.fromEntries(row.keys.map((key) => [camel(key), SAMPLE[key]]));
    chart.drawings.add(row.name, anchors, style);
  }
  fake.log.length = 0;
  await step();
  assert.deepEqual(errors, []);
  const made = take('drawing:created');
  assert.deepEqual(made.map((d) => d.tool), tools.map((row) => row.name));
  for (const [i, drawing] of made.entries()) {
    const row = tools[i];
    assert.equal(drawing.anchors.length, row.anchors, row.name);
    for (const key of row.keys) assert.ok(camel(key) in drawing.style, `${row.name} has ${camel(key)}`);
  }
  assert.deepEqual(made[tools.findIndex((row) => row.name === 'anchored_text')].anchors, [{ x: 0.3, y: 0.4 }]);
  // Painted on the drawings layer, with paths among the shapes.
  const onLayer1 = fake.log.filter((entry) => entry.layer === 1);
  assert.ok(onLayer1.some((entry) => entry.op === 'fill'), 'a filled path');
  assert.ok(onLayer1.some((entry) => entry.op === 'stroke'), 'a stroked line');
  assert.ok(onLayer1.some((entry) => entry.op === 'fillText'), 'a text');
});

test('on the real core, every tool is made by the pointer, and disarms itself after one drawing', async (t) => {
  const { chart, step, take, click, press, fake, errors } = await real(t);
  const points = [
    [200, 150],
    [400, 250],
    [300, 110],
    [520, 200],
    [600, 130],
    [660, 240],
    [720, 160],
  ];
  for (const row of TOOL_TABLE.filter((r) => !r.cursor)) {
    chart.drawings.setTool(row.name);
    await step();
    assert.deepEqual(take('tool'), [{ tool: row.name, stay: false }], row.name);
    if (row.name === 'brush' || row.name === 'highlighter') {
      press('pointerdown', 200, 150, 1);
      for (let i = 1; i <= 6; i++) press('pointermove', 200 + 30 * i, 150 + 10 * i, 1);
      press('pointerup', 380, 210, 0);
    } else if (row.more) {
      click(...points[0]);
      click(...points[1]);
      click(...points[2]);
      click(...points[2]);
      fake.wrapper.dispatch('dblclick', { clientX: points[2][0], clientY: points[2][1] });
    } else {
      for (let i = 0; i < row.anchors; i++) click(...points[i]);
    }
    await step();
    const made = take();
    const created = made.filter(([name]) => name === 'drawing:created').map(([, d]) => d);
    assert.equal(created.length, 1, `${row.name}: ${JSON.stringify(made)}`);
    assert.equal(created[0].tool, row.name);
    if (row.more && row.name !== 'brush' && row.name !== 'highlighter') assert.equal(created[0].anchors.length, 3, row.name);
    else if (!row.more) assert.equal(created[0].anchors.length, row.anchors, row.name);
    assert.deepEqual(made.filter(([name]) => name === 'tool').map(([, v]) => v), [{ tool: 'cursor', stay: false }], `${row.name} disarms`);
    assert.ok(made.some(([name, v]) => name === 'selection' && v.id === created[0].id), `${row.name} is selected`);
    assert.ok(created[0].id >= 0x80000000, 'the core numbers what the user makes');
    chart.drawings.clear();
    await step();
    take();
  }
  assert.deepEqual(errors, []);
});

test('on the real core, a dragged drawing repaints only the overlay until it is let go', async (t) => {
  const { chart, step, take, press, fake } = await real(t);
  chart.drawings.add('horizontal_line', [{ time: BTC[450].time, price: BTC[450].close }]);
  await step();
  const [line] = take('drawing:created');
  // Where is it? The core draws it as a line across the plot, on layer 1.
  const strokes = fake.log.filter((entry) => entry.layer === 1 && entry.op === 'stroke');
  const y = strokes.at(-1).segments[0][1];
  fake.log.length = 0;
  press('pointerdown', 300, y, 1);
  await step();
  take();
  const cleared = () => [...new Set(fake.log.filter((entry) => entry.op === 'clearRect').map((entry) => entry.layer))].sort();
  // The first move takes it off the drawings layer onto the overlay; the moves after that
  // repaint the overlay alone.
  for (let i = 1; i <= 4; i++) {
    fake.log.length = 0;
    press('pointermove', 300, y + 10 * i, 1);
    await step();
    assert.deepEqual(cleared(), i === 1 ? [1, 2] : [2], `move ${i}`);
  }
  fake.log.length = 0;
  press('pointerup', 300, y + 40, 0);
  await step();
  assert.ok(cleared().includes(1), 'layer 1 is painted again at the end');
  const changed = take('drawing:changed');
  assert.ok(changed.length >= 1);
  assert.equal(changed.at(-1).id, line.id);
  assert.ok(changed.at(-1).anchors[0].price < line.anchors[0].price, 'it went down');
});

test('on the real core, export and import give back the same drawings', async (t) => {
  const { chart, step, take, exported } = await real(t);
  chart.drawings.add('trend_line', dataAnchors(2), { lineColor: '#22c55e', lineWidth: 3, extendRight: true });
  chart.drawings.add('fib_retracement', dataAnchors(2), { levels: [{ ratio: 0, color: '#787b86' }, { ratio: 0.618, color: '#f59e0b', label: 'golden' }] }, { locked: true, z: 4 });
  chart.drawings.add('text', dataAnchors(1), { text: 'Ünïcödé\nline two', fontSize: 18 });
  chart.drawings.add('anchored_note', [{ x: 0.1, y: 0.2 }], { text: 'pinned' }, { hidden: true });
  await step();
  const made = take('drawing:created');
  assert.equal(made.length, 4);
  const document = await exported();
  assert.equal(document.version, 1);
  assert.equal(document.drawings.length, 4);
  // Kept as text, the way a page would keep it.
  const saved = JSON.stringify(document);
  chart.drawings.clear();
  await step();
  assert.equal(take('drawing:removed').length, 4);
  assert.deepEqual((await exported()).drawings, []);
  chart.drawings.import(saved);
  await step();
  // The document lists the drawings in painting order (by z), so they come back in that order.
  const byId = (list) => [...list].sort((a, b) => a.id - b.id);
  const back = take('drawing:created');
  assert.deepEqual(byId(back), byId(made));
  assert.deepEqual(back.map((d) => d.id), [1, 3, 4, 2]);
  assert.deepEqual(await exported(), document);
  // Importing again without replace adds copies with new ids; with replace, the copies go.
  chart.drawings.import(document);
  await step();
  const copies = take('drawing:created');
  assert.equal(copies.length, 4);
  assert.ok(copies.every((copy) => !made.some((d) => d.id === copy.id)), 'ids that are in use are renumbered');
  chart.drawings.import(document, { replace: true });
  await step();
  assert.equal(take('drawing:removed').length, 8);
  assert.equal((await exported()).drawings.length, 4);
});

test('on the real core, undo and redo step through creations, changes and removals, also by key', async (t) => {
  const { chart, step, take, fake } = await real(t);
  const line = chart.drawings.add('horizontal_line', [{ time: BTC[450].time, price: 60_000 }], { lineColor: '#ef4444' });
  await step();
  assert.equal(take('drawing:created').length, 1);
  line.update([{ time: BTC[450].time, price: 61_000 }]);
  await step();
  assert.equal(take('drawing:changed')[0].anchors[0].price, 61_000);
  chart.drawings.undo();
  await step();
  assert.equal(take('drawing:changed')[0].anchors[0].price, 60_000);
  chart.drawings.undo();
  await step();
  assert.deepEqual(take('drawing:removed'), [{ id: line.id }]);
  chart.drawings.redo();
  await step();
  assert.equal(take('drawing:created')[0].id, line.id);
  // By key: select, Delete, then Cmd+Z brings it back and Shift+Cmd+Z removes it again.
  line.select();
  await step();
  take();
  fake.wrapper.dispatch('keydown', { key: 'Delete' });
  await step();
  assert.deepEqual(take('drawing:removed'), [{ id: line.id }]);
  fake.wrapper.dispatch('keydown', { key: 'z', metaKey: true });
  await step();
  assert.equal(take('drawing:created')[0].id, line.id);
  fake.wrapper.dispatch('keydown', { key: 'z', metaKey: true, shiftKey: true });
  await step();
  assert.deepEqual(take('drawing:removed'), [{ id: line.id }]);
});

test('on the real core, Cmd+D clones the selected drawing, and Escape clears the selection', async (t) => {
  const { chart, step, take, fake } = await real(t);
  const line = chart.drawings.add('trend_line', dataAnchors(2));
  await step();
  line.select();
  await step();
  take();
  fake.wrapper.dispatch('keydown', { key: 'd', metaKey: true });
  await step();
  const [clone] = take('drawing:created');
  assert.equal(clone.tool, 'trend_line');
  assert.notEqual(clone.id, line.id);
  fake.wrapper.dispatch('keydown', { key: 'Escape' });
  await step();
  assert.deepEqual(take('selection').at(-1), { id: null });
});

test('on the real core, drawings the engine cannot make are refused with their reason', async (t) => {
  const { chart, step, take, errors, events } = await real(t);
  chart.drawings.add('trend_line', dataAnchors(1), {}, { id: 50 });
  chart.drawings.add('cross_line', dataAnchors(1), { text: 'no text here' }, { id: 51 });
  chart.drawings.add('horizontal_line', dataAnchors(1), {}, { id: 52, pane: 9 });
  chart.drawings.add('horizontal_line', dataAnchors(1), {}, { id: 53 });
  chart.drawings.add('vertical_line', dataAnchors(1), {}, { id: 53 });
  chart.drawings.get(77).remove();
  chart.drawings.import('{"version":1,');
  chart.drawings.add('ray', dataAnchors(2)); // the calls after a refusal still happen
  await step();
  assert.deepEqual(errors, []);
  const created = events.filter(([name]) => name === 'drawing:created').map(([, d]) => d.tool);
  assert.deepEqual(created, ['horizontal_line', 'ray'], 'drawing 53 once, and the ray');
  assert.deepEqual(take('drawing:rejected'), [
    { id: 50, code: 2, reason: 'anchor-count' },
    { id: 51, code: 3, reason: 'bad-property' },
    { id: 52, code: 4, reason: 'unknown-pane' },
    { id: 53, code: 6, reason: 'id-in-use' },
    { id: 77, code: 5, reason: 'unknown-drawing' },
    { id: 0, code: 7, reason: 'bad-json' },
  ]);
});

test('on the real core, a drawing goes in the pane of an indicator given by its handle, as soon as it exists', async (t) => {
  const { chart, step, take, errors } = await real(t);
  const rsi = chart.addIndicator('rsi');
  // `rsi.pane` is not known yet here; the handle is read when the call is applied.
  chart.drawings.add('horizontal_line', [{ time: BTC[450].time, price: 70 }], {}, { pane: rsi });
  await step();
  assert.deepEqual(errors, []);
  const [line] = take('drawing:created');
  assert.ok(rsi.pane > 0);
  assert.equal(line.pane, rsi.pane);
});

test('on the real core, setDefaults gives new drawings of a tool their style, and lock and hide change the flags', async (t) => {
  const { chart, step, take } = await real(t);
  chart.drawings.setDefaults('horizontal_line', { lineColor: '#f59e0b', lineDash: 'dashed' });
  const line = chart.drawings.add('horizontal_line', dataAnchors(1));
  await step();
  const [made] = take('drawing:created');
  assert.equal(made.style.lineColor, '#f59e0bff');
  assert.equal(made.style.lineDash, 'dashed');
  line.lock();
  line.hide();
  line.toFront();
  await step();
  const changed = take('drawing:changed');
  assert.deepEqual([changed.at(-1).locked, changed.at(-1).hidden], [true, true]);
  chart.drawings.setMagnet('strong');
  await step();
});

// ---- Selectable, export and undo flags; text on lines and boxes ----

test('the flags of a drawing: unselectable 8, no export 16, no undo 32, in the bytes and in the Drawing', () => {
  assert.deepEqual([dp.DRAWING_UNSELECTABLE, dp.DRAWING_NO_EXPORT, dp.DRAWING_NO_UNDO], [8, 16, 32]);
  assert.match(SPEC, /\| 3 \| 8 \| unselectable \|/);
  assert.match(SPEC, /\| 4 \| 16 \| no-export \|/);
  assert.match(SPEC, /\| 5 \| 32 \| no-undo \|/);
  const record = { id: 7, tool: 10, pane: 0, flags: 8 | 16 | 32 | 1, z: 0, anchors: LINE, properties: [] };
  const bytes = written(dp.addDrawingLength(record), (v, o) => dp.writeAddDrawing(v, o, record));
  assert.equal(new DataView(bytes.buffer, bytes.byteOffset).getUint32(20, true), 57);
  const drawing = drawingOf(record);
  assert.deepEqual([drawing.locked, drawing.selectable, drawing.excludeFromExport, drawing.excludeFromUndo], [true, false, true, true]);
  const plain = drawingOf({ ...record, flags: 0 });
  assert.deepEqual([plain.selectable, plain.excludeFromExport, plain.excludeFromUndo], [true, false, false]);
});

test('chart.drawings.add takes selectable, excludeFromExport and excludeFromUndo as flags', async (t) => {
  const { chart, frame, errors } = await scripted(t);
  chart.drawings.add('trend_line', LINE, {}, { selectable: false });
  chart.drawings.add('trend_line', LINE, {}, { excludeFromExport: true, excludeFromUndo: true, locked: true });
  chart.drawings.add('trend_line', LINE, {}, { selectable: true, excludeFromExport: false, excludeFromUndo: false });
  const commands = await frame();
  assert.deepEqual(errors, []);
  assert.deepEqual(commands.map((c) => c.drawingFlags), [8, 1 | 16 | 32, 0]);
});

test('text, textColor, fontSize, textAlign, extendLeft, extendRight and showPrice are the properties of the lines and the rectangle', async (t) => {
  const { chart, frame, errors } = await scripted(t);
  const style = { text: 'Level', textColor: '#ef4444', fontSize: 14, textAlign: 'right' };
  chart.drawings.add('trend_line', LINE, { ...style, showPrice: true });
  chart.drawings.add('horizontal_line', [LINE[0]], style);
  chart.drawings.add('vertical_line', [LINE[0]], style);
  chart.drawings.add('rectangle', LINE, { ...style, extendLeft: true, extendRight: true });
  const commands = await frame();
  assert.deepEqual(errors, []);
  const keys = (c) => c.entries.map(([key]) => key).sort((a, b) => a - b);
  assert.deepEqual(keys(commands[0]), [5, 6, 11, 12, 22]);
  assert.deepEqual(keys(commands[1]), [5, 6, 11, 12]);
  assert.deepEqual(keys(commands[2]), [5, 6, 11, 12]);
  assert.deepEqual(keys(commands[3]), [5, 6, 7, 8, 11, 12]);
  // The core's reply, read back by name.
  assert.deepEqual(styleOf([[11, 'Level'], [12, 2], [22, true], [7, true]]), { text: 'Level', textAlign: 'right', showPrice: true, extendLeft: true });
});

test('on the real core, an unselectable drawing is not hit, left out of the export, and no step of undo', async (t) => {
  const { chart, step, take, exported, errors } = await real(t);
  const one = chart.drawings.add('horizontal_line', dataAnchors(1), {}, { selectable: false, excludeFromExport: true, excludeFromUndo: true });
  const two = chart.drawings.add('trend_line', dataAnchors(2));
  await step();
  const made = take('drawing:created');
  assert.deepEqual(made.map((d) => [d.selectable, d.excludeFromExport, d.excludeFromUndo]), [[false, true, true], [true, false, false]]);
  assert.deepEqual((await exported()).drawings.map((d) => d.id), [two.id]);
  const document = JSON.stringify(await exported());
  assert.ok(!document.includes('selectable') && !document.includes('excludeFromUndo'));
  // Undo takes the trend line away and leaves the other.
  chart.drawings.undo();
  await step();
  assert.deepEqual(take('drawing:removed').map((r) => r.id), [two.id]);
  chart.drawings.undo();
  await step();
  assert.deepEqual(take('drawing:removed'), []);
  assert.deepEqual(errors, []);
  assert.ok(one.id > 0);
});

test('on the real core, a line or a rectangle with a text is painted with it', async (t) => {
  const { chart, step, fake, errors } = await real(t);
  chart.drawings.add('horizontal_line', [{ time: BTC[450].time, price: BTC[450].close }], { text: 'Resistance', textAlign: 'left' });
  chart.drawings.add('rectangle', dataAnchors(2), { text: 'Zone', extendRight: true });
  fake.log.length = 0;
  await step();
  assert.deepEqual(errors, []);
  const texts = fake.log.filter((e) => e.layer === 1 && e.op === 'fillText').map((e) => e.text);
  assert.ok(texts.some((text) => String(text).includes('Resistance')), 'the line text');
  assert.ok(texts.some((text) => String(text).includes('Zone')), 'the box text');
});

test('a click right after the first setTool, while the drawings module loads, places the first point', async (t) => {
  const { chart, step, take, click, press, errors } = await real(t);
  chart.drawings.setTool('trend_line');
  // At once: the module is still loading, and the click must wait for the SetTool.
  click(200, 200);
  await step();
  press('pointermove', 400, 120, 0);
  click(400, 120);
  await step();
  const created = take('drawing:created');
  assert.equal(created.length, 1, 'two clicks made one trend line');
  assert.equal(created[0].tool, 'trend_line');
  assert.equal(created[0].anchors.length, 2);
  assert.deepEqual(errors, []);
});

test('setTool("cursor") while a drawing is half placed cancels it, as Esc does', async (t) => {
  const { chart, step, take, click, press, errors } = await real(t);
  chart.drawings.setTool('trend_line');
  await step();
  click(200, 200);
  press('pointermove', 300, 150, 0);
  await step();
  chart.drawings.setTool('cursor');
  await step();
  press('pointermove', 400, 120, 0);
  click(400, 120);
  await step();
  assert.deepEqual(take('drawing:created'), [], 'nothing was drawn');
  assert.deepEqual(errors, []);
});

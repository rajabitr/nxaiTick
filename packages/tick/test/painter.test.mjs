import { test } from 'node:test';
import assert from 'node:assert/strict';
import { DEFAULT_FONT_FAMILY, fontString, paint } from '../dist/index.js';
import {
  baseFrame,
  clearing,
  clipClearMsg,
  clipSetMsg,
  fakeSurface,
  header,
  join,
  layerMsg,
  linesMsg,
  msg,
  rectsMsg,
  textMsg,
} from './helpers.mjs';

const error = (at, why) => ({ message: `nxaiTick: malformed display list at offset ${at} (${why})` });
const TRUNCATED = (at) => error(at, 'truncated');
const BAD_PAYLOAD = (at) => error(at, 'bad payload');

const FONTS = ['Inter, sans-serif', 'monospace'];

/** Three surfaces that share one log, as the three layers of a chart: 200 by 100 device pixels. */
function layers() {
  const log = [];
  const surfaces = [0, 1, 2].map((layer) => fakeSurface({ width: 200, height: 100, log, layer }));
  return { surfaces, log, base: surfaces[0], overlay: surfaces[1] };
}

/** Paints `bytes` on three fresh layers. Returns them and the number of messages. */
function painted(bytes, { ptr = 0, len = bytes.length, fonts = FONTS } = {}) {
  const memory = new Uint8Array(ptr + bytes.length + 64);
  memory.set(bytes, ptr);
  const target = layers();
  const ops = paint(target.surfaces, memory.buffer, ptr, len, fonts);
  return { ...target, ops };
}

/** Paints `bytes`, expects `expected` to be thrown, and returns the layers as they were left. */
function refused(bytes, expected, { len = bytes.length, prepare } = {}) {
  const memory = new Uint8Array(bytes.length + 64);
  memory.set(bytes);
  const target = layers();
  prepare?.(target);
  assert.throws(() => paint(target.surfaces, memory.buffer, 0, len, FONTS), expected);
  for (const surface of target.surfaces) {
    assert.equal(surface.depth, 0, 'no saved state is left behind');
    assert.equal(surface.saves, surface.restores, 'saves and restores balance');
  }
  return target;
}

/** What is drawn, without the bookkeeping: no save, restore, setTransform, clip or clearRect. */
const drawn = (log) => log.filter((entry) => ['fillRect', 'stroke', 'fillText'].includes(entry.op));

const CLEAR_BASE = clearing(200, 100, 0);
const CLEAR_OVERLAY = clearing(200, 100, 1);
const BLACK = rectsMsg(0x000000ff, [[1, 2, 3, 4]]);
const BLACK_RECT = { layer: 0, op: 'fillRect', fill: '#000000ff', x: 1, y: 2, w: 3, h: 4 };
const GOOD_CALL = { fill: '#000000ff', x: 1, y: 2, w: 3, h: 4 };

// ---- Frames and layers ----

test('a repainted layer is cleared, then painted; a kept layer is not touched', () => {
  const { log, ops, overlay } = painted(baseFrame(BLACK));
  assert.equal(ops, 4);
  assert.deepEqual(log, [...CLEAR_BASE, BLACK_RECT]);
  assert.deepEqual(overlay.calls, []);
});

test('clearing covers the whole backing store whatever transform is set, and puts the transform back', () => {
  const memory = baseFrame(BLACK);
  const { surfaces, base, log } = layers();
  base.setTransform(2, 0, 0, 2, 0, 0);
  log.length = 0;
  paint(surfaces, memory.buffer, 0, memory.length);
  assert.deepEqual(log.slice(0, 4), [
    { layer: 0, op: 'save' },
    { layer: 0, op: 'setTransform', m: [1, 0, 0, 1, 0, 0] },
    { layer: 0, op: 'clearRect', x: 0, y: 0, w: 200, h: 100 },
    { layer: 0, op: 'restore' },
  ]);
  assert.deepEqual(base.transform, [2, 0, 0, 2, 0, 0]);
});

test('the specification’s example frame keeps layers 0 and 1 and leaves layer 2 empty', () => {
  // docs/reference/protocol.md, "0x0103 Layer", Example.
  const bytes = Uint8Array.of(
    0x03, 0x01, 0x00, 0x00, 0x08, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00,
    0x03, 0x01, 0x00, 0x00, 0x08, 0x00, 0x00, 0x00,
    0x01, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00,
    0x03, 0x01, 0x00, 0x00, 0x08, 0x00, 0x00, 0x00,
    0x02, 0x00, 0x00, 0x00,
    0x01, 0x00, 0x00, 0x00,
  );
  assert.deepEqual(join(layerMsg(0, 0), layerMsg(1, 0), layerMsg(2, 1)), bytes);
  const { log, ops } = painted(bytes);
  assert.equal(ops, 3);
  assert.deepEqual(log, clearing(200, 100, 2));
});

test('operations go to the layer whose message came before them', () => {
  const bytes = join(
    layerMsg(0, 1),
    rectsMsg(0xff0000ff, [[1, 1, 1, 1]]),
    rectsMsg(0x00ff00ff, [[2, 2, 2, 2]]),
    layerMsg(1, 1),
    rectsMsg(0x0000ffff, [[3, 3, 3, 3]]),
    layerMsg(2, 0),
  );
  const { log, base, overlay, ops } = painted(bytes);
  assert.equal(ops, 6);
  assert.deepEqual(base.calls, [
    { fill: '#ff0000ff', x: 1, y: 1, w: 1, h: 1 },
    { fill: '#00ff00ff', x: 2, y: 2, w: 2, h: 2 },
  ]);
  assert.deepEqual(overlay.calls, [{ fill: '#0000ffff', x: 3, y: 3, w: 3, h: 3 }]);
  // Layer 0 is finished before layer 1 is cleared.
  assert.deepEqual(log.map((entry) => entry.layer), [0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 1]);
});

test('a frame that keeps every layer touches nothing', () => {
  const { log, ops } = painted(join(layerMsg(0, 0), layerMsg(1, 0), layerMsg(2, 0)));
  assert.equal(ops, 3);
  assert.deepEqual(log, []);
});

test('an empty frame paints nothing and clears nothing', () => {
  const { surfaces, log } = layers();
  assert.equal(paint(surfaces, new ArrayBuffer(8), 0, 0), 0);
  assert.deepEqual(log, []);
});

test('an empty frame does not look at its pointer', () => {
  // With a length of 0 the pointer is unspecified. It may even lie outside memory.
  const { surfaces, log } = layers();
  assert.equal(paint(surfaces, new ArrayBuffer(8), 4096, 0), 0);
  assert.deepEqual(log, []);
});

test('a frame is read from an offset inside memory, also an odd one', () => {
  for (const ptr of [64, 13]) {
    const { base, ops } = painted(baseFrame(rectsMsg(0x11223344, [[1.5, -2.25, 3, 4]])), { ptr });
    assert.equal(ops, 4);
    assert.deepEqual(base.calls, [{ fill: '#11223344', x: 1.5, y: -2.25, w: 3, h: 4 }], `ptr ${ptr}`);
  }
});

test('a Layer with another payload length is a bad payload', () => {
  for (const payload of [0, 16]) {
    const target = refused(join(msg(0x0103, new Uint8Array(payload)), layerMsg(1, 0)), BAD_PAYLOAD(0));
    assert.deepEqual(target.log, []);
  }
});

test('a Layer with a flag bit other than bit 0 is a bad payload', () => {
  for (const flags of [2, 3, 4, 0x80000000, 0x80000001, 0xffffffff]) {
    const target = refused(join(layerMsg(0, flags), layerMsg(1, 0)), BAD_PAYLOAD(0));
    assert.deepEqual(target.log, [], `flags ${flags}: the layer is not cleared`);
  }
});

test('layers must come in increasing order, each once', () => {
  // The second message of each frame is the one that is wrong.
  for (const [what, bytes] of [
    ['layer 0 twice', join(layerMsg(0, 1), layerMsg(0, 1))],
    ['layer 0 after layer 1', join(layerMsg(0, 0), layerMsg(1, 1), layerMsg(0, 1))],
    ['layer 1 twice', join(layerMsg(0, 0), layerMsg(1, 1), layerMsg(1, 1))],
  ]) {
    const at = bytes.length - 16;
    refused(bytes, error(at, 'layer out of order'), {});
    assert.ok(what);
  }
  // A frame that starts with layer 1 has skipped layer 0.
  const target = refused(join(layerMsg(1, 1), BLACK), error(0, 'layer out of order'));
  assert.deepEqual(target.log, [], 'nothing is cleared');
});

test('a layer this host has no surface for is refused', () => {
  const bytes = join(layerMsg(0, 0), layerMsg(1, 0), layerMsg(2, 0), layerMsg(3, 1), BLACK);
  const target = refused(bytes, error(48, 'unknown layer'));
  assert.deepEqual(target.log, []);
});

test('a frame that does not list every layer is refused once it has been painted', () => {
  const bytes = join(layerMsg(0, 1), BLACK);
  const target = refused(bytes, error(bytes.length, 'layer 1 missing'));
  assert.deepEqual(target.base.calls, [GOOD_CALL]);
});

test('an operation after a kept layer is refused, whatever it is', () => {
  for (const [name, op] of [
    ['RectBatch', BLACK],
    ['Lines', linesMsg(0x000000ff, 1, 0, [[0, 0, 1, 1]])],
    ['Text', textMsg({ text: 'x' })],
    ['ClipSet', clipSetMsg(0, 0, 1, 1)],
    ['ClipClear', clipClearMsg()],
  ]) {
    const target = refused(join(layerMsg(0, 0), op, layerMsg(1, 0)), error(16, 'operation in a kept layer'));
    assert.deepEqual(target.log, [], `${name}: nothing is painted`);
    // The same in the last layer, after the base was repainted.
    const last = refused(join(layerMsg(0, 1), layerMsg(1, 0), op), error(32, 'operation in a kept layer'));
    assert.deepEqual(last.log, CLEAR_BASE, name);
  }
});

test('an operation before the first Layer is refused', () => {
  const target = refused(join(BLACK, layerMsg(0, 1), layerMsg(1, 0)), error(0, 'operation before the first Layer'));
  assert.deepEqual(target.log, []);
});

test('the flags in the header of a draw operation are ignored, also on a Layer', () => {
  const bytes = baseFrame(BLACK, linesMsg(0x000000ff, 1, 0, []), textMsg({ text: 'x' }), clipSetMsg(0, 0, 9, 9), clipClearMsg());
  const view = new DataView(bytes.buffer);
  for (let at = 0; at < bytes.length; at += 8 + view.getUint32(at + 4, true)) view.setUint16(at + 2, 0xffff, true);
  const { base, ops, log } = painted(bytes);
  assert.equal(ops, 8);
  assert.deepEqual(base.calls, [GOOD_CALL]);
  assert.equal(drawn(log).length, 3);
});

test('a draw tag this painter does not know is skipped and counted, wherever it is', () => {
  const unknown = msg(0x01ff, new Uint8Array(16).fill(0xff));
  const bytes = join(
    layerMsg(0, 1),
    unknown,
    BLACK,
    msg(0x0109),
    msg(0x0000, new Uint8Array(8)),
    msg(0x0001, new Uint8Array(16)),
    msg(0x0201),
    layerMsg(1, 0),
    unknown, // after a kept layer: only a known operation is refused there
    layerMsg(2, 0),
  );
  const { log, ops } = painted(bytes);
  assert.equal(ops, 10);
  assert.deepEqual(log, [...CLEAR_BASE, BLACK_RECT]);
});

// ---- RectBatch ----

test('a RectBatch paints every rectangle in its color', () => {
  const { base } = painted(baseFrame(rectsMsg(0x3b82f6ff, [[1, 2, 3, 4], [5, 6, 7, 8]])));
  assert.deepEqual(base.calls, [
    { fill: '#3b82f6ff', x: 1, y: 2, w: 3, h: 4 },
    { fill: '#3b82f6ff', x: 5, y: 6, w: 7, h: 8 },
  ]);
});

test('the RectBatch example of the specification is painted', () => {
  // docs/reference/protocol.md, RectBatch: one rectangle at (1, 2), 3 by 4, color 0x11223344.
  const example = Uint8Array.of(
    0x01, 0x01, 0x00, 0x00, 0x18, 0x00, 0x00, 0x00,
    0x44, 0x33, 0x22, 0x11,
    0x01, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x80, 0x3f,
    0x00, 0x00, 0x00, 0x40,
    0x00, 0x00, 0x40, 0x40,
    0x00, 0x00, 0x80, 0x40,
  );
  assert.deepEqual(painted(baseFrame(example)).base.calls, [{ fill: '#11223344', x: 1, y: 2, w: 3, h: 4 }]);
});

test('a RectBatch with a count of 0 is one operation that fills nothing', () => {
  const batch = rectsMsg(0xff0000ff, []);
  assert.equal(batch.length, 16);
  const { base, ops } = painted(baseFrame(batch));
  assert.equal(ops, 4);
  assert.deepEqual(base.calls, []);
});

test('two batches are painted in order, each in its own color', () => {
  const { base } = painted(
    baseFrame(rectsMsg(0xff0000ff, [[1, 1, 1, 1], [2, 2, 2, 2]]), rectsMsg(0x00ff0080, [[3, 3, 3, 3]])),
  );
  assert.deepEqual(base.calls, [
    { fill: '#ff0000ff', x: 1, y: 1, w: 1, h: 1 },
    { fill: '#ff0000ff', x: 2, y: 2, w: 2, h: 2 },
    { fill: '#00ff0080', x: 3, y: 3, w: 3, h: 3 },
  ]);
});

for (const [rgba, css] of [
  [0xff0000ff, '#ff0000ff'],
  [0x80000001, '#80000001'],
  [0xffffffff, '#ffffffff'],
  [0x00000000, '#00000000'],
  [0x0000000a, '#0000000a'],
]) {
  test(`color 0x${rgba.toString(16).padStart(8, '0')} becomes ${css} for a rectangle, a line and a text`, () => {
    const { log } = painted(
      baseFrame(rectsMsg(rgba, [[0, 0, 1, 1]]), linesMsg(rgba, 1, 0, [[0, 0, 1, 1]]), textMsg({ rgba, text: 'x' })),
    );
    const [rect, line, text] = drawn(log);
    assert.equal(rect.fill, css);
    assert.equal(line.stroke, css);
    assert.equal(text.fill, css);
  });
}

test('a RectBatch with no payload is a bad payload', () => {
  const target = refused(baseFrame(BLACK, msg(0x0101)), BAD_PAYLOAD(48));
  assert.deepEqual(target.base.calls, [GOOD_CALL]);
});

test('a RectBatch whose count disagrees with its payload length is a bad payload', () => {
  // [payload_len, count]: too few rectangles, too many, and half a rectangle.
  for (const [payloadLen, count] of [[24, 0], [24, 2], [8, 1], [40, 1], [16, 0], [16, 1]]) {
    const payload = new Uint8Array(payloadLen);
    const view = new DataView(payload.buffer);
    view.setUint32(0, 0xff0000ff, true);
    view.setUint32(4, count, true);
    const target = refused(baseFrame(BLACK, msg(0x0101, payload)), BAD_PAYLOAD(48));
    assert.deepEqual(target.base.calls, [GOOD_CALL], `payload_len ${payloadLen}, count ${count}`);
    assert.equal(target.base.fillStyle, '#000000ff', 'the invalid batch does not set its color');
  }
});

test('a count whose size overflows 32 bits is a bad payload', () => {
  // 8 + 16 * 0x10000001 is 24 in 32-bit arithmetic, which would match payload_len.
  for (const count of [0x10000001, 0xffffffff, 0x80000000]) {
    const rects = new Uint8Array(24);
    new DataView(rects.buffer).setUint32(4, count, true);
    assert.deepEqual(refused(baseFrame(BLACK, msg(0x0101, rects)), BAD_PAYLOAD(48)).base.calls, [GOOD_CALL]);
    // The same for Lines, whose fixed part is 16 bytes: 16 + 16 * 0x10000001 is 32.
    const lines = new Uint8Array(32);
    new DataView(lines.buffer).setUint32(4, count, true);
    assert.deepEqual(refused(baseFrame(BLACK, msg(0x0102, lines)), BAD_PAYLOAD(48)).base.calls, [GOOD_CALL]);
  }
});

// ---- Lines ----

test('the Lines example of the specification is stroked', () => {
  // docs/reference/protocol.md, Lines: one dashed line, 1 pixel wide, from (0, 10.5) to
  // (740, 10.5), in color 0x334155FF.
  const example = Uint8Array.of(
    0x02, 0x01, 0x00, 0x00, 0x20, 0x00, 0x00, 0x00,
    0xff, 0x55, 0x41, 0x33,
    0x01, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x80, 0x3f,
    0x01, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x28, 0x41,
    0x00, 0x00, 0x39, 0x44,
    0x00, 0x00, 0x28, 0x41,
  );
  assert.deepEqual(linesMsg(0x334155ff, 1, 1, [[0, 10.5, 740, 10.5]]), example);
  assert.deepEqual(drawn(painted(baseFrame(example)).log), [
    {
      layer: 0,
      op: 'stroke',
      stroke: '#334155ff',
      width: 1,
      cap: 'butt',
      dash: [4, 4],
      dashOffset: 0,
      segments: [[0, 10.5, 740, 10.5]],
    },
  ]);
});

for (const [dash, name, pattern] of [
  [0, 'solid', []],
  [1, 'dashed', [4, 4]],
  [2, 'dotted', [1, 3]],
]) {
  test(`a ${name} line has the dash pattern [${pattern}] in CSS pixels`, () => {
    const [line] = drawn(painted(baseFrame(linesMsg(0x000000ff, 2.5, dash, [[1, 2, 3, 4]]))).log);
    assert.deepEqual(line.dash, pattern);
    assert.equal(line.width, 2.5);
  });
}

test('a batch of lines is one path, each segment on its own', () => {
  const segments = [[0, 0, 10, 0], [10, 0, 10, 10], [5.5, 5.5, -1, 20]];
  const lines = drawn(painted(baseFrame(linesMsg(0x000000ff, 1, 1, segments))).log);
  assert.equal(lines.length, 1, 'one stroke for the batch');
  assert.deepEqual(lines[0].segments, segments, 'a moveTo and a lineTo per segment');
});

test('a batch of lines does not continue the path of the batch before it', () => {
  const lines = drawn(
    painted(baseFrame(linesMsg(0xff0000ff, 1, 0, [[0, 0, 1, 1]]), linesMsg(0x0000ffff, 3, 2, [[2, 2, 3, 3]]))).log,
  );
  assert.deepEqual(lines.map((line) => [line.stroke, line.width, line.dash, line.segments]), [
    ['#ff0000ff', 1, [], [[0, 0, 1, 1]]],
    ['#0000ffff', 3, [1, 3], [[2, 2, 3, 3]]],
  ]);
});

test('lines get butt caps and a dash pattern that starts at the first point, whatever was set before', () => {
  const bytes = baseFrame(linesMsg(0x000000ff, 1, 1, [[0, 0, 9, 0]]));
  const { surfaces, base, log } = layers();
  base.lineCap = 'round';
  base.lineDashOffset = 3;
  base.setLineDash([9, 9]);
  paint(surfaces, bytes.buffer, 0, bytes.length);
  const [line] = drawn(log);
  assert.equal(line.cap, 'butt');
  assert.equal(line.dashOffset, 0);
  assert.deepEqual(line.dash, [4, 4]);
});

test('a solid line after a dashed one is solid again', () => {
  const lines = drawn(
    painted(baseFrame(linesMsg(0x000000ff, 1, 2, [[0, 0, 1, 1]]), linesMsg(0x000000ff, 1, 0, [[0, 0, 1, 1]]))).log,
  );
  assert.deepEqual(lines.map((line) => line.dash), [[1, 3], []]);
});

test('a Lines with a count of 0 strokes no segment', () => {
  const batch = linesMsg(0x000000ff, 1, 0, []);
  assert.equal(batch.length, 24);
  const { log, ops } = painted(baseFrame(batch));
  assert.equal(ops, 4);
  assert.deepEqual(drawn(log).map((line) => line.segments), [[]]);
});

test('a Lines shorter than its 16 fixed bytes is a bad payload', () => {
  for (const payload of [0, 8]) {
    const target = refused(baseFrame(BLACK, msg(0x0102, new Uint8Array(payload))), BAD_PAYLOAD(48));
    assert.deepEqual(drawn(target.log), [BLACK_RECT]);
  }
});

test('a Lines whose count disagrees with its payload length is a bad payload', () => {
  for (const [payloadLen, count] of [[32, 0], [32, 2], [16, 1], [48, 1], [24, 0], [24, 1]]) {
    const payload = new Uint8Array(payloadLen);
    const view = new DataView(payload.buffer);
    view.setUint32(0, 0xff0000ff, true);
    view.setUint32(4, count, true);
    view.setFloat32(8, 7, true);
    const target = refused(baseFrame(BLACK, msg(0x0102, payload)), BAD_PAYLOAD(48));
    assert.deepEqual(drawn(target.log), [BLACK_RECT], `payload_len ${payloadLen}, count ${count}`);
    assert.equal(target.base.strokeStyle, '#000000', 'the invalid batch does not set its color');
    assert.equal(target.base.lineWidth, 1, 'nor its width');
  }
});

test('a dash above 2 is a bad payload', () => {
  for (const dash of [3, 4, 0x80000000, 0xffffffff]) {
    const target = refused(baseFrame(BLACK, linesMsg(0xff0000ff, 1, dash, [[0, 0, 1, 1]])), BAD_PAYLOAD(48));
    assert.deepEqual(drawn(target.log), [BLACK_RECT], `dash ${dash}`);
    assert.equal(target.base.strokeStyle, '#000000');
  }
});

// ---- Text ----

test('the Text example of the specification is drawn', () => {
  // docs/reference/protocol.md, Text: "09:30" in color 0xE2E8F0FF, font role 0 at 11 pixels,
  // ending at x = 792 with its middle at y = 123.5.
  const example = Uint8Array.of(
    0x04, 0x01, 0x00, 0x00, 0x20, 0x00, 0x00, 0x00,
    0xff, 0xf0, 0xe8, 0xe2,
    0x00,
    0x02,
    0x01,
    0x00,
    0x00, 0x00, 0x46, 0x44,
    0x00, 0x00, 0xf7, 0x42,
    0x00, 0x00, 0x30, 0x41,
    0x05, 0x00, 0x00, 0x00,
    0x30, 0x39, 0x3a, 0x33, 0x30,
    0x00, 0x00, 0x00,
  );
  assert.deepEqual(
    textMsg({ rgba: 0xe2e8f0ff, font: 0, align: 2, baseline: 1, x: 792, y: 123.5, size: 11, text: '09:30' }),
    example,
  );
  assert.deepEqual(drawn(painted(baseFrame(example)).log), [
    {
      layer: 0,
      op: 'fillText',
      fill: '#e2e8f0ff',
      font: '11px Inter, sans-serif',
      align: 'right',
      baseline: 'middle',
      kerning: 'none',
      text: '09:30',
      x: 792,
      y: 123.5,
    },
  ]);
});

test('each align and each baseline is the canvas value of the specification', () => {
  const aligns = ['left', 'center', 'right'];
  const baselines = ['alphabetic', 'middle', 'top', 'bottom'];
  for (let align = 0; align < 3; align++) {
    for (let baseline = 0; baseline < 4; baseline++) {
      const [text] = drawn(painted(baseFrame(textMsg({ align, baseline, text: 'x' }))).log);
      assert.equal(text.align, aligns[align]);
      assert.equal(text.baseline, baselines[baseline]);
    }
  }
});

test('the font is the size in pixels and the family of the font role', () => {
  const font = (fields, fonts) => drawn(painted(baseFrame(textMsg({ text: 'x', ...fields })), { fonts }).log)[0].font;
  assert.equal(font({ font: 0, size: 12 }), '12px Inter, sans-serif');
  assert.equal(font({ font: 1, size: 12 }), '12px monospace');
  assert.equal(font({ font: 0, size: 10.5 }), '10.5px Inter, sans-serif');
  assert.equal(font({ font: 0, size: 100 }), '100px Inter, sans-serif');
  // A role the host gave no family for uses the family of role 0.
  assert.equal(font({ font: 2, size: 9 }), '9px Inter, sans-serif');
  assert.equal(font({ font: 255, size: 9 }), '9px Inter, sans-serif');
});

test('without a font map the painter uses the default family', () => {
  const bytes = baseFrame(textMsg({ size: 13, text: 'x' }));
  const { surfaces, log } = layers();
  paint(surfaces, bytes.buffer, 0, bytes.length);
  assert.equal(drawn(log)[0].font, `13px ${DEFAULT_FONT_FAMILY}`);
});

test('fontString is the string the painter sets', () => {
  assert.equal(fontString(FONTS, 0, 11), '11px Inter, sans-serif');
  assert.equal(fontString(FONTS, 1, 11.5), '11.5px monospace');
  assert.equal(fontString(FONTS, 7, 11), '11px Inter, sans-serif');
  const [text] = drawn(painted(baseFrame(textMsg({ font: 1, size: 11.5, text: 'x' }))).log);
  assert.equal(text.font, fontString(FONTS, 1, 11.5));
});

test('a text is drawn as it is: empty, without padding, with any character', () => {
  const texts = ['', '12345678', '123456789', '€ 1 234,50', 'a\u0000b', '\ufeffbom', 'two\nlines', '𝄞'];
  const { log } = painted(baseFrame(...texts.map((text, i) => textMsg({ text, x: i, y: 2 * i }))));
  assert.deepEqual(drawn(log).map((entry) => [entry.text, entry.x, entry.y]), texts.map((text, i) => [text, i, 2 * i]));
  assert.equal(textMsg({ text: '' }).length, 32);
  assert.equal(textMsg({ text: '12345678' }).length, 40);
});

test('a text after another one sets its own color, font, align and baseline', () => {
  const { log } = painted(
    baseFrame(
      textMsg({ rgba: 0xff0000ff, font: 1, align: 2, baseline: 3, size: 20, text: 'a' }),
      textMsg({ rgba: 0x00ff00ff, font: 0, align: 0, baseline: 0, size: 10, text: 'b' }),
    ),
  );
  assert.deepEqual(drawn(log).map(({ fill, font, align, baseline }) => [fill, font, align, baseline]), [
    ['#ff0000ff', '20px monospace', 'right', 'bottom'],
    ['#00ff00ff', '10px Inter, sans-serif', 'left', 'alphabetic'],
  ]);
});

/** A frame with one good rectangle and then a Text whose bytes `change` has altered. */
function brokenText(change, text = '09:30') {
  const broken = textMsg({ rgba: 0xff0000ff, align: 1, baseline: 1, size: 30, text });
  change(broken, new DataView(broken.buffer));
  return baseFrame(BLACK, broken);
}

/** Checks that the broken Text was refused before it changed anything. */
function assertTextRefused(bytes, why) {
  const target = refused(bytes, BAD_PAYLOAD(48));
  assert.deepEqual(drawn(target.log), [BLACK_RECT], why);
  assert.equal(target.base.fillStyle, '#000000ff', `${why}: the color is not set`);
  assert.equal(target.base.font, '10px sans-serif', `${why}: the font is not set`);
  assert.equal(target.base.textAlign, 'start', `${why}: the alignment is not set`);
}

test('a Text shorter than its 24 fixed bytes is a bad payload', () => {
  for (const payload of [0, 8, 16]) {
    assertTextRefused(baseFrame(BLACK, msg(0x0104, new Uint8Array(payload))), `payload_len ${payload}`);
  }
});

test('a Text with an align above 2, a baseline above 3 or a reserved byte that is not 0 is a bad payload', () => {
  for (const align of [3, 4, 255]) assertTextRefused(brokenText((bytes) => (bytes[8 + 5] = align)), `align ${align}`);
  for (const baseline of [4, 5, 255]) {
    assertTextRefused(brokenText((bytes) => (bytes[8 + 6] = baseline)), `baseline ${baseline}`);
  }
  for (const reserved of [1, 128, 255]) {
    assertTextRefused(brokenText((bytes) => (bytes[8 + 7] = reserved)), `reserved ${reserved}`);
  }
});

test('a Text whose byte length disagrees with its payload length is a bad payload', () => {
  // The message holds 8 bytes of string and padding: right for 1 to 8 bytes only.
  for (const byteLen of [0, 9, 16, 17, 0xffffffff, 0xfffffff9]) {
    assertTextRefused(brokenText((_bytes, view) => view.setUint32(8 + 20, byteLen, true)), `byte_len ${byteLen}`);
  }
  // And a message with no room for a string, which claims one.
  assertTextRefused(brokenText((_bytes, view) => view.setUint32(8 + 20, 1, true), ''), 'byte_len 1 with no room');
});

test('a Text with a padding byte that is not 0 is a bad payload', () => {
  // "09:30" is 5 bytes, at 32 to 36 of the message, so 37, 38 and 39 are padding.
  for (const at of [37, 38, 39]) assertTextRefused(brokenText((bytes) => (bytes[at] = 1)), `byte ${at}`);
});

test('a Text whose string is not UTF-8 is a bad payload', () => {
  for (const invalid of [[0xff], [0x80], [0xe2, 0x82], [0xc0, 0xaf], [0xed, 0xa0, 0x80], [0x61, 0xf0, 0x9d, 0x84]]) {
    assertTextRefused(
      baseFrame(BLACK, textMsg({ rgba: 0xff0000ff, size: 30, text: Uint8Array.from(invalid) })),
      `bytes ${invalid}`,
    );
  }
});

// ---- Clips ----

const RED = rectsMsg(0xff0000ff, [[5, 5, 5, 5]]);
const RED_RECT = { layer: 0, op: 'fillRect', fill: '#ff0000ff', x: 5, y: 5, w: 5, h: 5 };

test('a ClipSet clips what follows, and a ClipClear ends it', () => {
  const { log, base } = painted(baseFrame(BLACK, clipSetMsg(10, 20, 30, 40), RED, clipClearMsg(), BLACK));
  assert.deepEqual(log, [
    ...CLEAR_BASE,
    BLACK_RECT,
    { layer: 0, op: 'save' },
    { layer: 0, op: 'clip', rect: [10, 20, 30, 40] },
    { ...RED_RECT, clip: [10, 20, 30, 40] },
    { layer: 0, op: 'restore' },
    BLACK_RECT,
  ]);
  assert.equal(base.depth, 0);
});

test('a clip applies to rectangles, lines and text alike', () => {
  const { log } = painted(
    baseFrame(clipSetMsg(1, 2, 3, 4), BLACK, linesMsg(0x000000ff, 1, 0, [[0, 0, 1, 1]]), textMsg({ text: 'x' })),
  );
  assert.deepEqual(drawn(log).map((entry) => entry.clip), [[1, 2, 3, 4], [1, 2, 3, 4], [1, 2, 3, 4]]);
});

test('a second ClipSet replaces the first: the two do not intersect', () => {
  const { log, base } = painted(baseFrame(clipSetMsg(0, 0, 10, 10), BLACK, clipSetMsg(50, 50, 10, 10), RED));
  assert.deepEqual(log.slice(4), [
    { layer: 0, op: 'save' },
    { layer: 0, op: 'clip', rect: [0, 0, 10, 10] },
    { ...BLACK_RECT, clip: [0, 0, 10, 10] },
    { layer: 0, op: 'restore' },
    { layer: 0, op: 'save' },
    { layer: 0, op: 'clip', rect: [50, 50, 10, 10] },
    { ...RED_RECT, clip: [50, 50, 10, 10] },
    { layer: 0, op: 'restore' }, // the frame ended while clipped
  ]);
  assert.equal(base.saves, base.restores);
  assert.equal(base.depth, 0);
});

test('a ClipClear with no clip set does nothing, also twice', () => {
  const { log } = painted(baseFrame(clipClearMsg(), BLACK, clipSetMsg(0, 0, 9, 9), clipClearMsg(), clipClearMsg(), BLACK));
  assert.deepEqual(log.filter((entry) => entry.op === 'save' || entry.op === 'restore').length, 2 + 2);
  assert.deepEqual(drawn(log), [BLACK_RECT, BLACK_RECT]);
});

test('a new Layer ends the clip of the layer before it', () => {
  const overlayRect = rectsMsg(0x00ff00ff, [[7, 7, 7, 7]]);
  const { log, base, overlay } = painted(join(layerMsg(0, 1), clipSetMsg(0, 0, 10, 10), BLACK, layerMsg(1, 1), overlayRect, layerMsg(2, 0)));
  assert.deepEqual(log, [
    ...CLEAR_BASE,
    { layer: 0, op: 'save' },
    { layer: 0, op: 'clip', rect: [0, 0, 10, 10] },
    { ...BLACK_RECT, clip: [0, 0, 10, 10] },
    { layer: 0, op: 'restore' },
    ...CLEAR_OVERLAY,
    { layer: 1, op: 'fillRect', fill: '#00ff00ff', x: 7, y: 7, w: 7, h: 7 },
  ]);
  assert.equal(base.clipRect, null);
  assert.equal(overlay.clipRect, null);
});

test('a kept layer after a clipped one ends the clip too', () => {
  const { base } = painted(join(layerMsg(0, 1), clipSetMsg(0, 0, 10, 10), BLACK, layerMsg(1, 0), layerMsg(2, 0)));
  assert.equal(base.depth, 0);
  assert.equal(base.clipRect, null);
  assert.equal(base.saves, base.restores);
});

test('a clip keeps the transform the surface had', () => {
  const bytes = baseFrame(clipSetMsg(0, 0, 10, 10), BLACK, clipClearMsg());
  const { surfaces, base } = layers();
  base.setTransform(2, 0, 0, 2, 0, 0);
  paint(surfaces, bytes.buffer, 0, bytes.length);
  assert.deepEqual(base.transform, [2, 0, 0, 2, 0, 0]);
});

test('a ClipSet or a ClipClear with another payload length is a bad payload', () => {
  for (const payload of [0, 8, 24]) {
    const target = refused(baseFrame(BLACK, msg(0x0105, new Uint8Array(payload)), RED), BAD_PAYLOAD(48));
    assert.deepEqual(drawn(target.log), [BLACK_RECT], `ClipSet of ${payload}`);
    assert.equal(target.base.saves, 1, 'only the clear saved a state');
  }
  for (const payload of [8, 16]) {
    const target = refused(
      baseFrame(clipSetMsg(0, 0, 9, 9), BLACK, msg(0x0106, new Uint8Array(payload)), RED),
      BAD_PAYLOAD(16 + 24 + 32),
    );
    assert.equal(drawn(target.log).length, 1, `ClipClear of ${payload}`);
  }
});

test('saves and restores balance on every way out of a frame', () => {
  const clip = clipSetMsg(0, 0, 50, 50);
  const frames = {
    'no clip': baseFrame(BLACK),
    'set and cleared': baseFrame(clip, BLACK, clipClearMsg()),
    'ends while clipped': join(layerMsg(0, 1), clip, BLACK, layerMsg(1, 0), layerMsg(2, 1), clip, RED),
    'set many times': baseFrame(clip, clip, clip, BLACK, clipClearMsg(), clip),
    'cleared many times': baseFrame(clipClearMsg(), clip, clipClearMsg(), clipClearMsg()),
    'every layer clipped': join(layerMsg(0, 1), clip, BLACK, layerMsg(1, 1), clip, RED, clipClearMsg(), layerMsg(2, 1), clip, RED),
  };
  for (const [name, bytes] of Object.entries(frames)) {
    const { surfaces } = painted(bytes);
    for (const surface of surfaces) {
      assert.equal(surface.saves, surface.restores, name);
      assert.equal(surface.depth, 0, name);
      assert.equal(surface.clipRect, null, name);
    }
  }
});

test('a frame that turns out invalid while clipped leaves no saved state', () => {
  const clip = clipSetMsg(0, 0, 50, 50);
  // `refused` checks the balance on both surfaces.
  refused(baseFrame(clip, BLACK, msg(0x0101)), BAD_PAYLOAD(16 + 24 + 32));
  refused(join(layerMsg(0, 1), clip, BLACK, layerMsg(1, 1), clip, msg(0x0106, new Uint8Array(8))), BAD_PAYLOAD(112));
  refused(join(layerMsg(0, 1), clip, BLACK, new Uint8Array(4)), TRUNCATED(72));
  refused(join(layerMsg(0, 1), clip, BLACK), error(72, 'layer 1 missing'));
  refused(join(layerMsg(0, 1), clip, layerMsg(0, 1)), error(40, 'layer out of order'));
});

test('a surface that throws in the middle of a clipped frame is left with no saved state', () => {
  const failure = new Error('context lost');
  for (const method of ['fillRect', 'stroke', 'fillText', 'clip', 'rect', 'setLineDash']) {
    const bytes = baseFrame(
      clipSetMsg(0, 0, 50, 50),
      clipSetMsg(1, 1, 50, 50),
      BLACK,
      linesMsg(0x000000ff, 1, 1, [[0, 0, 1, 1]]),
      textMsg({ text: 'x' }),
    );
    const { surfaces, base } = layers();
    let calls = 0;
    const real = base[method];
    base[method] = function (...args) {
      // The second ClipSet is reached before anything throws, except for `rect` and `clip`.
      if (++calls === (method === 'rect' || method === 'clip' ? 2 : 1)) throw failure;
      return real.apply(this, args);
    };
    assert.throws(() => paint(surfaces, bytes.buffer, 0, bytes.length), (thrown) => thrown === failure, method);
    assert.equal(base.depth, 0, method);
    assert.equal(base.saves, base.restores, method);
  }
});

test('a surface that throws while it is cleared is left with no saved state', () => {
  const failure = new Error('context lost');
  for (const method of ['clearRect', 'setTransform']) {
    const bytes = baseFrame(BLACK);
    const { surfaces, base } = layers();
    base[method] = () => {
      throw failure;
    };
    assert.throws(() => paint(surfaces, bytes.buffer, 0, bytes.length), (thrown) => thrown === failure);
    assert.equal(base.depth, 0, method);
    assert.equal(base.saves, 1);
    assert.equal(base.restores, 1);
    assert.deepEqual(base.calls, []);
  }
});

// ---- Malformed frames: the specification's "Decoding and errors" ----

test('fewer than 8 bytes for the first header is truncated', () => {
  for (const len of [1, 4, 7]) {
    const target = refused(baseFrame(BLACK), TRUNCATED(0), { len });
    assert.deepEqual(target.log, [], `len ${len}`);
  }
});

test('trailing bytes after a valid message are a truncated header', () => {
  for (const extra of [1, 4, 7]) {
    const bytes = join(baseFrame(BLACK), new Uint8Array(extra));
    const target = refused(bytes, TRUNCATED(80));
    assert.deepEqual(target.base.calls, [GOOD_CALL], `extra ${extra}`);
  }
});

test('a payload length that is not a multiple of 8 is a bad payload', () => {
  for (const payloadLen of [1, 4, 12, 28]) {
    const bytes = join(layerMsg(0, 1), BLACK, new Uint8Array(64));
    header(new DataView(bytes.buffer), 48, 0x01ff, 0, payloadLen);
    const target = refused(bytes, BAD_PAYLOAD(48));
    assert.deepEqual(target.base.calls, [GOOD_CALL], `payload_len ${payloadLen}`);
  }
});

test('a payload length of 4 with no payload at all is a bad payload, not truncated', () => {
  // The specification's own example for the order of the checks.
  const bytes = join(layerMsg(0, 1), new Uint8Array(8));
  header(new DataView(bytes.buffer), 16, 0x0101, 0, 4);
  refused(bytes, BAD_PAYLOAD(16));
});

test('a payload that runs past the end is truncated', () => {
  // A second, valid batch of 24 payload bytes, of which the frame holds only 16.
  const bytes = join(layerMsg(0, 1), BLACK, RED);
  const target = refused(bytes, TRUNCATED(48), { len: bytes.length - 8 });
  assert.deepEqual(target.base.calls, [GOOD_CALL]);
});

test('an unknown tag whose payload runs past the end is truncated, not skipped', () => {
  const bytes = join(layerMsg(0, 1), BLACK, new Uint8Array(16));
  header(new DataView(bytes.buffer), 48, 0x01ff, 0, 16);
  const target = refused(bytes, TRUNCATED(48));
  assert.deepEqual(target.base.calls, [GOOD_CALL]);
});

test('a huge payload length is truncated and reads nothing outside the frame', () => {
  for (const tag of [0x0101, 0x0102, 0x0103, 0x0104, 0x0105, 0x0106, 0x01ff]) {
    const bytes = join(layerMsg(0, 1), BLACK, new Uint8Array(8));
    header(new DataView(bytes.buffer), 48, tag, 0, 0xfffffff8);
    const target = refused(bytes, TRUNCATED(48));
    assert.deepEqual(target.base.calls, [GOOD_CALL], `tag ${tag}`);
  }
});

test('nothing after the first invalid message is painted', () => {
  const bad = new Uint8Array(8);
  new DataView(bad.buffer).setUint32(4, 3, true); // count 3 in a payload that holds none
  const bytes = join(layerMsg(0, 1), BLACK, msg(0x0101, bad), RED, layerMsg(1, 1), RED);
  const target = refused(bytes, BAD_PAYLOAD(48));
  assert.deepEqual(target.log, [...CLEAR_BASE, BLACK_RECT], 'layer 1 is not even cleared');
});

test('the offset in the error is relative to the start of the frame', () => {
  const memory = new Uint8Array(256);
  const bytes = baseFrame(BLACK);
  memory.set(bytes, 40);
  const { surfaces } = layers();
  assert.throws(() => paint(surfaces, memory.buffer, 40, bytes.length + 3), TRUNCATED(bytes.length));
});

test('a frame that does not fit in memory is refused', () => {
  const { surfaces, log } = layers();
  assert.throws(() => paint(surfaces, new ArrayBuffer(64), 32, 64), /^Error: nxaiTick: display list .*outside memory/);
  assert.throws(() => paint(surfaces, new ArrayBuffer(64), 128, 8), /^Error: nxaiTick: display list .*128/);
  assert.deepEqual(log, []);
});

// ---- Text and kerning ----

test('text is drawn with kerning off, so its width is the sum of the widths of its characters', () => {
  const { log, base } = painted(baseFrame(textMsg({ size: 11, text: '46925.65' })));
  assert.equal(drawn(log)[0].kerning, 'none');
  assert.equal(base.fontKerning, 'none');
});

test('kerning is turned off for every text, also after something set it back', () => {
  const { surfaces, log } = layers();
  const bytes = baseFrame(textMsg({ text: 'a' }), textMsg({ text: 'b' }));
  surfaces[0].fontKerning = 'normal';
  paint(surfaces, bytes.buffer, 0, bytes.length, FONTS);
  assert.deepEqual(drawn(log).map((entry) => entry.kerning), ['none', 'none']);
});

test('a context without fontKerning is not given one', () => {
  const log = [];
  const surfaces = [0, 1, 2].map((layer) => fakeSurface({ width: 200, height: 100, log, layer, kerning: false }));
  const bytes = baseFrame(textMsg({ text: 'x' }));
  paint(surfaces, bytes.buffer, 0, bytes.length, FONTS);
  assert.equal('fontKerning' in surfaces[0], false);
  assert.equal(drawn(log)[0].text, 'x');
});

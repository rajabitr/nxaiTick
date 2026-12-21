// The WebGL2 painter without WebGL: Node has none, so these tests check what the painter builds
// for the GPU (vertex and instance data, the order of draw calls, clips and layers) through a
// recording `Gpu` and a fake glyph atlas, and that it checks display lists as the Canvas
// painter does. Its pixels are compared with the Canvas painter's in a browser:
// examples/webgl/compare.html.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { paint } from '../dist/index.js';
import { extraOps } from '../dist/painter.js';
import { paintPath } from '../dist/path.js';
import { Floats, INSTANCE_FLOATS, VERTEX_FLOATS, Painter, fan, figures, joinSegments, premultiplied, stroke } from '../dist/webgl.js';
import { baseFrame, clipClearMsg, clipSetMsg, fakeSurface, join, layerMsg, linesMsg, msg, rectsMsg, textMsg } from './helpers.mjs';

// The Canvas painter checks Path once the module that draws it is loaded, as here.
extraOps[0x0109] = paintPath;

const f32s = (...values) => new Uint8Array(Float32Array.from(values).buffer);
const u32s = (...values) => new Uint8Array(Uint32Array.from(values).buffer);
const polylineMsg = (rgba, width, dash, points) => msg(0x0107, join(u32s(rgba, points.length), f32s(width), u32s(dash), f32s(...points.flat())));
const polygonMsg = (rgba, points) => msg(0x0108, join(u32s(rgba, points.length), f32s(...points.flat())));
/** A Path message; `verbs` as numbers (0 M, 1 L, 2 Q, 3 C, 4 Z). */
function pathMsg({ fill = 0, stroke: line = 0, width = 1, dash = 0, verbs, points }) {
  const room = Math.ceil(verbs.length / 8) * 8;
  const v = new Uint8Array(room);
  v.set(verbs);
  return msg(0x0109, join(u32s(fill, line), f32s(width), u32s(dash, verbs.length, points.length), v, f32s(...points.flat())));
}

/** A Gpu that records what it is asked to draw, copying the data it is given. */
function recorder() {
  const calls = [];
  return {
    calls,
    begin: (layer) => calls.push(['begin', layer]),
    end: (layer) => calls.push(['end', layer]),
    compose: () => calls.push(['compose']),
    clip: (rect) => calls.push(['clip', rect && [...rect]]),
    quads: (data, count) => calls.push(['quads', count, Array.from(data.f.subarray(0, count * INSTANCE_FLOATS)), Array.from(data.u.subarray(0, count * INSTANCE_FLOATS))]),
    stroke: (data, rgba, dash, width) => calls.push(['stroke', rgba, dash, Array.from(data.f.subarray(0, data.n)), width]),
    fill: (data, box, rgba) => calls.push(['fill', rgba, [...box], Array.from(data.f.subarray(0, data.n))]),
  };
}

/** An atlas whose glyphs are 6 by 10 device pixels, advance 5 CSS pixels; a space has no box. */
function fakeAtlas({ capacity = Infinity } = {}) {
  const asked = [];
  let held = 0;
  return {
    asked,
    resets: 0,
    glyph(fonts, role, size, dpr, baseline, text) {
      asked.push(text);
      if (held >= capacity) return undefined;
      held++;
      const empty = text === ' ';
      return { uv: [0, 0, 0.5, 0.5], w: empty ? 0 : 6, h: empty ? 0 : 10, ox: 1, oy: 8, advance: 5 * [...text].length };
    },
    reset() {
      held = 0;
      this.resets++;
    },
  };
}

function painter(options) {
  const gpu = recorder();
  const atlas = fakeAtlas(options);
  const p = new Painter(gpu, atlas);
  return { gpu, atlas, p, run: (bytes) => p.paint(bytes.buffer, bytes.byteOffset, bytes.length) };
}

const close = (a, b, eps = 1e-4) => Math.abs(a - b) <= eps;

// ---- Geometry ----

/** The vertices of `out` as `[x, y, along, off]`. */
const vertices = (out) => {
  const v = [];
  for (let i = 0; i < out.n; i += VERTEX_FLOATS) v.push(Array.from(out.f.subarray(i, i + 4)));
  return v;
};

test('a stroke is two triangles per segment, offset by half its width and the fringe, with the distance along it and from its middle', () => {
  const out = new Floats();
  stroke(out, [0, 10, 10, 10], false, 2, 0, 0.5);
  const v = vertices(out);
  assert.equal(v.length, 6);
  assert.deepEqual([...new Set(v.map((p) => p[1]))].sort((a, b) => a - b), [8.5, 11.5], 'the sides are a half width and a fringe either side of the line');
  assert.deepEqual([...new Set(v.map((p) => p[0]))].sort((a, b) => a - b), [0, 10], 'butt ends stop at the points');
  for (const p of v) {
    assert.equal(p[2], p[0], 'along equals x on a line from x = 0');
    assert.equal(Math.abs(p[3]), 1.5, 'the distance from the middle at a side');
    assert.equal(Math.sign(p[3]), Math.sign(p[1] - 10), 'signed by the side');
  }
});

test('a polyline has a round join between segments, none at its ends; a closed one has one at every point', () => {
  const out = new Floats();
  stroke(out, [0, 0, 10, 0, 10, 10], false, 4, 8);
  assert.equal(out.n / VERTEX_FLOATS / 3, 2 + 2 + 8, 'two quads and one disc of eight triangles');
  const along = vertices(out).map((p) => p[2]);
  assert.equal(Math.max(...along), 20, 'the distance runs on from segment to segment');
  const disc = vertices(out).slice(6 * 2 - 6, 6 * 2 + 24).filter((p) => p[0] === 10 && p[1] === 0 && p[3] === 0);
  assert.ok(disc.length > 0, 'a disc has its centre at the join, at distance 0');
  out.n = 0;
  stroke(out, [0, 0, 10, 0, 10, 10], true, 4, 8);
  assert.equal(out.n / VERTEX_FLOATS / 3, 3 * 2 + 3 * 8);
  out.n = 0;
  stroke(out, [5, 5, 5, 5], false, 2, 8);
  assert.equal(out.n, 0, 'a segment of no length paints nothing');
});

test('joins are left out below a device pixel and capped above', () => {
  assert.equal(joinSegments(0.25, 2), 0);
  assert.equal(joinSegments(0.5, 2), 8);
  assert.equal(joinSegments(8, 2), 40);
  assert.equal(joinSegments(100, 2), 48);
});

test('a fan covers a figure from its first point and widens the box', () => {
  const out = new Floats();
  const box = [Infinity, Infinity, -Infinity, -Infinity];
  fan(out, [0, 0, 10, 0, 10, 10, 0, 10], box);
  assert.equal(out.n, 2 * 3 * VERTEX_FLOATS);
  assert.deepEqual(box, [0, 0, 10, 10]);
});

test('figures flatten curves to points on the curve and follow M and Z', () => {
  const bytes = pathMsg({ verbs: [0, 2, 4, 1, 3], points: [[0, 0], [5, 10], [10, 0], [20, 0], [20, 10], [30, 10], [30, 0]] });
  const view = new DataView(bytes.buffer);
  const figs = figures(view, 8 + 24, 5, 8 + 24 + 8, 1);
  assert.equal(figs.length, 2);
  assert.equal(figs[0].closed, true);
  const a = figs[0].xy;
  assert.deepEqual([a[0], a[1]], [0, 0]);
  assert.ok(close(a.at(-2), 10) && close(a.at(-1), 0), 'the quadratic ends at its end point');
  for (let i = 0; i < a.length; i += 2) {
    // On the curve (x, y) = (10t, 20t(1 - t)).
    const t = a[i] / 10;
    assert.ok(close(a[i + 1], 20 * t * (1 - t), 1e-3), `point ${i / 2} is on the curve`);
  }
  assert.ok(a.length / 2 > 4, 'a curve gets several points');
  // After Z, the L starts a new figure at the start of the closed one.
  const b = figs[1].xy;
  assert.deepEqual(b.slice(0, 4), [0, 0, 20, 0]);
  assert.ok(close(b.at(-2), 30) && close(b.at(-1), 0));
  assert.equal(figs[1].closed, false);
});

test('colours are premultiplied from 0xRRGGBBAA', () => {
  assert.deepEqual(premultiplied(0xff000080).map((v) => Math.round(v * 255)), [128, 0, 0, 128]);
  assert.deepEqual(premultiplied(0x3b82f6ff).map((v) => Math.round(v * 255)), [0x3b, 0x82, 0xf6, 255]);
});

// ---- The walk ----

test('a frame begins and ends each repainted layer, batches rectangles and text into one draw, and composes', () => {
  const { gpu, run } = painter();
  const bytes = baseFrame(rectsMsg(0x11223344, [[1, 2, 3, 4], [5, 6, 7, 8]]), textMsg({ rgba: 0xffffffff, x: 10, y: 20, text: 'a b', align: 2 }));
  assert.equal(run(bytes), 5);
  const kinds = gpu.calls.map((c) => c[0]);
  assert.deepEqual(kinds, ['begin', 'quads', 'end', 'compose']);
  const [, count, f, u] = gpu.calls[1];
  assert.equal(count, 4, 'two rectangles and two glyphs; the space has no quad');
  assert.deepEqual(f.slice(0, 5), [1, 2, 3, 4, -1]);
  assert.equal(u[8], 0x11223344);
  // Right-aligned at x = 10: the text is 15 wide, so the pen starts at -5; the glyph box is 1 left of it.
  const glyph = f.slice(2 * INSTANCE_FLOATS, 3 * INSTANCE_FLOATS);
  assert.deepEqual(glyph.slice(0, 4), [-6, 12, 6, 10]);
  assert.equal(u[3 * INSTANCE_FLOATS - 1], 0xffffffff);
});

test('glyphs land on device pixels at a device pixel ratio of 2', () => {
  const { gpu, p, run } = painter();
  p.dpr = 2;
  run(baseFrame(textMsg({ x: 10.3, y: 20.2, text: 'x' })));
  const [, , f] = gpu.calls[1];
  assert.deepEqual(f.slice(0, 4), [(21 - 1) / 2, (40 - 8) / 2, 3, 5]);
});

test('a stroke or a fill flushes the quads before it, so the order of the frame is kept', () => {
  const { gpu, run } = painter();
  run(baseFrame(rectsMsg(0xff0000ff, [[0, 0, 1, 1]]), linesMsg(0x00ff0080, 1, 1, [[0, 0, 10, 0]]), rectsMsg(0x0000ffff, [[0, 0, 1, 1]]), polygonMsg(0xffffffff, [[0, 0], [4, 0], [0, 4]])));
  assert.deepEqual(gpu.calls.map((c) => c[0]), ['begin', 'quads', 'stroke', 'quads', 'fill', 'end', 'compose']);
  assert.equal(gpu.calls[2][1], 0x00ff0080);
  assert.equal(gpu.calls[2][2], 1, 'the dash goes to the GPU');
  assert.deepEqual(gpu.calls[4][2], [0, 0, 4, 4]);
});

test('a clip is set and cleared between batches, and a new layer starts unclipped', () => {
  const { gpu, run } = painter();
  const bytes = join(layerMsg(0, 1), clipSetMsg(1, 2, 3, 4), rectsMsg(0xffffffff, [[0, 0, 9, 9]]), clipClearMsg(), layerMsg(1, 1), rectsMsg(0xffffffff, [[0, 0, 9, 9]]), layerMsg(2, 0));
  run(bytes);
  assert.deepEqual(
    gpu.calls.map((c) => (c[0] === 'clip' ? ['clip', c[1]] : c[0] === 'quads' ? 'quads' : c)),
    [['begin', 0], ['clip', [1, 2, 3, 4]], 'quads', ['clip', undefined], ['end', 0], ['begin', 1], 'quads', ['end', 1], ['compose']],
  );
});

test('a frame that keeps every layer draws and composes nothing; transparent colours draw nothing', () => {
  const { gpu, run } = painter();
  run(join(layerMsg(0, 0), layerMsg(1, 0), layerMsg(2, 0)));
  assert.deepEqual(gpu.calls, []);
  run(baseFrame(rectsMsg(0xffffff00, [[0, 0, 1, 1]]), linesMsg(0, 1, 0, [[0, 0, 1, 1]]), textMsg({ rgba: 0x12345600, text: 'x' })));
  assert.deepEqual(gpu.calls.map((c) => c[0]), ['begin', 'end', 'compose']);
});

test('Polyline gets round joins, Lines none; a Path is filled, then stroked, each when its alpha is not 0', () => {
  const { gpu, run } = painter();
  run(baseFrame(polylineMsg(0xffffffff, 4, 0, [[0, 0], [10, 0], [10, 10]]), linesMsg(0xffffffff, 4, 0, [[0, 0, 10, 0], [10, 0, 10, 10]])));
  assert.equal(gpu.calls[1][3].length / VERTEX_FLOATS / 3, 2 * 2 + joinSegments(2, 1));
  assert.equal(gpu.calls[2][3].length / VERTEX_FLOATS / 3, 2 * 2);
  assert.equal(gpu.calls[1][4], 4, 'the width goes to the GPU');
  gpu.calls.length = 0;
  run(baseFrame(pathMsg({ fill: 0x3b82f633, stroke: 0x3b82f6ff, width: 1.5, dash: 1, verbs: [0, 1, 1, 4], points: [[0, 0], [10, 0], [10, 10]] })));
  assert.deepEqual(gpu.calls.map((c) => c[0]), ['begin', 'fill', 'stroke', 'end', 'compose']);
  assert.equal(gpu.calls[2][2], 1);
  gpu.calls.length = 0;
  run(baseFrame(pathMsg({ fill: 0, stroke: 0x3b82f6ff, verbs: [0, 1], points: [[0, 0], [10, 0]] })));
  assert.deepEqual(gpu.calls.map((c) => c[0]), ['begin', 'stroke', 'end', 'compose']);
});

test('when the atlas is full the quads are drawn, the atlas emptied and the text laid out again', () => {
  const { gpu, atlas, run } = painter({ capacity: 2 });
  run(baseFrame(rectsMsg(0xffffffff, [[0, 0, 1, 1]]), textMsg({ text: 'abc' })));
  assert.equal(atlas.resets, 1);
  assert.deepEqual(gpu.calls.map((c) => [c[0], c[1]]), [['begin', 0], ['quads', 1], ['quads', 2], ['end', 0], ['compose', undefined]]);
});

test('text that needs shaping is one glyph, other text one per character', () => {
  const { atlas, run } = painter();
  run(baseFrame(textMsg({ text: 'ab' }), textMsg({ text: 'سلام' }), textMsg({ text: 'e\u0301' })));
  assert.deepEqual(atlas.asked, ['a', 'b', 'سلام', 'e\u0301']);
});

// ---- Checks, as painter.ts ----

const error = (at, why) => ({ message: `nxaiTick: malformed display list at offset ${at} (${why})` });

test('a display list that breaks a rule throws the error the Canvas painter throws, after composing what came before', () => {
  const cases = [
    [rectsMsg(0xffffffff, [[0, 0, 1, 1]]), undefined],
    [join(layerMsg(0, 1), msg(0x0101, u32s(0xffffffff, 2))), error(16, 'bad payload')],
    [join(rectsMsg(0xffffffff, [])), error(0, 'operation before the first Layer')],
    [join(layerMsg(0, 1), layerMsg(1, 0), rectsMsg(0xffffffff, [])), error(32, 'operation in a kept layer')],
    [join(layerMsg(1, 1)), error(0, 'layer out of order')],
    [join(layerMsg(0, 1), layerMsg(1, 1)), error(32, 'layer 2 missing')],
    [join(layerMsg(0, 3)), error(0, 'bad payload')],
    [join(layerMsg(0, 1), linesMsg(0xffffffff, 1, 3, [])), error(16, 'bad payload')],
    [join(layerMsg(0, 1), textMsg({ align: 3 })), error(16, 'bad payload')],
    [join(layerMsg(0, 1), pathMsg({ verbs: [1], points: [[0, 0]] })), error(16, 'bad payload')],
    [join(layerMsg(0, 1), pathMsg({ verbs: [0, 5], points: [[0, 0]] })), error(16, 'bad payload')],
    [join(layerMsg(0, 1), msg(0x0105, u32s(0, 0))), error(16, 'bad payload')],
    [join(layerMsg(0, 1), msg(0x0101, u32s(0, 0)).subarray(0, 12)), error(16, 'truncated')],
  ];
  for (const [bytes, expected] of cases) {
    const surfaces = [0, 1, 2].map((layer) => fakeSurface({ layer }));
    const memory = new Uint8Array(bytes);
    let canvasError;
    try {
      paint(surfaces, memory.buffer, 0, memory.length);
    } catch (e) {
      canvasError = e.message;
    }
    const { gpu, run } = painter();
    let glError;
    try {
      run(memory);
    } catch (e) {
      glError = e.message;
    }
    assert.equal(glError, canvasError, `the same outcome for ${Buffer.from(memory).toString('hex').slice(0, 40)}`);
    if (expected) assert.equal(glError, expected.message);
    if (gpu.calls.some((c) => c[0] === 'begin')) {
      assert.equal(gpu.calls.filter((c) => c[0] === 'begin').length, gpu.calls.filter((c) => c[0] === 'end').length, 'a layer begun is ended');
      assert.equal(gpu.calls.at(-1)[0], 'compose', 'what was painted is shown');
    }
  }
  const { run } = painter();
  assert.throws(() => run(new Uint8Array(4)), error(0, 'truncated'));
});

// ---- The conformance suite's frames ----

const DIR = new URL('../../../conformance/', import.meta.url);
const INDEX = JSON.parse(readFileSync(new URL('index.json', DIR), 'utf8'));

/** The display lists of a case file, in order. */
function displayLists(entry) {
  const file = readFileSync(new URL(entry.file, DIR));
  const view = new DataView(file.buffer, file.byteOffset, file.byteLength);
  const pad8 = (n) => Math.ceil(n / 8) * 8;
  const lists = [];
  let at = 16;
  for (let s = view.getUint32(12, true); s > 0; s--) {
    const [kind, a, b, c] = [0, 4, 8, 12].map((o) => view.getUint32(at + o, true));
    at += 16;
    if (kind === 1) at += pad8(a);
    else {
      lists.push(file.subarray(at, at + b));
      at += pad8(b) + pad8(c);
    }
  }
  return lists;
}

test('every frame of the conformance suite is walked with the counts of the Canvas painter and finite geometry', () => {
  let frames = 0;
  for (const entry of INDEX.cases) {
    const { gpu, run } = painter();
    for (const list of displayLists(entry)) {
      const bytes = new Uint8Array(list);
      const surfaces = [0, 1, 2].map((layer) => fakeSurface({ layer, width: 1600, height: 800 }));
      const canvasOps = paint(surfaces, bytes.buffer, 0, bytes.length);
      gpu.calls.length = 0;
      assert.equal(run(bytes), canvasOps, `${entry.name}: the number of messages`);
      // Every opaque rectangle the canvas filled is one quad, in the same order.
      const filled = surfaces.flatMap((s) => s.calls).filter((c) => !c.fill.endsWith('00'));
      const quads = gpu.calls.filter((c) => c[0] === 'quads').flatMap((c) => {
        const out = [];
        for (let i = 0; i < c[1]; i++) if (c[2][i * INSTANCE_FLOATS + 4] === -1) out.push(c[2].slice(i * INSTANCE_FLOATS, i * INSTANCE_FLOATS + 4));
        return out;
      });
      // The canvas also clears with clearRect, which is not a fillRect; fills of the layers are.
      assert.equal(quads.length, filled.length, `${entry.name}: one quad per rectangle`);
      for (const c of gpu.calls) {
        if (c[0] === 'stroke' || c[0] === 'fill') assert.ok(c[3].every(Number.isFinite), `${entry.name}: finite vertices`);
      }
      frames++;
    }
  }
  assert.ok(frames > 100, `${frames} frames`);
});

// The M3 wire format on the host side: the writers of the pane, scale, source and style
// commands, the Polyline and Polygon draw operations, the SourceError event, colors, the
// indicator table and the bucket rules. The byte examples are read from the specification
// itself, as crates/nxt-protocol/tests/spec_examples.rs reads them.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { paint, readEvents } from '../dist/index.js';
import * as sources from '../dist/sources.js';
import { QUERY_VALUES_LEN, writeQueryValues } from '../dist/replay.js';
import { INDICATORS, parseColor } from '../dist/studies.js';
import { Clock, builds, periodOf, periodOfMs } from '../dist/buckets.js';
import { zoneTable } from '../dist/timezone.js';
import { fakeSurface, join, layerMsg, msg } from './helpers.mjs';

const SPEC = readFileSync(new URL('../../../docs/reference/protocol.md', import.meta.url), 'utf8');

/** Every byte example of the specification with the nearest heading above it: the last one, and all of them in `ALL`. */
const ALL = new Map();
function examples() {
  const out = new Map();
  let heading = '';
  let bytes;
  let other = false;
  for (const line of SPEC.split('\n')) {
    if (bytes) {
      if (line === '```') {
        out.set(heading, Uint8Array.from(bytes));
        ALL.set(heading, [...(ALL.get(heading) ?? []), Uint8Array.from(bytes)]);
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

/** What a writer writes into a buffer of `len` bytes filled with 0xEE, so that a byte it misses shows. */
function written(len, write) {
  const bytes = new Uint8Array(len).fill(0xee);
  const n = write(new DataView(bytes.buffer), 0);
  assert.equal(n, len, 'the writer returns what it wrote');
  return bytes;
}

const ETH_BAR = [{ time: 1_767_225_600_000, open: 2904, high: 2928, low: 2896, close: 2920, volume: 100 }];
const utf8 = (text) => new TextEncoder().encode(text);

const COMMANDS = {
  // Two examples: Heikin Ashi in the 8-byte form, Renko with a box of 0.5 and wicks in the 24-byte form.
  '`0x0010` SetChartType': () => [
    written(sources.SET_CHART_TYPE_LEN, (v, o) => sources.writeSetChartType(v, o, 9)),
    written(sources.SET_CHART_TYPE_PARAMS_LEN, (v, o) => sources.writeSetChartType(v, o, 10, [0, 0.5, 0, 1])),
  ],
  '`0x0011` AddPane': () => written(sources.ADD_PANE_LEN, (v, o) => sources.writeAddPane(v, o, 1, 1)),
  '`0x0013` SetPaneWeights': () => written(sources.setPaneWeightsLength(2), (v, o) => sources.writeSetPaneWeights(v, o, [0, 3, 1, 1])),
  '`0x0014` SetScaleMode': () =>
    written(sources.SET_SCALE_MODE_LEN, (v, o) => sources.writeSetScaleMode(v, o, sources.MAIN_PANE, sources.SIDE_RIGHT, sources.SCALE_LOG)),
  '`0x0015` AddIndicator': () =>
    written(sources.addIndicatorLength(1), (v, o) => sources.writeAddIndicator(v, o, 7, 14, sources.DEFAULT_PANE, sources.SIDE_RIGHT, [14])),
  '`0x0016` SetIndicatorParams': () => written(sources.setIndicatorParamsLength(1), (v, o) => sources.writeSetIndicatorParams(v, o, 7, [21])),
  '`0x0018` SetPlotStyle': () => written(sources.SET_PLOT_STYLE_LEN, (v, o) => sources.writeSetPlotStyle(v, o, 7, 0, 0xf59e0bff, 2, 1, 0)),
  '`0x0019` AddCustomSource': () =>
    written(sources.addCustomSourceLength(1, 5), (v, o) =>
      sources.writeAddCustomSource(v, o, 8, sources.MAIN_PANE, sources.SIDE_RIGHT, [sources.PLOT_LINE, 0x3b82f6ff], utf8('my-ma')),
    ),
  '`0x001A` SetPlotData': () => written(sources.setPlotDataLength(2), (v, o) => sources.writeSetPlotData(v, o, 8, 0, 0, [105.25, Number.NaN])),
  '`0x001B` AddCompare': () =>
    written(sources.addCompareLength(1, 7), (v, o) => sources.writeAddCompare(v, o, 9, 0xa855f7ff, 60_000, ETH_BAR, utf8('ETHUSDT'))),
  '`0x001C` SetStyle': () => written(sources.SET_STYLE_LEN, (v, o) => sources.writeSetStyle(v, o, 4, 0x22c55eff)),
  // M6, in the M3 range of tags; replay.test.mjs covers it with the other M6 messages.
  '`0x001D` QueryValues': () => written(QUERY_VALUES_LEN, (v, o) => writeQueryValues(v, o, 4, 2, 100, 50)),
};

test('every M3 command example of the specification is what the writers write, byte for byte', () => {
  for (const [heading, write] of Object.entries(COMMANDS)) {
    const all = ALL.get(heading);
    assert.ok(all, `the specification has an example under ${heading}`);
    const bytes = [write()].flat();
    assert.deepEqual(bytes.map((b) => [...b]), all.map((b) => [...b]), heading);
  }
  // Every M3 command with an example is covered.
  const m3 = [...EXAMPLES.keys()].filter((heading) => /^`0x001[0-9A-F]`/.test(heading));
  assert.deepEqual(m3.sort(), Object.keys(COMMANDS).sort());
});

test('the commands without an example are written as the tables say', () => {
  const remove = written(sources.REMOVE_PANE_LEN, (v, o) => sources.writeRemovePane(v, o, 5));
  assert.deepEqual([...remove], [0x12, 0, 0, 0, 8, 0, 0, 0, 5, 0, 0, 0, 0, 0, 0, 0]);
  const source = written(sources.REMOVE_SOURCE_LEN, (v, o) => sources.writeRemoveSource(v, o, 0x01020304));
  assert.deepEqual([...source], [0x17, 0, 0, 0, 8, 0, 0, 0, 4, 3, 2, 1, 0, 0, 0, 0]);
  // A negative start of a SetPlotData is an i32; NaN is written as a NaN.
  const data = written(sources.setPlotDataLength(1), (v, o) => sources.writeSetPlotData(v, o, 1, 2, -3, [Number.NaN]));
  const view = new DataView(data.buffer);
  assert.equal(view.getInt32(16, true), -3);
  assert.ok(Number.isNaN(view.getFloat64(24, true)));
  // Names are padded with zeros to a multiple of 8, and the length counts the padding.
  assert.equal(sources.addCustomSourceLength(2, 9), 8 + 24 + 16 + 16);
  assert.equal(sources.addCompareLength(0, 0), 8 + 24);
  const named = written(sources.addCustomSourceLength(1, 1), (v, o) => sources.writeAddCustomSource(v, o, 1, 0, 1, [6, 0], utf8('x')));
  assert.deepEqual([...named.slice(-8)], [0x78, 0, 0, 0, 0, 0, 0, 0]);
  assert.equal(new DataView(named.buffer).getUint32(16, true), 1, 'side 1, left');
});

// ---- Polyline and Polygon ----

/** Paints the display list `ops` on one fresh layer and returns what it drew. */
function painted(...ops) {
  const bytes = join(layerMsg(0, 1), ...ops, layerMsg(1, 0));
  const log = [];
  const surfaces = [fakeSurface({ width: 200, height: 100, log }), fakeSurface({ width: 200, height: 100, log: [] })];
  const memory = new Uint8Array(bytes.length + 8);
  memory.set(bytes);
  const count = paint(surfaces, memory.buffer, 0, bytes.length, ['sans-serif']);
  return { count, drawn: log.filter((entry) => entry.op === 'stroke' || entry.op === 'fill') };
}

function polyline(rgba, width, dash, points) {
  const payload = new DataView(new ArrayBuffer(16 + 8 * points.length));
  payload.setUint32(0, rgba, true);
  payload.setUint32(4, points.length, true);
  payload.setFloat32(8, width, true);
  payload.setUint32(12, dash, true);
  points.forEach(([x, y], i) => {
    payload.setFloat32(16 + 8 * i, x, true);
    payload.setFloat32(20 + 8 * i, y, true);
  });
  return msg(0x0107, new Uint8Array(payload.buffer));
}

function polygon(rgba, points) {
  const payload = new DataView(new ArrayBuffer(8 + 8 * points.length));
  payload.setUint32(0, rgba, true);
  payload.setUint32(4, points.length, true);
  points.forEach(([x, y], i) => {
    payload.setFloat32(8 + 8 * i, x, true);
    payload.setFloat32(12 + 8 * i, y, true);
  });
  return msg(0x0108, new Uint8Array(payload.buffer));
}

test('the Polyline example is one dotted stroke with round joins and butt ends', () => {
  const { drawn } = painted(EXAMPLES.get('`0x0107` Polyline'));
  assert.deepEqual(drawn, [
    { op: 'stroke', stroke: '#f59e0bff', width: 1.5, cap: 'butt', join: 'round', dash: [1, 3], dashOffset: 0, segments: [[0, 10, 5, 12.5]] },
  ]);
});

test('the Polygon example is one closed path filled by the non-zero rule, with no stroke', () => {
  const { drawn } = painted(EXAMPLES.get('`0x0108` Polygon'));
  assert.deepEqual(drawn, [{ op: 'fill', fill: '#3b82f633', rule: 'nonzero', closed: true, segments: [[0, 0, 5, 0, 5, 5]] }]);
});

test('a Polyline is solid, dashed or dotted, and its pattern runs along the whole line', () => {
  const points = [[0, 0], [10, 0], [10, 10], [20, 10]];
  const dashes = [0, 1, 2].map((dash) => painted(polyline(0x000000ff, 2, dash, points)).drawn[0]);
  assert.deepEqual(dashes.map((stroke) => stroke.dash), [[], [4, 4], [1, 3]]);
  assert.deepEqual(dashes[1].segments, [[0, 0, 10, 0, 10, 10, 20, 10]], 'one path, one stroke');
});

test('a Polyline of fewer than 2 points and a Polygon of fewer than 3 paint nothing, and still count', () => {
  const { count, drawn } = painted(polyline(0xff, 1, 0, [[1, 1]]), polyline(0xff, 1, 0, []), polygon(0xff, [[0, 0], [1, 1]]), polygon(0xff, []));
  assert.equal(count, 6);
  assert.deepEqual(drawn, []);
});

test('a Polyline or Polygon whose length does not match its count, or a dash above 2, is refused', () => {
  const short = (bytes, cut) => {
    const copy = bytes.slice(0, bytes.length - cut);
    new DataView(copy.buffer).setUint32(4, new DataView(copy.buffer).getUint32(4, true) - cut, true);
    return copy;
  };
  const bad = [
    msg(0x0107, new Uint8Array(8)), // shorter than the fixed fields
    short(polyline(0xff, 1, 0, [[0, 0], [1, 1]]), 8),
    polyline(0xff, 1, 3, [[0, 0], [1, 1]]),
    short(polygon(0xff, [[0, 0], [1, 1], [2, 2]]), 8),
    msg(0x0108, new Uint8Array(0)),
  ];
  for (const op of bad) assert.throws(() => painted(op), /malformed display list at offset 16 \(bad payload\)/);
});

// ---- SourceError ----

test('the SourceError example is read as indicator 7, code 4, and its message', () => {
  const example = EXAMPLES.get('`0x0205` SourceError');
  const memory = new Uint8Array(example.length + 8);
  memory.set(example, 8);
  const seen = [];
  const count = readEvents(memory.buffer, 8, example.length, {
    cursor() {},
    measureText() {},
    sourceError: (id, code, message) => seen.push({ id, code, message }),
  });
  assert.equal(count, 1);
  assert.deepEqual(seen, [{ id: 7, code: 4, message: 'length out of range' }]);
});

test('a SourceError that breaks a rule is refused; a sink without sourceError skips it', () => {
  const event = (byteLen, reserved, text) => {
    const bytes = utf8(text);
    const payload = new Uint8Array(16 + Math.ceil(bytes.length / 8) * 8);
    const view = new DataView(payload.buffer);
    view.setUint32(0, 7, true);
    view.setUint32(4, 1, true);
    view.setUint32(8, byteLen, true);
    view.setUint32(12, reserved, true);
    payload.set(bytes, 16);
    return msg(0x0205, payload);
  };
  const read = (bytes, sink = { cursor() {}, measureText() {}, sourceError() {} }) => {
    const memory = new Uint8Array(bytes.length);
    memory.set(bytes);
    return readEvents(memory.buffer, 0, bytes.length, sink);
  };
  assert.throws(() => read(event(2, 1, 'ab')), /malformed events at offset 0 \(bad payload\)/, 'reserved must be 0');
  assert.throws(() => read(event(9, 0, 'ab')), /bad payload/, 'longer than the payload');
  assert.throws(() => read(msg(0x0205, new Uint8Array(8))), /bad payload/, 'shorter than the fixed fields');
  assert.equal(read(event(2, 0, 'ab'), { cursor() {}, measureText() {} }), 1);
});

// ---- Colors ----

test('colors are #rgb, #rgba, #rrggbb, #rrggbbaa, rgb(), rgba() or 0xRRGGBBAA', () => {
  assert.equal(parseColor('#f00', 'c'), 0xff0000ff);
  assert.equal(parseColor('#f008', 'c'), 0xff000088);
  assert.equal(parseColor('#22C55E', 'c'), 0x22c55eff);
  assert.equal(parseColor('#22c55e80', 'c'), 0x22c55e80);
  assert.equal(parseColor('rgb(1, 2, 3)', 'c'), 0x010203ff);
  assert.equal(parseColor('rgba(255,255,255,0.5)', 'c'), 0xffffff80);
  assert.equal(parseColor(0x11223344, 'c'), 0x11223344);
  for (const bad of ['red', '#12', '#12345', 'rgb(256,0,0)', 'rgba(0,0,0,2)', -1, 2 ** 32, 1.5, null, undefined, {}]) {
    assert.throws(() => parseColor(bad, 'up'), /^(Type|Range)Error: nxaiTick: up .* is not a color/, String(bad));
  }
});

// ---- The indicator table ----

test('the indicator table has the 23 built-in indicators in kind order, with their parameters and plots', () => {
  assert.deepEqual(
    INDICATORS.map((info) => info.name),
    'sma,ema,wma,vwap,bb,ichimoku,supertrend,psar,donchian,keltner,pivots,vp,volume,rsi,macd,stoch,atr,adx,cci,obv,mfi,willr,stochrsi'.split(','),
  );
  INDICATORS.forEach((info, i) => assert.equal(info.kind, i + 1));
  const rsi = INDICATORS[13];
  assert.equal(rsi.overlay, false);
  assert.deepEqual(rsi.params[0], { name: 'length', value: 14, min: 1, max: 10000, integer: true });
  assert.deepEqual(rsi.params[2].choices, ['wilder', 'sma', 'ema']);
  assert.deepEqual(rsi.params.map((p) => p.name), ['length', 'source', 'smoothing', 'ma', 'ma_length']);
  assert.deepEqual(rsi.params[3].choices, ['none', 'sma', 'ema', 'wilder']);
  assert.equal(rsi.params[3].value, 0, 'the average is off by default');
  // The optional average is numbered after the levels (-3), so plots 1 and 2 stay the levels.
  assert.deepEqual(rsi.plots, ['rsi', 'overbought', 'oversold', 'ma']);
  assert.deepEqual(rsi.roles, [-1, -2, -2, -3]);
  const stochRsi = INDICATORS[22];
  assert.equal(stochRsi.kind, 23);
  assert.deepEqual(stochRsi.params.map((p) => [p.name, p.value]), [['k_smooth', 3], ['d_length', 3], ['rsi_length', 14], ['stoch_length', 14], ['source', 0]]);
  assert.deepEqual(stochRsi.plots, ['k', 'd', 'overbought', 'oversold']);
  assert.deepEqual(stochRsi.roles, [-1, -1, -2, -2]);
  const bb = INDICATORS[4];
  assert.equal(bb.overlay, true);
  assert.deepEqual(bb.plots, ['middle', 'upper', 'lower', 'fill']);
  assert.deepEqual(bb.roles, [-1, -1, -1, 1], 'the band takes the color of the upper line');
  assert.deepEqual(INDICATORS[5].roles.slice(-2), [2, 3], 'the cloud takes the colors of the spans');
  assert.equal(INDICATORS[7].params[0].value, 0.02);
  assert.equal(INDICATORS[7].params[0].integer, false);
});

// ---- Buckets ----

const HOUR = 3_600_000;
const DAY = 24 * HOUR;

test('periods are read as the core reads them', () => {
  assert.deepEqual(periodOfMs(60_000), [0, 60_000]);
  assert.deepEqual(periodOfMs(DAY), [1, 1]);
  assert.deepEqual(periodOfMs(14 * DAY), [2, 2]);
  assert.deepEqual(periodOf({ unit: 3, count: 24 }), [1, 1], '24 hours are a day');
  assert.deepEqual(periodOf({ unit: 6, count: 3 }), [3, 3]);
  assert.equal(builds([0, HOUR], [0, 60_000]), true);
  assert.equal(builds([0, HOUR], [0, 7 * 60_000]), false);
  assert.equal(builds([2, 1], [0, HOUR]), true, 'weeks from hours');
  assert.equal(builds([3, 1], [1, 1]), true, 'months from days');
  assert.equal(builds([2, 1], [1, 2]), false, 'weeks not from two-day bars');
  assert.equal(builds([1, 1], [2, 1]), false);
});

test('buckets in UTC: fixed lengths from the session start, weeks from Monday, calendar months', () => {
  const utc = new Clock([], 0);
  const t = Date.UTC(2026, 11, 17, 13, 47); // a Thursday
  assert.equal(utc.start([0, HOUR], t), Date.UTC(2026, 11, 17, 13));
  assert.equal(utc.start([1, 1], t), Date.UTC(2026, 11, 17));
  assert.equal(utc.start([2, 1], t), Date.UTC(2026, 11, 14), 'Monday');
  assert.equal(utc.start([3, 1], t), Date.UTC(2026, 11, 1));
  assert.equal(utc.start([3, 3], t), Date.UTC(2026, 9, 1), 'quarters from January');
  const session = new Clock([], 9.5 * HOUR);
  assert.equal(session.start([1, 1], Date.UTC(2026, 11, 17, 8)), Date.UTC(2026, 11, 16, 9, 30));
  assert.equal(session.start([0, HOUR], Date.UTC(2026, 11, 17, 8, 45)), Date.UTC(2026, 11, 17, 8, 30));
});

test('buckets in a zone start at local midnight, also across a daylight-saving change', () => {
  const from = Date.UTC(2026, 0, 1);
  const zone = zoneTable('America/New_York', from, Date.UTC(2027, 0, 1));
  const ny = new Clock(zone, 0);
  // 2026-03-08 is the change to EDT (UTC-4); 2026-03-07 is in EST (UTC-5).
  assert.equal(ny.start([1, 1], Date.UTC(2026, 2, 7, 12)), Date.UTC(2026, 2, 7, 5));
  assert.equal(ny.start([1, 1], Date.UTC(2026, 2, 9, 12)), Date.UTC(2026, 2, 9, 4));
  assert.equal(ny.start([1, 1], Date.UTC(2026, 2, 9, 3)), Date.UTC(2026, 2, 8, 5), 'before local midnight: the day before');
  assert.equal(ny.start([2, 1], Date.UTC(2026, 2, 11, 12)), Date.UTC(2026, 2, 9, 4), 'Monday, local');
  assert.equal(ny.start([3, 1], Date.UTC(2026, 3, 1, 2)), Date.UTC(2026, 2, 1, 5), 'still March in New York');
});

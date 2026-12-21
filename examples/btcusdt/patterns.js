// What the page draws, and why. `analyse` asks the chart's pattern detector for candidates
// in a window of bars and turns the best of each kind into an object: the drawings that show
// it, the pivots it was fitted to (time, price, distance from the line), and facts the page
// measures itself from the bars, so that the picture can be checked against the data.
// `drawObjects` adds the drawings. Nothing here touches the page's DOM: the Node test runs it
// against the recordings.

/** The kinds, in the order the panel lists them. */
export const KINDS = ['channel', 'trend_line', 'compression', 'swing', 'level'];
/** At most this many horizontal levels; the detector keeps at most 4 candidates of a kind. */
export const MAX_LEVELS = 4;
/** The lowest score the detector keeps at a sensitivity (crates/nxt-patterns/README.md). */
export const minScore = (sensitivity) => 0.65 - 0.3 * sensitivity;
/** Above this ratio of highest high to lowest low the detector fits in log price. */
export const LOG_RATIO = 2;

/** One colour per kind, for each theme. */
export const PALETTE = {
  dark: { channel: '#a78bfa', trend_line: '#38bdf8', compression: '#f472b6', swing: '#f59e0b', level: '#2dd4bf', labelBg: '#0f131ae6' },
  light: { channel: '#7c3aed', trend_line: '#0284c7', compression: '#db2777', swing: '#d97706', level: '#0d9488', labelBg: '#ffffffe6' },
};

/** Wilder's average true range of `length` bars, bar by bar (NaN before it has `length` bars). */
export function atrOf(bars, length = 14) {
  const out = new Float64Array(bars.length).fill(NaN);
  let sum = 0;
  let atr = NaN;
  for (let i = 0; i < bars.length; i++) {
    const b = bars[i];
    const range = i === 0 ? b.high - b.low : Math.max(b.high - b.low, Math.abs(b.high - bars[i - 1].close), Math.abs(b.low - bars[i - 1].close));
    if (i < length) {
      sum += range;
      if (i === length - 1) atr = sum / length;
    } else atr = (atr * (length - 1) + range) / length;
    out[i] = atr;
  }
  // The first bars get the first full average, so that every bar has a unit of distance.
  for (let i = 0; i < Math.min(length - 1, bars.length); i++) out[i] = out[Math.min(length - 1, bars.length - 1)];
  return out;
}

/** A straight line through two points `{ i, price }` (bar index, price), in price or in log price. */
function line(a, b, log) {
  const f = log ? Math.log : (x) => x;
  const g = log ? Math.exp : (x) => x;
  const slope = (f(b.price) - f(a.price)) / (b.i - a.i || 1);
  const at = (i) => g(f(a.price) + slope * (i - a.i));
  return { at, slope, f, g, through: (p) => ({ at: (i) => g(f(p.price) + slope * (i - p.i)) }) };
}

/** The bar index of a time: exact for a bar, projected by the interval beyond the ends. */
function indexer(bars, intervalMs) {
  const map = new Map(bars.map((bar, i) => [bar.time, i]));
  const last = bars.length - 1;
  return (time) => {
    if (map.has(time)) return map.get(time);
    if (time > bars[last].time) return last + (time - bars[last].time) / intervalMs;
    if (time < bars[0].time) return (time - bars[0].time) / intervalMs;
    // A gap in the data: the bar before it.
    let lo = 0;
    let hi = last;
    while (hi - lo > 1) {
      const mid = (lo + hi) >> 1;
      if (bars[mid].time <= time) lo = mid;
      else hi = mid;
    }
    return lo;
  };
}

const timeAt = (bars, intervalMs, i) => {
  const last = bars.length - 1;
  if (i <= last && i >= 0 && Number.isInteger(i)) return bars[i].time;
  return bars[last].time + Math.round(i - last) * intervalMs;
};

/** The best candidate of each kind (up to MAX_LEVELS levels). */
export function bestOfEach(candidates) {
  const best = {};
  for (const c of candidates) {
    if (c.kind === 'level') (best.level ??= []).length < MAX_LEVELS && best.level.push(c);
    else best[c.kind] ??= c;
  }
  return best;
}

/**
 * Runs the detector over the last `window` bars up to `to` (default the last bar) at
 * `sensitivity`, and builds the objects to draw. For a kind with no candidate it asks again
 * at sensitivity 1 and reports the best score there, which the page shows but does not draw.
 */
export async function analyse(chart, bars, { window = 400, sensitivity = 0.75, to, intervalMs }) {
  if (bars.length < 30) throw new Error(`too few bars to look for patterns: ${bars.length}`);
  let end = bars.length - 1;
  if (to !== undefined) while (end > 0 && bars[end].time > to) end--;
  const start = Math.max(0, end - window + 1);
  const from = bars[start].time;
  const until = bars[end].time;
  let high = -Infinity;
  let low = Infinity;
  for (let i = start; i <= end; i++) {
    high = Math.max(high, bars[i].high);
    low = Math.min(low, bars[i].low);
  }
  const ratio = high / low;
  const log = ratio > LOG_RATIO;
  const started = Date.now();
  const found = await chart.detect({ from, to: until, sensitivity });
  const ms = Date.now() - started;
  const best = bestOfEach(found);
  const ctx = { bars, end, atr: atrOf(bars), index: indexer(bars, intervalMs), log, intervalMs };
  const objects = [];
  const missing = [];
  for (const kind of KINDS) {
    const list = kind === 'level' ? best.level ?? [] : best[kind] ? [best[kind]] : [];
    list.forEach((c, n) => objects.push(build(c, ctx, kind === 'level' ? `level-${n + 1}` : kind, sensitivity)));
    if (list.length === 0) missing.push({ kind });
  }
  // A second look, at the highest sensitivity, for the kinds not found: only to say how close
  // they came. The sensitivity only lowers the threshold, so the scores are the same ones.
  if (missing.length && sensitivity < 1) {
    const probe = bestOfEach(await chart.detect({ kinds: missing.map((m) => m.kind), from, to: until, sensitivity: 1 }));
    for (const m of missing) {
      const c = m.kind === 'level' ? probe.level?.[0] : probe[m.kind];
      if (c) m.probe = build(c, ctx, `${m.kind}-probe`, 1);
    }
  }
  placeLabels([...objects, ...missing.map((m) => m.probe).filter(Boolean)], ctx, { start, end, high, low });
  return {
    from,
    to: until,
    start,
    end,
    count: end - start + 1,
    sensitivity,
    threshold: minScore(sensitivity),
    ratio,
    log,
    ms,
    found,
    objects,
    missing,
  };
}

/**
 * Puts each object's label on its own line (`object.place`: the line `at(i)` and the bars
 * `min` to `max` it may go), moving it along the line when it would cover a label placed
 * before. A label is about an eighth of the window wide and a twenty-fifth of its height high,
 * hanging below its anchor.
 */
function placeLabels(objects, { bars, intervalMs, log }, { start, end, high, low }) {
  const width = Math.max(12, (end - start + 1) / 8);
  const y = log ? Math.log : (p) => p;
  const height = (y(high) - y(low)) / 25;
  // Rectangles taken, in bars and in (log) price: labels, and the Fibonacci level labels,
  // which are written to the left of the swing's start.
  const taken = [];
  for (const o of objects) {
    if (o.kind !== 'swing') continue;
    const prices = o.candidate.anchors.map((a) => y(a.price));
    taken.push({ i0: o.place.i - width, i1: o.place.i, y0: Math.min(...prices) - height, y1: Math.max(...prices) + height / 2 });
  }
  const rect = (i, price) => ({ i0: i, i1: i + width, y0: y(price) - height, y1: y(price) });
  const free = (r) => taken.every((p) => r.i1 <= p.i0 || r.i0 >= p.i1 || r.y1 <= p.y0 || r.y0 >= p.y1);
  for (const object of objects) {
    const { at, min, max } = object.place;
    let i = Math.max(start, object.place.i);
    const tries = [0, 0.5, 1, 1.5, 2, 3, -1, 4, 5, -2].map((k) => i + k * width).filter((x) => x >= Math.max(start, min) && x <= Math.min(max, end));
    i = tries.find((x) => free(rect(x, at(x)))) ?? i;
    const price = at(i);
    taken.push(rect(i, price));
    object.drawings.push({ role: 'label', tool: 'text', anchors: [{ time: timeAt(bars, intervalMs, Math.round(i)), price }] });
  }
}

/** One object: what to draw for candidate `c`, its pivots and its facts. */
function build(c, ctx, key, sensitivity) {
  const { bars, atr, index, log, intervalMs, end } = ctx;
  const at = (a) => ({ i: index(a.time), price: a.price });
  const bar = (i) => bars[Math.max(0, Math.min(bars.length - 1, Math.round(i)))];
  const unit = (i) => atr[Math.max(0, Math.min(bars.length - 1, Math.round(i)))];
  const object = { key, kind: c.kind, label: c.label, score: c.score, sensitivity, candidate: c, drawings: [], pivots: [], facts: {}, focus: null };
  const pivotIdx = c.pivots.map((time) => index(time));
  /** A pivot that touches one of `lines` (`{ name, at, side }`): the nearer of its high and low. */
  const touch = (time, i, lines) => {
    const b = bar(i);
    let bestPivot;
    for (const l of lines) {
      const price = l.side === 'low' ? b.low : b.high;
      const value = l.at(i);
      const off = (price - value) / unit(i);
      if (!bestPivot || Math.abs(off) < Math.abs(bestPivot.offAtr)) bestPivot = { time, price, side: l.side, line: l.name, linePrice: value, offAtr: off };
    }
    return bestPivot;
  };
  const firstI = Math.min(...pivotIdx);
  const lastI = Math.max(...pivotIdx);
  /**
   * The bar that goes furthest through the lines from `i0` to `i1`: a high above `upper` or a
   * low below `lower` (either may be left out), in ATR and in price. Negative: none goes through.
   */
  const poke = (i0, i1, upper, lower) => {
    let worst = { atr: -Infinity };
    for (let i = Math.max(0, Math.round(i0)); i <= Math.min(end, Math.round(i1)); i++) {
      for (const [l, side, sign] of [[upper, 'high', 1], [lower, 'low', -1]]) {
        if (!l) continue;
        const by = sign * (bars[i][side] - l.at(i));
        if (by / atr[i] > worst.atr) worst = { atr: by / atr[i], price: by, time: bars[i].time, side };
      }
    }
    return worst;
  };

  if (c.kind === 'trend_line') {
    const [a, b] = c.anchors.map(at);
    const l = line(a, b, log);
    const side = c.label === 'support' ? 'low' : 'high';
    object.pivots = c.pivots.map((time, n) => touch(time, pivotIdx[n], [{ name: c.label, at: l.at, side }]));
    let beyond = 0;
    for (let i = Math.round(b.i) + 1; i <= end; i++) {
      const v = l.at(i);
      if (side === 'low' ? bars[i].close < v : bars[i].close > v) beyond++;
    }
    object.facts = {
      touches: c.pivots.length,
      spanBars: Math.round(b.i - a.i),
      slopePct: (l.at(a.i + 1) / l.at(a.i) - 1) * 100,
      worstTouchAtr: Math.max(...object.pivots.map((p) => Math.abs(p.offAtr))),
      closesBeyondAfter: beyond,
      barsAfter: end - Math.round(b.i),
      nowPrice: l.at(end),
      lastClose: bars[end].close,
      // Between the first and the last touch: the bar that goes furthest through the line.
      poke: side === 'low' ? poke(a.i, b.i, null, l) : poke(a.i, b.i, l, null),
    };
    object.drawings.push({ role: 'line', tool: 'trend_line', anchors: c.anchors, style: { extendRight: true } });
    object.place = { i: a.i, at: l.at, min: a.i, max: end };
    object.focus = { from: a.i, to: end };
  } else if (c.kind === 'channel') {
    const [u0, u1, l0] = c.anchors.map(at);
    const upper = line(u0, u1, log);
    const lower = upper.through(l0);
    object.pivots = c.pivots.map((time, n) =>
      touch(time, pivotIdx[n], [
        { name: 'upper', at: upper.at, side: 'high' },
        { name: 'lower', at: lower.at, side: 'low' },
      ]),
    );
    let inside = 0;
    const i0 = Math.round(u0.i);
    const i1 = Math.round(u1.i);
    for (let i = i0; i <= i1; i++) if (bars[i].close <= upper.at(i) && bars[i].close >= lower.at(i)) inside++;
    object.facts = {
      touchesUpper: object.pivots.filter((p) => p.line === 'upper').length,
      touchesLower: object.pivots.filter((p) => p.line === 'lower').length,
      spanBars: i1 - i0,
      slopePct: (upper.at(u0.i + 1) / upper.at(u0.i) - 1) * 100,
      widthAtr: (upper.at(i1) - lower.at(i1)) / unit(i1),
      widthPct: (upper.at(i1) / lower.at(i1) - 1) * 100,
      insidePct: (inside / (i1 - i0 + 1)) * 100,
      worstTouchAtr: Math.max(...object.pivots.map((p) => Math.abs(p.offAtr))),
      poke: poke(i0, i1, upper, lower),
    };
    object.drawings.push({ role: 'channel', tool: 'parallel_channel', anchors: c.anchors });
    object.place = { i: u0.i, at: upper.at, min: u0.i, max: u1.i };
    object.focus = { from: u0.i, to: Math.max(u1.i, end) };
  } else if (c.kind === 'compression') {
    const [a, b, cc, d] = c.anchors.map(at);
    const first = line(a, cc, log);
    const second = line(b, d, log);
    const mid = (Math.max(a.i, b.i) + Math.min(cc.i, d.i)) / 2;
    const firstIsUpper = first.at(mid) > second.at(mid);
    const upper = firstIsUpper ? first : second;
    const lower = firstIsUpper ? second : first;
    object.pivots = c.pivots.map((time, n) =>
      touch(time, pivotIdx[n], [
        { name: 'upper', at: upper.at, side: 'high' },
        { name: 'lower', at: lower.at, side: 'low' },
      ]),
    );
    // The apex: where the two lines meet (in log price when the detector fitted in log price).
    const apexI = a.i + (upper.f(lower.at(a.i)) - upper.f(upper.at(a.i))) / (upper.slope - lower.slope);
    const startI = Math.max(a.i, b.i);
    const endI = Math.max(cc.i, d.i);
    object.facts = {
      touchesUpper: object.pivots.filter((p) => p.line === 'upper').length,
      touchesLower: object.pivots.filter((p) => p.line === 'lower').length,
      spanBars: Math.round(endI - Math.min(a.i, b.i)),
      startWidthPct: (upper.at(startI) / lower.at(startI) - 1) * 100,
      endWidthPct: (upper.at(endI) / lower.at(endI) - 1) * 100,
      upperSlopePct: (upper.at(startI + 1) / upper.at(startI) - 1) * 100,
      lowerSlopePct: (lower.at(startI + 1) / lower.at(startI) - 1) * 100,
      apexTime: Number.isFinite(apexI) ? timeAt(bars, intervalMs, Math.round(apexI)) : null,
      apexBarsAfterEnd: Number.isFinite(apexI) ? Math.round(apexI - end) : null,
      apexPrice: Number.isFinite(apexI) ? upper.at(apexI) : null,
      worstTouchAtr: Math.max(...object.pivots.map((p) => Math.abs(p.offAtr))),
      poke: poke(Math.min(a.i, b.i), endI, upper, lower),
    };
    object.drawings.push({ role: 'line', tool: 'trend_line', anchors: [c.anchors[0], c.anchors[2]] });
    object.drawings.push({ role: 'line', tool: 'trend_line', anchors: [c.anchors[1], c.anchors[3]] });
    // Dashed to the apex, when it is ahead of the pattern and not too far.
    const reach = Number.isFinite(apexI) && apexI > endI && apexI - endI <= 2 * (endI - Math.min(a.i, b.i));
    if (reach) {
      const apex = { time: timeAt(bars, intervalMs, Math.round(apexI)), price: upper.at(Math.round(apexI)) };
      object.drawings.push({ role: 'projection', tool: 'trend_line', anchors: [c.anchors[2], apex] });
      object.drawings.push({ role: 'projection', tool: 'trend_line', anchors: [c.anchors[3], apex] });
    }
    const top = firstIsUpper ? a : b;
    object.place = { i: top.i, at: upper.at, min: top.i, max: endI };
    object.focus = { from: Math.min(a.i, b.i), to: Math.max(end, endI) };
  } else if (c.kind === 'swing') {
    const [s, e] = c.anchors.map(at);
    const up = e.price > s.price;
    object.pivots = c.pivots.map((time, n) => {
      const i = pivotIdx[n];
      const b = bar(i);
      const isStart = Math.abs(i - s.i) <= Math.abs(i - e.i);
      const side = isStart === up ? 'low' : 'high';
      const target = isStart ? s.price : e.price;
      return { time, price: b[side], side, line: isStart ? 'start' : 'end', linePrice: target, offAtr: (b[side] - target) / unit(i) };
    });
    const move = e.price - s.price;
    const last = bars[end].close;
    object.facts = {
      startTime: c.anchors[0].time,
      startPrice: s.price,
      endTime: c.anchors[1].time,
      endPrice: e.price,
      movePct: (move / s.price) * 100,
      moveAtr: Math.abs(move) / unit(e.i),
      bars: Math.round(e.i - s.i),
      retracedPct: ((e.price - last) / move) * 100,
      lastClose: last,
    };
    object.drawings.push({ role: 'fib', tool: 'fib_retracement', anchors: c.anchors, style: { extendRight: true } });
    // The label hangs below the swing's low, from its start.
    const lowPrice = Math.min(s.price, e.price);
    object.place = { i: s.i, at: () => lowPrice, min: s.i, max: e.i };
    object.focus = { from: s.i, to: end };
  } else if (c.kind === 'level') {
    const price = c.anchors[0].price;
    const flat = { at: () => price };
    object.pivots = c.pivots.map((time, n) =>
      touch(time, pivotIdx[n], [
        { name: 'level', at: flat.at, side: 'high' },
        { name: 'level', at: flat.at, side: 'low' },
      ]),
    );
    let crossings = 0;
    for (let i = firstI + 1; i <= lastI; i++) if ((bars[i - 1].close - price) * (bars[i].close - price) < 0) crossings++;
    object.facts = {
      price,
      touches: c.pivots.length,
      firstTouch: bars[Math.round(firstI)]?.time,
      lastTouch: bars[Math.round(lastI)]?.time,
      crossings,
      distancePct: (price / bars[end].close - 1) * 100,
      worstTouchAtr: Math.max(...object.pivots.map((p) => Math.abs(p.offAtr))),
    };
    object.drawings.push({ role: 'level', tool: 'horizontal_line', anchors: c.anchors });
    object.place = { i: firstI, at: flat.at, min: firstI, max: end };
    object.focus = { from: firstI, to: end };
  }
  const pad = Math.max(8, (object.focus.to - object.focus.from) * 0.15);
  object.focus = {
    from: timeAt(bars, intervalMs, Math.max(0, Math.round(object.focus.from - pad))),
    to: timeAt(bars, intervalMs, Math.round(object.focus.to + pad)),
  };
  return object;
}

/** The style of one drawing of an object, in the colours of `theme`. */
export function styleOf(object, drawing, theme, labelText) {
  const p = PALETTE[theme];
  const color = p[object.kind];
  const weak = object.key.endsWith('-probe');
  const dash = weak ? { lineDash: 'dotted' } : {};
  switch (drawing.role) {
    case 'line':
      return { lineColor: color, lineWidth: 2, ...dash, ...drawing.style };
    case 'projection':
      return { lineColor: color, lineWidth: 1, lineDash: 'dashed' };
    case 'channel':
      return { lineColor: color, lineWidth: 2, fillColor: color + '1c', showMiddle: true, ...dash };
    case 'fib':
      return {
        lineColor: color,
        lineWidth: 1,
        fillColor: color + '12',
        extendRight: true,
        levels: [0, 0.236, 0.382, 0.5, 0.618, 0.786, 1].map((ratio) => ({ ratio, color: color + (ratio === 0.5 || ratio === 0.618 ? 'ff' : 'a0') })),
      };
    case 'level':
      return { lineColor: color, lineWidth: 1, lineDash: weak ? 'dotted' : 'dashed', showPrice: true };
    case 'label':
      return { text: labelText, textColor: color, fontSize: 11, backgroundColor: p.labelBg, borderColor: color + '80' };
    default:
      return {};
  }
}

/**
 * Adds the drawings of `object` to the chart and keeps their handles on it. `labelText` is
 * the text of its label. The drawings are ordinary: the user can select, move or delete them.
 */
export function drawObject(chart, object, theme, labelText) {
  // Not steps of the undo history: Ctrl+Z undoes the user's own drawings, not the detector's.
  object.handles = object.drawings.map((d) => chart.drawings.add(d.tool, d.anchors, styleOf(object, d, theme, labelText), { excludeFromUndo: true }));
  object.visible = true;
  return object.handles;
}

/**
 * Marks the pivots of an object on the chart: an arrow pointing at each high or low it was
 * fitted to. The marks cannot be selected and are left out of exports and of the undo history.
 */
export function markPivots(chart, object, theme) {
  const color = PALETTE[theme][object.kind];
  const options = { selectable: false, excludeFromExport: true, excludeFromUndo: true, z: 5 };
  return object.pivots.map((p) => chart.drawings.add(p.side === 'low' ? 'arrow_up' : 'arrow_down', [{ time: p.time, price: p.price }], { fillColor: color + 'd0' }, options));
}

/** Removes the drawings of an object; ids in `gone` were removed already (by the user). */
export function eraseObject(object, gone = new Set()) {
  for (const handle of object.handles ?? []) if (!gone.has(handle.id)) handle.remove();
  object.handles = [];
  object.visible = false;
}

/** Shows or hides an object's drawings. */
export function showObject(object, visible, gone = new Set()) {
  for (const handle of object.handles ?? []) if (!gone.has(handle.id)) handle.hide(!visible);
  object.visible = visible;
}

/** Restyles an object's drawings for another theme or language. */
export function restyleObject(object, theme, labelText, gone = new Set()) {
  object.drawings.forEach((d, n) => {
    const handle = object.handles?.[n];
    if (handle && !gone.has(handle.id)) handle.update(null, styleOf(object, d, theme, labelText));
  });
}

// The side panel "Why this was drawn": a plain model of each object (`entriesOf`, which the
// Node test checks against the chart's drawings) and its rendering (`renderPanel`).
import { KINDS } from './patterns.js';
import { num, t, when } from './i18n.js';

/** The text on the chart next to an object. */
export function labelOf(object) {
  const name = t(`label.${object.label}`);
  const score = num(object.score, 2);
  if (object.kind === 'swing') return `Fib · ${name} ${score}`;
  return `${name} ${score}`;
}

const pct = (v, digits = 2) => num(v, digits);

/** The bar that goes furthest through an object's lines, in words. */
function pokeOf(poke, single) {
  if (!poke || !(poke.atr > 0)) return t('poke.none');
  const where = single ? t('poke.beyond') : t(poke.side === 'high' ? 'poke.above' : 'poke.below');
  return t('poke.some', { side: t(`side.${poke.side}`), time: when(poke.time), by: num(poke.price, 2), atr: num(poke.atr, 2), where });
}

/** Sentences that say how the object was found, from facts measured on the bars. */
export function howOf(object) {
  const f = object.facts;
  const label = t(`label.${object.label}`);
  switch (object.kind) {
    case 'channel':
      return `${t('how.channel', { u: num(f.touchesUpper, 0), l: num(f.touchesLower, 0), inside: pct(f.insidePct, 0), span: num(f.spanBars, 0), width: num(f.widthAtr, 1), widthPct: pct(f.widthPct, 1), slope: pct(f.slopePct, 3) })} ${pokeOf(f.poke)}`;
    case 'trend_line':
      return `${t('how.trend_line', {
        label,
        touches: num(f.touches, 0),
        side: t(`side.${object.label === 'support' ? 'low' : 'high'}`),
        span: num(f.spanBars, 0),
        worst: num(f.worstTouchAtr, 2),
        slope: pct(f.slopePct, 3),
        after: num(f.barsAfter, 0),
        beyond: num(f.closesBeyondAfter, 0),
        now: num(f.nowPrice, 2),
      })} ${pokeOf(f.poke, true)}`;
    case 'compression': {
      const apex = f.apexBarsAfterEnd === null ? '–' : f.apexBarsAfterEnd > 0 ? t('how.apex', { bars: num(f.apexBarsAfterEnd, 0), price: num(f.apexPrice, 0) }) : t('how.apexPast');
      return `${t('how.compression', { label, u: num(f.touchesUpper, 0), l: num(f.touchesLower, 0), us: pct(f.upperSlopePct, 3), ls: pct(f.lowerSlopePct, 3), w0: num(f.startWidthPct, 1), w1: num(f.endWidthPct, 1), span: num(f.spanBars, 0), apex })} ${pokeOf(f.poke)}`;
    }
    case 'swing':
      return t('how.swing', { label, p0: num(f.startPrice, 2), t0: when(f.startTime), p1: num(f.endPrice, 2), t1: when(f.endTime), move: pct(f.movePct, 1), bars: num(f.bars, 0), atr: num(f.moveAtr, 1), last: num(f.lastClose, 2), retraced: pct(f.retracedPct, 1) });
    case 'level':
      return t('how.level', { touches: num(f.touches, 0), price: num(f.price, 2), first: when(f.firstTouch), last: when(f.lastTouch), cross: num(f.crossings, 0), dist: pct(f.distancePct, 2) });
    default:
      return '';
  }
}

/**
 * The panel's entries: one per drawn object, with the ids of its drawings and its pivots, and
 * one per kind that was not found, with the reason.
 */
export function entriesOf(analysis, interval) {
  const entries = analysis.objects.map((object) => ({
    key: object.key,
    kind: object.kind,
    found: true,
    title: t(`kind.${object.kind}`),
    label: t(`label.${object.label}`),
    score: object.score,
    drawingIds: (object.handles ?? []).map((h) => h.id),
    tools: object.drawings.map((d) => d.tool),
    pivots: object.pivots.map((p) => ({ time: p.time, price: p.price, side: p.side, line: p.line, offAtr: p.offAtr })),
    how: howOf(object),
    focus: object.focus,
  }));
  for (const m of analysis.missing) {
    const kind = t(`kinds.${m.kind}`);
    const reason = t('none', { kind, interval, s: num(analysis.sensitivity, 2), min: num(analysis.threshold, 2) });
    const probe = m.probe ? t('probe', { kind, score: num(m.probe.score, 2), label: t(`label.${m.probe.label}`) }) : t('probeNone');
    entries.push({ key: `missing-${m.kind}`, kind: m.kind, found: false, title: t(`kind.${m.kind}`), reason, probe, weak: m.probe ?? null, drawingIds: (m.probe?.handles ?? []).map((h) => h.id) });
  }
  const order = (e) => KINDS.indexOf(e.kind);
  return entries.sort((a, b) => order(a) - order(b));
}

const LINES = ['upper', 'lower', 'start', 'end'];

const el = (tag, attrs = {}, ...children) => {
  const node = document.createElement(tag);
  for (const [k, v] of Object.entries(attrs)) {
    if (k.startsWith('on')) node.addEventListener(k.slice(2), v);
    else if (v !== undefined && v !== null && v !== false) node.setAttribute(k, v === true ? '' : v);
  }
  node.append(...children.flat().filter((c) => c !== null && c !== undefined && c !== false));
  return node;
};

/**
 * Renders the entries into `root`. `actions` has `toggle(key)`, `focus(key)`, `drawWeak(kind)`,
 * `visible(key)` and `color(kind)`.
 */
export function renderPanel(root, analysis, entries, actions) {
  const list = el('div', { class: 'entries' });
  for (const e of entries) {
    const swatch = el('span', { class: 'swatch', style: `background:${actions.color(e.kind)}` });
    if (!e.found) {
      const weakShown = e.weak && actions.visible(`${e.kind}-probe`);
      list.append(
        el(
          'section',
          { class: 'entry missing', 'data-key': e.key },
          el('header', {}, swatch, el('b', {}, e.title), el('span', { class: 'tag' }, '—')),
          el('p', {}, e.reason),
          el('p', { class: 'mute' }, e.probe),
          e.weak ? el('div', { class: 'row' }, el('button', { type: 'button', class: weakShown ? 'on' : '', onclick: () => actions.drawWeak(e.kind) }, weakShown ? t('hide') : t('showWeak')), weakShown ? el('button', { type: 'button', onclick: () => actions.focus(`${e.kind}-probe`) }, t('focus')) : null) : null,
        ),
      );
      continue;
    }
    const shown = actions.visible(e.key);
    const pivots = el(
      'table',
      { class: 'pivots' },
      el('caption', {}, t('pivots')),
      e.pivots.map((p) =>
        el(
          'tr',
          {},
          el('td', {}, when(p.time)),
          el('td', { class: 'num' }, num(p.price, 2)),
          el('td', { class: 'mute' }, LINES.includes(p.line) ? `${t(`side.${p.side}`)} · ${t(`line.${p.line}`)}` : t(`side.${p.side}`)),
          el('td', { class: 'num mute', title: 'ATR' }, `${p.offAtr >= 0 ? '+' : ''}${num(p.offAtr, 2)}`),
        ),
      ),
    );
    list.append(
      el(
        'section',
        { class: `entry${shown ? '' : ' off'}`, 'data-key': e.key },
        el('header', {}, swatch, el('b', {}, e.title), el('span', { class: 'label' }, e.label), el('span', { class: 'score', title: t('score') }, num(e.score, 2))),
        el('p', {}, e.how),
        el('details', {}, el('summary', {}, `${t('pivots')} (${num(e.pivots.length, 0)})`), pivots),
        el('div', { class: 'row' }, el('button', { type: 'button', onclick: () => actions.toggle(e.key) }, shown ? t('hide') : t('show')), el('button', { type: 'button', onclick: () => actions.focus(e.key) }, t('focus'))),
      ),
    );
  }
  root.replaceChildren(list);
}

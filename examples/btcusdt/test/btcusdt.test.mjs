// The page logic of examples/btcusdt against its recordings, on the real core and detector, in
// the fake browser of packages/tick/test: the detector runs, every object the page draws is
// in chart.drawings, the panel's entries match the drawings, and nothing reports an error.
//
//   node --test examples/btcusdt/test/
//
// Needs the built packages (packages/tick/dist with nxt.wasm and nxt-detect.wasm).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { createChart } from '../../../packages/tick/dist/index.js';
import { fakeBrowser } from '../../../packages/tick/test/helpers.mjs';
import { INTERVALS, INTERVAL_MS, barOf, recordedFeed } from '../data.js';
import { KINDS, MAX_LEVELS, analyse, drawObject, eraseObject, markPivots, minScore, showObject } from '../patterns.js';
import { entriesOf, labelOf } from '../panel.js';
import { setLanguage } from '../i18n.js';

const dist = new URL('../../../packages/tick/dist/', import.meta.url);
const wasm = readFileSync(new URL('nxt.wasm', dist));
const detectWasm = readFileSync(new URL('nxt-detect.wasm', dist));
const recording = (interval) => JSON.parse(readFileSync(new URL(`../data/btcusdt-${interval}.json`, import.meta.url), 'utf8')).map(barOf);
const VERBOSE = process.env.VERBOSE === '1';

const flush = () => new Promise((resolve) => setImmediate(resolve));

/** A chart on the fake browser with `bars`; `pump(promise)` lets frames run until it settles. */
async function chartWith(t, bars, interval) {
  const fake = fakeBrowser({ width: 1200, height: 700 });
  const chart = createChart(fake.container, { wasm, detectWasm });
  t.after(() => {
    chart.destroy();
    fake.restore();
  });
  const errors = [];
  const rejected = [];
  chart.on('error', (error) => errors.push(error));
  chart.on('drawing:rejected', (r) => rejected.push(r));
  chart.setData(bars, { interval });
  const pump = async (promise) => {
    let done = false;
    let value;
    let failure;
    promise.then(
      (v) => ((done = true), (value = v)),
      (e) => ((done = true), (failure = e)),
    );
    for (let i = 0; i < 400 && !done; i++) {
      await new Promise((resolve) => setTimeout(resolve, 1));
      await flush();
      fake.refresh();
    }
    assert.ok(done, 'settled');
    if (failure) throw failure;
    return value;
  };
  await pump(chart.ready);
  const frames = async (n = 3) => {
    for (let i = 0; i < n; i++) {
      await flush();
      fake.refresh();
    }
    await flush();
  };
  return { chart, pump, frames, errors, rejected };
}

for (const interval of INTERVALS) {
  test(`btcusdt ${interval}: the detector runs on the recording, its objects are drawn and listed`, async (t) => {
    const bars = recording(interval);
    assert.ok(bars.length >= 900, `${bars.length} recorded bars`);
    const { chart, pump, frames, errors, rejected } = await chartWith(t, bars, interval);
    const analysis = await pump(analyse(chart, bars, { window: 400, sensitivity: 0.75, intervalMs: INTERVAL_MS[interval] }));

    // The detector ran over the window and answered; what it found is ranked and above the threshold.
    assert.equal(analysis.count, 400);
    assert.equal(analysis.to, bars.at(-1).time);
    assert.ok(analysis.found.length > 0, 'at least one candidate (a swing is nearly always there)');
    for (const c of analysis.found) {
      assert.ok(c.score >= minScore(0.75) - 1e-9, `${c.kind} ${c.score} is above the threshold`);
      assert.ok(c.pivots.every((time) => time >= analysis.from && time <= analysis.to), 'pivots inside the window');
    }
    // Every kind is either drawn or reported missing, never both.
    for (const kind of KINDS) {
      const drawn = analysis.objects.filter((o) => o.kind === kind).length;
      const missing = analysis.missing.some((m) => m.kind === kind);
      assert.ok(drawn > 0 !== missing, `${kind}: drawn ${drawn}, missing ${missing}`);
      assert.ok(drawn <= (kind === 'level' ? MAX_LEVELS : 1));
    }
    // The pivots the panel lists are bars of the data, and touch their line within the detector's tolerance.
    const times = new Set(bars.map((b) => b.time));
    for (const o of analysis.objects) {
      for (const p of o.pivots) {
        assert.ok(times.has(p.time), 'a pivot is a bar');
        const b = bars.find((x) => x.time === p.time);
        assert.equal(p.price, b[p.side]);
        if (o.kind !== 'swing') assert.ok(Math.abs(p.offAtr) < 1.2, `${o.key} pivot ${new Date(p.time).toISOString()} is ${p.offAtr.toFixed(2)} ATR from its line`);
      }
      if (o.kind === 'channel') assert.ok(o.facts.insidePct >= 85, `channel holds ${o.facts.insidePct}% of closes`);
    }

    // Draw them, as the page does, and check the chart has each drawing.
    const created = [];
    chart.on('drawing:created', (d) => created.push(d));
    for (const o of analysis.objects) drawObject(chart, o, 'dark', labelOf(o));
    await frames();
    const doc = await pump(chart.drawings.export());
    const ids = new Set(doc.drawings.map((d) => d.id));
    for (const o of analysis.objects) {
      assert.equal(o.handles.length, o.drawings.length);
      o.handles.forEach((h, n) => {
        assert.ok(ids.has(h.id), `${o.key}: drawing ${h.id} (${o.drawings[n].tool}) is in chart.drawings`);
        const made = created.find((d) => d.id === h.id);
        assert.equal(made.tool, o.drawings[n].tool);
      });
    }
    assert.equal(doc.drawings.length, analysis.objects.reduce((n, o) => n + o.drawings.length, 0), 'no other drawings');

    // The panel lists each drawn object with the ids of its drawings, and each missing kind.
    for (const lang of ['en', 'fa']) {
      setLanguage(lang);
      const entries = entriesOf(analysis, interval);
      const drawn = entries.filter((e) => e.found);
      assert.deepEqual(drawn.map((e) => e.key).sort(), analysis.objects.map((o) => o.key).sort());
      for (const e of drawn) {
        const o = analysis.objects.find((x) => x.key === e.key);
        assert.deepEqual(e.drawingIds, o.handles.map((h) => h.id));
        assert.ok(e.drawingIds.every((id) => ids.has(id)));
        assert.equal(e.score, o.score);
        assert.equal(e.pivots.length, o.candidate.pivots.length);
        assert.ok(e.how.length > 20 && !e.how.includes('{'), `a sentence for ${e.key}: ${e.how}`);
        assert.ok(e.focus.from < e.focus.to);
      }
      const missing = entries.filter((e) => !e.found);
      assert.deepEqual(missing.map((e) => e.kind).sort(), analysis.missing.map((m) => m.kind).sort());
      for (const e of missing) assert.ok(!e.reason.includes('{') && !e.probe.includes('{'), e.reason);
    }
    setLanguage('en');

    // Focus marks the pivots of an object with arrows that are not exported.
    const focused = analysis.objects[0];
    const marks = markPivots(chart, focused, 'dark');
    await frames();
    assert.equal(marks.length, focused.pivots.length);
    assert.ok(marks.every((h) => created.some((d) => d.id === h.id && d.tool === (focused.pivots[marks.indexOf(h)].side === 'low' ? 'arrow_up' : 'arrow_down'))));
    assert.equal((await pump(chart.drawings.export())).drawings.length, doc.drawings.length, 'the marks are left out of exports');
    for (const h of marks) h.remove();

    // Hiding, showing and removing go through the handles.
    for (const o of analysis.objects) showObject(o, false);
    for (const o of analysis.objects) showObject(o, true);
    for (const o of analysis.objects) eraseObject(o);
    await frames();
    assert.equal((await pump(chart.drawings.export())).drawings.length, 0);

    assert.deepEqual(rejected, []);
    assert.deepEqual(errors, []);

    if (VERBOSE) {
      console.log(`\n${interval}: ${analysis.found.length} candidates, log ${analysis.log} (ratio ${analysis.ratio.toFixed(2)})`);
      for (const o of analysis.objects) console.log(`  drawn ${o.key} ${o.label} ${o.score.toFixed(2)} pivots ${o.pivots.length}`, JSON.stringify(o.facts));
      for (const m of analysis.missing) console.log(`  missing ${m.kind}; at sensitivity 1: ${m.probe ? `${m.probe.label} ${m.probe.score.toFixed(2)}` : 'none'}`);
    }
  });
}

test('the recorded feed pages history and serves only BTCUSDT', async () => {
  const feed = recordedFeed(async (interval) => recording(interval));
  const info = await feed.resolveSymbol('BTCUSDT');
  assert.deepEqual(info.baseIntervals, INTERVALS);
  const first = await feed.getBars({ symbol: 'BTCUSDT', interval: '1h', limit: 600 });
  assert.equal(first.bars.length, 600);
  assert.equal(first.noMore, false);
  const older = await feed.getBars({ symbol: 'BTCUSDT', interval: '1h', limit: 600, before: first.bars[0].time });
  assert.ok(older.noMore && older.bars.at(-1).time < first.bars[0].time);
  await assert.rejects(feed.resolveSymbol('ETHUSDT'));
});

test('made-up bars in a rising channel: the page builds the channel, and its edges hold the pivots and the closes', async (t) => {
  const { channelBars } = await import('../../guides/channel-bars.js');
  const bars = channelBars();
  const { chart, pump, frames, errors, rejected } = await chartWith(t, bars, '1h');
  const analysis = await pump(analyse(chart, bars, { window: 300, sensitivity: 0.5, intervalMs: 3_600_000 }));
  const channel = analysis.objects.find((o) => o.kind === 'channel');
  assert.ok(channel, `a channel among ${analysis.found.map((c) => c.label)}`);
  assert.equal(channel.label, 'ascending channel');
  assert.ok(channel.facts.insidePct >= 90, `${channel.facts.insidePct}% of closes inside`);
  assert.ok(channel.facts.touchesUpper >= 2 && channel.facts.touchesLower >= 2);
  assert.ok(channel.pivots.every((p) => Math.abs(p.offAtr) < 1.2));
  assert.ok(channel.facts.slopePct > 0);
  drawObject(chart, channel, 'light', labelOf(channel));
  await frames();
  const doc = await pump(chart.drawings.export());
  assert.deepEqual(doc.drawings.map((d) => d.tool), ['parallel_channel', 'text']);
  setLanguage('en');
  const entry = entriesOf(analysis, '1h').find((e) => e.key === 'channel');
  assert.deepEqual(entry.drawingIds, channel.handles.map((h) => h.id));
  assert.match(entry.how, /of closes between them/);
  assert.deepEqual(rejected, []);
  assert.deepEqual(errors, []);
});

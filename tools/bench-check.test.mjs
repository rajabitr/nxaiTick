import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { check, gatesOf, parseResults } from './bench-check.mjs';

const OUTPUT = [
  '   Compiling nxt-bench v0.0.0',
  '{"name":"replay_step_100k_10_indicators","ns_per_iter":58921}',
  '{"name":"replay_seek_100k_10_indicators","ns_per_iter":1600000}',
  'warning: unused',
  '{"name":"other","ns_per_iter":"fast"}',
].join('\n');

test('reads one result per line and skips everything else', () => {
  assert.deepEqual(parseResults(OUTPUT), { replay_step_100k_10_indicators: 58921, replay_seek_100k_10_indicators: 1600000 });
});

test('the gates are the entries with max_ns_per_iter; size budgets are not gates', () => {
  assert.deepEqual(gatesOf({ web_host: { max_gzip_bytes: 1, files: [] }, a: { max_ns_per_iter: 5 } }), { a: 5 });
});

test('passes within the gates, fails above one and for a missing benchmark', () => {
  const results = parseResults(OUTPUT);
  assert.equal(check(results, { replay_step_100k_10_indicators: 150000 }).ok, true);
  const slow = check(results, { replay_seek_100k_10_indicators: 1500000 });
  assert.equal(slow.ok, false);
  assert.deepEqual(slow.rows[0], { name: 'replay_seek_100k_10_indicators', ns: 1600000, limit: 1500000, ok: false });
  assert.equal(check(results, { replay_step_back_100k_10_indicators: 300000 }).ok, false);
});

test('bench/budgets.json gates the M6 benchmarks', () => {
  const config = JSON.parse(readFileSync(new URL('../bench/budgets.json', import.meta.url), 'utf8'));
  assert.deepEqual(Object.keys(gatesOf(config)).sort(), [
    'detect_1000_bars_sens_1',
    'replay_seek_100k_10_indicators',
    'replay_step_100k_10_indicators',
    'replay_step_back_100k_10_indicators',
  ]);
});

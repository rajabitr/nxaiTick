import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { TARGET, plotNames, plotTokens, readRegistry, render } from './indicator-table.mjs';

const entry = (fields) => ({ kind: 1, name: 'x', placement: 'pane', params: [], outputs: [], fills: [], levels: [], ...fields });

test('the generated indicator table matches the registry of crates/nxt-indicators', () => {
  const registry = readRegistry();
  assert.equal(registry.length, 23);
  assert.equal(readFileSync(TARGET, 'utf8'), render(registry), 'run: node tools/indicator-table.mjs --write');
});

test('plots are outputs, then fill slots with the output whose color they take, then levels', () => {
  const bb = entry({
    outputs: [{ name: 'middle', plot: 'line' }, { name: 'upper', plot: 'line' }, { name: 'lower', plot: 'line' }],
    fills: [{ kind: 'band', a: 1, b: 2 }],
  });
  assert.deepEqual(plotTokens(bb), ['middle', 'upper', 'lower', 'fill>1']);
  const cloud = entry({ outputs: [{ name: 'a', plot: 'line' }, { name: 'b', plot: 'line' }], fills: [{ kind: 'cloud', a: 0, b: 1 }] });
  assert.deepEqual(plotTokens(cloud), ['a', 'b', 'cloud_up>0', 'cloud_down>1']);
  const rsi = entry({ outputs: [{ name: 'rsi', plot: 'line' }], levels: [{ name: 'overbought' }, { name: 'oversold' }] });
  assert.deepEqual(plotTokens(rsi), ['rsi', 'overbought~', 'oversold~']);
  assert.deepEqual(plotNames(rsi), ['rsi', 'overbought', 'oversold']);
  // An optional output is numbered after the levels, so the plots a host styles keep their numbers.
  const when = { param: 3, off: 0, only: [4] };
  const rsiMa = entry({
    outputs: [{ name: 'rsi', plot: 'line' }, { name: 'ma', plot: 'line', when }],
    levels: [{ name: 'overbought' }, { name: 'oversold' }],
  });
  assert.deepEqual(plotTokens(rsiMa), ['rsi', 'overbought~', 'oversold~', 'ma^']);
  assert.deepEqual(plotNames(rsiMa), ['rsi', 'overbought', 'oversold', 'ma']);
  assert.throws(
    () => plotTokens(entry({ outputs: [{ name: 'ma', plot: 'line', when }, { name: 'rsi', plot: 'line' }] })),
    /optional output comes before a fixed one/,
  );
  assert.throws(() => plotTokens(entry({ outputs: [{ name: 'l', plot: 'level' }] })), /does not fit the compact table/);
});

test('render refuses kinds out of order and names the compact table cannot hold', () => {
  assert.throws(() => render([entry({ kind: 2 })]), /kind 2 at position 1/);
  assert.throws(() => render([entry({ name: 'a|b' })]), /does not fit the compact table/);
  const text = render([
    entry({
      name: 'ma',
      placement: 'overlay',
      params: [
        { name: 'length', default: 20, min: 1, max: 100, integer: true, choices: [] },
        { name: 'source', default: 3, min: 0, max: 1, integer: true, choices: ['open', 'close'] },
      ],
      outputs: [{ name: 'ma', plot: 'line' }],
    }),
  ]);
  assert.match(text, /export const TABLE = `ma\|o\|length=20:1:100:i,source=3:open\/close\|ma`;/);
  assert.match(text, /ma: \{ length\?: number; source\?: 'open' \| 'close' \| number \};/);
});

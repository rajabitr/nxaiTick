import { test } from 'node:test';
import assert from 'node:assert/strict';
import { check } from './size-check.mjs';

test('passes when every size is within its budget', () => {
  const result = check({ wasm_core: 1000, web_host: 500 }, { wasm_core: 1000, web_host: 600 });
  assert.equal(result.ok, true);
  assert.deepEqual(result.rows.map((r) => r.ok), [true, true]);
});

test('fails when one size is over its budget', () => {
  const result = check({ wasm_core: 1001, web_host: 500 }, { wasm_core: 1000, web_host: 600 });
  assert.equal(result.ok, false);
  assert.deepEqual(result.rows[0], { name: 'wasm_core', size: 1001, limit: 1000, ok: false });
});

test('fails when a budgeted file was not measured', () => {
  const result = check({}, { wasm_core: 1000 });
  assert.equal(result.ok, false);
});

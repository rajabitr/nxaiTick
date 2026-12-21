import { test } from 'node:test';
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { DETECT_EXPORTS, MODULES, SIM_EXPORTS, interfaceProblems, optimize, wasmOptArgs } from './build-wasm.mjs';
import { stubCore } from '../packages/tick/test/helpers.mjs';

test('a module with exactly the C ABI has no problems', () => {
  assert.deepEqual(interfaceProblems(stubCore()), []);
});

test('an import is a problem, and it is named', () => {
  assert.deepEqual(interfaceProblems(stubCore({ imports: true })), [
    'it imports env.host_call (function), and a core has no imports',
  ]);
});

test('a missing function is a problem', () => {
  assert.deepEqual(interfaceProblems(stubCore({ omit: ['nxt_display_len'] })), [
    'it does not export nxt_display_len (function)',
  ]);
});

test('a missing memory is a problem', () => {
  assert.deepEqual(interfaceProblems(stubCore({ memory: false })), ['it does not export memory (memory)']);
});

test('an export that is not part of the C ABI is a problem', () => {
  // (module (func (export "nxt_debug")) (global (export "__heap_base") i32 (i32.const 0)))
  const extra = Uint8Array.of(
    0x00, 0x61, 0x73, 0x6d, 0x01, 0x00, 0x00, 0x00,
    0x01, 0x04, 0x01, 0x60, 0x00, 0x00,
    0x03, 0x02, 0x01, 0x00,
    0x06, 0x06, 0x01, 0x7f, 0x00, 0x41, 0x00, 0x0b,
    0x07, 0x1b, 0x02,
    0x09, ...Buffer.from('nxt_debug'), 0x00, 0x00,
    0x0b, ...Buffer.from('__heap_base'), 0x03, 0x00,
    0x0a, 0x04, 0x01, 0x02, 0x00, 0x0b,
  );
  const problems = interfaceProblems(extra);
  assert.ok(problems.includes('it exports nxt_debug (function), which is not part of the C ABI'));
  assert.ok(problems.includes('it exports __heap_base (global), which is not part of the C ABI'));
  assert.equal(problems.length, 11 + 2, 'and all eleven exports of the C ABI are missing');
});

test('bytes that are not WebAssembly are a problem', () => {
  const problems = interfaceProblems(new Uint8Array([1, 2, 3, 4]));
  assert.equal(problems.length, 1);
  assert.match(problems[0], /^it is not a WebAssembly module/);
});

test('importing the tool does not run a build', () => {
  // Reaching this line is the test: the import at the top returned without starting cargo.
  assert.equal(typeof interfaceProblems, 'function');
});

test('wasm-opt runs at -O3 with the features rustc emits', () => {
  assert.deepEqual(wasmOptArgs('in.wasm', 'out.wasm'), [
    '-O3',
    '--enable-bulk-memory',
    '--enable-nontrapping-float-to-int',
    '--enable-sign-ext',
    '--enable-mutable-globals',
    'in.wasm',
    '-o',
    'out.wasm',
  ]);
});

test('without wasm-opt, optimize leaves the file and says so by returning nothing', () => {
  const dir = mkdtempSync(path.join(tmpdir(), 'nxt-opt-'));
  try {
    const file = path.join(dir, 'core.wasm');
    writeFileSync(file, stubCore());
    assert.equal(optimize(file, path.join(dir, 'no-such-wasm-opt')), undefined);
    assert.deepEqual(new Uint8Array(readFileSync(file)), stubCore());
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

const haveWasmOpt = !spawnSync('wasm-opt', ['--version']).error;

test('with wasm-opt, optimize keeps a valid core and gives the same bytes every time', { skip: !haveWasmOpt && 'wasm-opt is not on PATH' }, () => {
  const dir = mkdtempSync(path.join(tmpdir(), 'nxt-opt-'));
  try {
    const outputs = [1, 2].map((n) => {
      const file = path.join(dir, `core${n}.wasm`);
      writeFileSync(file, stubCore());
      assert.match(optimize(file), /wasm-opt/);
      return readFileSync(file);
    });
    assert.deepEqual(interfaceProblems(outputs[0]), []);
    assert.deepEqual(outputs[0], outputs[1]);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test('three modules are built: the chart core without the detector, the simulator and the detector', () => {
  assert.deepEqual(
    MODULES.map((m) => [m.crate, m.features.join(' '), m.out]),
    [
      ['nxt-wasm', '--no-default-features --features replay', 'nxt.wasm'],
      ['nxt-sim-wasm', '', 'nxt-sim.wasm'],
      ['nxt-detect-wasm', '', 'nxt-detect.wasm'],
    ],
  );
  assert.deepEqual(Object.keys(SIM_EXPORTS).sort(), ['memory', ...['abi_version', 'engine_free', 'engine_new', 'events_len', 'events_ptr', 'input_reserve', 'input_submit', 'step'].map((n) => `nxs_${n}`)].sort());
  assert.deepEqual(Object.keys(DETECT_EXPORTS).sort(), ['memory', ...['abi_version', 'engine_free', 'engine_new', 'events_len', 'events_ptr', 'input_reserve', 'input_submit'].map((n) => `nxd_${n}`)].sort());
});

test('the side modules in dist have exactly their C ABI, and the chart core is not one of them', () => {
  const dist = new URL('../packages/tick/dist/', import.meta.url);
  const sim = readFileSync(new URL('nxt-sim.wasm', dist));
  const detect = readFileSync(new URL('nxt-detect.wasm', dist));
  assert.deepEqual(interfaceProblems(sim, SIM_EXPORTS), []);
  assert.deepEqual(interfaceProblems(detect, DETECT_EXPORTS), []);
  assert.ok(interfaceProblems(sim).length > 0, 'the simulator is not a chart core');
  assert.ok(interfaceProblems(stubCore(), DETECT_EXPORTS).length > 0, 'a chart core is not the detector');
});

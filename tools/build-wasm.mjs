#!/usr/bin/env node
// Builds the WebAssembly modules (the chart core, the simulator and the detector), copies
// them next to the web package and checks that each copy has the interface a host expects.
import { spawnSync } from 'node:child_process';
import { copyFileSync, mkdirSync, readFileSync, renameSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import path from 'node:path';
import { gzipSize } from './size-check.mjs';

/** Everything a core exports, by kind. See "C ABI" in docs/reference/protocol.md. */
const CORE_EXPORTS = {
  memory: 'memory',
  nxt_abi_version: 'function',
  nxt_engine_new: 'function',
  nxt_engine_free: 'function',
  nxt_input_reserve: 'function',
  nxt_input_submit: 'function',
  nxt_render: 'function',
  nxt_display_len: 'function',
  nxt_display_ptr: 'function',
  nxt_events_len: 'function',
  nxt_events_ptr: 'function',
};

/** The exports of a module with the simulator's or the detector's C functions, by prefix. */
const moduleExports = (prefix, extra) =>
  Object.fromEntries([
    ['memory', 'memory'],
    ...['abi_version', 'engine_new', 'engine_free', 'input_reserve', 'input_submit', ...extra, 'events_len', 'events_ptr'].map((name) => [
      `${prefix}_${name}`,
      'function',
    ]),
  ]);

/** The simulator's exports: docs/reference/sim-protocol.md, "C functions". */
export const SIM_EXPORTS = moduleExports('nxs', ['step']);
/** The detector's exports: docs/reference/detect-protocol.md, "C functions". */
export const DETECT_EXPORTS = moduleExports('nxd', []);

/**
 * The modules the web package ships: the cargo package and its arguments, the cargo profile,
 * the file cargo writes, the name in packages/tick/dist and the exports it must have. The
 * chart core is built without its `detect` feature: the web host runs the detector in
 * nxt-detect.wasm. It is built with the `web` profile of Cargo.toml (release, with the crates
 * that hold most of its code built for size); the other two with `release`.
 */
export const MODULES = [
  { crate: 'nxt-wasm', features: ['--no-default-features', '--features', 'replay'], profile: 'web', file: 'nxt_wasm.wasm', out: 'nxt.wasm', exports: CORE_EXPORTS },
  { crate: 'nxt-sim-wasm', features: [], profile: 'release', file: 'nxt_sim_wasm.wasm', out: 'nxt-sim.wasm', exports: SIM_EXPORTS },
  { crate: 'nxt-detect-wasm', features: [], profile: 'release', file: 'nxt_detect_wasm.wasm', out: 'nxt-detect.wasm', exports: DETECT_EXPORTS },
];

/**
 * Says what is wrong with the interface of a core (or of the module whose `exports` are
 * given), one line per problem: an import, a missing export, or an export that is not part of
 * the C ABI. Returns `[]` for a good module.
 */
export function interfaceProblems(bytes, exports = CORE_EXPORTS) {
  let module;
  try {
    module = new WebAssembly.Module(bytes);
  } catch (error) {
    return [`it is not a WebAssembly module (${error.message})`];
  }
  const problems = WebAssembly.Module.imports(module).map(
    (entry) => `it imports ${entry.module}.${entry.name} (${entry.kind}), and a core has no imports`,
  );
  const exported = new Map(WebAssembly.Module.exports(module).map((entry) => [entry.name, entry.kind]));
  for (const [name, kind] of Object.entries(exports)) {
    if (exported.get(name) !== kind) problems.push(`it does not export ${name} (${kind})`);
  }
  for (const [name, kind] of exported) {
    if (!Object.hasOwn(exports, name)) {
      problems.push(`it exports ${name} (${kind}), which is not part of the C ABI`);
    }
  }
  return problems;
}

/**
 * The arguments of `wasm-opt` for the core: `-O3`, with the WebAssembly features that rustc
 * emits for wasm32-unknown-unknown enabled, so that wasm-opt accepts the module and may keep
 * using them. Its output depends only on its input and its version.
 */
export function wasmOptArgs(input, output) {
  return [
    '-O3',
    '--enable-bulk-memory',
    '--enable-nontrapping-float-to-int',
    '--enable-sign-ext',
    '--enable-mutable-globals',
    input,
    '-o',
    output,
  ];
}

/**
 * Optimizes the module at `file` in place with `wasm-opt` (`command`, default from PATH).
 * Returns the version line of wasm-opt, or undefined when it is not installed; throws when
 * it is installed and fails.
 */
export function optimize(file, command = 'wasm-opt') {
  const version = spawnSync(command, ['--version'], { encoding: 'utf8' });
  if (version.error || version.status !== 0) return undefined;
  const temporary = `${file}.opt`;
  const run = spawnSync(command, wasmOptArgs(file, temporary), { stdio: 'inherit' });
  if (run.status !== 0) throw new Error(`wasm-opt failed (${run.signal ? `signal ${run.signal}` : `exit code ${run.status}`})`);
  renameSync(temporary, file);
  return version.stdout.trim();
}

function fail(message) {
  console.error(`build-wasm: ${message}`);
  process.exit(1);
}

const self = fileURLToPath(import.meta.url);
if (process.argv[1] && path.resolve(process.argv[1]) === self) {
  const root = path.dirname(path.dirname(self));
  // Given to cargo explicitly, so the files copied below are the ones this build wrote, whatever
  // CARGO_TARGET_DIR or a cargo configuration file says.
  const targetDir = path.join(root, 'target');
  let note = false;
  for (const module of MODULES) {
    // Cargo writes a profile's output in a directory of that name.
    const built = path.join(targetDir, 'wasm32-unknown-unknown', module.profile, module.file);
    const out = path.join(root, 'packages', 'tick', 'dist', module.out);
    const cargo = spawnSync(
      'cargo',
      ['build', '--locked', '-p', module.crate, ...module.features, '--profile', module.profile, '--target', 'wasm32-unknown-unknown', '--target-dir', targetDir],
      { cwd: root, stdio: 'inherit' },
    );
    if (cargo.error) {
      fail(`cargo could not be started (${cargo.error.code ?? cargo.error.message}). Install Rust with rustup and make sure cargo is on PATH.`);
    }
    if (cargo.status !== 0) {
      fail(`cargo build of ${module.crate} failed (${cargo.signal ? `signal ${cargo.signal}` : `exit code ${cargo.status}`}).`);
    }

    mkdirSync(path.dirname(out), { recursive: true });
    copyFileSync(built, out);
    // opt-level 3 from cargo, then wasm-opt -O3: about 4% smaller gzipped, and no slower.
    let optimized;
    try {
      optimized = optimize(out);
    } catch (error) {
      fail(error.message);
    }
    if (optimized) console.log(`${module.out}: optimized with ${optimized}`);
    else note = true;

    const bytes = readFileSync(out);
    const problems = interfaceProblems(bytes, module.exports);
    if (problems.length > 0) {
      fail(`${path.relative(root, out)} is not a valid module:\n${problems.map((line) => `  - ${line}`).join('\n')}`);
    }
    console.log(`${module.out}: ${bytes.length} bytes, ${gzipSize(out)} bytes gzipped`);
  }
  if (note) {
    console.log(
      'NOTE: wasm-opt is not on PATH, so the modules are not optimized (about 4% larger gzipped). ' +
        'Install Binaryen (brew install binaryen, apt install binaryen) for the size CI measures.',
    );
  }
}

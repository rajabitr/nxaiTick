#!/usr/bin/env node
// Fails when a core benchmark is slower than its gate (`max_ns_per_iter`) in bench/budgets.json.
// It reads the output of `cargo run --release -p nxt-bench` (one `{"name":…,"ns_per_iter":…}`
// per line) from a file named on the command line, or from standard input:
//
//   cargo run --release -p nxt-bench | node tools/bench-check.mjs
//
// A gated benchmark missing from the output fails too. Lines that are not results are ignored.
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import path from 'node:path';

/** The results in `text`: benchmark name → nanoseconds per iteration. */
export function parseResults(text) {
  const results = {};
  for (const line of text.split('\n')) {
    let value;
    try {
      value = JSON.parse(line);
    } catch {
      continue;
    }
    if (typeof value?.name === 'string' && Number.isFinite(value.ns_per_iter)) results[value.name] = value.ns_per_iter;
  }
  return results;
}

/** The timing gates of a budgets file: name → most nanoseconds per iteration. */
export function gatesOf(config) {
  const gates = {};
  for (const [name, entry] of Object.entries(config)) if (entry.max_ns_per_iter !== undefined) gates[name] = entry.max_ns_per_iter;
  return gates;
}

/** Compares results with gates. */
export function check(results, gates) {
  const rows = Object.entries(gates).map(([name, limit]) => {
    const ns = results[name];
    return { name, ns, limit, ok: typeof ns === 'number' && ns <= limit };
  });
  return { ok: rows.every((row) => row.ok), rows };
}

const self = fileURLToPath(import.meta.url);
if (process.argv[1] && path.resolve(process.argv[1]) === self) {
  const root = path.dirname(path.dirname(self));
  const config = JSON.parse(readFileSync(path.join(root, 'bench', 'budgets.json'), 'utf8'));
  const input = readFileSync(process.argv[2] ?? 0, 'utf8');
  const { ok, rows } = check(parseResults(input), gatesOf(config));
  for (const row of rows) {
    const shown = row.ns === undefined ? 'missing' : `${row.ns} ns`;
    console.log(`${row.ok ? 'ok  ' : 'SLOW'} ${row.name}: ${shown} of ${row.limit} ns per iteration`);
  }
  process.exit(ok ? 0 : 1);
}

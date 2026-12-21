#!/usr/bin/env node
// Fails when a build output is larger than its budget (`max_gzip_bytes`) in bench/budgets.json.
// `--files` also prints the gzipped size of each file.
import { readFileSync } from 'node:fs';
import { gzipSync } from 'node:zlib';
import { fileURLToPath } from 'node:url';
import path from 'node:path';

/** Compares measured sizes with limits. Both are maps from budget name to bytes. */
export function check(sizes, budgets) {
  const rows = Object.entries(budgets).map(([name, limit]) => {
    const size = sizes[name];
    return { name, size, limit, ok: typeof size === 'number' && size <= limit };
  });
  return { ok: rows.every((row) => row.ok), rows };
}

export function gzipSize(file) {
  return gzipSync(readFileSync(file), { level: 9 }).length;
}

const self = fileURLToPath(import.meta.url);
if (process.argv[1] && path.resolve(process.argv[1]) === self) {
  const root = path.dirname(path.dirname(self));
  const config = JSON.parse(readFileSync(path.join(root, 'bench', 'budgets.json'), 'utf8'));
  const sizes = {};
  const budgets = {};
  for (const [name, entry] of Object.entries(config)) {
    // Entries with `max_ns_per_iter` are timing gates of the core benchmarks: tools/bench-check.mjs.
    if (entry.max_gzip_bytes === undefined) continue;
    budgets[name] = entry.max_gzip_bytes;
    sizes[name] = entry.files.reduce((total, file) => total + gzipSize(path.join(root, file)), 0);
  }
  const { ok, rows } = check(sizes, budgets);
  // With --files, each file's own gzipped size is listed under its budget.
  const perFile = process.argv.includes('--files');
  for (const row of rows) {
    console.log(`${row.ok ? 'ok  ' : 'OVER'} ${row.name}: ${row.size} of ${row.limit} bytes gzipped`);
    if (perFile) {
      for (const file of config[row.name].files) console.log(`       ${String(gzipSize(path.join(root, file))).padStart(7)}  ${file}`);
    }
  }
  process.exit(ok ? 0 : 1);
}

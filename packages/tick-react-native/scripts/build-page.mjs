#!/usr/bin/env node
// Builds the chart page of the WebView: the web host of @nxai/tick and the page side of the
// bridge, bundled into one script, with nxt.wasm inlined as base64. Writes
//   dist/page.html  the page, to look at in a browser or to serve yourself
//   dist/page.js    `export const CHART_PAGE_HTML = "…"`, what <NxaiChartView> loads
// and prints their sizes. Run after `tsc` (the package's build script does both).

import { readFileSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { gzipSync } from 'node:zlib';
import * as esbuild from 'esbuild-wasm';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const require = createRequire(path.join(root, 'package.json'));
// @nxai/tick's package.json exports no './package.json'; find its dist through its main file.
const tickDist = path.dirname(require.resolve('@nxai/tick'));

const bundle = await esbuild.build({
  entryPoints: [path.join(root, 'src/page-entry.ts')],
  bundle: true,
  write: false,
  format: 'iife',
  target: 'es2020',
  minify: true,
  legalComments: 'none',
  // The page passes the core's bytes, so the default URLs of the wasm files are never used.
  define: { 'import.meta.url': '"about:blank"' },
  logLevel: 'warning',
});
await esbuild.stop?.();
const script = bundle.outputFiles[0].text.replaceAll('</script', '<\\/script');
const wasm = readFileSync(path.join(tickDist, 'nxt.wasm'));

const html =
  '<!DOCTYPE html><html><head><meta charset="utf-8">' +
  '<meta name="viewport" content="width=device-width,initial-scale=1,maximum-scale=1,user-scalable=no">' +
  '<style>html,body{margin:0;padding:0;width:100%;height:100%;overflow:hidden;background:transparent}' +
  '#chart{position:absolute;inset:0}</style></head><body><div id="chart"></div>' +
  `<script>var NXT_WASM="${wasm.toString('base64')}";</script>` +
  `<script>${script}</script></body></html>\n`;

const dist = path.join(root, 'dist');
writeFileSync(path.join(dist, 'page.html'), html);
writeFileSync(
  path.join(dist, 'page.js'),
  `// Written by scripts/build-page.mjs: the chart page, with nxt.wasm as base64.\nexport const CHART_PAGE_HTML = ${JSON.stringify(html)};\n`,
);
const kb = (n) => `${(n / 1024).toFixed(1)} KiB`;
console.log(
  `page: ${kb(html.length)} (script ${kb(script.length)}, wasm ${kb(wasm.length)} as ${kb(Math.ceil(wasm.length / 3) * 4)} base64); ` +
    `gzipped ${kb(gzipSync(html, { level: 9 }).length)}`,
);

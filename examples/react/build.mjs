#!/usr/bin/env node
// Bundles app.jsx with React, react-dom and @nxai/tick-react into dist/app.js. @nxai/tick stays
// outside the bundle: index.html maps it to packages/tick/dist/index.js, which finds nxt.wasm
// beside itself. Build the packages first: pnpm -r --filter './packages/*' build
import { createRequire } from 'node:module';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const here = path.dirname(fileURLToPath(import.meta.url));
const pkg = path.join(here, '../../packages/tick-react');
// esbuild-wasm, React and react-dom are dev dependencies of @nxai/tick-react: resolve them there.
const require = createRequire(path.join(pkg, 'package.json'));
const esbuild = await import(require.resolve('esbuild-wasm'));

await esbuild.build({
  entryPoints: [path.join(here, 'app.jsx')],
  outfile: path.join(here, 'dist/app.js'),
  bundle: true,
  format: 'esm',
  jsx: 'automatic',
  minify: true,
  external: ['@nxai/tick'],
  nodePaths: [path.join(pkg, 'node_modules')],
  alias: { '@nxai/tick-react': path.join(pkg, 'dist/index.js') },
  define: { 'process.env.NODE_ENV': '"production"' },
  logLevel: 'warning',
});
console.log('wrote examples/react/dist/app.js');

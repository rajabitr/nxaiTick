// Keeps the user guides honest. Run it with `node tools/check-guides.mjs`, or with `--write`
// to copy each example file into the guides that include it.
//
// A guide under docs/guides/ (except 99-internals/) shows its example by including it:
//
//   <!-- example: examples/guides/first-chart.html -->
//   ```html
//   ...the same bytes as the file...
//   ```
//
// Checks:
//   1. Every guide has at least one include marker followed by a fenced block. Each block is
//      byte-identical to its file (after normalising the final newline). The first block of a
//      guide is at most 15 lines.
//   2. Every file in examples/guides/ is used by some guide.
//   3. Every examples/guides/*.html page is RUN: its one <script type="module"> is executed
//      under Node against the fake browser of packages/tick/test/helpers.mjs and the real
//      WebAssembly core. It fails if it throws or paints no frame with text and drawing calls.
//      `@nxai/tick` and relative imports of the package's dist/index.js are mapped to the
//      built file; a fetch of any URL that ends in `nxt.wasm`, `nxt-sim.wasm` or `nxt-detect.wasm`
//      reads that file from dist. `@nxai/tick-ui` and `@nxai/tick-ui/<entry>` (through its
//      `exports`) resolve to a copy of packages/tick-ui/dist whose own imports of `@nxai/tick`
//      point at the same shim, so the charts the UI makes are recorded and destroyed too.
//      A page that imports the UI and makes a chart must paint like any other; one that makes
//      no chart passes if it does not throw. LIMIT: a UI page runs on a fake DOM without
//      layout, CSS or real events (see below): what it shows is not checked, only that it
//      builds and that its charts paint. No page in examples/guides imports `@nxai/tick-ui`
//      today (the UI guides use .tsx); examples/ui and examples/market are not run here.
//   4. LIMIT: .jsx and .tsx examples (React, Next.js, React Native) are NOT run. They are
//      checked for inclusion (rule 1), for every name imported from `@nxai/tick` being a real
//      export of dist/index.js, for every name imported from `@nxai/tick-react` or
//      `@nxai/tick-react-native` being declared in that package's dist/index.d.ts, and for every
//      `chart.<method>(` call (also `instance.` and `chartRef.current.`) naming a real method of a chart. Nothing else about them is
//      verified: not their JSX, not their hooks, not their behavior.
//   5. Relative links between guides (and to repository files) resolve to existing files.
//
// `@nxai/tick` is served through a small shim that records every chart the page creates.
// After the check those charts are destroyed before the fake browser is removed, so that
// work a page started (a NeedHistory, a frame asked for late) does not run against a
// browser that is gone. Animation-frame calls that still come after that are no-ops.
//
// The page is run with a fake DOM that has one container: `document.getElementById(id)`
// returns it for the first <div> that has an id, and a fake element for every other id the
// page declares. `document.createElement` makes any tag. Fake elements take children
// (`appendChild`, `append`), attributes (`setAttribute`, `getAttribute`), listeners,
// `style`, `textContent`, `classList`, `focus()`, `remove()` and any property a page sets,
// such as `value`, `checked`, `disabled` or `title`, so that UI a page builds with the DOM
// (for example `mountReplayBar` of `@nxai/tick/replay`) runs. They do no layout and draw
// nothing. For the UI package there are also `customElements`, a base `HTMLElement` whose
// instances are fake elements with a shadow root, `connectedCallback` when an element is
// appended under the container, `dataset`, `querySelector(All)` (tag, `.class`, `[attr]`,
// `[attr=value]`, comma lists only), `previousElementSibling`, `getRootNode`, `contains`
// and `createElementNS`. A page that needs more of the DOM fails with the error the missing
// call raises.
// `@nxai/tick/<entry>` imports resolve through the package's `exports`.

import { mkdir, mkdtemp, readFile, readdir, rm, writeFile } from 'node:fs/promises';
import { existsSync, readFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const DEFAULT_ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
/** The built @nxai/tick-ui. Like the fake browser, it belongs to this repository whatever `root` is. */
const UI_DIST = path.join(DEFAULT_ROOT, 'packages/tick-ui/dist');
const MAX_FIRST_EXAMPLE_LINES = 15;
/** The modules a page may fetch, by the end of their URL; each is read from dist. */
const WASM = ['nxt-sim.wasm', 'nxt-detect.wasm', 'nxt.wasm'];
const MARKER = /^<!--\s*example:\s*(\S+)\s*-->\s*$/;

/** Every file under `dir`, as absolute paths in a stable order. Missing directory: none. */
async function walk(dir) {
  if (!existsSync(dir)) return [];
  const out = [];
  for (const entry of (await readdir(dir, { withFileTypes: true })).sort((a, b) => a.name.localeCompare(b.name))) {
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) out.push(...(await walk(full)));
    else out.push(full);
  }
  return out;
}

const normalise = (text) => text.replace(/\n*$/, '\n');

/**
 * Finds the include markers of a guide. Returns `{ blocks, problems, lines }` where each block
 * is `{ file, start, end, fence }`: `start..end` are the line indexes of the content between
 * the fences.
 */
function parseGuide(text) {
  const lines = text.split('\n');
  const blocks = [];
  const problems = [];
  for (let i = 0; i < lines.length; i++) {
    const marker = lines[i].match(MARKER);
    if (!marker) continue;
    if (!lines[i + 1]?.startsWith('```')) {
      problems.push(`line ${i + 1}: the example marker is not followed by a fenced code block`);
      continue;
    }
    let end = i + 2;
    while (end < lines.length && !lines[end].startsWith('```')) end++;
    if (end >= lines.length) {
      problems.push(`line ${i + 1}: the code block after the example marker is never closed`);
      continue;
    }
    blocks.push({ file: marker[1], start: i + 2, end, line: i + 1 });
    i = end;
  }
  return { lines, blocks, problems };
}

/** Links `[text](target)` outside fenced blocks, with their line numbers. */
function linksOf(text) {
  const links = [];
  let fenced = false;
  text.split('\n').forEach((line, index) => {
    if (line.startsWith('```')) fenced = !fenced;
    if (fenced) return;
    for (const match of line.matchAll(/\[[^\]]*\]\(([^)\s]+)\)/g)) links.push({ target: match[1], line: index + 1 });
  });
  return links;
}

// ---- Running a page ----

/** The single `<script type="module">` of a page, or an error message. */
function moduleScript(html) {
  const scripts = [...html.matchAll(/<script\s+type=["']module["'][^>]*>([\s\S]*?)<\/script>/g)];
  if (scripts.length !== 1) return { error: `has ${scripts.length} <script type="module"> elements, not 1` };
  return { source: scripts[0][1] };
}

/** Points the imports of a script at files, so that it can run from a temporary directory. */
function mapImports(source, exampleDir, packageFile, distDir, ui) {
  let error;
  const mapped = source.replace(/(\bfrom\s*|\bimport\s*\(?\s*)(['"])([^'"]+)\2/g, (whole, lead, quote, spec) => {
    if (ui && (spec === '@nxai/tick-ui' || spec.startsWith('@nxai/tick-ui/'))) {
      const entry = spec === '@nxai/tick-ui' ? path.join(UI_DIST, 'index.js') : packageEntry(UI_DIST, spec.slice('@nxai/tick-ui/'.length));
      if (entry) return `${lead}${quote}${pathToFileURL(path.join(ui, path.relative(UI_DIST, entry))).href}${quote}`;
    }
    if (ui && spec.startsWith('.') && path.resolve(exampleDir, spec).startsWith(UI_DIST + path.sep)) {
      return `${lead}${quote}${pathToFileURL(path.join(ui, path.relative(UI_DIST, path.resolve(exampleDir, spec)))).href}${quote}`;
    }
    if (spec === '@nxai/tick') return `${lead}${quote}${pathToFileURL(packageFile).href}${quote}`;
    const entry = spec.startsWith('@nxai/tick/') ? packageEntry(distDir, spec.slice('@nxai/tick/'.length)) : undefined;
    if (entry) return `${lead}${quote}${pathToFileURL(entry).href}${quote}`;
    if (spec.startsWith('.') && /(^|\/)dist\/index\.js$/.test(spec)) {
      return `${lead}${quote}${pathToFileURL(packageFile).href}${quote}`;
    }
    if (spec.startsWith('.')) {
      const file = path.resolve(exampleDir, spec);
      return `${lead}${quote}${pathToFileURL(file).href}${quote}`;
    }
    error = `imports '${spec}', which the checker cannot resolve`;
    return whole;
  });
  return { source: mapped, error };
}

/** The file of `@nxai/tick/<sub>` by the package's `exports`, next to `distDir`; else undefined. */
function packageEntry(distDir, sub) {
  try {
    const pkg = JSON.parse(readFileSync(path.join(distDir, '..', 'package.json'), 'utf8'));
    const target = pkg.exports?.[`./${sub}`];
    const file = typeof target === 'string' ? target : target?.default;
    return file ? path.resolve(distDir, '..', file) : undefined;
  } catch {
    return undefined;
  }
}

/** Gives a fake element of the test helpers what UI built with the DOM needs. */
function fuller(element, tag) {
  const attributes = new Map();
  element.tagName = tag.toUpperCase();
  element.textContent ??= '';
  element.classList ??= { toggle() {}, add() {}, remove() {}, contains: () => false };
  element.setAttribute = (name, value) => attributes.set(name, String(value));
  element.getAttribute = (name) => attributes.get(name) ?? null;
  element.removeAttribute = (name) => attributes.delete(name);
  element.hasAttribute = (name) => attributes.has(name);
  element.focus = () => {};
  element.blur = () => {};
  element.append = (...nodes) => {
    for (const node of nodes) if (typeof node === 'object' && node) element.appendChild(node);
  };
  const kebab = (name) => `data-${name.replace(/[A-Z]/g, (c) => `-${c.toLowerCase()}`)}`;
  element.dataset = new Proxy({}, {
    get: (_, name) => (typeof name === 'string' ? element.getAttribute(kebab(name)) ?? undefined : undefined),
    set: (_, name, value) => (element.setAttribute(kebab(name), value), true),
  });
  element.isConnected ??= false;
  element.replaceChildren = (...nodes) => {
    element.children.splice(0).forEach((child) => (child.parent = null));
    element.append(...nodes);
  };
  const sibling = (step) => () => element.parent?.children[element.parent.children.indexOf(element) + step] ?? null;
  Object.defineProperties(element, {
    previousElementSibling: { get: sibling(-1), configurable: true },
    nextElementSibling: { get: sibling(1), configurable: true },
    parentElement: { get: () => element.parent ?? null, configurable: true },
  });
  element.getRootNode = () => (element.parent ? element.parent.getRootNode() : element);
  element.contains = (node) => node === element || element.children.some((child) => child.contains?.(node));
  const matches = (node, selector) => selector.split(',').some((one) => {
    const part = one.trim();
    if (part.startsWith('.')) return String(node.getAttribute?.('class') ?? '').split(/\s+/).includes(part.slice(1));
    const [, tag, attr, value] = part.match(/^([\w-]*)(?:\[([\w-]+)(?:=["']?([^"'\]]*)["']?)?\])?$/) ?? [];
    return (!tag || node.tagName === tag.toUpperCase()) && (!attr || (value === undefined ? node.getAttribute?.(attr) !== null : node.getAttribute?.(attr) === value));
  });
  const found = (node, selector) => (node.children ?? []).flatMap((child) => [...(matches(child, selector) ? [child] : []), ...found(child, selector)]);
  element.querySelectorAll = (selector) => found(element, selector);
  element.querySelector = (selector) => found(element, selector)[0] ?? null;
  return element;
}

/**
 * What custom elements need from a browser: `customElements`, a base class `HTMLElement` whose
 * instances are fake elements, a shadow root that is a fake element, and `connectedCallback`
 * when an element is appended to a connected parent (the container is). `create(tag)` makes
 * an element of a defined tag for `document.createElement`. No upgrade of existing markup.
 */
function customElementsFor(make, container) {
  const registry = new Map();
  let pending;
  const connect = (node) => {
    if (node.isConnected) return;
    node.isConnected = true;
    node.connectedCallback?.();
    for (const child of node.children ?? []) connect(child);
  };
  const watch = (element) => {
    const add = element.appendChild;
    element.appendChild = (child) => {
      add.call(element, child);
      if (element.isConnected) connect(child);
      return child;
    };
    return element;
  };
  watch(container).isConnected = true;
  class HTMLElement {
    constructor() {
      return Object.setPrototypeOf(pending, new.target.prototype);
    }
  }
  const create = (tag) => {
    const Custom = registry.get(tag);
    if (!Custom) return undefined;
    pending = watch(make('div'));
    pending.tagName = tag.toUpperCase();
    const host = pending;
    host.attachShadow = () => (host.shadowRoot = Object.assign(watch(make('div')), { isConnected: true }));
    try {
      return new Custom();
    } finally {
      pending = undefined;
    }
  };
  const customElements = { define: (name, constructor) => registry.set(name, constructor), get: (name) => registry.get(name) };
  return { HTMLElement, customElements, create };
}

/**
 * A module that re-exports the package and records every chart `createChart` returns in
 * `globalThis[CHARTS]`, so that the checker can destroy them.
 */
const CHARTS = Symbol.for('nxaiTick.checkGuides.charts');
function shimSource(distIndex) {
  const url = JSON.stringify(pathToFileURL(distIndex).href);
  return `import * as tick from ${url};
export * from ${url};
export function createChart(...args) {
  const chart = tick.createChart(...args);
  globalThis[Symbol.for('nxaiTick.checkGuides.charts')].push(chart);
  return chart;
}
`;
}

/**
 * A copy of the built @nxai/tick-ui in `target` whose imports of `@nxai/tick` and
 * `@nxai/tick/<entry>` point at the shim and the package's files, so the charts the UI
 * creates are recorded and destroyed like the page's own. Relative imports stay as they are.
 */
async function mirrorUi(target, shim, distDir) {
  for (const file of await walk(UI_DIST)) {
    if (!file.endsWith('.js')) continue;
    const text = (await readFile(file, 'utf8')).replace(/(\bfrom\s*|\bimport\s*\(?\s*)(['"])(@nxai\/tick(?:\/[^'"]+)?)\2/g, (whole, lead, quote, spec) => {
      const entry = spec === '@nxai/tick' ? shim : packageEntry(distDir, spec.slice('@nxai/tick/'.length));
      return entry ? `${lead}${quote}${pathToFileURL(entry).href}${quote}` : whole;
    });
    const out = path.join(target, path.relative(UI_DIST, file));
    await mkdir(path.dirname(out), { recursive: true });
    await writeFile(out, text);
  }
}

/** Animation frames asked for after the fake browser is gone: never run. */
function inertFrames() {
  for (const name of ['requestAnimationFrame', 'cancelAnimationFrame']) {
    if (typeof globalThis[name] !== 'function') {
      Object.defineProperty(globalThis, name, { value: () => 0, configurable: true, writable: true });
    }
  }
}

// The fake browser lives next to this repository's tests, whatever `root` is.
async function loadHelpers() {
  return import(pathToFileURL(path.join(DEFAULT_ROOT, 'packages/tick/test/helpers.mjs')).href);
}

/** Runs one page. Returns an error message, or undefined when the page drew a chart. */
async function runPage(file, root, distDir) {
  const html = await readFile(file, 'utf8');
  const script = moduleScript(html);
  if (script.error) return script.error;
  const distIndex = path.join(distDir, 'index.js');
  if (!existsSync(distIndex)) return `${path.relative(root, distIndex)} is missing. Run: pnpm --filter @nxai/tick build`;
  const dir = await mkdtemp(path.join(tmpdir(), 'check-guides-'));
  const shim = path.join(dir, 'tick.mjs');
  await writeFile(shim, shimSource(distIndex));
  let ui;
  if (/@nxai\/tick-ui|packages\/tick-ui\/dist/.test(script.source) && existsSync(path.join(UI_DIST, 'index.js'))) {
    ui = path.join(dir, 'ui');
    await mirrorUi(ui, shim, distDir);
  }
  const mapped = mapImports(script.source, path.dirname(file), shim, distDir, ui);
  if (mapped.error) {
    await rm(dir, { recursive: true, force: true });
    return mapped.error;
  }

  const { fakeBrowser } = await loadHelpers();
  const browser = fakeBrowser({ width: 800, height: 400 });
  // The first <div> with an id is the chart's container. Any other id gets a stub element.
  const containerId = html.match(/<div\b[^>]*\bid=["']([^"']+)["']/)?.[1];
  const ids = new Set([...html.matchAll(/\bid=["']([^"']+)["']/g)].map((m) => m[1]));
  const created = globalThis.document.createElement;
  const make = (tag) => fuller(tag === 'canvas' ? created('canvas') : created('div'), tag);
  const ce = customElementsFor(make, fuller(browser.container, 'section'));
  const makeAny = (tag) => ce.create(tag) ?? make(tag);
  const elements = new Map();
  const byId = (id) => {
    if (!elements.has(id)) elements.set(id, make('div'));
    return elements.get(id);
  };
  const saved = {
    fetch: Object.getOwnPropertyDescriptor(globalThis, 'fetch'),
    window: Object.getOwnPropertyDescriptor(globalThis, 'window'),
    HTMLElement: Object.getOwnPropertyDescriptor(globalThis, 'HTMLElement'),
    customElements: Object.getOwnPropertyDescriptor(globalThis, 'customElements'),
  };
  const define = (name, value) => Object.defineProperty(globalThis, name, { value, configurable: true, writable: true });
  const charts = [];
  globalThis[CHARTS] = charts;
  try {
    globalThis.document.getElementById = (id) => (id === containerId ? browser.container : ids.has(id) ? byId(id) : null);
    globalThis.document.createElement = makeAny;
    globalThis.document.addEventListener ??= () => {};
    globalThis.document.removeEventListener ??= () => {};
    globalThis.document.createElementNS = (_ns, tag) => make(tag);
    globalThis.document.querySelector = () => browser.container;
    define('window', globalThis);
    define('HTMLElement', ce.HTMLElement);
    define('customElements', ce.customElements);
    define('fetch', async (url) => {
      const name = WASM.find((file) => String(url).endsWith(file));
      if (!name) throw new Error(`fetch(${JSON.stringify(String(url))}): the checker serves only ${WASM.join(', ')}`);
      const bytes = await readFile(path.join(distDir, name));
      const body = bytes.buffer.slice(bytes.byteOffset, bytes.byteOffset + bytes.byteLength);
      return { ok: true, status: 200, arrayBuffer: async () => body };
    });

    const temporary = path.join(dir, 'example.mjs');
    await writeFile(temporary, mapped.source);
    try {
      await import(pathToFileURL(temporary).href);
    } catch (error) {
      return `the page's script threw: ${error?.message ?? error}`;
    }
    // A page of the UI package that makes no chart (a lone element or helper) passes by not throwing.
    if (ui && charts.length === 0) return undefined;
    // createChart returns at once and loads the core in the background, so the page's
    // script ends before the first frame. Give the event loop up to two seconds, running
    // animation frames as they are asked for, until a frame with numbers is painted.
    const paintedNumbers = () => browser.log.some((entry) => entry.op === 'fillText' && /\d/.test(entry.text));
    for (let i = 0; i < 400 && !paintedNumbers(); i++) {
      await new Promise((resolve) => setTimeout(resolve, 5));
      for (let j = 0; j < 20 && browser.waiting > 0; j++) browser.refresh();
    }

    const drawn = browser.log.filter((entry) => ['fillRect', 'stroke', 'fillText'].includes(entry.op));
    if (drawn.length === 0) return 'the page painted no drawing calls to the chart canvas';
    if (!drawn.some((entry) => entry.op === 'fillText' && /\d/.test(entry.text))) {
      return 'the page painted no axis numbers: the chart has no data, or never painted a frame with data';
    }
    return undefined;
  } finally {
    // Stop what the page started while the fake browser is still there.
    for (const chart of charts) {
      try {
        chart.destroy();
      } catch {
        // Already destroyed by the page.
      }
    }
    await new Promise((resolve) => setTimeout(resolve, 0));
    for (const [name, descriptor] of Object.entries(saved)) {
      if (descriptor) Object.defineProperty(globalThis, name, descriptor);
      else delete globalThis[name];
    }
    browser.restore();
    inertFrames();
    delete globalThis[CHARTS];
    await rm(dir, { recursive: true, force: true });
  }
}

// ---- Name checks for examples that cannot run ----

/** The React packages: the names their dist/index.d.ts declares are the names a guide may import. */
const REACT_PACKAGES = {
  '@nxai/tick-react': 'packages/tick-react/dist/index.d.ts',
  '@nxai/tick-react-native': 'packages/tick-react-native/dist/index.d.ts',
};

/** The names a declaration file exports: values and types. */
export function declaredNames(text) {
  const names = new Set();
  for (const match of text.matchAll(/export\s+(?:type\s+)?\{([^}]*)\}/g)) {
    for (const part of match[1].split(',')) {
      const item = part.trim().replace(/^type\s+/, '');
      if (!item) continue;
      const [name, alias] = item.split(/\s+as\s+/);
      names.add((alias ?? name).trim());
    }
  }
  for (const match of text.matchAll(/export\s+(?:declare\s+)?(?:const|function|class|let|interface|type)\s+(\w+)/g)) names.add(match[1]);
  return names;
}

/** The real exports of dist/index.js and the real methods of a chart. */
async function realNames(root, distDir) {
  const index = await import(pathToFileURL(path.join(distDir, 'index.js')).href);
  const { fakeBrowser } = await loadHelpers();
  const browser = fakeBrowser();
  try {
    const wasm = await readFile(path.join(distDir, 'nxt.wasm'));
    const chart = await index.createChart(browser.container, { wasm });
    const methods = Object.keys(chart);
    chart.destroy();
    const packages = {};
    for (const [name, file] of Object.entries(REACT_PACKAGES)) {
      const full = path.join(DEFAULT_ROOT, file);
      packages[name] = existsSync(full) ? declaredNames(readFileSync(full, 'utf8')) : undefined;
    }
    return { exports: new Set(Object.keys(index)), methods: new Set(methods), packages };
  } finally {
    browser.restore();
  }
}

function nameCheck(source, names) {
  const errors = [];
  for (const match of source.matchAll(/import\s*(?:type\s*)?\{([^}]*)\}\s*from\s*['"]@nxai\/tick['"]/g)) {
    for (const part of match[1].split(',')) {
      const item = part.trim();
      if (!item || item.startsWith('type ')) continue;
      const name = item.split(/\s+as\s+/)[0].trim();
      if (!names.exports.has(name)) errors.push(`imports '${name}' from '@nxai/tick', which is not an export`);
    }
  }
  for (const [pkg, declared] of Object.entries(names.packages ?? {})) {
    const from = new RegExp(`import\\s*(?:type\\s*)?\\{([^}]*)\\}\\s*from\\s*['"]${pkg.replace('/', '\\/')}['"]`, 'g');
    for (const match of source.matchAll(from)) {
      if (!declared) {
        errors.push(`imports from '${pkg}', which is not built. Run: pnpm -r --filter './packages/*' build`);
        continue;
      }
      for (const part of match[1].split(',')) {
        const name = part.trim().replace(/^type\s+/, '').split(/\s+as\s+/)[0].trim();
        if (name && !declared.has(name)) errors.push(`imports '${name}' from '${pkg}', which is not an export`);
      }
    }
  }
  for (const match of source.matchAll(/\b(?:chart|instance|chartRef\.current)\??\.(\w+)\s*\(/g)) {
    if (!names.methods.has(match[1])) errors.push(`calls chart.${match[1]}(), which is not a method of a chart`);
  }
  return errors;
}

// ---- The whole check ----

/**
 * Checks the guides under `root`. With `write`, copies the example files into the guides first.
 * Returns `{ errors, guides, ran, nameChecked }`.
 */
export async function checkGuides({ root = DEFAULT_ROOT, distDir, write = false } = {}) {
  // The built package belongs to this repository, whatever `root` is.
  distDir ??= path.join(DEFAULT_ROOT, 'packages/tick/dist');
  const guidesDir = path.join(root, 'docs/guides');
  const examplesDir = path.join(root, 'examples/guides');
  const errors = [];
  const rel = (file) => path.relative(root, file);
  const fail = (file, message) => errors.push(`${rel(file)}: ${message}`);

  const guides = (await walk(guidesDir)).filter(
    (file) => file.endsWith('.md') && !rel(file).split(path.sep).includes('99-internals'),
  );
  const used = new Set();

  for (const guide of guides) {
    let text = await readFile(guide, 'utf8');
    const parsed = parseGuide(text);
    for (const problem of parsed.problems) fail(guide, problem);
    if (parsed.blocks.length === 0 && parsed.problems.length === 0) {
      fail(guide, 'has no example marker (<!-- example: examples/guides/<file> -->)');
    }
    let rewritten = false;
    // From the last block to the first, so that earlier line numbers stay valid.
    const lines = parsed.lines;
    for (const [n, block] of parsed.blocks.entries()) {
      const file = path.resolve(root, block.file);
      used.add(file);
      if (!existsSync(file)) {
        fail(guide, `line ${block.line}: the example file ${block.file} does not exist`);
        continue;
      }
      const expected = normalise(await readFile(file, 'utf8'));
      const actual = normalise(lines.slice(block.start, block.end).join('\n'));
      if (n === 0) {
        const count = expected.replace(/\n$/, '').split('\n').length;
        if (count > MAX_FIRST_EXAMPLE_LINES) {
          fail(guide, `the first example (${block.file}) is ${count} lines, more than ${MAX_FIRST_EXAMPLE_LINES}`);
        }
      }
      if (actual !== expected) {
        if (write) rewritten = true;
        else fail(guide, `line ${block.line}: the code block differs from ${block.file}. Run: node tools/check-guides.mjs --write`);
      }
    }
    if (write) {
      // Rewrite in reverse order so that line indexes of earlier blocks do not move.
      for (const block of [...parsed.blocks].reverse()) {
        const file = path.resolve(root, block.file);
        if (!existsSync(file)) continue;
        const expected = normalise(await readFile(file, 'utf8')).replace(/\n$/, '').split('\n');
        lines.splice(block.start, block.end - block.start, ...expected);
      }
      if (rewritten) {
        text = lines.join('\n');
        await writeFile(guide, text);
      }
    }
    for (const link of linksOf(text)) {
      const target = link.target;
      if (/^[a-z][a-z0-9+.-]*:/i.test(target) || target.startsWith('#')) continue;
      const file = path.resolve(path.dirname(guide), target.split('#')[0]);
      if (!existsSync(file)) fail(guide, `line ${link.line}: the link ${target} does not exist`);
    }
  }

  const examples = await walk(examplesDir);
  for (const file of examples) {
    if (!used.has(file)) fail(file, 'is not included by any guide');
  }

  const ran = [];
  const nameChecked = [];
  let names;
  for (const file of examples) {
    if (file.endsWith('.html')) {
      const message = await runPage(file, root, distDir);
      if (message) fail(file, message);
      else ran.push(rel(file));
    } else if (file.endsWith('.jsx') || file.endsWith('.tsx')) {
      if (!existsSync(path.join(distDir, 'index.js'))) {
        fail(file, `${rel(path.join(distDir, 'index.js'))} is missing. Run: pnpm --filter @nxai/tick build`);
        continue;
      }
      names ??= await realNames(root, distDir);
      const problems = nameCheck(await readFile(file, 'utf8'), names);
      for (const problem of problems) fail(file, problem);
      if (problems.length === 0) nameChecked.push(rel(file));
    }
  }
  return { errors, guides: guides.map(rel), ran, nameChecked };
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const write = process.argv.includes('--write');
  const result = await checkGuides({ write });
  for (const error of result.errors) console.error(`FAIL ${error}`);
  console.log(
    `${result.guides.length} guides, ${result.ran.length} examples run, ` +
      `${result.nameChecked.length} examples name-checked only, ${result.errors.length} problems`,
  );
  process.exit(result.errors.length ? 1 : 0);
}

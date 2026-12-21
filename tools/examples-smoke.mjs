// Smoke test of the example pages: `node tools/examples-smoke.mjs [--write-gallery] [--no-run]`.
//
// No real browser is available to this tool, so it checks what can be checked without one:
//
//  1. STATIC, every page under examples/ (including examples/guides): every local file the page
//     names (scripts, styles, images, links, iframes, the import map's targets) exists; every
//     import of an inline or external module script, and of the local modules it imports,
//     resolves (relative paths, or bare names through the page's import map) to a file that
//     exists; every string in those scripts that looks like a data file (`.json`, `.csv`,
//     `.wasm`, ...) and is a relative path names a file that exists. This covers the `?offline`
//     recordings. A pattern with `${...}` is checked as a glob.
//  2. GALLERY: every page under examples/ except examples/guides is linked from
//     examples/index.html, and the list of the guide examples in it is the list of the files
//     (`--write-gallery` rewrites that list).
//  3. FAKE RUN, every page outside examples/guides (the guide pages are run by
//     tools/check-guides.mjs): the page's module scripts are imported under Node in the fake
//     browser of packages/tick/test/helpers.mjs, with the page's import map, the built
//     packages, local files served for fetch() and the network refused, in a child process
//     with a time limit. The fake DOM is permissive: any property or call the page makes on an
//     element answers with a stand-in, so what the page SHOWS is not checked, only that its
//     imports exist (a name that the built package does not export fails), that its top level
//     runs, and whether it paints a frame with numbers. A failure of the first kind is an
//     error; a page that throws on something the fake DOM cannot do is listed as a note.
//
// LIMIT: this is not a browser. CSS, layout, real events, WebGL, Workers, WebSocket and the
// network are not exercised. Pages are verified by eye in a real browser pane. Exit code 1 on
// any error; notes do not fail the run.

import { execFile } from 'node:child_process';
import { existsSync, readFileSync, readdirSync, statSync, writeFileSync } from 'node:fs';
import { mkdtemp, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const EXAMPLES = path.join(ROOT, 'examples');
const GALLERY = path.join(EXAMPLES, 'index.html');
const WASM = ['nxt-sim.wasm', 'nxt-detect.wasm', 'nxt.wasm'];
const DATA_EXT = /\.(json|csv|txt)$/i;

const rel = (f) => path.relative(ROOT, f).split(path.sep).join('/');
const run = (re, s) => re['exec'](s);

function walk(dir, out = []) {
  for (const name of readdirSync(dir).sort()) {
    if (name === 'node_modules') continue;
    const p = path.join(dir, name);
    if (statSync(p).isDirectory()) walk(p, out);
    else out.push(p);
  }
  return out;
}

// ---- HTML reading ----------------------------------------------------------------------------

function readPage(file) {
  const html = readFileSync(file, 'utf8');
  let importMap = {};
  const scripts = [];
  for (const m of html.matchAll(/<script\b([^>]*)>([\s\S]*?)<\/script>/gi)) {
    const attrs = m[1];
    const type = run(/\btype=["']([^"']+)["']/i, attrs)?.[1] ?? '';
    const src = run(/\bsrc=["']([^"']+)["']/i, attrs)?.[1];
    if (type === 'importmap') {
      try { importMap = JSON.parse(m[2]).imports ?? {}; } catch { importMap = null; }
    } else scripts.push({ type, src, body: m[2] });
  }
  const refs = [];
  const stripped = html.replace(/<script\b[^>]*>[\s\S]*?<\/script>/gi, (s) => s.slice(0, s.indexOf('>') + 1) + '</script>');
  for (const m of stripped.matchAll(/\s(?:src|href)=["']([^"']*)["']/gi)) refs.push(m[1].replace(/&amp;/g, '&'));
  return { html, importMap, scripts, refs };
}

const isRemote = (u) => /^([a-z][a-z0-9+.-]*:|\/\/|#)/i.test(u);

/** Looks a bare name up in an import map: exact match, else the longest prefix ending in a slash. */
function mapSpecifier(spec, importMap) {
  if (!importMap) return undefined;
  if (spec in importMap) return importMap[spec];
  let best;
  for (const key of Object.keys(importMap)) if (key.endsWith('/') && spec.startsWith(key) && (!best || key.length > best.length)) best = key;
  return best ? importMap[best] + spec.slice(best.length) : undefined;
}

function specifiersOf(source) {
  const out = new Set();
  // Static `import ... from 'x'`, `export ... from 'x'`, `import 'x'` (at the start of a statement) and `import('x')`.
  for (const m of source.matchAll(/(?:^|[\n;}])[ \t]*(?:import|export)\b[^;'"`]*?\bfrom\s*(['"])([^'"\n]+)\1/g)) out.add(m[2]);
  for (const m of source.matchAll(/(?:^|[\n;}])[ \t]*import\s*(['"])([^'"\n]+)\1/g)) out.add(m[2]);
  for (const m of source.matchAll(/\bimport\s*\(\s*(['"])([^'"\n]+)\1\s*\)/g)) out.add(m[2]);
  return [...out];
}

function stringLiteralsOf(source) {
  const out = [];
  for (const m of source.matchAll(/(['"`])((?:\\.|(?!\1)[^\\\n])+)\1/g)) out.push(m[2]);
  return out;
}

function globToRegex(g) {
  return new RegExp(`^${g.split('*').map((s) => s.replace(/[.+?^${}()|[\]\\]/g, '\\$&')).join('[^/]*')}$`);
}

function pathExists(p) {
  const clean = p.split('?')[0].split('#')[0];
  if (clean.includes('${') || clean.includes('*')) {
    const pattern = clean.replace(/\$\{[^}]*\}/g, '*');
    const dir = path.dirname(pattern);
    if (!existsSync(dir)) return false;
    const re = globToRegex(path.basename(pattern));
    return readdirSync(dir).some((n) => re.test(n));
  }
  if (!existsSync(clean)) return false;
  if (statSync(clean).isDirectory()) return existsSync(path.join(clean, 'index.html'));
  return true;
}

/** Static checks of one page. Returns a list of problems. */
function checkStatic(file) {
  const problems = [];
  const page = readPage(file);
  const dir = path.dirname(file);
  if (page.importMap === null) problems.push('the import map is not valid JSON');
  for (const u of page.refs) {
    if (!u || isRemote(u)) continue;
    if (!pathExists(path.resolve(dir, decodeURI(u)))) problems.push(`refers to ${u}, which does not exist`);
  }
  for (const [name, target] of Object.entries(page.importMap ?? {})) {
    if (!isRemote(target) && !existsSync(path.resolve(dir, target))) problems.push(`import map: "${name}" -> ${target} does not exist`);
  }
  const seen = new Set();
  const sources = [];
  const queue = (target, importer) => {
    if (seen.has(target) || !existsSync(target) || !/\.m?js$/.test(target) || target.endsWith('.d.ts')) return;
    seen.add(target);
    sources.push({ code: readFileSync(target, 'utf8'), from: target, importer });
  };
  for (const s of page.scripts) {
    if (s.type !== 'module') continue;
    if (s.src) {
      if (!isRemote(s.src)) queue(path.resolve(dir, s.src), file);
    } else sources.push({ code: s.body, from: file, inline: true });
  }
  for (const src of sources) {
    const srcDir = path.dirname(src.from);
    const where = src.inline ? 'inline script' : rel(src.from);
    for (const spec of specifiersOf(src.code)) {
      let target;
      if (/^(\.|\/)/.test(spec)) target = path.resolve(src.inline ? dir : srcDir, spec);
      else {
        const mapped = mapSpecifier(spec, page.importMap);
        if (mapped === undefined) {
          // The guide pages are run by tools/check-guides.mjs, which maps @nxai/* itself.
          if (/^(node:|https?:)/.test(spec) || (rel(file).startsWith('examples/guides/') && spec.startsWith('@nxai/'))) continue;
          problems.push(`${where}: imports "${spec}", which the page's import map does not name`);
          continue;
        }
        if (isRemote(mapped)) continue;
        target = path.resolve(dir, mapped);
      }
      if (!existsSync(target)) problems.push(`${where}: imports "${spec}", which does not exist (${rel(target)})`);
      else queue(target, src.from);
    }
    // Data files named by the script: a relative path is looked for beside the page and beside the module.
    if (rel(src.from).startsWith('packages/')) continue;
    for (const lit of stringLiteralsOf(src.code)) {
      if (!DATA_EXT.test(lit.split('?')[0]) || isRemote(lit) || lit.startsWith('/') || WASM.includes(lit)) continue;
      if (!/^[\w.${}*/-]+$/.test(lit)) continue;
      const candidates = [path.resolve(dir, lit), path.resolve(srcDir, lit)];
      if (!candidates.some(pathExists)) problems.push(`${where}: names the file "${lit}", which does not exist beside the page${src.inline ? '' : ' or the module'}`);
    }
  }
  return problems;
}

// ---- gallery ---------------------------------------------------------------------------------

const GUIDE_START = '<!-- guide-examples:start';
const GUIDE_END = '<!-- guide-examples:end -->';

function guideListHtml(files) {
  return `<ul class="guide-list">\n${files.map((f) => `      <li><a href="guides/${f}">${f.replace(/\.html$/, '')}</a></li>`).join('\n')}\n    </ul>`;
}

function guidePages() {
  return readdirSync(path.join(EXAMPLES, 'guides')).filter((n) => n.endsWith('.html')).sort();
}

function checkGallery(write) {
  const problems = [];
  if (!existsSync(GALLERY)) return ['examples/index.html does not exist'];
  let html = readFileSync(GALLERY, 'utf8');
  const a = html.indexOf(GUIDE_START);
  const b = html.indexOf(GUIDE_END);
  if (a < 0 || b < 0) return ['examples/index.html has no guide-examples markers'];
  const open = html.indexOf('-->', a) + 3;
  const expected = guideListHtml(guidePages());
  const current = html.slice(open, b).trim();
  if (current !== expected) {
    if (write) {
      html = `${html.slice(0, open)}\n    ${expected}\n    ${html.slice(b)}`;
      writeFileSync(GALLERY, html);
      console.log('examples-smoke: rewrote the guide examples list in examples/index.html');
    } else problems.push('the list of guide examples in examples/index.html is out of date (run: node tools/examples-smoke.mjs --write-gallery)');
  }
  const linked = new Set();
  for (const m of html.matchAll(/\shref="([^"#?]+)/g)) {
    if (isRemote(m[1])) continue;
    let t = path.resolve(EXAMPLES, m[1]);
    if (existsSync(t) && statSync(t).isDirectory()) t = path.join(t, 'index.html');
    linked.add(t);
  }
  const pages = walk(EXAMPLES).filter((f) => f.endsWith('.html') && !f.startsWith(path.join(EXAMPLES, 'guides') + path.sep) && f !== GALLERY);
  for (const f of pages) if (!linked.has(f)) problems.push(`${rel(f)} is not linked from examples/index.html`);
  return problems;
}

// ---- fake run (child process) ----------------------------------------------------------------

async function child(pagePath, query) {
  const events = { blocked: 0, unhandled: [] };
  process.on('unhandledRejection', (e) => events.unhandled.push(String(e?.message ?? e)));
  process.on('uncaughtException', (e) => events.unhandled.push(String(e?.message ?? e)));

  const { fakeBrowser } = await import(pathToFileURL(path.join(ROOT, 'packages/tick/test/helpers.mjs')).href);
  const browser = fakeBrowser({ width: 900, height: 500 });
  const page = readPage(pagePath);
  const pageUrl = pathToFileURL(pagePath);
  pageUrl.search = query;

  // A stand-in that answers every property and call with itself.
  const stub = () =>
    new Proxy(function () {}, {
      get: (_, k) => (k === Symbol.toPrimitive ? () => '' : k === 'length' ? 0 : k === 'then' ? undefined : k === Symbol.iterator ? function* () {} : stub()),
      apply: () => stub(),
      construct: () => stub(),
      set: () => true,
    });
  const wrap = (el) =>
    new Proxy(el, {
      get(target, k, receiver) {
        if (k === 'style' && target.style) {
          const st = target.style;
          st.setProperty ??= (name, value) => { st[name] = value; };
          st.removeProperty ??= () => '';
          st.getPropertyValue ??= () => '';
          return st;
        }
        if (k in target) return Reflect.get(target, k, receiver);
        if (k === 'classList') return (target[k] = { add() {}, remove() {}, toggle() {}, contains: () => false });
        if (k === 'dataset') return (target[k] = {});
        if (k === 'children' || k === 'childNodes') return [];
        if (k === 'then') return undefined;
        return stub();
      },
    });
  const base = globalThis.document;
  const makeEl = base.createElement.bind(base);
  // The fake document makes canvases and divs only; any other tag is a div.
  const create = (tag) => (String(tag).toLowerCase() === 'canvas' ? makeEl('canvas') : makeEl('div'));
  const ids = new Map();
  const named = (key) => { if (!ids.has(key)) ids.set(key, wrap(create('div'))); return ids.get(key); };
  const doc = new Proxy(base, {
    get(target, k) {
      if (k === 'createElement') return (tag) => wrap(create(tag));
      if (k === 'createElementNS') return (_ns, tag) => wrap(create(tag));
      if (k === 'getElementById') return (id) => named(id);
      if (k === 'querySelector') return () => named('#query');
      if (k === 'querySelectorAll') return () => [];
      if (k === 'body' || k === 'head' || k === 'documentElement') return named(`#${k}`);
      if (k in target) return target[k];
      if (k === 'hidden') return false;
      if (k === 'title') return '';
      if (k === 'addEventListener' || k === 'removeEventListener') return () => {};
      return stub();
    },
    set: (t, k, v) => { t[k] = v; return true; },
  });
  const define = (name, value) => Object.defineProperty(globalThis, name, { value, configurable: true, writable: true });
  define('document', doc);
  define('window', globalThis);
  const store = () => {
    const m = new Map();
    return { getItem: (k) => m.get(k) ?? null, setItem: (k, v) => void m.set(k, String(v)), removeItem: (k) => void m.delete(k), clear: () => m.clear(), key: (i) => [...m.keys()][i] ?? null, get length() { return m.size; } };
  };
  define('localStorage', store());
  define('sessionStorage', store());
  define('location', { href: pageUrl.href, search: query, hash: '', pathname: pageUrl.pathname, origin: 'http://localhost:8080', host: 'localhost:8080', hostname: 'localhost', protocol: 'http:', reload() {}, assign() {}, replace() {} });
  define('history', { pushState() {}, replaceState() {}, back() {}, forward() {}, state: null });
  define('navigator', { userAgent: 'examples-smoke', language: 'en-US', languages: ['en-US'], platform: 'smoke', hardwareConcurrency: 4, clipboard: { writeText: async () => {} }, maxTouchPoints: 0 });
  define('getComputedStyle', () => stub());
  define('requestIdleCallback', (f) => setTimeout(f, 0));
  define('addEventListener', () => {});
  define('removeEventListener', () => {});
  define('dispatchEvent', () => true);
  define('postMessage', () => {});
  define('innerWidth', 1200);
  define('innerHeight', 800);
  define('Option', class { constructor(text = '', value = '') { this.text = text; this.value = value; } });
  define('Event', class { constructor(type, init = {}) { this.type = type; Object.assign(this, init); } preventDefault() {} stopPropagation() {} });
  define('CustomEvent', class { constructor(type, init = {}) { this.type = type; this.detail = init.detail; } });
  define('HTMLElement', class { attachShadow() { return wrap(create('div')); } addEventListener() {} removeEventListener() {} dispatchEvent() { return true; } setAttribute() {} getAttribute() { return null; } });
  define('customElements', { define() {}, get: () => undefined, whenDefined: async () => {} });
  define('alert', () => {});
  define('confirm', () => true);
  define('prompt', () => null);
  define('open', () => null);
  define('Image', class { set src(_) {} });
  define('WebSocket', class { constructor() { events.blocked++; } send() {} close() {} addEventListener() {} removeEventListener() {} });
  define('EventSource', class { constructor() { events.blocked++; } close() {} addEventListener() {} });
  define('BroadcastChannel', class { postMessage() {} close() {} addEventListener() {} });
  for (const name of ['MutationObserver', 'IntersectionObserver']) define(name, class { observe() {} disconnect() {} takeRecords() { return []; } });
  define('fetch', async (input) => {
    const raw = typeof input === 'string' ? input : input?.url ?? String(input);
    const u = new URL(raw, pageUrl);
    let file;
    if (u.protocol === 'file:') file = fileURLToPath(u);
    const wasm = WASM.find((n) => u.pathname.endsWith(n));
    if (wasm) file = path.join(ROOT, 'packages/tick/dist', wasm);
    if (!file) { events.blocked++; throw new TypeError(`network refused in the smoke test: ${u.href}`); }
    if (!existsSync(file)) return { ok: false, status: 404, statusText: 'Not Found', json: async () => { throw new Error('404'); }, text: async () => '', arrayBuffer: async () => new ArrayBuffer(0) };
    const bytes = readFileSync(file);
    const buf = bytes.buffer.slice(bytes.byteOffset, bytes.byteOffset + bytes.byteLength);
    return { ok: true, status: 200, statusText: 'OK', headers: new Map(), json: async () => JSON.parse(bytes.toString('utf8')), text: async () => bytes.toString('utf8'), arrayBuffer: async () => buf, clone() { return this; } };
  });

  // The page's import map, through a resolve hook.
  const { registerHooks } = await import('node:module');
  const dir = path.dirname(pagePath);
  registerHooks({
    resolve(specifier, context, nextResolve) {
      if (!/^(\.|\/|file:|node:|data:)/.test(specifier)) {
        const mapped = mapSpecifier(specifier, page.importMap);
        if (mapped !== undefined) return nextResolve(pathToFileURL(path.resolve(dir, mapped)).href, context);
      }
      return nextResolve(specifier, context);
    },
  });

  const tmp = await mkdtemp(path.join(tmpdir(), 'examples-smoke-'));
  const result = { status: 'ok', painted: false, notes: [] };
  try {
    let n = 0;
    for (const s of page.scripts) {
      if (s.type !== 'module') continue;
      let target;
      if (s.src) target = path.resolve(dir, s.src);
      else {
        // Relative specifiers and import.meta.url refer to the page, not to the temporary file.
        const code = s.body
          .replace(/(\bfrom\s*|\bimport\s*\(?\s*)(['"])(\.{1,2}\/[^'"]+)\2/g, (_w, lead, q, spec) => `${lead}${q}${pathToFileURL(path.resolve(dir, spec)).href}${q}`)
          .replace(/import\.meta\.url/g, JSON.stringify(pageUrl.href));
        target = path.join(tmp, `inline-${n++}.mjs`);
        await writeFile(target, code);
      }
      try {
        await import(pathToFileURL(target).href);
      } catch (e) {
        const msg = String(e?.message ?? e);
        const hard = e instanceof SyntaxError || /does not provide an export|Cannot find (module|package)|Failed to resolve|ERR_MODULE_NOT_FOUND|ERR_PACKAGE_PATH/.test(`${e?.code} ${msg}`);
        if (hard) { result.status = 'fail'; result.error = msg; break; }
        result.notes.push(`top level threw: ${msg}`);
      }
    }
    if (result.status === 'ok') {
      const painted = () => browser.log.some((e) => e.op === 'fillText' && /\d/.test(e.text));
      for (let i = 0; i < 240 && !painted(); i++) {
        await new Promise((r) => setTimeout(r, 5));
        for (let j = 0; j < 20 && browser.waiting > 0; j++) browser.refresh();
      }
      result.painted = painted();
      for (const m of events.unhandled) {
        if (/network refused/.test(m)) continue;
        if (/does not provide an export|Cannot find module/.test(m)) { result.status = 'fail'; result.error = m; } else result.notes.push(`async error: ${m}`);
      }
    }
  } finally {
    await rm(tmp, { recursive: true, force: true });
  }
  result.blocked = events.blocked;
  process.stdout.write(`\n@@RESULT@@${JSON.stringify(result)}\n`);
  process.exit(0);
}

function runChild(pagePath, query) {
  return new Promise((resolve) => {
    execFile(process.execPath, [fileURLToPath(import.meta.url), '--child', pagePath, query], { timeout: 30000, maxBuffer: 8 << 20 }, (err, stdout, stderr) => {
      const m = run(/@@RESULT@@(.*)\n/, stdout ?? '');
      if (m) return resolve(JSON.parse(m[1]));
      resolve({ status: 'fail', error: err?.killed ? 'timed out after 30 s' : `the child process failed: ${(stderr || err?.message || '').split('\n').slice(0, 3).join(' | ')}` });
    });
  });
}

// ---- main ------------------------------------------------------------------------------------

async function main() {
  const args = process.argv.slice(2);
  const errors = [];
  const notes = [];

  for (const p of checkGallery(args.includes('--write-gallery'))) errors.push(`gallery: ${p}`);

  const pages = walk(EXAMPLES).filter((f) => f.endsWith('.html'));
  let staticProblems = 0;
  for (const f of pages) {
    for (const p of checkStatic(f)) { errors.push(`${rel(f)}: ${p}`); staticProblems++; }
  }
  console.log(`examples-smoke: static: ${pages.length} pages checked, ${staticProblems} problems`);

  if (!args.includes('--no-run')) {
    const distIndex = path.join(ROOT, 'packages/tick/dist/index.js');
    if (!existsSync(distIndex)) errors.push('packages/tick/dist/index.js is missing: build the packages first (pnpm run build)');
    else {
      const toRun = pages.filter((f) => !f.startsWith(path.join(EXAMPLES, 'guides') + path.sep) && f !== GALLERY);
      const results = new Map();
      let next = 0;
      const worker = async () => {
        while (next < toRun.length) {
          const f = toRun[next++];
          const text = [f, ...walk(path.dirname(f)).filter((x) => x.endsWith('.js'))].map((x) => readFileSync(x, 'utf8')).join('');
          results.set(f, await runChild(f, /offline/.test(text) ? '?offline' : ''));
        }
      };
      await Promise.all([worker(), worker(), worker(), worker()]);
      let ok = 0;
      let painted = 0;
      for (const f of toRun) {
        const r = results.get(f);
        if (r.status === 'fail') errors.push(`${rel(f)}: fake run failed: ${r.error}`);
        else {
          ok++;
          if (r.painted) painted++;
          for (const n of r.notes ?? []) notes.push(`${rel(f)}: ${n}`);
          if (!r.painted) notes.push(`${rel(f)}: ran, but painted no frame with numbers in the fake browser`);
        }
      }
      console.log(`examples-smoke: fake run: ${toRun.length} pages, ${ok} loaded and ran, ${painted} painted a chart with numbers`);
    }
  }

  for (const n of notes) console.log(`  note: ${n}`);
  for (const e of errors) console.log(`  ERROR: ${e}`);
  console.log(`examples-smoke: ${errors.length} errors, ${notes.length} notes. Not a browser: see the header of tools/examples-smoke.mjs for what is not checked.`);
  process.exit(errors.length ? 1 : 0);
}

if (process.argv[2] === '--child') await child(process.argv[3], process.argv[4] ?? '');
else await main();

// Builds the documentation site: `node tools/docs-site/build.mjs [--out site]`.
//
// Turns docs/guides, docs/reference and the project files (changelog, versioning, security,
// contributing, code of conduct, examples/README.md) into static HTML in site/, with a
// sidebar from the folder structure, a title search (search-index.json + assets/site.js),
// a dark and a light theme, and every `.md` link rewritten to its `.html` page. It copies
// examples/ and the built packages/*/dist into site/, so the example pages run from the site
// when it is served over HTTP (the pages load modules and WebAssembly, so file:// does not work).
// No dependency beyond Node.

import { cpSync, existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { COPY, ROOT, collectPages, parseAll, resolveLink, siteTarget, sortPages } from './lib.mjs';
import { escapeHtml, renderMarkdown } from './md.mjs';

const args = process.argv.slice(2);
const outDir = path.resolve(ROOT, args.includes('--out') ? args[args.indexOf('--out') + 1] : 'site');

const pages = parseAll(collectPages());
const byOut = new Map(pages.map((p) => [p.out, p]));

// ---- structure -------------------------------------------------------------------------------

/** Sections in sidebar order, each with its pages. */
function buildSections() {
  const order = [];
  const map = new Map();
  for (const p of sortPages(pages)) {
    const key = p.base === 'guides' ? `guides/${p.dirKey}` : p.base === 'reference' ? 'reference' : p.base === 'project' && p.section === 'Examples' ? 'examples' : 'project';
    if (!map.has(key)) { map.set(key, { key, title: p.section, pages: [] }); order.push(key); }
    map.get(key).pages.push(p);
  }
  const rank = (k) => (k.startsWith('guides/') ? [0, k] : k === 'reference' ? [1, k] : k === 'examples' ? [2, k] : [3, k]);
  return order.map((k) => map.get(k)).sort((a, b) => { const x = rank(a.key); const y = rank(b.key); return x[0] - y[0] || x[1].localeCompare(y[1]); });
}
const sections = buildSections();
for (const s of sections) {
  s.out = s.key === 'examples' ? 'examples/index.html' : `${s.key}/index.html`;
  s.generated = s.key !== 'examples';
}
const sectionOf = (p) => sections.find((s) => s.pages.includes(p));

const rel = (from, to) => path.posix.relative(path.posix.dirname(from), to) || path.posix.basename(to);

// ---- page chrome -----------------------------------------------------------------------------

function sidebar(current, here) {
  const cur = current ?? null;
  const li = (out, text, active) => `<li><a href="${rel(here, out)}"${active ? ' aria-current="page" class="current"' : ''}>${escapeHtml(text)}</a></li>`;
  let html = '<nav id="sidebar" aria-label="Documentation"><ul class="top">';
  html += li('index.html', 'Home', here === 'index.html');
  html += '</ul>';
  for (const s of sections) {
    const open = cur && sectionOf(cur) === s || here === s.out;
    html += `<details class="sec"${open ? ' open' : ''}><summary>${escapeHtml(s.title)}</summary><ul>`;
    if (s.key === 'examples') {
      html += li('examples/index.html', 'Example gallery', here === 'examples/index.html');
      html += li('examples/README.html', 'About the examples', here === 'examples/README.html');
    } else {
      html += li(s.out, `All of ${s.title.toLowerCase()}`, here === s.out);
      if (open) {
        let group = null;
        for (const p of s.pages) {
          if (p.group !== group) {
            if (group !== null && group !== '') html += '</ul></li>';
            group = p.group;
            if (group) html += `<li class="group"><span>${escapeHtml(group.replace(/-/g, ' '))}</span><ul>`;
          }
          html += li(p.out, p.title, p === cur);
        }
        if (group) html += '</ul></li>';
      }
    }
    html += '</ul></details>';
  }
  return `${html}</nav>`;
}

function toc(headings) {
  const hs = headings.filter((h) => h.level === 2 || h.level === 3);
  if (hs.length < 3) return '';
  return `<aside id="toc" aria-label="On this page"><p>On this page</p><ul>${hs.map((h) => `<li class="l${h.level}"><a href="#${h.id}">${escapeHtml(h.text)}</a></li>`).join('')}</ul></aside>`;
}

function shell({ here, title, body, current, tocHtml = '', description = '' }) {
  const root = rel(here, 'x').replace(/x$/, '');
  return `<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>${escapeHtml(title)} · nxaiTick</title>
${description ? `<meta name="description" content="${escapeHtml(description.slice(0, 200))}">` : ''}
<script>try{var t=localStorage.getItem('nxt-docs-theme');document.documentElement.dataset.theme=t||(matchMedia('(prefers-color-scheme: light)').matches?'light':'dark')}catch(e){document.documentElement.dataset.theme='dark'}</script>
<link rel="stylesheet" href="${root}assets/site.css">
</head>
<body data-root="${root}">
<header id="top">
  <button id="menu" aria-label="Menu" aria-expanded="false">☰</button>
  <a class="brand" href="${root}index.html">nxaiTick <span>docs</span></a>
  <div class="search"><input id="q" type="search" placeholder="Search titles ( / )" autocomplete="off" aria-label="Search the documentation"><ul id="results" hidden></ul></div>
  <a class="toplink" href="${root}examples/index.html">Examples</a>
  <button id="theme" aria-label="Switch between dark and light">◐</button>
</header>
<div id="layout">
${sidebar(current, here)}
<main id="content">
${body}
</main>
${tocHtml}
</div>
<script src="${root}assets/site.js" defer></script>
</body>
</html>
`;
}

// ---- pages -----------------------------------------------------------------------------------

function writeOut(out, content) {
  const file = path.join(outDir, out);
  mkdirSync(path.dirname(file), { recursive: true });
  writeFileSync(file, content);
}

rmSync(outDir, { recursive: true, force: true });
mkdirSync(outDir, { recursive: true });

let pageCount = 0;
for (const p of pages) {
  const r = renderMarkdown(p.source, {
    rewriteLink: (url) => resolveLink(p, url, pages).href,
    rewriteExample: (repoPath) => { const t = siteTarget(repoPath, pages); return t && /\.html$/.test(t.out) ? rel(p.out, t.out) : null; },
  });
  const sec = sectionOf(p);
  const idx = sec.pages.indexOf(p);
  const prev = idx > 0 ? sec.pages[idx - 1] : null;
  const next = idx < sec.pages.length - 1 ? sec.pages[idx + 1] : null;
  const pager = prev || next
    ? `<nav class="pager">${prev ? `<a class="prev" href="${rel(p.out, prev.out)}">← ${escapeHtml(prev.title)}</a>` : '<span></span>'}${next ? `<a class="next" href="${rel(p.out, next.out)}">${escapeHtml(next.title)} →</a>` : ''}</nav>`
    : '';
  const crumb = `<p class="crumb"><a href="${rel(p.out, sec.out)}">${escapeHtml(sec.title)}</a>${p.group ? ` / ${escapeHtml(p.group.replace(/-/g, ' '))}` : ''}</p>`;
  writeOut(p.out, shell({ here: p.out, title: p.title, current: p, body: `${crumb}\n${r.html}\n${pager}`, tocHtml: toc(r.headings), description: p.summary }));
  pageCount++;
}

// Section index pages (the examples section has the gallery from examples/index.html instead).
for (const s of sections) {
  if (!s.generated) continue;
  let body = `<h1>${escapeHtml(s.title)}</h1>\n`;
  let group = null;
  let open = false;
  for (const p of s.pages) {
    if (p.group !== group) {
      if (open) body += '</ul>\n';
      group = p.group;
      if (group) body += `<h2>${escapeHtml(group.replace(/-/g, ' '))}</h2>\n`;
      body += '<ul class="index">';
      open = true;
    }
    body += `<li><a href="${rel(s.out, p.out)}">${escapeHtml(p.title)}</a>${p.summary ? `<span>${escapeHtml(p.summary.length > 160 ? `${p.summary.slice(0, 157)}…` : p.summary)}</span>` : ''}</li>`;
  }
  if (open) body += '</ul>\n';
  writeOut(s.out, shell({ here: s.out, title: s.title, body }));
}

// Home.
{
  const guideSections = sections.filter((s) => s.key.startsWith('guides/'));
  const body = `<h1>nxaiTick documentation</h1>
<p>A fast, small, portable charting and market-simulation engine. One Rust core draws charts, runs indicators, holds every drawing tool, replays candles and runs backtests, in the browser (WebAssembly), in apps (a native library) and on servers (the <code>nxt</code> command line).</p>
<p class="cta"><a href="${rel('index.html', 'guides/00-start/install.html')}">Install and draw a first chart</a> <a href="${rel('index.html', 'examples/index.html')}">Open the example gallery</a> <a href="${rel('index.html', 'reference/index.html')}">Read the protocol reference</a></p>
<h2>Guides</h2>
<ul class="cards">${guideSections.map((s) => `<li><a href="${rel('index.html', s.out)}"><strong>${escapeHtml(s.title)}</strong><span>${s.pages.length} ${s.pages.length === 1 ? 'page' : 'pages'}</span></a></li>`).join('')}</ul>
<h2>More</h2>
<ul class="index">
<li><a href="${rel('index.html', 'reference/index.html')}">Reference</a><span>The byte-level specifications of the core, the simulator and the detector.</span></li>
<li><a href="${rel('index.html', 'examples/index.html')}">Examples</a><span>Runnable pages for every feature area, served from this site.</span></li>
<li><a href="${rel('index.html', 'project/versioning.html')}">Versioning</a><span>What a breaking change is, deprecations, and which versions are supported.</span></li>
<li><a href="${rel('index.html', 'project/changelog.html')}">Changelog</a><span>What each release contains.</span></li>
<li><a href="${rel('index.html', 'project/contributing.html')}">Contributing</a><span>Run <code>pnpm run ci</code>, the rules, the license.</span></li>
</ul>
<p class="note">The example pages load modules and WebAssembly, so open this site through a web server (for example <code>python3 -m http.server</code> in the <code>site</code> folder), not from <code>file://</code>.</p>`;
  writeOut('index.html', shell({ here: 'index.html', title: 'Documentation', body, description: 'nxaiTick documentation: guides, reference and examples.' }));
}

// ---- search index ----------------------------------------------------------------------------

const index = pages.map((p) => ({
  t: p.title,
  u: p.out,
  s: p.group ? `${sectionOf(p).title} / ${p.group.replace(/-/g, ' ')}` : sectionOf(p).title,
  h: p.headings.filter((h) => h.level > 1).map((h) => h.text).join(' | '),
  d: p.summary.slice(0, 140),
}));
for (const s of sections) if (s.generated) index.push({ t: s.title, u: s.out, s: 'Section', h: '', d: '' });
const galleryFile = path.join(ROOT, 'examples/index.html');
if (existsSync(galleryFile)) {
  index.push({ t: 'Example gallery', u: 'examples/index.html', s: 'Examples', h: '', d: 'Every example page, by area.' });
  for (const m of readFileSync(galleryFile, 'utf8').matchAll(/<a class="ex" href="([^"]+)"[^>]*>\s*<strong>([^<]+)<\/strong>(?:\s*<span>([^<]*)<\/span>)?/g)) {
    index.push({ t: m[2].trim().replace(/&amp;/g, '&').replace(/&lt;/g, '<').replace(/&gt;/g, '>'), u: `examples/${m[1]}`, s: 'Examples', h: '', d: (m[3] ?? '').trim().slice(0, 140) });
  }
}
writeOut('search-index.json', JSON.stringify(index));

// ---- assets ----------------------------------------------------------------------------------

writeOut('assets/site.css', readFileSync(new URL('./assets/site.css', import.meta.url), 'utf8'));
writeOut('assets/site.js', readFileSync(new URL('./assets/site.js', import.meta.url), 'utf8'));

// ---- copies ----------------------------------------------------------------------------------

let copied = 0;
for (const c of COPY) {
  const from = path.join(ROOT, c.from);
  if (!existsSync(from)) { console.warn(`docs:build: ${c.from} does not exist; not copied`); continue; }
  cpSync(from, path.join(outDir, c.to), {
    recursive: true,
    filter: (src) => {
      const r = path.relative(ROOT, src).split(path.sep).join('/');
      if (r.split('/').some((seg) => seg === 'node_modules' || seg === '.DS_Store' || seg === 'test')) return false;
      if (r.endsWith('.d.ts') || r.endsWith('.map')) return false;
      if (c.skip?.(r)) return false;
      copied++;
      return true;
    },
  });
}

for (const need of ['packages/tick/dist/index.js']) {
  if (!existsSync(path.join(outDir, need))) console.warn(`docs:build: ${need} is missing; build the packages first (pnpm run build) or the example pages will not run`);
}

console.log(`docs:build: ${pageCount} pages, ${sections.length} sections, ${index.length} search entries, ${copied} files copied -> ${path.relative(ROOT, outDir) || '.'}/`);

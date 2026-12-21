// Checks the links of the documentation: `node tools/docs-site/check-links.mjs [--site site] [--json]`.
//
// 1. Source check: every relative link in docs/guides, docs/reference and the project files
//    must point at a file or directory that exists, and every `#anchor` (in the same file or
//    in another page) must be a heading of the page it points at, by the same rule the
//    site builder uses for heading ids.
// 2. Site check (when site/ has been built): every relative href and src in the generated
//    pages must name a file in site/, and every anchor in a link to a generated page must be
//    an id on that page. This catches a rewrite that went wrong, not a mistake in a source.
//
// External links (http, https, mailto) are not fetched. Exits 1 when anything is broken.

import { existsSync, readFileSync, statSync } from 'node:fs';
import path from 'node:path';
import { ROOT, collectPages, parseAll, resolveLink } from './lib.mjs';

const args = process.argv.slice(2);
const siteDir = path.resolve(ROOT, args.includes('--site') ? args[args.indexOf('--site') + 1] : 'site');
const asJson = args.includes('--json');

const pages = parseAll(collectPages());
const problems = [];
let checked = 0;

for (const p of pages) {
  for (const link of p.links) {
    const r = resolveLink(p, link.url, pages);
    if (r.kind === 'external') continue;
    checked++;
    if (r.kind === 'missing') {
      problems.push({ file: p.src, link: link.url, text: link.text, why: `no such file: ${r.repoPath}` });
      continue;
    }
    if (r.anchor === undefined || r.anchor === '') continue;
    const target = r.kind === 'anchor' ? p : r.target;
    if (!target) continue; // an anchor into a file the site does not read: not checked
    if (!target.headings.some((h) => h.id === r.anchor)) {
      problems.push({ file: p.src, link: link.url, text: link.text, why: `no heading with id "${r.anchor}" in ${target.src}` });
    }
  }
}
const sourceProblems = problems.length;

// ---- the built site --------------------------------------------------------------------------

let siteChecked = 0;
if (existsSync(siteDir)) {
  const idsCache = new Map();
  const idsOf = (file) => {
    if (!idsCache.has(file)) idsCache.set(file, new Set([...readFileSync(file, 'utf8').matchAll(/\sid="([^"]+)"/g)].map((m) => m[1])));
    return idsCache.get(file);
  };
  const outs = [...pages.map((p) => p.out), 'index.html', ...new Set(pages.filter((p) => p.base === 'guides').map((p) => `guides/${p.dirKey}/index.html`)), 'reference/index.html', 'project/index.html'];
  for (const out of outs) {
    const file = path.join(siteDir, out);
    if (!existsSync(file)) { problems.push({ file: `site/${out}`, link: '', text: '', why: 'page was not generated' }); continue; }
    const html = readFileSync(file, 'utf8');
    for (const m of html.matchAll(/\s(?:href|src)="([^"]+)"/g)) {
      const url = m[1].replace(/&amp;/g, '&');
      if (/^[a-z][a-z0-9+.-]*:/i.test(url)) continue;
      siteChecked++;
      const [rawPath, anchor] = url.split('#');
      let target = rawPath ? path.resolve(path.dirname(file), decodeURI(rawPath.split('?')[0])) : file;
      if (existsSync(target) && statSync(target).isDirectory()) target = path.join(target, 'index.html');
      if (!existsSync(target)) { problems.push({ file: `site/${out}`, link: url, text: '', why: 'no such file in the site' }); continue; }
      if (anchor && target.endsWith('.html') && !idsOf(target).has(anchor)) {
        problems.push({ file: `site/${out}`, link: url, text: '', why: `no element with id "${anchor}"` });
      }
    }
  }
}

if (asJson) {
  console.log(JSON.stringify({ checked, siteChecked, problems }, null, 2));
} else {
  const byFile = new Map();
  for (const pr of problems) { if (!byFile.has(pr.file)) byFile.set(pr.file, []); byFile.get(pr.file).push(pr); }
  for (const [file, list] of byFile) {
    console.log(file);
    for (const pr of list) console.log(`  ${pr.link ? `[${pr.text}](${pr.link})  ` : ''}${pr.why}`);
  }
  console.log(`docs:check: ${checked} source links in ${pages.length} pages, ${siteChecked} links in the built site; ${problems.length} broken (${sourceProblems} in sources, ${problems.length - sourceProblems} in the site)`);
}
process.exit(problems.length ? 1 : 0);

// What the site builder and the link checker share: which Markdown files become which pages,
// and how a link written in a source file resolves.

import { existsSync, readFileSync, readdirSync, statSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { renderMarkdown } from './md.mjs';

export const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');

// Markdown sources that become pages, and where. Everything else under the repository is
// either copied into the site (see COPY) or shown as plain text when a page links to it.
const FIXED = [
  { src: 'docs/versioning.md', out: 'project/versioning.html', section: 'Project' },
  { src: 'CHANGELOG.md', out: 'project/changelog.html', section: 'Project' },
  { src: 'CONTRIBUTING.md', out: 'project/contributing.html', section: 'Project' },
  { src: 'SECURITY.md', out: 'project/security.html', section: 'Project' },
  { src: 'CODE_OF_CONDUCT.md', out: 'project/code-of-conduct.html', section: 'Project' },
  { src: 'examples/README.md', out: 'examples/README.html', section: 'Examples' },
];

// Directories copied as they are, so the example pages and the packages they import run.
export const COPY = [
  { from: 'examples', to: 'examples', skip: (p) => p.includes('node_modules') },
  { from: 'packages/tick/dist', to: 'packages/tick/dist' },
  { from: 'packages/tick-ui/dist', to: 'packages/tick-ui/dist' },
  { from: 'packages/tick-react/dist', to: 'packages/tick-react/dist' },
  { from: 'packages/tick-react-native/dist', to: 'packages/tick-react-native/dist' },
  { from: 'docs/plans/img', to: 'docs/plans/img' },
];

const START_ORDER = ['choose-your-package', 'install', 'concepts', 'first-chart-html', 'first-chart-react', 'first-chart-nextjs', 'static-data'];

function walk(dir, out = []) {
  for (const name of readdirSync(dir).sort()) {
    const p = path.join(dir, name);
    if (statSync(p).isDirectory()) walk(p, out);
    else out.push(p);
  }
  return out;
}

const posix = (p) => p.split(path.sep).join('/');

export function sectionName(dir) {
  const n = dir.replace(/^\d+-/, '').replace(/-/g, ' ');
  if (n === 'ui') return 'UI';
  return n.charAt(0).toUpperCase() + n.slice(1);
}

/** Every Markdown page: `{ src, out, section, group, title?, ... }` with `out` relative to site/. */
export function collectPages(root = ROOT) {
  const pages = [];
  for (const base of ['guides', 'reference']) {
    const dir = path.join(root, 'docs', base);
    if (!existsSync(dir)) continue;
    for (const file of walk(dir)) {
      if (!file.endsWith('.md')) continue;
      const rel = posix(path.relative(dir, file));
      const parts = rel.split('/');
      const name = parts[parts.length - 1].replace(/\.md$/, '');
      let section;
      let group = '';
      if (base === 'reference') section = 'Reference';
      else {
        section = sectionName(parts[0]);
        group = parts.length > 2 ? parts.slice(1, -1).join('/') : '';
      }
      pages.push({ src: posix(path.relative(root, file)), out: `${base}/${rel.replace(/\.md$/, '.html')}`, section, group, name, base, dirKey: base === 'guides' ? parts[0] : 'reference' });
    }
  }
  for (const f of FIXED) if (existsSync(path.join(root, f.src))) pages.push({ ...f, group: '', name: path.basename(f.src, '.md'), base: 'project', dirKey: f.section.toLowerCase() });
  return pages;
}

/** Sorting of pages inside a section: the first guides in a fixed order, the rest by file name. */
export function sortPages(pages) {
  const rank = (p) => {
    if (p.dirKey === '00-start') { const i = START_ORDER.indexOf(p.name); return i < 0 ? 99 : i; }
    return 0;
  };
  return [...pages].sort((a, b) => rank(a) - rank(b) || a.group.localeCompare(b.group) || (a.title ?? a.name).localeCompare(b.title ?? b.name));
}

/** Where a repository path lands in the site, or null when the site does not carry it. */
export function siteTarget(repoPath, pages, root = ROOT) {
  const clean = posix(path.normalize(repoPath)).replace(/\/$/, '');
  const page = pages.find((p) => p.src === clean);
  if (page) return { kind: 'page', out: page.out };
  for (const c of COPY) {
    if (clean === c.from || clean.startsWith(`${c.from}/`)) {
      if (c.skip?.(clean)) return null;
      const abs = path.join(root, clean);
      if (!existsSync(abs)) return { kind: 'missing', repoPath: clean };
      const out = c.to + clean.slice(c.from.length);
      if (statSync(abs).isDirectory()) {
        return existsSync(path.join(abs, 'index.html')) ? { kind: 'file', out: `${out}/index.html` } : null;
      }
      return { kind: 'file', out };
    }
  }
  return null;
}

/**
 * Resolves one link written in the page `from`.
 * Returns `{ kind: 'external' | 'anchor' | 'page' | 'file' | 'repo' | 'missing', href, anchor?, target? }`.
 * `href` is the URL to write into the HTML (relative to the page's own output path), or null
 * for a repository file the site does not carry (shown as text).
 */
export function resolveLink(from, url, pages, root = ROOT) {
  if (/^[a-z][a-z0-9+.-]*:/i.test(url)) return { kind: 'external', href: url };
  const [pathPart, anchor] = url.split('#');
  if (!pathPart) return { kind: 'anchor', href: url, anchor, target: from };
  const abs = path.resolve(root, path.dirname(from.src), decodeURI(pathPart));
  const repoPath = posix(path.relative(root, abs));
  if (repoPath.startsWith('..')) return { kind: 'missing', href: null, repoPath };
  if (!existsSync(abs)) return { kind: 'missing', href: null, repoPath };
  const t = siteTarget(repoPath, pages, root);
  if (!t) return { kind: 'repo', href: null, repoPath, anchor };
  const href = path.posix.relative(path.posix.dirname(from.out), t.out) + (anchor ? `#${anchor}` : '');
  return { kind: t.kind, href, anchor, target: pages.find((p) => p.out === t.out), repoPath };
}

/** Reads and renders every page once (without link rewriting); the checker uses the result. */
export function parseAll(pages, root = ROOT) {
  for (const p of pages) {
    const source = readFileSync(path.join(root, p.src), 'utf8');
    const r = renderMarkdown(source);
    p.source = source;
    p.title = r.title || p.name;
    p.summary = r.summary;
    p.headings = r.headings;
    p.links = r.links;
  }
  return pages;
}

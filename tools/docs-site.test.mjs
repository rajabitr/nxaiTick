import assert from 'node:assert/strict';
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import test from 'node:test';
import { collectPages, parseAll, resolveLink } from './docs-site/lib.mjs';
import { renderMarkdown, slugify } from './docs-site/md.mjs';

test('headings get GitHub-style ids, with a suffix for a repeat', () => {
  const r = renderMarkdown('# A title\n\n## What `x()` does?\n\n## What `x()` does?\n');
  assert.deepEqual(r.headings.map((h) => h.id), ['a-title', 'what-x-does', 'what-x-does-1']);
  assert.equal(r.title, 'A title');
  assert.equal(slugify('Pitfalls & Notes'), 'pitfalls--notes');
});

test('inline code, bold, italics and escapes', () => {
  const { html } = renderMarkdown('Use `a < b`, **bold**, *it* and \\*literal\\* with a_b_c.');
  assert.equal(html, '<p>Use <code>a &lt; b</code>, <strong>bold</strong>, <em>it</em> and *literal* with a_b_c.</p>');
});

test('raw HTML is escaped', () => {
  assert.equal(renderMarkdown('<script>alert(1)</script>').html, '<p>&lt;script&gt;alert(1)&lt;/script&gt;</p>');
});

test('tables split on unescaped pipes and keep \\| inside code', () => {
  const { html } = renderMarkdown('| A | B |\n|---|:-:|\n| `x \\| y` | 2 |\n');
  assert.match(html, /<th>A<\/th><th style="text-align:center">B<\/th>/);
  assert.match(html, /<td><code>x \| y<\/code><\/td><td style="text-align:center">2<\/td>/);
});

test('nested lists and a fenced block inside a list item', () => {
  const md = '1. One\n   ```sh\n   npm i\n   ```\n2. Two\n   - inner a\n   - inner b\n3. Three\n';
  const { html } = renderMarkdown(md);
  assert.equal(html.match(/<ol>/g).length, 1);
  assert.match(html, /<li>One\n<pre data-lang="sh"><code class="language-sh">.*npm i.*<\/code><\/pre><\/li>/s);
  assert.match(html, /<li>Two\n<ul><li>inner a<\/li><li>inner b<\/li><\/ul><\/li>/);
  assert.match(html, /<li>Three<\/li>/);
});

test('links are collected as written and rewritten by the callback', () => {
  const r = renderMarkdown('See [the guide](../a/b.md#x) and [out](https://example.com/).', { rewriteLink: (u) => (u.endsWith('.md#x') ? '../a/b.html#x' : u) });
  assert.deepEqual(r.links.map((l) => l.url), ['../a/b.md#x', 'https://example.com/']);
  assert.match(r.html, /<a href="\.\.\/a\/b\.html#x">the guide<\/a>/);
  assert.match(r.html, /<a href="https:\/\/example.com\/" rel="noopener">out<\/a>/);
});

test('a link the callback refuses becomes plain text', () => {
  assert.match(renderMarkdown('[src](../../crates/x.rs)', { rewriteLink: () => null }).html, /<span class="repo-file">src<\/span>/);
});

test('the example marker becomes a run link and the comment is not shown', () => {
  const r = renderMarkdown('<!-- example: examples/guides/x.html -->\n```html\n<div></div>\n```\n', { rewriteExample: () => '../x.html' });
  assert.match(r.html, /<a href="\.\.\/x\.html">Run this example<\/a>/);
  assert.deepEqual(r.examples, ['examples/guides/x.html']);
  assert.match(r.html, /&lt;div&gt;/);
});

test('links resolve to pages, copied files, repository files and missing files', () => {
  const root = mkdtempSync(path.join(tmpdir(), 'docs-site-test-'));
  try {
    const put = (f, text = '') => { mkdirSync(path.dirname(path.join(root, f)), { recursive: true }); writeFileSync(path.join(root, f), text); };
    put('docs/guides/00-start/a.md', '# A\n\n## Part\n');
    put('docs/guides/10-data/b.md', '# B\n');
    put('docs/reference/p.md', '# P\n');
    put('examples/first/index.html', '<html></html>');
    put('crates/x/lib.rs', '');
    const pages = parseAll(collectPages(root), root);
    const a = pages.find((p) => p.src.endsWith('00-start/a.md'));
    const r = (u) => resolveLink(a, u, pages, root);
    assert.equal(r('../10-data/b.md').href, '../10-data/b.html');
    assert.equal(r('../../reference/p.md#x').href, '../../reference/p.html#x');
    assert.equal(r('#part').kind, 'anchor');
    assert.equal(r('../../../examples/first/').href, '../../examples/first/index.html');
    assert.equal(r('../../../crates/x/lib.rs').kind, 'repo');
    assert.equal(r('nope.md').kind, 'missing');
    assert.equal(r('https://example.com').kind, 'external');
    assert.deepEqual(a.headings.map((h) => h.id), ['a', 'part']);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

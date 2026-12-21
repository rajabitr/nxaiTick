// A small Markdown converter for the documentation site. It covers what docs/guides and
// docs/reference use: headings, paragraphs, fenced code (also inside list items), pipe
// tables, nested bullet and numbered lists, inline code, bold, italics, links, and the
// `<!-- example: path -->` marker that check-guides.mjs reads. It is not CommonMark: block
// quotes, images, reference links and inline HTML are not supported, and raw HTML is escaped.
//
//   const { html, headings, links, title, summary, text } = renderMarkdown(source, { rewriteLink });
//
// `links` lists every link target as written (`{ url, text }`), so the link checker and the
// builder see the same links. `rewriteLink(url)` returns the href to write, or null to show
// the text without a link (a file of the repository that the site does not carry).

const run = (re, s) => re['exec'](s);

export function escapeHtml(s) {
  return s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');
}

/** GitHub-style heading anchor: lower case, punctuation removed, spaces to hyphens. */
export function slugify(text) {
  return text
    .toLowerCase()
    .replace(/[^\p{L}\p{N}\s_-]/gu, '')
    .trim()
    .replace(/\s/g, '-');
}

/** Plain text of an inline Markdown string (links to their text, no code ticks or emphasis). */
export function stripInline(s) {
  return s
    .replace(/\[([^\]]*)\]\([^)]*\)/g, '$1')
    .replace(/`+/g, '')
    .replace(/\*\*|__/g, '')
    .replace(/(^|[^\w])[*_]([^*_]+)[*_](?=$|[^\w])/g, '$1$2')
    .replace(/\\([\\`*_{}[\]()#+\-.!|<>])/g, '$1');
}

const ESCAPABLE = /\\([\\`*_{}[\]()#+\-.!|<>~])/g;

/** Inline Markdown to HTML. `ctx.links` collects link targets. */
export function renderInline(src, ctx = {}) {
  const stash = [];
  const keep = (html) => `\u0000${stash.push(html) - 1}\u0000`;
  let s = src;
  // Code spans first, so nothing inside them is touched.
  s = s.replace(/(`+)([\s\S]+?[^`])\1(?!`)/g, (_, _t, code) => keep(`<code>${escapeHtml(code.replace(/^ (.*) $/, '$1'))}</code>`));
  // Backslash escapes.
  s = s.replace(ESCAPABLE, (_, ch) => keep(escapeHtml(ch)));
  s = escapeHtml(s);
  // Links. The text may hold code spans (already stashed) but not another link.
  s = s.replace(/\[([^\]]*)\]\(((?:[^()\s]|\([^()]*\))*)(?:\s+&quot;([^&]*)&quot;)?\)/g, (_, text, url, title) => {
    const raw = url.replace(/&amp;/g, '&');
    ctx.links?.push({ url: raw, text: text.replace(/\u0000(\d+)\u0000/g, (_m, i) => stripInline(stash[+i].replace(/<[^>]+>/g, ''))) });
    const href = ctx.rewriteLink ? ctx.rewriteLink(raw) : raw;
    const t = title ? ` title="${title}"` : '';
    if (href === null) return keep(`<span class="repo-file"${t}>${text}</span>`);
    const external = /^[a-z][a-z0-9+.-]*:/i.test(href);
    const rel = external ? ' rel="noopener"' : '';
    return keep(`<a href="${escapeHtml(href)}"${t}${rel}>${text}</a>`);
  });
  s = s.replace(/\*\*([^*\s][^*]*?)\*\*/g, '<strong>$1</strong>');
  s = s.replace(/(^|[^\w*])\*([^*\s][^*]*?)\*(?![\w*])/g, '$1<em>$2</em>');
  s = s.replace(/(^|[^\w])_([^_\s][^_]*?)_(?![\w])/g, '$1<em>$2</em>');
  // The text of a link may itself contain stashed code; unwind until nothing is left.
  for (let i = 0; i < 4 && s.includes('\u0000'); i++) s = s.replace(/\u0000(\d+)\u0000/g, (_, n) => stash[+n]);
  return s;
}

const FENCE = /^(\s*)(`{3,}|~{3,})\s*([\w+-]*)\s*$/;
const FENCE_CLOSE = /^(\s*)(`{3,}|~{3,})\s*$/;
const LIST_ITEM = /^(\s*)([-*+]|\d{1,9}[.)])(\s+|$)/;
const HEADING = /^(#{1,6})\s+(.*?)\s*#*\s*$/;
const HR = /^\s{0,3}([-*_])(\s*\1){2,}\s*$/;
const TABLE_SEP = /^\s*\|?\s*:?-+:?\s*(\|\s*:?-+:?\s*)*\|?\s*$/;
const EXAMPLE = /^\s*<!--\s*example:\s*(\S+)\s*-->\s*$/;
const COMMENT = /^\s*<!--.*-->\s*$/;

function splitRow(line) {
  let s = line.trim();
  if (s.startsWith('|')) s = s.slice(1);
  if (s.endsWith('|') && !s.endsWith('\\|')) s = s.slice(0, -1);
  const cells = [];
  let cur = '';
  let inCode = 0;
  for (let i = 0; i < s.length; i++) {
    const c = s[i];
    if (c === '\\' && s[i + 1] === '|') { cur += '|'; i++; continue; }
    if (c === '`') {
      let n = 1;
      while (s[i + n] === '`') n++;
      if (!inCode) inCode = n; else if (inCode === n) inCode = 0;
      cur += s.slice(i, i + n);
      i += n - 1;
      continue;
    }
    if (c === '|') { cells.push(cur.trim()); cur = ''; continue; }
    cur += c;
  }
  cells.push(cur.trim());
  return cells;
}

function startsBlock(line) {
  return FENCE.test(line) || HEADING.test(line) || LIST_ITEM.test(line) || HR.test(line) || EXAMPLE.test(line) || /^\s*\|/.test(line);
}

function indentOf(line) {
  return run(/^ */, line)[0].length;
}

export function renderMarkdown(source, options = {}) {
  const ctx = { links: [], rewriteLink: options.rewriteLink };
  const headings = [];
  const used = new Map();
  const examples = [];
  let title = '';
  let summary = '';
  const textParts = [];

  const uniqueId = (text) => {
    const base = slugify(text) || 'section';
    const n = used.get(base) ?? 0;
    used.set(base, n + 1);
    return n === 0 ? base : `${base}-${n}`;
  };

  function blocks(lines, top) {
    const out = [];
    let i = 0;
    while (i < lines.length) {
      const line = lines[i];
      if (!line.trim()) { i++; continue; }
      let m;
      if ((m = run(EXAMPLE, line))) {
        examples.push(m[1]);
        const href = options.rewriteExample ? options.rewriteExample(m[1]) : m[1]; // null: not part of the site
        out.push(href ? `<p class="example-run"><a href="${escapeHtml(href)}">Run this example</a> <code>${escapeHtml(m[1])}</code></p>` : `<p class="example-run">Example file: <code>${escapeHtml(m[1])}</code></p>`);
        i++;
        continue;
      }
      if (COMMENT.test(line)) { i++; continue; }
      if ((m = run(FENCE, line))) {
        const [, indent, fence, lang] = m;
        const body = [];
        i++;
        while (i < lines.length) {
          const l = lines[i];
          const close = run(FENCE_CLOSE, l);
          if (close && close[2][0] === fence[0] && close[2].length >= fence.length) { i++; break; }
          body.push(l.startsWith(indent) ? l.slice(indent.length) : l.trimStart());
          i++;
        }
        const code = body.join('\n');
        textParts.push(code);
        const cls = lang ? ` class="language-${escapeHtml(lang)}"` : '';
        out.push(`<pre data-lang="${escapeHtml(lang)}"><code${cls}>${highlight(code, lang)}</code></pre>`);
        continue;
      }
      if ((m = run(HEADING, line))) {
        const level = m[1].length;
        const text = stripInline(m[2]);
        const id = uniqueId(text);
        if (top) {
          headings.push({ level, text, id });
          if (level === 1 && !title) title = text;
        }
        textParts.push(text);
        out.push(`<h${level} id="${id}">${renderInline(m[2], ctx)}<a class="anchor" href="#${id}" aria-label="Link to this section">#</a></h${level}>`);
        i++;
        continue;
      }
      if (HR.test(line) && !LIST_ITEM.test(line)) { out.push('<hr>'); i++; continue; }
      if (/^\s*\|/.test(line) && i + 1 < lines.length && TABLE_SEP.test(lines[i + 1]) && lines[i + 1].includes('-')) {
        const head = splitRow(line);
        const aligns = splitRow(lines[i + 1]).map((c) => (c.startsWith(':') && c.endsWith(':') ? 'center' : c.endsWith(':') ? 'right' : ''));
        i += 2;
        const rows = [];
        while (i < lines.length && /^\s*\|/.test(lines[i])) rows.push(splitRow(lines[i++]));
        const cell = (tag, c, k) => `<${tag}${aligns[k] ? ` style="text-align:${aligns[k]}"` : ''}>${renderInline(c, ctx)}</${tag}>`;
        textParts.push(head.join(' '), ...rows.map((r) => r.join(' ')));
        out.push(
          `<div class="table-wrap"><table><thead><tr>${head.map((c, k) => cell('th', c, k)).join('')}</tr></thead><tbody>` +
            rows.map((r) => `<tr>${head.map((_, k) => cell('td', r[k] ?? '', k)).join('')}</tr>`).join('') +
            '</tbody></table></div>',
        );
        continue;
      }
      if (run(LIST_ITEM, line)) {
        const res = list(lines, i);
        out.push(res.html);
        i = res.next;
        continue;
      }
      // Paragraph.
      const para = [line.trim()];
      i++;
      while (i < lines.length && lines[i].trim() && !startsBlock(lines[i]) && !COMMENT.test(lines[i])) para.push(lines[i++].trim());
      const text = para.join(' ');
      if (!summary && top && title) summary = stripInline(text);
      textParts.push(stripInline(text));
      out.push(`<p>${renderInline(text, ctx)}</p>`);
    }
    return out.join('\n');
  }

  function list(lines, start) {
    const first = run(LIST_ITEM, lines[start]);
    const ordered = /\d/.test(first[2]);
    const baseIndent = first[1].length;
    const startNum = ordered ? parseInt(first[2], 10) : 1;
    const items = [];
    let i = start;
    while (i < lines.length) {
      const m = run(LIST_ITEM, lines[i]);
      if (!m || m[1].length !== baseIndent || /\d/.test(m[2]) !== ordered) break;
      const contentIndent = m[1].length + m[2].length + Math.max(1, Math.min(m[3].length, 4));
      const body = [lines[i].slice(m[0].length)];
      i++;
      let blankSeen = false;
      while (i < lines.length) {
        const l = lines[i];
        if (!l.trim()) { blankSeen = true; body.push(''); i++; continue; }
        const ind = indentOf(l);
        if (ind >= contentIndent) {
          body.push(l.slice(contentIndent));
          blankSeen = false;
          i++;
          continue;
        }
        if (!blankSeen && ind > baseIndent && !startsBlock(l)) {
          body.push(l.trim());
          i++;
          continue;
        }
        if (!blankSeen && ind <= baseIndent && !startsBlock(l) && body[body.length - 1].trim()) {
          body.push(l.trim()); // lazy continuation of a paragraph
          i++;
          continue;
        }
        break;
      }
      while (body.length && !body[body.length - 1].trim()) body.pop();
      items.push(body);
      // A blank line between items, followed by another item of this list, keeps the list going.
      let j = i;
      while (j < lines.length && !lines[j].trim()) j++;
      if (j < lines.length) {
        const nm = run(LIST_ITEM, lines[j]);
        if (nm && nm[1].length === baseIndent && /\d/.test(nm[2]) === ordered) i = j;
      }
    }
    const tag = ordered ? 'ol' : 'ul';
    const attr = ordered && startNum !== 1 ? ` start="${startNum}"` : '';
    const lis = items.map((body) => {
      let inner = blocks(body, false);
      // A tight item is shown without its paragraph tags when the paragraph is the first block.
      if (inner.startsWith('<p>') && !/<p>/.test(inner.slice(3).replace(/^[\s\S]*?<\/p>/, ''))) inner = inner.replace(/^<p>([\s\S]*?)<\/p>/, '$1');
      return `<li>${inner}</li>`;
    });
    return { html: `<${tag}${attr}>${lis.join('')}</${tag}>`, next: i };
  }

  const lines = source.replace(/\r\n?/g, '\n').split('\n');
  const html = blocks(lines, true);
  return { html, headings, links: ctx.links, title, summary, examples, text: textParts.join(' ').replace(/\s+/g, ' ').trim() };
}

// ---- A very small syntax highlighter (unknown languages are left plain) ----

const KEYWORDS = {
  js: 'const let var function return if else for while of in new class import from export default await async try catch throw typeof instanceof true false null undefined switch case break continue this',
  rust: 'fn let mut pub use mod struct enum impl trait for in if else match return const static self Self true false as where loop while crate unsafe move ref',
  python: 'def class return if elif else for while in import from as with try except raise None True False lambda yield not and or is pass',
  go: 'func var const type struct interface package import return if else for range switch case default go defer nil true false map chan',
  kotlin: 'fun val var class object interface return if else for while when in import package null true false override private public',
  swift: 'func let var class struct enum protocol return if else for while in import switch case default nil true false guard self init',
  c: 'int char void unsigned const static struct typedef return if else for while sizeof enum uint8_t uint16_t uint32_t uint64_t size_t NULL',
  sh: 'cd export if then fi for do done echo',
};
const ALIAS = { javascript: 'js', mjs: 'js', jsx: 'js', ts: 'js', tsx: 'js', typescript: 'js', rs: 'rust', py: 'python', kt: 'kotlin', bash: 'sh', shell: 'sh' };

export function highlight(code, lang) {
  const l = ALIAS[lang] ?? lang;
  if (l === 'html') return highlightHtml(code);
  if (l === 'json') return highlightWith(code, null, /\/\/.*|\/\*[\s\S]*?\*\//y);
  const kw = KEYWORDS[l];
  if (!kw) return escapeHtml(code);
  const comment = l === 'python' || l === 'sh' ? /#.*/y : /\/\/.*|\/\*[\s\S]*?\*\//y;
  return highlightWith(code, new Set(kw.split(' ')), comment);
}

function highlightWith(code, keywords, commentRe) {
  const tok = /("(?:[^"\\\n]|\\.)*"|'(?:[^'\\\n]|\\.)*'|`(?:[^`\\]|\\[\s\S])*`)|(\b\d[\d_.]*(?:e[+-]?\d+)?\b)|([A-Za-z_$][\w$]*)/y;
  let out = '';
  let i = 0;
  while (i < code.length) {
    commentRe.lastIndex = i;
    let m = run(commentRe, code);
    if (m) { out += `<span class="tk-c">${escapeHtml(m[0])}</span>`; i += m[0].length; continue; }
    tok.lastIndex = i;
    m = run(tok, code);
    if (m) {
      if (m[1]) out += `<span class="tk-s">${escapeHtml(m[1])}</span>`;
      else if (m[2]) out += `<span class="tk-n">${m[2]}</span>`;
      else out += keywords && keywords.has(m[3]) ? `<span class="tk-k">${m[3]}</span>` : escapeHtml(m[3]);
      i += m[0].length;
      continue;
    }
    out += escapeHtml(code[i]);
    i++;
  }
  return out;
}

function highlightHtml(code) {
  // Tags, attribute strings and comments; script bodies get the JavaScript treatment.
  let out = '';
  let i = 0;
  const tagRe = /<!--[\s\S]*?-->|<\/?[A-Za-z][^>]*>/g;
  while (i < code.length) {
    tagRe.lastIndex = i;
    const m = run(tagRe, code);
    if (!m) { out += escapeHtml(code.slice(i)); break; }
    out += escapeHtml(code.slice(i, m.index));
    const t = m[0];
    i = m.index + t.length;
    if (t.startsWith('<!--')) { out += `<span class="tk-c">${escapeHtml(t)}</span>`; continue; }
    out += `<span class="tk-t">${escapeHtml(t).replace(/(&quot;[^&]*?&quot;)/g, '<span class="tk-s">$1</span>')}</span>`;
    if (/^<script\b/i.test(t) && !/\/>$/.test(t)) {
      const end = code.indexOf('</script>', i);
      const bodyEnd = end < 0 ? code.length : end;
      out += highlight(code.slice(i, bodyEnd), 'js');
      i = bodyEnd;
    }
  }
  return out;
}

import { test } from 'node:test';
import assert from 'node:assert/strict';
import { mkdir, mkdtemp, readFile, readdir, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { checkGuides, declaredNames } from './check-guides.mjs';

const GOOD_PAGE = `<div id="chart" style="height: 300px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  const wasm = await (await fetch('../../packages/tick/dist/nxt.wasm')).arrayBuffer();
  const chart = await createChart(document.getElementById('chart'), { wasm });
  chart.setData([
    { time: 60_000, open: 10, high: 12, low: 9, close: 11 },
    { time: 120_000, open: 11, high: 13, low: 10, close: 12 },
  ]);
</script>
`;

const block = (file, content, lang = 'html') => `<!-- example: examples/guides/${file} -->\n\`\`\`${lang}\n${content}\`\`\`\n`;
const guide = (...parts) => `# A guide\n\n## Example\n\n${parts.join('\n')}\n## Related\n`;

/** A temporary repository with these files, checked against the real built package. */
async function scenario(t, files, options = {}) {
  const root = await mkdtemp(path.join(tmpdir(), 'check-guides-test-'));
  t.after(() => rm(root, { recursive: true, force: true }));
  for (const [name, content] of Object.entries(files)) {
    await mkdir(path.dirname(path.join(root, name)), { recursive: true });
    await writeFile(path.join(root, name), content);
  }
  return { root, result: await checkGuides({ root, ...options }) };
}

const messages = (result) => result.errors.join('\n');

test('a guide that includes a page that draws a chart passes, and the page is run', async (t) => {
  const { result } = await scenario(t, {
    'docs/guides/00-start/a.md': guide(block('a.html', GOOD_PAGE)),
    'examples/guides/a.html': GOOD_PAGE,
  });
  assert.deepEqual(result.errors, []);
  assert.deepEqual(result.ran, ['examples/guides/a.html']);
});

test('a guide without an example marker fails', async (t) => {
  const { result } = await scenario(t, { 'docs/guides/00-start/a.md': '# A guide\n\nNo example.\n' });
  assert.match(messages(result), /a\.md: has no example marker/);
});

test('guides under 99-internals are not checked', async (t) => {
  const { result } = await scenario(t, { 'docs/guides/99-internals/a.md': '# Internals\n' });
  assert.deepEqual(result.errors, []);
  assert.deepEqual(result.guides, []);
});

test('a marker that is not followed by a code block fails', async (t) => {
  const { result } = await scenario(t, {
    'docs/guides/00-start/a.md': '# G\n\n<!-- example: examples/guides/a.html -->\n\nText.\n',
    'examples/guides/a.html': GOOD_PAGE,
  });
  assert.match(messages(result), /not followed by a fenced code block/);
});

test('a block that differs from its file fails, and --write repairs it', async (t) => {
  const { root, result } = await scenario(t, {
    'docs/guides/00-start/a.md': guide(block('a.html', GOOD_PAGE.replace('300px', '999px'))),
    'examples/guides/a.html': GOOD_PAGE,
  });
  assert.match(messages(result), /differs from examples\/guides\/a\.html/);
  const written = await checkGuides({ root, write: true });
  assert.deepEqual(written.errors, []);
  assert.match(await readFile(path.join(root, 'docs/guides/00-start/a.md'), 'utf8'), /height: 300px/);
  assert.deepEqual((await checkGuides({ root })).errors, []);
});

test('the final newline of a block does not matter', async (t) => {
  const { result } = await scenario(t, {
    'docs/guides/00-start/a.md': guide(block('a.html', GOOD_PAGE + '\n\n')),
    'examples/guides/a.html': GOOD_PAGE,
  });
  assert.deepEqual(result.errors, []);
});

test('a marker for a file that does not exist fails', async (t) => {
  const { result } = await scenario(t, { 'docs/guides/00-start/a.md': guide(block('nope.html', 'x\n')) });
  assert.match(messages(result), /examples\/guides\/nope\.html does not exist/);
});

test('a first example of more than 15 lines fails; 15 lines pass', async (t) => {
  const lines = (n) => Array.from({ length: n }, (_, i) => `// line ${i}`).join('\n') + '\n';
  const long = await scenario(t, {
    'docs/guides/00-start/a.md': guide(block('long.js', lines(16), 'js')),
    'examples/guides/long.js': lines(16),
  });
  assert.match(messages(long.result), /is 16 lines, more than 15/);
  const ok = await scenario(t, {
    'docs/guides/00-start/a.md': guide(block('ok.js', lines(15), 'js')),
    'examples/guides/ok.js': lines(15),
  });
  assert.deepEqual(ok.result.errors, []);
});

test('only the first example is limited to 15 lines', async (t) => {
  const lines = (n) => Array.from({ length: n }, (_, i) => `// ${i}`).join('\n') + '\n';
  const { result } = await scenario(t, {
    'docs/guides/00-start/a.md': guide(block('a.html', GOOD_PAGE), block('big.js', lines(40), 'js')),
    'examples/guides/a.html': GOOD_PAGE,
    'examples/guides/big.js': lines(40),
  });
  assert.deepEqual(result.errors, []);
});

test('an example that no guide includes fails', async (t) => {
  const { result } = await scenario(t, {
    'docs/guides/00-start/a.md': guide(block('a.html', GOOD_PAGE)),
    'examples/guides/a.html': GOOD_PAGE,
    'examples/guides/orphan.html': GOOD_PAGE,
  });
  assert.match(messages(result), /orphan\.html: is not included by any guide/);
});

test('a page whose script throws fails', async (t) => {
  const page = GOOD_PAGE.replace('chart.setData([', "throw new Error('boom');\n  chart.setData([");
  const { result } = await scenario(t, {
    'docs/guides/00-start/a.md': guide(block('a.html', page)),
    'examples/guides/a.html': page,
  });
  assert.match(messages(result), /the page's script threw: boom/);
});

test('a page that never gives the chart data fails', async (t) => {
  const page = GOOD_PAGE.replace(/chart\.setData\(\[[\s\S]*?\]\);/, '');
  const { result } = await scenario(t, {
    'docs/guides/00-start/a.md': guide(block('a.html', page)),
    'examples/guides/a.html': page,
  });
  assert.match(messages(result), /painted no axis numbers/);
});

test('a page that rejects the data fails (the error surfaces)', async (t) => {
  const page = GOOD_PAGE.replace('time: 120_000', 'time: 60_000');
  const { result } = await scenario(t, {
    'docs/guides/00-start/a.md': guide(block('a.html', page)),
    'examples/guides/a.html': page,
  });
  assert.match(messages(result), /not after the time of bar 0/);
});

test('a page with no module script, or two, fails', async (t) => {
  const none = await scenario(t, {
    'docs/guides/00-start/a.md': guide(block('a.html', '<p>hi</p>\n')),
    'examples/guides/a.html': '<p>hi</p>\n',
  });
  assert.match(messages(none.result), /has 0 <script type="module"> elements, not 1/);
  const two = GOOD_PAGE + GOOD_PAGE;
  const twice = await scenario(t, {
    'docs/guides/00-start/a.md': guide(block('a.html', two)),
    'examples/guides/a.html': two,
  });
  assert.match(messages(twice.result), /has 2 <script type="module"> elements, not 1/);
});

test('a page that imports a package the checker cannot resolve fails', async (t) => {
  const page = GOOD_PAGE.replace("'../../packages/tick/dist/index.js'", "'left-pad'");
  const { result } = await scenario(t, {
    'docs/guides/00-start/a.md': guide(block('a.html', page)),
    'examples/guides/a.html': page,
  });
  assert.match(messages(result), /imports 'left-pad'/);
});

test('a page may import @nxai/tick by name', async (t) => {
  const page = GOOD_PAGE.replace("'../../packages/tick/dist/index.js'", "'@nxai/tick'");
  const { result } = await scenario(t, {
    'docs/guides/00-start/a.md': guide(block('a.html', page)),
    'examples/guides/a.html': page,
  });
  assert.deepEqual(result.errors, []);
});

test('a page may build UI with the DOM: mountReplayBar from @nxai/tick/replay runs', async (t) => {
  const page = GOOD_PAGE.replace("'../../packages/tick/dist/index.js';", `'@nxai/tick';
  import { mountReplayBar } from '@nxai/tick/replay';`)
    .replace('<div id="chart" style="height: 300px"></div>', '<div id="chart" style="height: 300px"></div>\n<div id="bar"></div>')
    .replace('  ]);\n</script>', `  ]);
  const bar = mountReplayBar(document.getElementById('bar'), chart, { subInterval: '1m' });
  if (bar.element.getAttribute('role') !== 'toolbar' || !bar.element.parent) throw new Error('not mounted');
</script>`);
  // Second in its guide, so that the limit of 15 lines for a first example does not apply.
  const { result } = await scenario(t, {
    'docs/guides/00-start/a.md': guide(block('a.html', GOOD_PAGE), block('b.html', page)),
    'examples/guides/a.html': GOOD_PAGE,
    'examples/guides/b.html': page,
  });
  assert.deepEqual(result.errors, []);
  assert.deepEqual(result.ran, ['examples/guides/a.html', 'examples/guides/b.html']);
});

test('an entry the package does not export is not resolved', async (t) => {
  const page = GOOD_PAGE.replace("'../../packages/tick/dist/index.js';", "'@nxai/tick';\n  import '@nxai/tick/nothing';");
  const { result } = await scenario(t, {
    'docs/guides/00-start/a.md': guide(block('a.html', page)),
    'examples/guides/a.html': page,
  });
  assert.match(messages(result), /imports '@nxai\/tick\/nothing', which the checker cannot resolve/);
});

const UI_PAGE = `<div id="t" style="height: 300px"></div>
<script type="module">
  import { mountTerminal } from '@nxai/tick-ui';
  const wasm = await (await fetch('../../packages/tick/dist/nxt.wasm')).arrayBuffer();
  mountTerminal(document.getElementById('t'), { wasm, data: [
    { time: 60_000, open: 10, high: 12, low: 9, close: 11 },
    { time: 120_000, open: 11, high: 13, low: 10, close: 12 },
  ] });
</script>
`;

test('a page may import @nxai/tick-ui: mountTerminal runs on the fake DOM and its charts paint', async (t) => {
  const { result } = await scenario(t, {
    'docs/guides/00-start/a.md': guide(block('a.html', UI_PAGE)),
    'examples/guides/a.html': UI_PAGE,
  });
  assert.deepEqual(result.errors, []);
  assert.deepEqual(result.ran, ['examples/guides/a.html']);
});

test('@nxai/tick-ui/<entry> resolves through the package exports; a page of it that makes no chart passes', async (t) => {
  const page = `<div id="t"></div>
<script type="module">
  import { icon } from '@nxai/tick-ui';
  import { NxtToolbar } from '@nxai/tick-ui/toolbar';
  if (typeof icon !== 'function' || typeof NxtToolbar !== 'function') throw new Error('not resolved');
</script>
`;
  const { result } = await scenario(t, {
    'docs/guides/00-start/a.md': guide(block('a.html', page)),
    'examples/guides/a.html': page,
  });
  assert.deepEqual(result.errors, []);
});

test('a @nxai/tick-ui entry the package does not export is not resolved', async (t) => {
  const page = UI_PAGE.replace("'@nxai/tick-ui';", "'@nxai/tick-ui';\n  import '@nxai/tick-ui/nothing';");
  const { result } = await scenario(t, {
    'docs/guides/00-start/a.md': guide(block('a.html', page)),
    'examples/guides/a.html': page,
  });
  assert.match(messages(result), /imports '@nxai\/tick-ui\/nothing', which the checker cannot resolve/);
});

test('a UI page that throws fails', async (t) => {
  const page = UI_PAGE.replace('mountTerminal(document', 'mountTerminal(null, { wasm }); mountTerminal(document');
  const { result } = await scenario(t, {
    'docs/guides/00-start/a.md': guide(block('a.html', page)),
    'examples/guides/a.html': page,
  });
  assert.match(messages(result), /the page's script threw/);
});

test('a relative link to a file that does not exist fails; one that exists passes', async (t) => {
  const { result } = await scenario(t, {
    'docs/guides/00-start/a.md': guide(block('a.html', GOOD_PAGE)) + '[ok](b.md) [web](https://example.com) [top](#x) [bad](missing.md#part)\n',
    'docs/guides/00-start/b.md': guide(block('a.html', GOOD_PAGE)),
    'examples/guides/a.html': GOOD_PAGE,
  });
  assert.match(messages(result), /the link missing\.md#part does not exist/);
  assert.doesNotMatch(messages(result), /b\.md does not exist/);
  assert.equal(result.errors.length, 1);
});

test('links inside code blocks are not checked', async (t) => {
  const { result } = await scenario(t, {
    'docs/guides/00-start/a.md': guide(block('a.html', GOOD_PAGE)) + '```md\n[x](nothing.md)\n```\n',
    'examples/guides/a.html': GOOD_PAGE,
  });
  assert.deepEqual(result.errors, []);
});

const GOOD_JSX = `import { createChart } from '@nxai/tick';
export const f = async (el, wasm) => {
  const chart = await createChart(el, { wasm });
  chart.setData([]);
  chart.destroy();
};
`;

test('a jsx example is name-checked, not run', async (t) => {
  const { result } = await scenario(t, {
    'docs/guides/00-start/a.md': guide(block('a.jsx', GOOD_JSX, 'jsx')),
    'examples/guides/a.jsx': GOOD_JSX,
  });
  assert.deepEqual(result.errors, []);
  assert.deepEqual(result.nameChecked, ['examples/guides/a.jsx']);
  assert.deepEqual(result.ran, []);
});

test('a jsx example that imports a name that is not exported fails', async (t) => {
  const jsx = GOOD_JSX.replace('{ createChart }', '{ createChart, makeChart, type Chart }');
  const { result } = await scenario(t, {
    'docs/guides/00-start/a.md': guide(block('a.jsx', jsx, 'jsx')),
    'examples/guides/a.jsx': jsx,
  });
  assert.match(messages(result), /imports 'makeChart' from '@nxai\/tick', which is not an export/);
  assert.doesNotMatch(messages(result), /'Chart'/);
});

test('a jsx example that calls a method a chart does not have fails', async (t) => {
  const jsx = GOOD_JSX.replace('chart.destroy()', 'chart.goToDate(1)');
  const { result } = await scenario(t, {
    'docs/guides/00-start/a.md': guide(block('a.jsx', jsx, 'jsx')),
    'examples/guides/a.jsx': jsx,
  });
  assert.match(messages(result), /chart\.goToDate\(\), which is not a method of a chart/);
});

test('names imported from @nxai/tick-react and @nxai/tick-react-native are checked against their declarations', async (t) => {
  const jsx = `import { NxaiChart, useNxaiChart, type IndicatorSpec } from '@nxai/tick-react';
import { NxaiChartView, makeView } from '@nxai/tick-react-native';
export const A = () => <NxaiChart />;
`;
  const { result } = await scenario(t, {
    'docs/guides/00-start/a.md': guide(block('a.jsx', jsx, 'jsx')),
    'examples/guides/a.jsx': jsx,
  });
  assert.deepEqual(result.errors, ["examples/guides/a.jsx: imports 'makeView' from '@nxai/tick-react-native', which is not an export"]);
});

test('declaredNames reads the exports of a declaration file', () => {
  const names = declaredNames(`export { a, type B, c as d } from './x.js';
export type { E } from './y.js';
export declare const F: number;
export declare function g(): void;
export interface H {}
export type I = string;
declare const hidden: number;`);
  assert.deepEqual([...names].sort(), ['B', 'E', 'F', 'H', 'I', 'a', 'd', 'g']);
});

test('a missing build fails with a hint instead of a crash', async (t) => {
  const { result } = await scenario(
    t,
    {
      'docs/guides/00-start/a.md': guide(block('a.html', GOOD_PAGE)),
      'examples/guides/a.html': GOOD_PAGE,
    },
    { distDir: path.join(tmpdir(), 'no-such-dist') },
  );
  assert.match(messages(result), /is missing\. Run: pnpm --filter @nxai\/tick build/);
});

test('running a page leaves no temporary files and no globals behind', async (t) => {
  const before = (await readdir(tmpdir())).filter((name) => name.startsWith('check-guides-'));
  const hadDocument = 'document' in globalThis;
  const hadFetch = Object.getOwnPropertyDescriptor(globalThis, 'fetch');
  await scenario(t, {
    'docs/guides/00-start/a.md': guide(block('a.html', GOOD_PAGE)),
    'examples/guides/a.html': GOOD_PAGE,
  });
  const after = (await readdir(tmpdir())).filter((name) => name.startsWith('check-guides-') && !name.startsWith('check-guides-test-'));
  assert.deepEqual(after, before.filter((name) => !name.startsWith('check-guides-test-')));
  assert.equal('document' in globalThis, hadDocument);
  assert.deepEqual(Object.getOwnPropertyDescriptor(globalThis, 'fetch'), hadFetch);
});

test('charts a page created are destroyed before the fake browser goes, so late work does not crash', async (t) => {
  // The first frame with numbers ends the check; this page asks for more frames after it.
  const page = GOOD_PAGE.replace(
    '</script>',
    `  globalThis.lateChart = chart;
  setTimeout(() => { chart.fit(); chart.redraw(); }, 40);
</script>`,
  );
  const { result } = await scenario(t, {
    'docs/guides/00-start/a.md': guide(block('a.html', page)),
    'examples/guides/a.html': page,
  });
  assert.deepEqual(result.errors, []);
  const late = globalThis.lateChart;
  delete globalThis.lateChart;
  await new Promise((resolve) => setTimeout(resolve, 80));
  // Destroyed: calls do nothing instead of asking a missing browser for frames.
  late.setData([{ time: 60_000, open: 1, high: 1, low: 1, close: 1 }]);
  late.redraw();
  if (typeof globalThis.requestAnimationFrame === 'function') assert.equal(globalThis.requestAnimationFrame(() => assert.fail('ran')), 0);
});

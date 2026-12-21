// <NxaiChart> and useNxaiChart on the real web host and the real core, in the fake browser of
// packages/tick/test/helpers.mjs, rendered with react-test-renderer (whose createNodeMock hands
// the fake container to the component's ref) and react-dom/server.

import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { StrictMode, act, createElement as h, createRef } from 'react';
import { renderToString } from 'react-dom/server';
import TestRenderer from 'react-test-renderer';
import { NxaiChart, useNxaiChart } from '../dist/index.js';
import { LAYER_COUNT } from '@nxai/tick';
import { fakeBrowser } from '../../tick/test/helpers.mjs';
import { bars } from './fake-chart.mjs';

globalThis.IS_REACT_ACT_ENVIRONMENT = true;
const wasm = await readFile(new URL('../../tick/dist/nxt.wasm', import.meta.url));
const options = { wasm };

function browser(t) {
  const fake = fakeBrowser();
  t.after(() => fake.restore());
  return fake;
}

/**
 * Renders `element` with the fake container as the host node. With `strict`, the root is in
 * strict mode: react-test-renderer runs effects twice only then, even inside <StrictMode>.
 */
async function render(fake, element, strict = false, node = () => fake.container) {
  let renderer;
  // react-test-renderer still works with React 19 but says on each create that it is deprecated.
  const error = console.error;
  console.error = (...args) => {
    if (!String(args[0]).startsWith('react-test-renderer is deprecated')) error(...args);
  };
  try {
    await act(async () => {
      renderer = TestRenderer.create(element, { createNodeMock: node, unstable_isStrictMode: strict });
    });
  } finally {
    console.error = error;
  }
  return renderer;
}

const settle = () => act(() => new Promise((resolve) => setTimeout(resolve, 20)));

/** The closes the next frame draws: display refreshes are let through until the answer comes. */
async function closes(fake, chart) {
  let done = false;
  const answer = chart.values().finally(() => (done = true));
  for (let i = 0; i < 50 && !done; i++) {
    fake.refresh();
    await new Promise((resolve) => setTimeout(resolve, 1));
  }
  return (await answer)[3];
}

/** Wraps the chart's methods so that later calls are recorded as `[name, ...args]`. */
function spy(chart) {
  const calls = [];
  for (const name of ['setData', 'setSymbol', 'setInterval', 'setTimeZone', 'setFeed', 'setTheme', 'setType', 'setStyle', 'addIndicator']) {
    const original = chart[name];
    chart[name] = (...args) => {
      calls.push([name, ...args]);
      return original.apply(chart, args);
    };
  }
  return calls;
}

test('server rendering gives the empty container and creates nothing', () => {
  assert.equal(typeof document, 'undefined');
  const html = renderToString(h(NxaiChart, { className: 'chart', style: { height: 300 }, data: bars(5), theme: 'light' }));
  assert.equal(html, '<div class="chart" style="height:300px"></div>');
});

test('mounting creates one chart, gives it to the ref and to onReady, and paints the data', async (t) => {
  const fake = browser(t);
  const ref = createRef();
  const ready = [];
  await render(fake, h(NxaiChart, { ref, options, data: bars(50), onReady: (c) => ready.push(c) }));
  await act(() => ref.current.ready);
  await settle();
  assert.equal(fake.container.children.length, 1, 'one chart element in the container');
  assert.equal(typeof ref.current.setData, 'function');
  assert.deepEqual(ready, [ref.current]);
  const close = await closes(fake, ref.current);
  assert.equal(close.length, 50);
});

test('StrictMode: one chart is made and stays', async (t) => {
  const fake = browser(t);
  const ref = createRef();
  const ready = [];
  await render(fake, h(StrictMode, null, h(NxaiChart, { ref, options, data: bars(20), onReady: (c) => ready.push(c) })), true);
  await act(() => ref.current.ready);
  await settle();
  assert.equal(fake.container.children.length, 1);
  assert.deepEqual(ready, [ref.current], 'onReady only for the chart that stays');
  // The chart is made by an effect that depends on the element. The ref sets the element after
  // the mount effects that strict mode runs twice, so even strict mode makes only one chart.
  assert.equal(fake.canvases.length, LAYER_COUNT, 'one chart was made');
  const close = await closes(fake, ref.current);
  assert.equal(close.length, 20);
});

test('unmount destroys the chart and removes its element and handlers', async (t) => {
  const fake = browser(t);
  const ref = createRef();
  const ranges = [];
  const renderer = await render(fake, h(NxaiChart, { ref, options, data: bars(30), onRange: (r) => ranges.push(r) }));
  const chart = ref.current;
  await act(() => chart.ready);
  await settle();
  assert.ok(ranges.length > 0, 'range events while mounted');
  await act(async () => renderer.unmount());
  assert.equal(fake.container.children.length, 0);
  assert.equal(ref.current, null);
  assert.ok(fake.observers.every((observer) => observer.disconnected), 'resize observers disconnected');
  const before = ranges.length;
  chart.setData(bars(40));
  fake.refresh();
  assert.equal(ranges.length, before, 'a destroyed chart reports nothing');
});

test('re-rendering sends only the props that changed', async (t) => {
  const fake = browser(t);
  const ref = createRef();
  const data = bars(60);
  const props = { ref, options, data, theme: 'dark', indicators: [{ id: 'ema', name: 'ema', params: { length: 10 } }] };
  const renderer = await render(fake, h(NxaiChart, props));
  await act(() => ref.current.ready);
  const calls = spy(ref.current);
  await act(async () => renderer.update(h(NxaiChart, { ...props, indicators: [{ id: 'ema', name: 'ema', params: { length: 10 } }] })));
  assert.deepEqual(calls, [], 'equal props: no call');
  await act(async () => renderer.update(h(NxaiChart, { ...props, theme: 'light', type: 'line' })));
  assert.deepEqual(calls.splice(0), [
    ['setTheme', 'light'],
    ['setType', 'line'],
  ]);
  await act(async () => renderer.update(h(NxaiChart, { ...props, theme: 'light', type: 'line', interval: '5m' })));
  assert.deepEqual(calls.splice(0), [['setInterval', '5m']]);
  await settle();
  const close = await closes(fake, ref.current);
  assert.equal(close.length, 12, '60 one-minute bars shown as 12 five-minute bars');
  assert.equal(fake.container.children.length, 1, 'still the same single chart');
});

test('a new element destroys the chart and makes another in it', async (t) => {
  const fake = browser(t);
  const second = document.createElement('div');
  const made = [];
  function Swap({ k }) {
    const { ref, chart } = useNxaiChart({ options, data: bars(10), onReady: (c) => made.push(c) });
    return h('div', { key: k, ref, 'data-k': k, 'data-chart': chart ? 'yes' : 'no' });
  }
  const node = (element) => (element.props['data-k'] === 'a' ? fake.container : second);
  const renderer = await render(fake, h(Swap, { k: 'a' }), false, node);
  await settle();
  await act(async () => renderer.update(h(Swap, { k: 'b' })));
  await settle();
  assert.equal(fake.canvases.length, 2 * LAYER_COUNT, 'two charts were made');
  assert.equal(fake.container.children.length, 0, 'the first was destroyed');
  assert.equal(second.children.length, 1, 'the second is in the new element');
  assert.equal(made.length, 2);
  assert.equal(renderer.toJSON().props['data-chart'], 'yes');
});

test('useNxaiChart puts the chart in an element of your own', async (t) => {
  const fake = browser(t);
  let seen;
  function Custom() {
    const { ref, chart } = useNxaiChart({ options, data: bars(10) });
    seen = chart;
    return h('section', { ref, style: { height: 200 } });
  }
  const renderer = await render(fake, h(Custom));
  assert.ok(seen && typeof seen.fit === 'function', 'the hook returns the chart after its effect');
  await act(() => seen.ready);
  assert.equal(fake.container.children.length, 1);
  await act(async () => renderer.unmount());
  assert.equal(fake.container.children.length, 0);
});

test('a chart that cannot be created reports to onError and renders the container', async (t) => {
  const fake = browser(t);
  const errors = [];
  await render(fake, h(NxaiChart, { options: { ...options, initialBars: -1 }, onError: (e) => errors.push(e.message) }));
  assert.match(errors[0], /initialBars/);
  assert.equal(fake.container.children.length, 0);
});

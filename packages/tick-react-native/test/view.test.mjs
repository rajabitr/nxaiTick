// <NxaiChartView> with a stand-in for react-native-webview's WebView. The stand-in reads the
// batch out of each script the view injects, hands it to the page side of the bridge (which
// runs the real web host in a fake browser), and passes the page's batches to onMessage.

import { test } from 'node:test';
import assert from 'node:assert/strict';
import { act, createElement as h, createRef, forwardRef, useImperativeHandle } from 'react';
import TestRenderer from 'react-test-renderer';
import { createChart } from '@nxai/tick';
import { createNxaiChartView, startPage } from '../dist/bridge.js';
import { bars, browser, settled, until, wasm } from './harness.mjs';

globalThis.IS_REACT_ACT_ENVIRONMENT = true;

const PREFIX = 'window.__nxaiTick&&window.__nxaiTick.receive(';
const SUFFIX = ');true;';

/** The batch in a script the view injects. Fails for a script of another shape. */
function batchOf(script) {
  assert.ok(script.startsWith(PREFIX) && script.endsWith(SUFFIX), `an injected script of the expected shape: ${script.slice(0, 60)}`);
  return JSON.parse(script.slice(PREFIX.length, -SUFFIX.length));
}

/** A WebView stand-in and the page it shows. `load()` loads the page again, as after a crash. */
function fakeWebView(fake) {
  const view = { props: undefined, injected: [], page: undefined };
  view.load = () => {
    view.page?.destroy();
    for (const child of [...fake.container.children]) child.remove();
    view.page = startPage({
      createChart,
      container: fake.container,
      wasm,
      post: (json) => setTimeout(() => view.props?.onMessage({ nativeEvent: { data: json } }), 0),
    });
  };
  view.Component = forwardRef(function WebView(props, ref) {
    view.props = props;
    useImperativeHandle(ref, () => ({
      injectJavaScript(script) {
        view.injected.push(script);
        const page = view.page;
        const json = batchOf(script);
        setTimeout(() => page.receive(json), 0);
      },
    }));
    return h('webview', { html: props.source.html.length });
  });
  return view;
}

/** The messages of the injected batches: the path of a call, the type of anything else. */
const sentPaths = (view) => view.injected.flatMap((script) => JSON.parse(batchOf(script)).m.map((m) => (m.t === 'call' ? m.path : m.t)));

async function render(element, strict = false) {
  let renderer;
  const error = console.error;
  console.error = (...args) => {
    if (!String(args[0]).startsWith('react-test-renderer is deprecated')) error(...args);
  };
  try {
    await act(async () => {
      renderer = TestRenderer.create(element, { unstable_isStrictMode: strict });
    });
  } finally {
    console.error = error;
  }
  return renderer;
}

test('the view renders a WebView with the page and drives its chart with the props', async (t) => {
  const fake = browser(t);
  const view = fakeWebView(fake);
  const View = createNxaiChartView(view.Component, '<html>page</html>');
  const ref = createRef();
  const ready = [];
  const props = { ref, data: bars(80), theme: 'light', indicators: [{ id: 'ema', name: 'ema', params: { length: 5 } }], onReady: (c) => ready.push(c) };
  view.load();
  const renderer = await render(h(View, props));
  assert.equal(view.props.source.html, '<html>page</html>');
  assert.equal(typeof view.props.onMessage, 'function');
  await act(() => settled(fake, ref.current.ready));
  await act(() => until(fake, () => ready.length === 1));
  assert.deepEqual(ready, [ref.current]);
  assert.equal(fake.container.children.length, 1, 'the page made one chart');
  assert.deepEqual(sentPaths(view), ['create', 'setData', 'addIndicator']);
  assert.equal(view.injected.length, 1, 'one batch');
  const [, , , close] = await act(() => settled(fake, ref.current.values()));
  assert.equal(close.length, 80);

  // A change of one prop: one call.
  view.injected.length = 0;
  await act(async () => renderer.update(h(View, { ...props, theme: 'dark' })));
  await act(() => until(fake, () => view.injected.length > 0));
  assert.deepEqual(sentPaths(view), ['setTheme']);

  // Unmount: the page goes away with the WebView. Nothing more is injected, and the remote
  // chart refuses further calls.
  const chart = ref.current;
  view.injected.length = 0;
  await act(async () => renderer.unmount());
  await new Promise((resolve) => setTimeout(resolve, 5));
  assert.deepEqual(sentPaths(view), []);
  assert.equal(ref.current, null);
  await assert.rejects(chart.values(), /destroyed/);
});

test('a page loaded again gets a new chart with the current props', async (t) => {
  const fake = browser(t);
  const view = fakeWebView(fake);
  const View = createNxaiChartView(view.Component, '<html></html>');
  const ref = createRef();
  view.load();
  await render(h(View, { ref, data: bars(30), type: 'line' }));
  await act(() => settled(fake, ref.current.ready));
  const first = ref.current;
  view.injected.length = 0;
  view.load();
  // The new page says hello; the view answers with a new chart. React state updates wait for act.
  await until(fake, () => view.injected.length > 0);
  await act(async () => {});
  assert.notEqual(ref.current, first);
  await act(() => settled(fake, ref.current.ready));
  assert.deepEqual(sentPaths(view), ['create', 'setData', 'setType']);
  assert.equal(fake.container.children.length, 1);
  const [, , , close] = await act(() => settled(fake, ref.current.values()));
  assert.equal(close.length, 30);
});

test('strict mode: the first remote chart is dropped before the page hears of it', async (t) => {
  const fake = browser(t);
  const view = fakeWebView(fake);
  const View = createNxaiChartView(view.Component, '<html></html>');
  const ref = createRef();
  view.load();
  const renderer = await render(h(View, { ref, data: bars(20) }), true);
  await act(() => settled(fake, ref.current.ready));
  assert.deepEqual(sentPaths(view), ['create', 'setData'], 'one create: the first chart sent nothing');
  assert.equal(fake.container.children.length, 1);
  await act(async () => renderer.unmount());
});

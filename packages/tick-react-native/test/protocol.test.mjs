import { test } from 'node:test';
import assert from 'node:assert/strict';
import { PROTOCOL_VERSION, RemoteChart, decodeBatch, encodeBatch, toError } from '../dist/bridge.js';

test('a batch carries the version and the messages', () => {
  const json = encodeBatch([{ t: 'call', path: 'fit', args: [] }]);
  assert.equal(json, `{"nxt":${PROTOCOL_VERSION},"m":[{"t":"call","path":"fit","args":[]}]}`);
  assert.deepEqual(decodeBatch(json), { version: PROTOCOL_VERSION, messages: [{ t: 'call', path: 'fit', args: [] }] });
});

test('values JSON cannot carry are wrapped and unwrapped', () => {
  const error = Object.assign(new Error('bad interval'), { code: 4, source: 2 });
  const json = encodeBatch([
    {
      values: [NaN, Infinity, -Infinity, 1.5],
      columns: new Float64Array([1, NaN]),
      since: new Date(1_700_000_000_000),
      error,
    },
  ]);
  assert.match(json, /\{"\$n":"NaN"\}/);
  const [message] = decodeBatch(json).messages;
  assert.deepEqual(message.values, [NaN, Infinity, -Infinity, 1.5]);
  assert.deepEqual(message.columns, [1, NaN]);
  assert.equal(message.since, 1_700_000_000_000);
  assert.ok(message.error instanceof Error);
  assert.equal(message.error.message, 'bad interval');
  assert.equal(message.error.code, 4);
  assert.equal(message.error.source, 2);
});

test('handles and the feed are references, resolved by the decoding end', () => {
  const handle = { some: 'handle' };
  const json = encodeBatch([{ args: [handle, { pane: handle }, { $feed: 1 }] }], (value) => (value === handle ? 7 : undefined));
  assert.equal(json, '{"nxt":1,"m":[{"args":[{"$h":7},{"pane":{"$h":7}},{"$feed":1}]}]}');
  const feed = { feed: true };
  const [message] = decodeBatch(json, { handle: (n) => `handle ${n}`, feed: () => feed }).messages;
  assert.deepEqual(message.args, ['handle 7', { pane: 'handle 7' }, feed]);
});

test('text that is not a batch is refused with the reason', () => {
  assert.throws(() => decodeBatch('{"m":[]}'), /not a batch/);
  assert.throws(() => decodeBatch('not json'), SyntaxError);
});

test('toError keeps the fields of an error that crossed', () => {
  const error = toError({ name: 'Error', message: 'x', code: 3 });
  assert.equal(error.message, 'x');
  assert.equal(error.code, 3);
});

// ---- The React Native side's encoder ----

/** A remote chart whose batches are recorded, decoded, after the page said hello. */
function recorded() {
  const sent = [];
  const remote = new RemoteChart({ send: (json) => sent.push(JSON.parse(json)), schedule: (flush) => queueMicrotask(flush) });
  return { remote, sent, hello: () => remote.receive(encodeBatch([{ t: 'hello', version: PROTOCOL_VERSION }])) };
}
const tick = () => new Promise((resolve) => setTimeout(resolve, 0));

test('nothing is sent before hello; then everything goes in one batch, create first', async () => {
  const { remote, sent, hello } = recorded();
  remote.setTheme('light');
  remote.create({ theme: 'dark', symbol: 'BTC', feed: { subscribe() {} }, wasm: new Uint8Array(4), onFrame() {} });
  remote.setType('line');
  await tick();
  assert.equal(sent.length, 0);
  hello();
  await tick();
  assert.equal(sent.length, 1);
  assert.deepEqual(sent[0].m, [
    { t: 'create', options: { theme: 'dark', symbol: 'BTC' }, feed: true },
    { t: 'call', path: 'setTheme', args: ['light'] },
    { t: 'call', path: 'setType', args: ['line'] },
  ]);
});

test('calls of one turn leave in one batch; handles travel as references', async () => {
  const { remote, sent, hello } = recorded();
  remote.create({});
  hello();
  const rsi = remote.addIndicator('rsi', { length: 14 });
  remote.addIndicator('sma', { length: 9 }, { pane: rsi });
  rsi.style('rsi', { color: '#f00' });
  remote.signals.set([{ id: 1, type: 'x', points: [{ time: new Date(5), price: 1 }] }], { merge: true });
  remote.trading.setTrades([{ entryTime: new Date(10), entryPrice: 1, side: 'long' }]);
  await tick();
  assert.equal(sent.length, 1);
  const calls = sent[0].m.slice(1);
  assert.deepEqual(calls, [
    { t: 'call', path: 'addIndicator', args: ['rsi', { length: 14 }], ret: 1, id: 1 },
    { t: 'call', path: 'addIndicator', args: ['sma', { length: 9 }, { pane: { $h: 1 } }], ret: 2, id: 2 },
    { t: 'call', path: 'handle.style', args: ['rsi', { color: '#f00' }], handle: 1 },
    { t: 'call', path: 'signals.set', args: [[{ id: 1, type: 'x', points: [{ time: 5, price: 1 }] }], { merge: true }] },
    { t: 'call', path: 'trading.setTrades', args: [[{ entryTime: 10, entryPrice: 1, side: 'long' }]] },
  ]);
});

test('on and off are sent for the first handler and after the last', async () => {
  const { remote, sent, hello } = recorded();
  remote.create({});
  hello();
  const a = remote.on('crosshair', () => {});
  const b = remote.on('crosshair', () => {});
  a();
  b();
  b();
  await tick();
  assert.deepEqual(sent[0].m.slice(1), [
    { t: 'on', event: 'crosshair' },
    { t: 'off', event: 'crosshair' },
  ]);
});

test('an answer resolves the call; a refusal rejects it with the error', async () => {
  const { remote, sent, hello } = recorded();
  remote.create({});
  hello();
  const exported = remote.drawings.export();
  const interval = remote.setInterval('7m');
  await tick();
  const [exportCall, intervalCall] = sent[0].m.slice(1);
  remote.receive(
    encodeBatch([
      { t: 'result', id: exportCall.id, ok: true, value: { version: 1, drawings: [] } },
      { t: 'result', id: intervalCall.id, ok: false, error: new Error('cannot build 7m') },
    ]),
  );
  assert.deepEqual(await exported, { version: 1, drawings: [] });
  await assert.rejects(interval, /cannot build 7m/);
});

test('a page of another protocol version is refused', () => {
  const errors = [];
  const remote = new RemoteChart({ send() {}, onError: (e) => errors.push(e.message) });
  remote.receive(JSON.stringify({ nxt: 99, m: [{ t: 'hello', version: 99 }] }));
  assert.match(errors[0], /protocol 99/);
});

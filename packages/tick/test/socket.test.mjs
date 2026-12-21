import test from 'node:test';
import assert from 'node:assert/strict';

import { BACKOFF_FIRST_MS, BACKOFF_MAX_MS, ReconnectingSocket } from '../dist/socket.js';
import { fakeSocketClass, fakeTimers } from './fakes.mjs';

function setup(options = {}) {
  const FakeSocket = fakeSocketClass();
  const timers = fakeTimers();
  const messages = [];
  const states = [];
  const opens = [];
  const socket = new ReconnectingSocket({
    url: 'wss://feed.test/ws',
    WebSocket: FakeSocket,
    timers,
    random: () => 0.5,
    heartbeatMs: 10_000,
    onOpen: (open) => {
      opens.push(FakeSocket.last);
      open.send('subscribe');
    },
    onMessage: (data) => messages.push(data),
    onState: (state) => states.push(state),
    ...options,
  });
  return { socket, FakeSocket, timers, messages, states, opens };
}

test('it connects at once, subscribes on open and passes messages on', () => {
  const { socket, FakeSocket, messages, states } = setup();
  assert.equal(FakeSocket.sockets.length, 1);
  assert.equal(FakeSocket.last.url, 'wss://feed.test/ws');
  assert.equal(socket.open, false);
  assert.equal(socket.send('early'), false, 'nothing is sent before the connection opens');
  FakeSocket.last.open();
  assert.equal(socket.open, true);
  assert.deepEqual(FakeSocket.last.sent, ['subscribe']);
  FakeSocket.last.receive('a');
  FakeSocket.last.receive('b');
  assert.deepEqual(messages, ['a', 'b']);
  assert.deepEqual(states, ['open']);
  socket.close();
});

test('after a loss it reconnects with delays of 1 s doubling to 30 s, and subscribes again', async () => {
  const { socket, FakeSocket, timers, states, opens } = setup({ heartbeatMs: 1e9 });
  FakeSocket.last.open();
  const delays = [];
  for (let i = 0; i < 8; i++) {
    FakeSocket.last.drop();
    delays.push(timers.delays.at(-1));
    await timers.advance(timers.delays.at(-1));
  }
  assert.deepEqual(delays, [1000, 2000, 4000, 8000, 16_000, 30_000, 30_000, 30_000]);
  assert.equal(FakeSocket.sockets.length, 9);
  FakeSocket.last.open();
  assert.deepEqual(FakeSocket.last.sent, ['subscribe'], 'subscribed again on the new connection');
  assert.equal(opens.length, 2);
  assert.deepEqual(states.slice(0, 3), ['open', 'reconnecting', 'reconnecting']);
  assert.equal(states.at(-1), 'open');
  assert.equal(socket.opens, 2);
  socket.close();
});

test('the delays start again at 1 s once a connection delivers a message', async () => {
  const { socket, FakeSocket, timers } = setup({ heartbeatMs: 1e9 });
  FakeSocket.last.drop();
  await timers.advance(1000);
  FakeSocket.last.drop();
  assert.deepEqual(timers.delays, [2000]);
  await timers.advance(2000);
  FakeSocket.last.open();
  FakeSocket.last.drop();
  assert.deepEqual(timers.delays, [4000], 'opening is not enough: a server that drops at once must not cause a storm');
  await timers.advance(4000);
  FakeSocket.last.open();
  FakeSocket.last.receive('x');
  FakeSocket.last.drop();
  assert.deepEqual(timers.delays, [1000]);
  socket.close();
});

test('each delay is spread by up to 20% either way', () => {
  for (const [random, expected] of [
    [0, [800, 1600, 24_000]],
    [0.5, [1000, 2000, 30_000]],
    [0.999999, [1200, 2400, 36_000]],
  ]) {
    const { socket } = setup({ random: () => random });
    assert.deepEqual([socket.delay(0), socket.delay(1), socket.delay(10)], expected);
    socket.close();
  }
  assert.equal(BACKOFF_FIRST_MS, 1000);
  assert.equal(BACKOFF_MAX_MS, 30_000);
});

test('a constructor that throws counts as a loss and causes no storm', async () => {
  const FakeSocket = fakeSocketClass();
  FakeSocket.throws = 3;
  const timers = fakeTimers();
  const states = [];
  const socket = new ReconnectingSocket({ url: 'wss://x', WebSocket: FakeSocket, timers, random: () => 0.5, onMessage() {}, onState: (s) => states.push(s) });
  assert.equal(FakeSocket.sockets.length, 0);
  assert.deepEqual(timers.delays, [1000], 'one timer, not a loop');
  await timers.advance(1000);
  assert.deepEqual(timers.delays, [2000]);
  await timers.advance(2000);
  assert.deepEqual(timers.delays, [4000]);
  await timers.advance(4000);
  assert.equal(FakeSocket.sockets.length, 1, 'the fourth try works');
  assert.deepEqual(states, ['reconnecting', 'reconnecting', 'reconnecting']);
  socket.close();
  assert.equal(timers.pending, 0);
});

test('silence for longer than the heartbeat replaces the connection', async () => {
  const { socket, FakeSocket, timers, states } = setup();
  FakeSocket.last.open();
  await timers.advance(9_000);
  FakeSocket.last.receive('x');
  await timers.advance(9_000);
  assert.equal(FakeSocket.sockets.length, 1, 'a message resets the heartbeat');
  await timers.advance(1_000);
  assert.equal(FakeSocket.sockets[0].closed, true);
  assert.deepEqual(states, ['open', 'reconnecting']);
  await timers.advance(1000);
  assert.equal(FakeSocket.sockets.length, 2);
  socket.close();
});

test('a connection that never opens is given up after the heartbeat', async () => {
  const { socket, FakeSocket, timers } = setup();
  await timers.advance(10_000);
  assert.equal(FakeSocket.sockets[0].closed, true);
  await timers.advance(1000);
  assert.equal(FakeSocket.sockets.length, 2);
  socket.close();
});

test('the keep-alive message is sent on schedule while open', async () => {
  const { socket, FakeSocket, timers } = setup({ keepAlive: { message: 'ping', everyMs: 3000 }, heartbeatMs: 1e9 });
  FakeSocket.last.open();
  await timers.advance(9000);
  assert.deepEqual(FakeSocket.last.sent, ['subscribe', 'ping', 'ping', 'ping']);
  socket.close();
  assert.equal(timers.pending, 0);
});

test('close shuts the connection, never reconnects and leaves no timer, and can be called twice', async () => {
  const { socket, FakeSocket, timers, states } = setup({ keepAlive: { message: 'ping', everyMs: 3000 } });
  FakeSocket.last.open();
  socket.close();
  socket.close();
  assert.equal(FakeSocket.last.closed, true);
  assert.equal(timers.pending, 0);
  FakeSocket.last.onclose?.({});
  await timers.advance(60_000);
  assert.equal(FakeSocket.sockets.length, 1);
  assert.deepEqual(states, ['open']);
});

test('close while a reconnect waits cancels it', async () => {
  const { socket, FakeSocket, timers } = setup();
  FakeSocket.last.drop();
  assert.equal(timers.pending, 1);
  socket.close();
  assert.equal(timers.pending, 0);
  await timers.advance(60_000);
  assert.equal(FakeSocket.sockets.length, 1);
});

test('events of a replaced connection are ignored', async () => {
  const { socket, FakeSocket, timers, messages } = setup({ heartbeatMs: 1e9 });
  const first = FakeSocket.last;
  first.open();
  first.drop();
  await timers.advance(1000);
  first.onmessage?.({ data: 'stale' });
  assert.deepEqual(messages, []);
  socket.close();
});

test('with no WebSocket at all it says so', () => {
  const saved = globalThis.WebSocket;
  delete globalThis.WebSocket;
  try {
    assert.throws(() => new ReconnectingSocket({ url: 'wss://x', onMessage() {} }), { message: 'nxaiTick: no WebSocket: pass one in the options' });
  } finally {
    if (saved) globalThis.WebSocket = saved;
  }
});

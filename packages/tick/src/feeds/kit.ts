// What an adapter written outside this package needs: the reconnecting WebSocket, the HTTP
// helpers of the built-in adapters, and the feed controller for driving a feed without a
// chart (tests, smoke runs, servers).
export { BACKOFF_FIRST_MS, BACKOFF_JITTER, BACKOFF_MAX_MS, ReconnectingSocket, type ReconnectingSocketOptions, type SocketConstructor, type SocketLike } from '../socket.js';
export { FeedController, type FeedControllerOptions, type FeedSink, type FeedStats, cleanBars, staleThreshold } from '../controller.js';
export { type FetchLike, type NetworkOptions, type ResponseLike, barOf, fill, getJson, parseMessage, pollLive } from './common.js';

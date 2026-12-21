#!/usr/bin/env node
// Live smoke run against Hyperliquid's public API.
// node tools/live-smoke/hyperliquid.mjs [--seconds 60] [--symbol BTC] [--interval 1m] [--pages 3] [--drop-at 30]
import { hyperliquid } from '../../packages/tick/dist/feeds/hyperliquid.js';
import { args, runSmoke, trackedWebSocket } from './run.mjs';

const options = args({ symbol: 'BTC' });
const { Tracked, sockets } = trackedWebSocket();
const feed = hyperliquid({ WebSocket: Tracked });
const result = await runSmoke({ name: 'hyperliquid', feed, sockets, ...options });
process.exit(result.missing + result.extra + result.duplicates + result.holes === 0 ? 0 : 1);

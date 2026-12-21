#!/usr/bin/env node
// Live smoke run against Binance's public market data.
// node tools/live-smoke/binance.mjs [--seconds 60] [--symbol BTCUSDT] [--interval 1m] [--market spot|usdm] [--pages 3] [--drop-at 30]
import { binance } from '../../packages/tick/dist/feeds/binance.js';
import { args, runSmoke, trackedWebSocket } from './run.mjs';

const options = args({ symbol: 'BTCUSDT', market: 'spot' });
const { Tracked, sockets } = trackedWebSocket();
const feed = binance({ market: options.market, WebSocket: Tracked });
const result = await runSmoke({ name: `binance ${options.market}`, feed, sockets, ...options });
process.exit(result.missing + result.extra + result.duplicates + result.holes === 0 ? 0 : 1);

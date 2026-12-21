import { chooseBase, interval, intervalMs, parseInterval } from './interval.js';
import { FEED_ENDED, FEED_LIVE, FEED_RECONNECTING, FEED_STALE, PRICE_PRECISION_AUTO } from './protocol.js';
import { resolveTimeZone, zoneTable } from './timezone.js';
import { Clock, periodOfMs } from './buckets.js';
const STATE_CODES = {
    live: FEED_LIVE,
    stale: FEED_STALE,
    reconnecting: FEED_RECONNECTING,
    ended: FEED_ENDED,
};
const DAY = 86_400_000;
const ZONE_AHEAD = 30 * DAY;
const MAX_BUFFER = 10_000;
const MAX_GAP_PAGES = 5;
export function staleThreshold(baseMs) {
    return Math.min(600_000, Math.max(60_000, 2 * baseMs));
}
export function cleanBars(bars) {
    const out = [];
    for (const entry of bars) {
        const bar = cleanBar(entry);
        if (bar)
            out.push(bar);
    }
    let sorted = true;
    for (let i = 1; i < out.length; i++)
        if (out[i].time <= out[i - 1].time)
            sorted = false;
    if (sorted)
        return out;
    const byTime = new Map();
    for (const bar of out)
        byTime.set(bar.time, bar);
    return [...byTime.values()].sort((a, b) => a.time - b.time);
}
function cleanBar(entry) {
    if (entry === null || typeof entry !== 'object')
        return undefined;
    const { time, open, high, low, close, volume } = entry;
    const values = [time, open, high, low, close, volume ?? 0];
    if (!values.every((value) => typeof value === 'number' && Number.isFinite(value)))
        return undefined;
    const ms = Math.floor(time);
    if (!Number.isSafeInteger(ms))
        return undefined;
    return { time: ms, open, high, low, close, volume: volume ?? 0 };
}
const isBar = (data) => typeof data.open === 'number';
export class FeedController {
    options;
    session;
    unsubscribe;
    aborts = new Set();
    pending = new Set();
    zone;
    stats = { pages: 0, liveMessages: 0, dropped: 0, gapFills: 0, reconnects: 0 };
    constructor(options) {
        this.options = options;
        this.zone = options.timeZone ?? 'UTC';
    }
    get state() {
        return this.session?.state;
    }
    get range() {
        const s = this.session;
        return s?.first === undefined || s.last === undefined ? undefined : [s.first, s.last];
    }
    async load(symbol, name) {
        const display = interval(name);
        if (typeof symbol !== 'string' || symbol === '')
            throw new Error(`nxaiTick: symbol ${JSON.stringify(symbol)} is not a name`);
        this.stop();
        const s = {
            active: true,
            symbol,
            baseName: '',
            baseMs: 0,
            display,
            precision: PRICE_PRECISION_AUTO,
            loaded: false,
            noMore: false,
            buffer: [],
            paging: false,
            pageToken: 0,
            failures: 0,
            gapFilling: false,
            connected: true,
            needsGap: false,
            ended: false,
            live: false,
            lastDataAt: this.options.timers.now(),
            zoneFrom: 0,
            zoneTo: 0,
            dropped: 0,
        };
        this.session = s;
        try {
            await this.start(s, symbol, name, display);
        }
        catch (error) {
            if (!s.active)
                return;
            this.stop();
            throw error;
        }
    }
    async start(s, symbol, name, display) {
        const info = await this.options.feed.resolveSymbol(symbol);
        if (!s.active)
            return;
        if (!info || !Array.isArray(info.baseIntervals)) {
            throw new Error(`nxaiTick: the feed's resolveSymbol(${JSON.stringify(symbol)}) gave no baseIntervals`);
        }
        const base = chooseBase(display, info.baseIntervals);
        if (!base) {
            throw new Error(`nxaiTick: ${symbol} has no interval that ${name} can be built from ` +
                `(the feed lists ${info.baseIntervals.join(', ') || 'none'})`);
        }
        s.info = info;
        s.base = base;
        if (this.options.symbolTimeZone && typeof info.timeZone === 'string') {
            try {
                this.zone = resolveTimeZone(info.timeZone);
            }
            catch {
            }
        }
        s.baseName = info.baseIntervals.find((listed) => {
            const parsed = parseInterval(listed);
            return parsed?.unit === base.unit && parsed.count === base.count;
        });
        s.baseMs = intervalMs(base);
        const precision = info.pricePrecision;
        s.precision = Number.isInteger(precision) && precision >= 0 && precision <= 12 ? precision : PRICE_PRECISION_AUTO;
        const unsubscribe = this.options.feed.subscribe({ symbol, interval: s.baseName }, (data) => this.onData(s, data), (state) => this.onFeedState(s, state));
        if (s.active)
            this.unsubscribe = unsubscribe;
        else
            unsubscribe();
        const result = await this.fetchBars(s, undefined, this.options.initialBars ?? 1000);
        if (!s.active)
            return;
        const bars = cleanBars(result.bars);
        this.stats.pages++;
        s.first = bars[0]?.time;
        s.last = bars.at(-1)?.time;
        const sink = this.options.sink;
        const session = Math.floor(info.sessionStartSeconds ?? 0);
        sink.setSymbol(s.precision, session >= 0 && session < 86_400 ? session : 0, String(info.name ?? symbol), String(info.description ?? ''));
        this.sendZone(s);
        sink.setBars(bars, s.baseMs, s.precision);
        sink.setInterval(display.unit, display.count);
        if (result.noMore || bars.length === 0) {
            s.noMore = true;
            sink.prependBars([], true);
        }
        s.loaded = true;
        if (s.needsGap && s.connected) {
            void this.gapFill(s);
        }
        else {
            this.flush(s);
            this.settle(s);
        }
    }
    stop() {
        const s = this.session;
        if (s)
            s.active = false;
        for (const controller of this.aborts)
            controller.abort();
        this.aborts.clear();
        for (const handle of this.pending)
            this.options.timers.clearTimeout(handle);
        this.pending.clear();
        const unsubscribe = this.unsubscribe;
        this.unsubscribe = undefined;
        if (unsubscribe) {
            try {
                unsubscribe();
            }
            catch (error) {
                this.report(error);
            }
        }
    }
    setTimeZone(zone) {
        this.zone = zone;
        const s = this.session;
        if (s?.active && s.loaded)
            this.sendZone(s);
    }
    async needHistory(_beforeMs, count) {
        const s = this.session;
        if (!s?.active || !s.loaded || s.paging)
            return;
        const sink = this.options.sink;
        if (s.noMore || s.first === undefined) {
            sink.prependBars([], true);
            return;
        }
        s.paging = true;
        const token = ++s.pageToken;
        const perDisplayed = Math.max(1, Math.round(intervalMs(s.display) / s.baseMs));
        const limit = Math.min(this.options.pageBars ?? 1000, Math.max(1, Math.ceil(count * perDisplayed)));
        try {
            if (s.failures > 0)
                await this.sleep(s, this.backoff(s.failures - 1));
            const before = s.first;
            const result = await this.fetchBars(s, before, limit);
            if (!s.active || token !== s.pageToken)
                return;
            this.stats.pages++;
            const bars = cleanBars(result.bars).filter((bar) => bar.time < before);
            const noMore = result.noMore || bars.length === 0;
            s.failures = 0;
            if (bars.length > 0) {
                s.first = bars[0].time;
                this.ensureZone(s, s.first);
            }
            s.noMore = noMore;
            sink.prependBars(bars, noMore);
        }
        catch (error) {
            if (!s.active || token !== s.pageToken)
                return;
            s.failures++;
            sink.prependBars([], false);
            this.report(error);
        }
        finally {
            if (token === s.pageToken)
                s.paging = false;
        }
    }
    onData(s, data) {
        if (!s.active || data === null || typeof data !== 'object')
            return;
        this.stats.liveMessages++;
        s.lastDataAt = this.options.timers.now();
        if (!s.loaded || s.gapFilling) {
            if (s.buffer.length >= MAX_BUFFER)
                s.buffer.shift();
            s.buffer.push(data);
            return;
        }
        if (s.state === 'stale')
            this.setState(s, 'live');
        this.apply(s, data);
    }
    apply(s, data) {
        const sink = this.options.sink;
        if (isBar(data)) {
            const bar = cleanBar(data);
            if (!bar)
                return;
            if (s.last !== undefined && bar.time < s.last) {
                s.dropped++;
                this.stats.dropped++;
                return;
            }
            sink.updateBars([bar]);
            s.last = bar.time;
            s.first ??= bar.time;
        }
        else {
            const time = Math.floor(data.time);
            const size = data.size ?? 0;
            if (!Number.isSafeInteger(time) || !Number.isFinite(data.price) || !(size >= 0 && size < Infinity))
                return;
            if (s.last !== undefined && time < s.last) {
                s.dropped++;
                this.stats.dropped++;
                return;
            }
            sink.tick(time, data.price, size);
            const offset = (s.info?.sessionStartSeconds ?? 0) * 1000;
            const start = Math.floor((time - offset) / s.baseMs) * s.baseMs + offset;
            if (s.last === undefined || start > s.last)
                s.last = start;
            s.first ??= s.last;
        }
        this.ensureZone(s, s.last);
    }
    flush(s) {
        const held = s.buffer;
        s.buffer = [];
        for (const data of held)
            this.apply(s, data);
    }
    onFeedState(s, state) {
        if (!s.active)
            return;
        if (state === 'reconnecting') {
            if (s.connected)
                this.stats.reconnects++;
            s.connected = false;
            s.needsGap = true;
            if (s.loaded)
                this.setState(s, 'reconnecting');
        }
        else if (state === 'live') {
            s.connected = true;
            if (!s.loaded || s.gapFilling)
                return;
            if (s.needsGap)
                void this.gapFill(s);
            else
                this.settle(s);
        }
        else if (state === 'ended') {
            s.ended = true;
            if (s.loaded)
                this.setState(s, 'ended');
        }
        else if (state === 'stale' && s.loaded) {
            this.setState(s, 'stale');
        }
    }
    settle(s) {
        this.setState(s, s.ended ? 'ended' : s.connected ? 'live' : 'reconnecting');
    }
    async gapFill(s) {
        s.gapFilling = true;
        s.needsGap = false;
        this.stats.gapFills++;
        const sink = this.options.sink;
        try {
            const pages = [];
            let before;
            let reached = false;
            for (let page = 0; page < MAX_GAP_PAGES && !reached; page++) {
                const missing = s.last === undefined ? Infinity : Math.ceil((this.options.timers.now() - s.last) / s.baseMs) + 2;
                const limit = Math.min(this.options.pageBars ?? 1000, Math.max(2, missing));
                const result = await this.fetchBars(s, before, limit);
                if (!s.active)
                    return;
                this.stats.pages++;
                const bars = cleanBars(result.bars);
                pages.unshift(bars);
                reached = bars.length === 0 || result.noMore || s.last === undefined || bars[0].time <= s.last;
                before = bars[0]?.time;
            }
            const last = s.last;
            if (!reached && last !== undefined) {
                const newest = pages.at(-1);
                s.pageToken++;
                s.paging = false;
                s.noMore = false;
                s.first = newest[0]?.time;
                s.last = newest.at(-1)?.time;
                this.sendZone(s);
                sink.setBars(newest, s.baseMs, s.precision);
                sink.setInterval(s.display.unit, s.display.count);
            }
            else {
                const fresh = cleanBars(pages.flat()).filter((bar) => last === undefined || bar.time >= last);
                if (fresh.length > 0) {
                    sink.updateBars(fresh);
                    s.last = fresh.at(-1).time;
                    s.first ??= fresh[0].time;
                    this.ensureZone(s, s.last);
                }
            }
        }
        catch (error) {
            if (!s.active)
                return;
            this.report(error);
        }
        s.gapFilling = false;
        this.flush(s);
        if (s.needsGap && s.connected)
            void this.gapFill(s);
        else
            this.settle(s);
    }
    setState(s, state) {
        if (!s.active)
            return;
        if (s.staleTimer !== undefined) {
            this.clear(s.staleTimer);
            s.staleTimer = undefined;
        }
        if (state === 'live')
            this.armStale(s);
        if (s.state === state)
            return;
        s.state = state;
        if (state === 'live')
            s.live = true;
        this.options.sink.setFeedState(STATE_CODES[state === 'ended' && !s.live ? 'live' : state]);
        this.options.onState?.(state);
    }
    armStale(s) {
        const limit = this.options.staleAfterMs ?? staleThreshold(s.baseMs);
        const check = () => {
            s.staleTimer = undefined;
            if (!s.active || (s.state !== 'live' && s.state !== 'stale'))
                return;
            const quiet = this.options.timers.now() - s.lastDataAt;
            if (quiet >= limit) {
                if (s.state === 'live')
                    this.setState(s, 'stale');
                return;
            }
            s.staleTimer = this.later(check, limit - quiet);
        };
        s.staleTimer = this.later(check, Math.max(0, limit - (this.options.timers.now() - s.lastDataAt)));
    }
    sendZone(s) {
        const now = this.options.timers.now();
        s.zoneFrom = (s.first ?? now) - DAY;
        s.zoneTo = Math.max(s.last ?? now, now) + ZONE_AHEAD;
        this.options.sink.setTimeZone(zoneTable(this.zone, s.zoneFrom, s.zoneTo));
    }
    ensureZone(s, time) {
        if (this.zone === 'UTC')
            return;
        if (time < s.zoneFrom || time > s.zoneTo - DAY)
            this.sendZone(s);
    }
    async fetchBars(s, before, limit) {
        const tries = this.options.tries ?? 3;
        for (let attempt = 0;; attempt++) {
            const controller = new AbortController();
            this.aborts.add(controller);
            try {
                const result = await this.options.feed.getBars({
                    symbol: s.symbol,
                    interval: s.baseName,
                    ...(before === undefined ? {} : { before }),
                    limit,
                    signal: controller.signal,
                });
                if (!result || !Array.isArray(result.bars)) {
                    throw new Error(`nxaiTick: the feed's getBars gave ${JSON.stringify(result)}, not { bars, noMore }`);
                }
                return result;
            }
            catch (error) {
                if (!s.active || attempt + 1 >= tries)
                    throw error;
            }
            finally {
                this.aborts.delete(controller);
            }
            await this.sleep(s, this.backoff(attempt));
        }
    }
    backoff(attempt) {
        const random = this.options.random ?? Math.random;
        return Math.round(Math.min(30_000, 1000 * 2 ** attempt) * (1 + 0.2 * (2 * random() - 1)));
    }
    sleep(s, ms) {
        return new Promise((resolve) => {
            if (s.active)
                this.later(resolve, ms);
        });
    }
    later(callback, ms) {
        const handle = this.options.timers.setTimeout(() => {
            this.pending.delete(handle);
            callback();
        }, ms);
        this.pending.add(handle);
        return handle;
    }
    clear(handle) {
        this.pending.delete(handle);
        this.options.timers.clearTimeout(handle);
    }
    report(error) {
        this.options.onError?.(error instanceof Error ? error : new Error(String(error)));
    }
}
export function mirrorSink(sink, mirror) {
    const touch = (from) => {
        mirror.version++;
        mirror.from = Math.min(mirror.from, from);
    };
    const fold = (time, bar, price = 0, size = 0) => {
        const rows = mirror.bars;
        const last = rows[rows.length - 1];
        if (last && time < last.time)
            return;
        if (!bar) {
            if (!(Number.isFinite(price) && Number.isFinite(size) && size >= 0))
                return;
            const start = new Clock(mirror.zone, mirror.session).start(periodOfMs(mirror.ms), time);
            bar =
                last && start <= last.time
                    ? { ...last, high: Math.max(last.high, price), low: Math.min(last.low, price), close: price, volume: (last.volume ?? 0) + size }
                    : { time: start, open: price, high: price, low: price, close: price, volume: size };
        }
        if (last && bar.time === last.time)
            rows[rows.length - 1] = bar;
        else
            rows.push(bar);
        touch(bar.time);
    };
    return {
        setSymbol(precision, session, name, description) {
            if (mirror.session !== session * 1000)
                touch(-Infinity);
            mirror.session = session * 1000;
            sink.setSymbol(precision, session, name, description);
        },
        setTimeZone(entries) {
            mirror.zone = entries;
            touch(-Infinity);
            sink.setTimeZone(entries);
        },
        setBars(bars, ms, precision) {
            mirror.bars = bars.slice();
            mirror.ms = ms;
            mirror.loads++;
            touch(-Infinity);
            sink.setBars(bars, ms, precision);
        },
        setInterval(unit, count) {
            mirror.interval = { unit, count };
            touch(-Infinity);
            sink.setInterval(unit, count);
        },
        updateBars(bars) {
            for (const bar of bars)
                fold(bar.time, bar);
            sink.updateBars(bars);
        },
        prependBars(bars, noMore) {
            if (bars.length > 0) {
                mirror.bars = bars.concat(mirror.bars);
                touch(-Infinity);
            }
            sink.prependBars(bars, noMore);
        },
        tick(time, price, size) {
            sink.tick(time, price, size);
            fold(time, undefined, price, size);
        },
        setFeedState: (state) => sink.setFeedState(state),
    };
}

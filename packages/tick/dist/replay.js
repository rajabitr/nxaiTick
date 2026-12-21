import { intervalMs, parseInterval } from './interval.js';
import { HEADER_LEN, barCount, malformed, readInt64, writeBarsAt, writeHeader, writeInt64 } from './protocol.js';
export const CMD_QUERY_VALUES = 0x001d;
export const CMD_REPLAY_START = 0x0040;
export const CMD_REPLAY_STOP = 0x0041;
export const CMD_REPLAY_PLAY = 0x0042;
export const CMD_REPLAY_PAUSE = 0x0043;
export const CMD_REPLAY_STEP = 0x0044;
export const CMD_REPLAY_SEEK = 0x0045;
export const CMD_ADVANCE = 0x0046;
export const CMD_SET_SUB_BARS = 0x0047;
export const CMD_REPLAY_PICK = 0x0048;
export const EVENT_VALUES = 0x0207;
export const EVENT_REPLAY_STATE = 0x0230;
export const EVENT_NEED_SUB_BARS = 0x0231;
export const MAX_VALUE_BARS = 65_536;
export const MAX_VALUE_PLOTS = 64;
export const REPLAY_SUB_BARS = 1;
export const REPLAY_PICKING = 2;
export const QUERY_VALUES_LEN = HEADER_LEN + 16;
export const REPLAY_START_LEN = HEADER_LEN + 16;
export const REPLAY_EMPTY_LEN = HEADER_LEN;
export const REPLAY_8_LEN = HEADER_LEN + 8;
export const setSubBarsLength = (count) => HEADER_LEN + 16 + 48 * count;
export function writeQueryValues(view, offset, requestId, sourceId, from, count) {
    writeHeader(view, offset, CMD_QUERY_VALUES, 16);
    view.setUint32(offset + 8, requestId, true);
    view.setUint32(offset + 12, sourceId, true);
    view.setInt32(offset + 16, from, true);
    view.setUint32(offset + 20, count, true);
    return QUERY_VALUES_LEN;
}
export function writeReplayStart(view, offset, atMs, subIntervalMs) {
    writeHeader(view, offset, CMD_REPLAY_START, 16);
    writeInt64(view, offset + 8, atMs);
    writeInt64(view, offset + 16, subIntervalMs);
    return REPLAY_START_LEN;
}
export function writeReplayEmpty(view, offset, tag) {
    writeHeader(view, offset, tag, 0);
    return REPLAY_EMPTY_LEN;
}
export function writeReplayF64(view, offset, tag, value) {
    writeHeader(view, offset, tag, 8);
    view.setFloat64(offset + 8, value, true);
    return REPLAY_8_LEN;
}
export function writeReplayStep(view, offset, steps) {
    writeHeader(view, offset, CMD_REPLAY_STEP, 8);
    view.setInt32(offset + 8, steps, true);
    view.setUint32(offset + 12, 0, true);
    return REPLAY_8_LEN;
}
export function writeReplaySeek(view, offset, atMs) {
    writeHeader(view, offset, CMD_REPLAY_SEEK, 8);
    writeInt64(view, offset + 8, atMs);
    return REPLAY_8_LEN;
}
export function writeReplayPick(view, offset, on) {
    writeHeader(view, offset, CMD_REPLAY_PICK, 8);
    view.setUint32(offset + 8, on ? 1 : 0, true);
    view.setUint32(offset + 12, 0, true);
    return REPLAY_8_LEN;
}
export function writeSetSubBars(view, offset, intervalMs, bars) {
    const count = barCount(bars);
    writeHeader(view, offset, CMD_SET_SUB_BARS, 16 + 48 * count);
    view.setUint32(offset + 8, count, true);
    view.setUint32(offset + 12, 0, true);
    writeInt64(view, offset + 16, intervalMs);
    writeBarsAt(view, offset + 24, bars, count);
    return setSubBarsLength(count);
}
export function readReplayEvent(tag, view, payload, payloadLen, at, sink) {
    const bad = () => {
        throw malformed('events', at, 'bad payload');
    };
    const u32 = (o) => view.getUint32(payload + o, true);
    if (tag === EVENT_VALUES) {
        if (payloadLen < 24)
            bad();
        const plots = u32(12);
        const count = u32(16);
        if (plots > MAX_VALUE_PLOTS || count > MAX_VALUE_BARS || u32(20) !== 0 || payloadLen !== 24 + 8 * plots * count)
            bad();
        const values = [];
        for (let p = 0; p < plots; p++) {
            const row = (values[p] = []);
            for (let i = 0; i < count; i++)
                row.push(view.getFloat64(payload + 24 + 8 * (p * count + i), true));
        }
        sink.values({ requestId: u32(0), sourceId: u32(4), from: view.getInt32(payload + 8, true), values });
    }
    else if (tag === EVENT_REPLAY_STATE) {
        const index = payloadLen === 32 ? view.getInt32(payload + 24, true) : bad();
        if (u32(0) > 3 || u32(4) > 3 || index < -1 || u32(28) !== 0)
            bad();
        sink.state({ mode: u32(0), flags: u32(4), cursor: readInt64(view, payload + 8), speed: view.getFloat64(payload + 16, true), index });
    }
    else if (tag === EVENT_NEED_SUB_BARS) {
        if (payloadLen !== 24)
            bad();
        const from = readInt64(view, payload);
        const to = readInt64(view, payload + 8);
        const ms = readInt64(view, payload + 16);
        if (to <= from || ms <= 0)
            bad();
        sink.needSubBars(from, to, ms);
    }
    else
        return false;
    return true;
}
export const MODES = ['off', 'paused', 'playing', 'ended'];
const show = (value) => (typeof value === 'string' ? JSON.stringify(value) : String(value));
export const REPLAY_OFF = Object.freeze({ mode: 'off', cursor: null, index: -1, speed: 1, subBars: false, picking: false });
const PAGE = 1000;
const HIDDEN_MS = 250;
function timeOf(value, what) {
    const ms = value instanceof Date ? value.getTime() : value;
    if (typeof ms === 'number' && Number.isSafeInteger(Math.round(ms)))
        return Math.round(ms);
    throw new Error(`nxaiTick: ${what} ${show(value)} is not a time in milliseconds or a Date`);
}
function whole(value, low, high, what) {
    if (Number.isInteger(value) && value >= low && value <= high)
        return value;
    throw new Error(`nxaiTick: ${what} ${show(value)} is not a whole number from ${low} to ${high}`);
}
function subOf(value) {
    if (typeof value === 'string') {
        const parsed = parseInterval(value);
        if (parsed && parsed.unit <= 4)
            return [intervalMs(parsed), value];
    }
    else if (Number.isSafeInteger(value) && value > 0) {
        const ms = value;
        const unit = [86_400_000, 3_600_000, 60_000, 1000].find((u) => ms % u === 0);
        return [ms, unit ? `${ms / unit}${'dhms'[[86_400_000, 3_600_000, 60_000, 1000].indexOf(unit)]}` : undefined];
    }
    throw new Error(`nxaiTick: subInterval ${show(value)} is not an interval such as '1m' or '5m', nor milliseconds above 0`);
}
function within(bars, from, to) {
    const rows = [];
    const columns = bars;
    const count = barCount(bars);
    for (let i = 0; i < count; i++) {
        const bar = Array.isArray(bars)
            ? bars[i]
            : { time: columns.time[i], open: columns.open[i], high: columns.high[i], low: columns.low[i], close: columns.close[i], volume: columns.volume?.[i] ?? 0 };
        const { time, open, high, low, close } = bar;
        const volume = bar.volume ?? 0;
        if (!(Number.isSafeInteger(time) && time >= from && time < to && time > (rows.at(-1)?.time ?? -Infinity)))
            continue;
        if ([open, high, low, close, volume].every(Number.isFinite))
            rows.push({ time, open, high, low, close, volume });
    }
    return rows;
}
export class ChartReplay {
    host;
    state = REPLAY_OFF;
    playing = false;
    last = 0;
    timer;
    queries = [];
    waiting = new Map();
    nextRequest = 1;
    subMs = 0;
    subName;
    subSource;
    token = 0;
    chain = Promise.resolve();
    onVisibility = () => {
        if (this.playing)
            this.next();
    };
    constructor(host) {
        this.host = host;
        globalThis.document?.addEventListener?.('visibilitychange', this.onVisibility);
    }
    run(method, _id, args) {
        try {
            this[method](...args);
        }
        catch (error) {
            this.host.error(error instanceof Error ? error : new Error(String(error)));
        }
    }
    start(options) {
        const given = (options !== null && typeof options === 'object' && !(options instanceof Date) ? options : { at: options });
        const at = timeOf(given.at, 'replay start');
        const [ms, name] = given.subInterval === undefined || given.subInterval === 0 ? [0, undefined] : subOf(given.subInterval);
        if (given.subBars !== undefined && typeof given.subBars !== 'function')
            throw new Error('nxaiTick: subBars is not a function');
        const [count, base] = this.host.bars();
        if (count === 0)
            throw new Error('nxaiTick: a replay needs bars on the chart');
        if (ms >= base)
            throw new Error(`nxaiTick: sub-bars of ${ms} ms are not shorter than the chart's bars (${base} ms)`);
        if (ms !== this.subMs)
            this.token++;
        this.subMs = ms;
        this.subName = name;
        this.subSource = given.subBars;
        this.playing = false;
        this.host.command(REPLAY_START_LEN, 'ReplayStart', (view, offset) => writeReplayStart(view, offset, at, ms));
        this.guess({ mode: 'paused', cursor: at, subBars: ms > 0, picking: false });
    }
    stop() {
        this.playing = false;
        this.token++;
        this.host.command(REPLAY_EMPTY_LEN, 'ReplayStop', (view, offset) => writeReplayEmpty(view, offset, CMD_REPLAY_STOP));
        this.guess({ mode: 'off', cursor: null, index: -1, subBars: false });
    }
    play(options) {
        const speed = options?.speed ?? this.state.speed;
        if (!(speed === 0 || (typeof speed === 'number' && speed >= 0.1 && speed <= 1000))) {
            throw new Error(`nxaiTick: replay speed ${show(speed)} is not a number of steps per second from 0.1 to 1000, or 0`);
        }
        if (this.state.mode === 'ended')
            return;
        this.playing = true;
        this.last = this.host.now();
        this.host.command(REPLAY_8_LEN, 'ReplayPlay', (view, offset) => writeReplayF64(view, offset, CMD_REPLAY_PLAY, speed));
        if (this.state.mode !== 'off')
            this.guess({ mode: 'playing', speed });
    }
    pause() {
        this.playing = false;
        this.host.command(REPLAY_EMPTY_LEN, 'ReplayPause', (view, offset) => writeReplayEmpty(view, offset, CMD_REPLAY_PAUSE));
        if (this.state.mode === 'playing')
            this.guess({ mode: 'paused' });
    }
    step(n = 1) {
        const steps = whole(n, -0x80000000, 0x7fffffff, 'replay step');
        this.host.command(REPLAY_8_LEN, 'ReplayStep', (view, offset) => writeReplayStep(view, offset, steps));
        if (steps < 0 && this.state.mode === 'ended')
            this.guess({ mode: 'paused' });
    }
    guess(change) {
        this.state = { ...this.state, ...change };
    }
    back(n = 1) {
        this.step(-whole(n, -0x7fffffff, 0x7fffffff, 'replay back'));
    }
    seek(at) {
        const ms = timeOf(at, 'replay seek');
        this.host.command(REPLAY_8_LEN, 'ReplaySeek', (view, offset) => writeReplaySeek(view, offset, ms));
        if (this.state.mode === 'ended')
            this.guess({ mode: 'paused' });
    }
    pick(on = true) {
        const value = !!on;
        this.host.command(REPLAY_8_LEN, 'ReplayPick', (view, offset) => writeReplayPick(view, offset, value));
    }
    values(id, options, resolve, reject) {
        try {
            const from = whole(options?.from ?? 0, -0x80000000, 0x7fffffff, 'values from');
            const count = whole(options?.count ?? MAX_VALUE_BARS, 0, MAX_VALUE_BARS, 'values count');
            this.queries.push([id, Math.max(0, from), count, resolve, reject]);
            this.host.schedule();
        }
        catch (error) {
            reject(error);
        }
    }
    beforeFrame() {
        for (const [id, from, count, resolve, reject] of this.queries.splice(0)) {
            const request = this.nextRequest++;
            if (this.nextRequest > 0xffffffff)
                this.nextRequest = 1;
            this.waiting.set(request, [resolve, reject]);
            this.host.queue(QUERY_VALUES_LEN, 'QueryValues', (view, offset) => writeQueryValues(view, offset, request, id, from, count));
        }
        if (!this.playing)
            return;
        const now = this.host.now();
        const elapsed = Math.min(1000, Math.max(0, now - this.last) || 0);
        this.last = now;
        this.host.queue(REPLAY_8_LEN, 'Advance', (view, offset) => writeReplayF64(view, offset, CMD_ADVANCE, elapsed));
        this.next();
    }
    next() {
        if (globalThis.document?.hidden) {
            this.timer ??= setTimeout(() => {
                this.timer = undefined;
                if (this.playing)
                    this.host.frame();
            }, HIDDEN_MS);
        }
        else
            this.host.schedule();
    }
    event(tag, view, payload, payloadLen, at) {
        readReplayEvent(tag, view, payload, payloadLen, at, {
            values: ({ requestId, values }) => {
                const pending = this.waiting.get(requestId);
                this.waiting.delete(requestId);
                if (pending)
                    queueMicrotask(() => pending[0](values));
            },
            state: ({ mode, flags, cursor, speed, index }) => {
                const state = {
                    mode: MODES[mode],
                    cursor: mode ? cursor : null,
                    index,
                    speed,
                    subBars: (flags & REPLAY_SUB_BARS) !== 0,
                    picking: (flags & REPLAY_PICKING) !== 0,
                };
                const was = this.playing;
                this.playing = mode === 2;
                if (this.playing && !was) {
                    this.last = this.host.now();
                    this.next();
                }
                if (!state.subBars && this.subMs)
                    this.token++;
                this.state = state;
                queueMicrotask(() => this.host.emit('replay', state));
            },
            needSubBars: (from, to, ms) => this.needSubBars(from, to, ms),
        });
    }
    needSubBars(from, to, ms) {
        if (ms !== this.subMs)
            return;
        const token = this.token;
        const source = this.subSource;
        const name = this.subName;
        const send = (bars) => {
            if (token === this.token && bars.length > 0) {
                this.host.command(setSubBarsLength(bars.length), 'SetSubBars', (view, offset) => writeSetSubBars(view, offset, ms, bars));
            }
        };
        this.chain = this.chain
            .then(async () => {
            if (token !== this.token)
                return;
            if (source)
                return send(within(await source(from, to, ms), from, to));
            const feed = this.host.feed();
            if (!feed || !name)
                return;
            for (let start = from; start < to && token === this.token;) {
                const end = Math.min(to, start + PAGE * ms);
                const { bars } = await feed.feed.getBars({ symbol: feed.symbol, interval: name, before: end, limit: Math.ceil((end - start) / ms) });
                send(within(bars, start, end));
                start = end;
            }
        })
            .catch((error) => {
            if (token === this.token)
                this.host.error(error instanceof Error ? error : new Error(String(error)));
        });
    }
    destroy() {
        this.playing = false;
        this.token++;
        clearTimeout(this.timer);
        globalThis.document?.removeEventListener?.('visibilitychange', this.onVisibility);
        const error = new Error('nxaiTick: the chart was destroyed before the values came');
        for (const [, reject] of this.waiting.values())
            reject(error);
        for (const query of this.queries)
            query[4](error);
        this.waiting.clear();
        this.queries = [];
    }
}

export function fetchOf(options, label) {
    const given = options.fetch ?? globalThis.fetch;
    if (typeof given !== 'function')
        throw new Error(`nxaiTick: ${label}: no fetch: pass one in the options`);
    return given;
}
export const feedError = (label, message) => new Error(`nxaiTick: ${label}: ${message}`);
export async function getJson(fetch, label, url, init) {
    const response = await fetch(url, init);
    const text = await response.text();
    let body;
    try {
        body = JSON.parse(text);
    }
    catch {
        if (!response.ok) {
            const said = text.replace(/\s+/g, ' ').trim().slice(0, 120);
            throw feedError(label, `HTTP ${response.status} from ${url}${said ? `: ${said}` : ''}`);
        }
        throw feedError(label, `the answer from ${url} is not JSON: ${text.slice(0, 80)}`);
    }
    if (!response.ok) {
        const said = serverMessage(body);
        throw feedError(label, `HTTP ${response.status} from ${url}${said ? `: ${said}` : ''}`);
    }
    return body;
}
export function serverMessage(body) {
    if (body === null || typeof body !== 'object')
        return typeof body === 'string' ? body : undefined;
    const record = body;
    for (const key of ['msg', 'errmsg', 'error', 'message']) {
        if (typeof record[key] === 'string')
            return record[key];
    }
    return undefined;
}
export const num = (value) => typeof value === 'number' ? value : typeof value === 'string' && value.trim() !== '' ? Number(value) : Number.NaN;
export function barOf(time, open, high, low, close, volume) {
    const bar = { time: num(time), open: num(open), high: num(high), low: num(low), close: num(close), volume: volume === undefined ? 0 : num(volume) };
    for (const value of Object.values(bar))
        if (!Number.isFinite(value))
            return undefined;
    return bar;
}
export function decimalsOf(tickSize) {
    if (typeof tickSize !== 'string' || !/^\d+(\.\d+)?$/.test(tickSize) || !(Number(tickSize) > 0))
        return undefined;
    const fraction = tickSize.split('.')[1]?.replace(/0+$/, '') ?? '';
    return Math.min(12, fraction.length);
}
export function fill(template, values, encode = true) {
    return template.replace(/\{(\w+)\}/g, (whole, name) => {
        if (!(name in values))
            return whole;
        const value = String(values[name]);
        return encode ? encodeURIComponent(value) : value;
    });
}
export function parseMessage(data) {
    if (typeof data !== 'string')
        return undefined;
    try {
        return JSON.parse(data);
    }
    catch {
        return undefined;
    }
}
export function pollLive(timers, everyMs, newest, onData, onState) {
    let stopped = false;
    let failing = false;
    let timer;
    let controller;
    const poll = async () => {
        timer = undefined;
        controller = new AbortController();
        try {
            const bars = await newest(controller.signal);
            if (stopped)
                return;
            if (failing) {
                failing = false;
                onState?.('live');
            }
            for (const bar of bars)
                onData(bar);
        }
        catch {
            if (stopped)
                return;
            if (!failing) {
                failing = true;
                onState?.('reconnecting');
            }
        }
        if (!stopped)
            timer = timers.setTimeout(() => void poll(), everyMs);
    };
    timer = timers.setTimeout(() => void poll(), everyMs);
    return () => {
        stopped = true;
        controller?.abort();
        if (timer !== undefined)
            timers.clearTimeout(timer);
    };
}
export const pollPeriod = (ms) => Math.min(60_000, Math.max(5_000, ms));

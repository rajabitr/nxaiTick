const DAY = 86_400_000;
const formatters = new Map();
export function resolveTimeZone(name) {
    if (name === 'UTC' || name === undefined)
        return 'UTC';
    if (name === 'local')
        return new Intl.DateTimeFormat().resolvedOptions().timeZone ?? 'UTC';
    if (typeof name === 'string') {
        try {
            return new Intl.DateTimeFormat('en-US', { timeZone: name }).resolvedOptions().timeZone;
        }
        catch {
        }
    }
    throw new (typeof name === 'string' ? RangeError : TypeError)(`nxaiTick: time zone ${JSON.stringify(name)} is not 'UTC', 'local' or an IANA name such as 'Europe/Berlin'`);
}
export function offsetAt(zone, ms) {
    let format = formatters.get(zone);
    if (!format) {
        format = new Intl.DateTimeFormat('en-US', {
            timeZone: zone,
            hourCycle: 'h23',
            year: 'numeric',
            month: 'numeric',
            day: 'numeric',
            hour: 'numeric',
            minute: 'numeric',
            second: 'numeric',
        });
        formatters.set(zone, format);
    }
    const at = Math.floor(ms / 1000) * 1000;
    const parts = {};
    for (const part of format.formatToParts(at))
        parts[part.type] = Number(part.value);
    const local = Date.UTC(parts.year, parts.month - 1, parts.day, parts.hour % 24, parts.minute, parts.second);
    return Math.round((local - at) / 1000);
}
export function zoneTable(zone, fromMs, toMs) {
    if (zone === 'UTC')
        return [];
    let offset = offsetAt(zone, fromMs);
    const table = [fromMs, offset];
    for (let low = fromMs; low < toMs;) {
        const high = Math.min(low + DAY, toMs);
        const next = offsetAt(zone, high);
        if (next !== offset) {
            let a = Math.floor(low / 1000);
            let b = Math.floor(high / 1000);
            while (b - a > 1) {
                const middle = Math.floor((a + b) / 2);
                if (offsetAt(zone, middle * 1000) === offset)
                    a = middle;
                else
                    b = middle;
            }
            table.push(b * 1000, next);
            offset = next;
        }
        low = high;
    }
    return table;
}

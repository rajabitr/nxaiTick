import { UNIT_DAY, UNIT_MONTH, UNIT_WEEK } from './protocol.js';
const SUFFIX = 'xsmhdwM';
const UNIT_OF = { s: 1, m: 2, h: 3, d: 4, D: 4, w: 5, W: 5, M: 6 };
const UNIT_LENGTH = [0, 1000, 60_000, 3_600_000, 86_400_000, 604_800_000, 2_592_000_000];
const MOST = [0, 86_400, 1_440, 24, 1e9, 1e9, 1e9];
export function parseInterval(name) {
    if (typeof name !== 'string')
        return undefined;
    const parts = name.match(/^([1-9]\d{0,8})([smhdDwWM])$/);
    if (!parts)
        return undefined;
    const unit = UNIT_OF[parts[2]];
    const count = Number(parts[1]);
    return count <= MOST[unit] ? { unit, count } : undefined;
}
export function interval(name) {
    const parsed = parseInterval(name);
    if (!parsed) {
        throw new (typeof name === 'string' ? RangeError : TypeError)(`nxaiTick: interval ${JSON.stringify(name)} is not a count and a unit (s, m, h, d, w, M) ` +
            `such as '1s', '15m', '4h', '1d', '1w' or '1M'`);
    }
    return parsed;
}
export function intervalName(value) {
    return `${value.count}${SUFFIX[value.unit]}`;
}
export function intervalMs(value) {
    return value.count * UNIT_LENGTH[value.unit];
}
export function divides(base, target) {
    if (base.unit === UNIT_MONTH || base.unit === UNIT_WEEK) {
        return target.unit === base.unit && target.count % base.count === 0;
    }
    const room = target.unit === UNIT_MONTH || target.unit === UNIT_WEEK ? UNIT_LENGTH[UNIT_DAY] : intervalMs(target);
    return room % intervalMs(base) === 0;
}
export function chooseBase(target, listed) {
    let best;
    for (const name of listed) {
        const base = parseInterval(name);
        if (!base)
            continue;
        if (base.unit === target.unit && base.count === target.count)
            return base;
        if (divides(base, target) && (!best || intervalMs(base) > intervalMs(best)))
            best = base;
    }
    return best;
}

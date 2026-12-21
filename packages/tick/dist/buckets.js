import { intervalMs } from './interval.js';
const DAY = 86_400_000;
const MAX_OFFSET = 18 * 3_600_000;
export const periodOfMs = (ms) => ms % (7 * DAY) === 0 ? [2, ms / (7 * DAY)] : ms % DAY === 0 ? [1, ms / DAY] : [0, Math.max(1, ms)];
export const periodOf = (value) => (value.unit <= 3 ? periodOfMs(intervalMs(value)) : [value.unit - 3, value.count]);
export function builds(period, base) {
    const [u, n] = period;
    const [b, m] = base;
    if (u === b && n === m)
        return true;
    if (b === 0)
        return u === 0 ? n % m === 0 : DAY % m === 0;
    return u === b ? n % m === 0 : b === 1 && m === 1 && u > 1;
}
export class Clock {
    zone;
    session;
    constructor(zone, session) {
        this.zone = zone;
        this.session = session;
    }
    entry(t) {
        let low = 0;
        let high = this.zone.length >> 1;
        while (low < high) {
            const middle = (low + high) >> 1;
            if (this.zone[2 * middle] <= t)
                low = middle + 1;
            else
                high = middle;
        }
        return Math.max(0, low - 1);
    }
    local(t) {
        return this.zone.length ? t + this.zone[2 * this.entry(t) + 1] * 1000 : t;
    }
    firstAt(local) {
        const zone = this.zone;
        const count = zone.length >> 1;
        if (count === 0)
            return local;
        const high = local + MAX_OFFSET;
        let best = high;
        for (let e = this.entry(local - MAX_OFFSET); e <= this.entry(high); e++) {
            const end = e + 1 < count ? zone[2 * e + 2] : Infinity;
            const candidate = Math.max(e === 0 ? -Infinity : zone[2 * e], local - zone[2 * e + 1] * 1000);
            if (candidate < end && candidate < best)
                best = candidate;
        }
        return best;
    }
    dayStart(day) {
        return this.firstAt(day * DAY + this.session);
    }
    day(t) {
        let day = Math.floor((this.local(t) - this.session) / DAY);
        let start = this.dayStart(day);
        for (let i = 0; i < 4; i++) {
            if (start > t)
                start = this.dayStart(--day);
            else if (this.dayStart(day + 1) <= t)
                start = this.dayStart(++day);
            else
                break;
        }
        return day;
    }
    start([unit, n], t) {
        if (unit === 0)
            return Math.floor((t - this.session) / n) * n + this.session;
        const day = this.day(t);
        if (unit === 1)
            return this.dayStart(Math.floor(day / n) * n);
        if (unit === 2)
            return this.dayStart(Math.floor(Math.floor((day + 3) / 7) / n) * n * 7 - 3);
        const date = new Date(day * DAY);
        const first = Math.floor((date.getUTCFullYear() * 12 + date.getUTCMonth()) / n) * n;
        return this.dayStart(Date.UTC(Math.floor(first / 12), first % 12, 1) / DAY);
    }
}

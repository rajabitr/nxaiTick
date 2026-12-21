export const PROTOCOL_VERSION = 1;
export const COALESCED_EVENTS = new Set(['crosshair', 'range']);
export function encodeBatch(messages, handleOf) {
    return JSON.stringify({ nxt: PROTOCOL_VERSION, m: messages }, function replacer(key, value) {
        const raw = this[key];
        if (typeof raw === 'number')
            return Number.isFinite(raw) ? raw : { $n: String(raw) };
        if (raw === null || typeof raw !== 'object')
            return value;
        if (raw instanceof Date)
            return raw.getTime();
        if (ArrayBuffer.isView(raw))
            return Array.from(raw, (n) => (Number.isFinite(n) ? n : { $n: String(n) }));
        if (raw instanceof Error)
            return { $error: errorFields(raw) };
        const handle = handleOf?.(raw);
        if (handle !== undefined)
            return { $h: handle };
        return value;
    });
}
export function errorFields(error) {
    const fields = { name: error.name, message: error.message };
    for (const [k, v] of Object.entries(error))
        if (v === null || typeof v !== 'object')
            fields[k] = v;
    return fields;
}
export function toError(fields) {
    if (fields instanceof Error)
        return fields;
    const record = (fields && typeof fields === 'object' ? fields : { message: String(fields) });
    const error = new Error(String(record.message ?? 'nxaiTick: unknown error'));
    for (const [k, v] of Object.entries(record))
        if (k !== 'message')
            error[k] = v;
    return error;
}
export function decodeBatch(json, hooks = {}) {
    const batch = JSON.parse(json, (_key, value) => {
        if (value === null || typeof value !== 'object' || Array.isArray(value))
            return value;
        const keys = Object.keys(value);
        if (keys.length !== 1 || keys[0][0] !== '$')
            return value;
        switch (keys[0]) {
            case '$n':
                return Number(value.$n);
            case '$h':
                return hooks.handle ? hooks.handle(value.$h) : value;
            case '$feed':
                return hooks.feed ? hooks.feed() : value;
            case '$error':
                return toError(value.$error);
            default:
                return value;
        }
    });
    if (!batch || typeof batch !== 'object' || typeof batch.nxt !== 'number' || !Array.isArray(batch.m)) {
        throw new Error('nxaiTick bridge: a message is not a batch {"nxt":version,"m":[…]}');
    }
    return { version: batch.nxt, messages: batch.m };
}

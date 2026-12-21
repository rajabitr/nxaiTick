import { NO_ORDER, decimal, readSimEvents, toNumber as unitsToNumber, units, writeBacktestRun, writeOrderCancel, writeOrderModify, writeOrderPlace, writePositionClose, writeSimBars, writeSimConfigure, writeSimTick, writeStrategyReply, } from './sim-protocol.js';
import { SimCore, compileSide, loadSide } from './wasm-module.js';
class PageBackend {
    core;
    constructor(core) {
        this.core = core;
    }
    open = async () => (await this.core).open();
    run = async (engine, bytes, maxBars) => (await this.core).run(engine, bytes, maxBars);
    close(engine) {
        void this.core.then((core) => core.close(engine), () => { });
    }
    terminate() { }
}
class WorkerBackend {
    worker;
    waiting = new Map();
    next = 1;
    constructor(module) {
        this.worker = new Worker(new URL('./sim-worker.js', import.meta.url), { type: 'module' });
        this.worker.onmessage = ({ data }) => {
            const pending = this.waiting.get(data.id);
            this.waiting.delete(data.id);
            if (data.error !== undefined)
                pending?.[1](new Error(data.error));
            else
                pending?.[0](data.value);
        };
        this.worker.onerror = (event) => this.fail(new Error(`nxaiTick: the simulator's worker failed (${event.message})`));
        this.worker.postMessage({ op: 'init', module });
    }
    ask(message, transfer = []) {
        const id = this.next++;
        return new Promise((resolve, reject) => {
            this.waiting.set(id, [resolve, reject]);
            this.worker.postMessage({ ...message, id }, transfer);
        });
    }
    open = () => this.ask({ op: 'open' });
    run = (engine, bytes, maxBars) => {
        const copy = bytes.slice();
        return this.ask({ op: 'run', engine, bytes: copy, step: maxBars }, [copy.buffer]);
    };
    close(engine) {
        this.worker.postMessage({ op: 'close', engine });
    }
    fail(error) {
        for (const [, reject] of this.waiting.values())
            reject(error);
        this.waiting.clear();
    }
    terminate() {
        this.worker.terminate();
        this.fail(new Error('nxaiTick: the simulator was destroyed'));
    }
}
const SIDES = ['buy', 'sell'];
const TYPES = ['market', 'limit', 'stop', 'stop-limit'];
const STATUSES = ['working', 'filled', 'cancelled', 'rejected'];
const ROLES = ['entry', 'stop-loss', 'take-profit', 'liquidation', 'end-of-data'];
const REASONS = ['none', 'host', 'oco', 'flat', 'margin'];
const encoder = new TextEncoder();
const LIMIT = 2n ** 53n;
const I64_MIN = -(2n ** 63n);
const I64_MAX = 2n ** 63n - 1n;
const num = (value) => (value < LIMIT && value > -LIMIT ? Number(value) / 1e8 : unitsToNumber(value));
const orNull = (value) => (value === 0n ? null : num(value));
const idOf = (id) => (id === NO_ORDER ? null : Number(id));
const choice = (list, value, what) => {
    const index = list.indexOf(value);
    if (index < 0)
        throw new Error(`nxaiTick: ${what} ${JSON.stringify(value)} is not one of ${list.join(', ')}`);
    return index;
};
const label = (value, what) => {
    const bytes = encoder.encode(typeof value === 'string' ? value : '');
    if ((value !== undefined && typeof value !== 'string') || bytes.length > 64)
        throw new Error(`nxaiTick: ${what} is not a string of at most 64 bytes`);
    return bytes;
};
export function wireConfig(config = {}) {
    const fx = (key, fallback) => units(config[key] ?? fallback, key);
    const taker = fx('takerFee', '0.0004');
    let slippageKind = 0;
    let slippageN = 0;
    let atrMult = 0n;
    const slip = config.slippage ?? 'none';
    const parts = typeof slip === 'string' ? slip.split(':') : undefined;
    if (parts ? parts[0] === 'ticks' && parts.length === 2 : 'ticks' in slip) {
        slippageKind = 1;
        slippageN = parts ? Number(parts[1]) : slip.ticks;
    }
    else if (parts ? parts[0] === 'atr' && parts.length === 3 : 'atr' in slip) {
        slippageKind = 2;
        atrMult = units(parts ? parts[1] : slip.atr, 'slippage ATR multiple');
        slippageN = parts ? Number(parts[2]) : slip.length;
    }
    else if (slip !== 'none')
        throw new Error(`nxaiTick: slippage ${JSON.stringify(slip)} is not 'none', 'ticks:N' or 'atr:MULT:LEN'`);
    if (!Number.isInteger(slippageN) || slippageN < 0 || slippageN > 0xffffffff)
        throw new Error(`nxaiTick: slippage ${JSON.stringify(slip)} has no whole number of ticks or bars`);
    return {
        balance: fx('balance', 10000),
        leverage: fx('leverage', 1),
        maintenance: fx('maintenance', 0),
        makerFee: config.makerFee === undefined ? taker : fx('makerFee', 0),
        takerFee: taker,
        fixedFee: fx('fixedFee', 0),
        spread: fx('spread', 0),
        tickSize: fx('tickSize', 0),
        qtyStep: fx('qtyStep', 0),
        slippageKind,
        slippageN,
        atrMult,
        positionMode: 0,
        policy: label(config.policy, 'policy'),
        currency: label(config.currency, 'currency'),
    };
}
export function wireOrder(order, clientId) {
    if (order === null || typeof order !== 'object')
        throw new Error('nxaiTick: an order is an object such as { side: "buy", qty: 1 }');
    const type = choice(TYPES, order.type ?? 'market', 'order type');
    const has = (value) => value !== undefined && value !== null;
    const oco = order.oco ?? 0;
    if (!Number.isInteger(oco) || oco < 0 || oco > 0xffffffff)
        throw new Error(`nxaiTick: OCO group ${oco} is not a whole number`);
    return {
        side: choice(SIDES, order.side, 'order side'),
        type,
        flags: (order.reduceOnly ? 1 : 0) | (has(order.stopLoss) ? 2 : 0) | (has(order.takeProfit) ? 4 : 0) | (oco ? 8 : 0),
        oco,
        qty: units(order.qty, 'order qty'),
        price: type === 0 ? 0n : units(order.price, 'order price'),
        trigger: type === 3 ? units(order.trigger, 'order trigger') : 0n,
        stopLoss: has(order.stopLoss) ? units(order.stopLoss, 'stop-loss') : 0n,
        takeProfit: has(order.takeProfit) ? units(order.takeProfit, 'take-profit') : 0n,
        tag: order.tag ?? 0,
        clientId,
    };
}
const orderOf = (u) => ({
    id: idOf(u.orderId),
    clientId: u.clientId,
    status: STATUSES[u.status] ?? 'rejected',
    cancelReason: REASONS[u.cancelReason] ?? 'none',
    role: ROLES[u.role] ?? 'entry',
    side: SIDES[u.side] ?? 'buy',
    type: TYPES[u.type] ?? 'market',
    qty: num(u.qty),
    price: num(u.price),
    trigger: orNull(u.trigger),
    stopLoss: orNull(u.stopLoss),
    takeProfit: orNull(u.takeProfit),
    reduceOnly: (u.flags & 1) !== 0,
    triggered: (u.flags & 2) !== 0,
    tag: u.tag,
});
const positionOf = (p) => ({
    id: 1,
    qty: num(p.qty),
    avgPrice: num(p.avgPrice),
    unrealized: num(p.unrealized),
    mark: num(p.mark),
    stopLossOrder: idOf(p.stopLossOrder),
    stopLoss: orNull(p.stopLoss),
    takeProfitOrder: idOf(p.takeProfitOrder),
    takeProfit: orNull(p.takeProfit),
});
const FLAT = Object.freeze({ id: 1, qty: 0, avgPrice: 0, unrealized: 0, mark: 0, stopLossOrder: null, stopLoss: null, takeProfitOrder: null, takeProfit: null });
function jsonNumber(value, key) {
    if (typeof value === 'number' && Number.isFinite(value))
        return JSON.stringify(value);
    if (typeof value === 'string' && /^-?\d+(\.\d+)?$/.test(value))
        return value;
    throw new Error(`nxaiTick: parameter ${key} ${JSON.stringify(value)} is not a number`);
}
function reportOf(text) {
    const report = JSON.parse(text);
    Object.defineProperty(report, 'raw', { value: text });
    return report;
}
const join = (parts) => {
    const out = new Uint8Array(parts.reduce((n, p) => n + p.length, 0));
    let at = 0;
    for (const part of parts) {
        out.set(part, at);
        at += part.length;
    }
    return out;
};
const STEP_BARS = 4096;
const YIELD_MS = 24;
const now = () => globalThis.performance?.now() ?? Date.now();
function actionsOf(actions, index) {
    if (actions === undefined || actions === null)
        return [];
    if (!Array.isArray(actions))
        throw new Error(`nxaiTick: the strategy returned ${String(actions)} on bar ${index}, not a list of actions`);
    return actions.map((a) => {
        if (a?.action === 'place')
            return { kind: 1, orderId: 0n, order: wireOrder(a, a.clientId ?? 0) };
        if (a?.action === 'cancel')
            return { kind: 2, orderId: BigInt(a.id) };
        if (a?.action === 'cancelAll')
            return { kind: 3, orderId: 0n };
        if (a?.action === 'close')
            return { kind: 4, orderId: 0n, order: { ...wireOrder({ side: 'buy', qty: 0 }, 0), qty: a.qty === undefined ? 0n : units(a.qty, 'close qty') } };
        throw new Error(`nxaiTick: the strategy returned ${JSON.stringify(a)} on bar ${index}: an action is place, cancel, cancelAll or close`);
    });
}
function contextOf(call, params, state) {
    return {
        index: call.barIndex,
        time: call.time,
        open: num(call.open),
        high: num(call.high),
        low: num(call.low),
        close: num(call.close),
        volume: num(call.volume),
        position: { qty: num(call.positionQty), avgPrice: num(call.avgPrice) },
        balance: num(call.balance),
        equity: num(call.equity),
        orders: call.orders.map((o) => ({ id: Number(o.orderId), clientId: o.clientId, side: SIDES[o.side], type: TYPES[o.type], role: ROLES[o.role], qty: num(o.qty), price: num(o.price) })),
        params,
        state,
    };
}
class Simulator {
    orders = new Map();
    position = FLAT;
    account = null;
    time = null;
    module;
    useWorkers;
    maxWorkers;
    workers = [];
    page;
    paper;
    chain = Promise.resolve();
    handlers = new Map();
    nextClient = 1;
    nextRequest = 1;
    destroyed = false;
    constructor(options) {
        this.module = compileSide(options.wasm ?? new URL('./nxt-sim.wasm', import.meta.url), 'nxt-sim.wasm');
        this.module.catch(() => { });
        const cores = globalThis.navigator?.hardwareConcurrency ?? 2;
        this.maxWorkers = Math.max(0, Math.floor(options.workers ?? Math.min(4, Math.max(1, cores - 1))));
        this.useWorkers = typeof Worker === 'function' && this.maxWorkers > 0;
    }
    on(name, handler) {
        let set = this.handlers.get(name);
        if (!set)
            this.handlers.set(name, (set = new Set()));
        set.add(handler);
        return () => set.delete(handler);
    }
    emit(name, value) {
        for (const handler of this.handlers.get(name) ?? []) {
            try {
                handler(value);
            }
            catch (error) {
                if (name !== 'error')
                    this.emit('error', error instanceof Error ? error : new Error(String(error)));
            }
        }
    }
    pageBackend() {
        return (this.page ??= new PageBackend(loadSide(this.module, 'nxs', 'nxt-sim.wasm').then((side) => new SimCore(side))));
    }
    async pool(count) {
        if (!this.useWorkers)
            return [this.pageBackend()];
        const module = await this.module;
        while (this.workers.length < Math.max(1, Math.min(count, this.maxWorkers)))
            this.workers.push(new WorkerBackend(module));
        return this.workers.slice(0, Math.max(1, Math.min(count, this.maxWorkers)));
    }
    alive() {
        if (this.destroyed)
            throw new Error('nxaiTick: the simulator was destroyed');
    }
    send(bytes) {
        const run = this.chain.then(async () => {
            this.alive();
            this.paper ??= this.pool(1).then(async ([backend]) => [backend, await backend.open()]);
            const [backend, engine] = await this.paper;
            const events = await backend.run(engine, bytes, 0);
            const orders = [];
            const rejected = [];
            const later = [];
            readSimEvents(events, {
                order: (u) => {
                    orders.push(u);
                    const order = orderOf(u);
                    if (order.id !== null) {
                        if (order.status === 'working')
                            this.orders.set(order.id, order);
                        else
                            this.orders.delete(order.id);
                    }
                    later.push(() => this.emit('order', order));
                },
                fill: (f) => {
                    const fill = {
                        orderId: idOf(f.orderId),
                        time: f.time,
                        side: SIDES[f.side],
                        role: ROLES[f.role],
                        liquidity: f.liquidity ? 'taker' : 'maker',
                        tag: f.tag,
                        qty: num(f.qty),
                        price: num(f.price),
                        fee: num(f.fee),
                        realized: num(f.realized),
                    };
                    later.push(() => this.emit('fill', fill));
                },
                position: (p) => {
                    const position = (this.position = positionOf(p));
                    later.push(() => this.emit('position', position));
                },
                account: (a) => {
                    const account = (this.account = {
                        balance: num(a.balance),
                        equity: num(a.equity),
                        realized: num(a.realized),
                        fees: num(a.fees),
                        initialMargin: num(a.initialMargin),
                        freeMargin: num(a.freeMargin),
                        available: num(a.available),
                        currency: a.currency,
                    });
                    later.push(() => this.emit('account', account));
                },
                rejected: (r) => {
                    rejected.push(r);
                    later.push(() => this.emit('rejected', { ...r }));
                },
            });
            for (const report of later)
                report();
            return { orders, rejected };
        });
        this.chain = run.catch(() => { });
        return run;
    }
    async command(bytes, tag) {
        const { orders, rejected } = await this.send(bytes);
        const refused = rejected.find((r) => r.tag === tag);
        if (refused)
            throw new Error(`nxaiTick: ${refused.message}`);
        return orders;
    }
    async configure(config) {
        await this.command(writeSimConfigure(wireConfig(config)), 0x60);
    }
    async bars(bars) {
        const times = Array.isArray(bars) ? bars.map((bar) => bar.time) : bars.time;
        const bytes = writeSimBars(1, bars);
        if (times.length)
            this.time = times[times.length - 1];
        await this.command(bytes, 0x61);
    }
    async tick(tick) {
        const time = tick?.time instanceof Date ? tick.time.getTime() : tick?.time;
        if (!Number.isSafeInteger(time))
            throw new Error(`nxaiTick: tick time ${String(time)} is not a time in milliseconds`);
        const bytes = writeSimTick(time, units(tick.price, 'tick price'), units(tick.size ?? 0, 'tick size'));
        this.time = time;
        await this.command(bytes, 0x62);
    }
    async place(order) {
        const clientId = this.nextClient++;
        if (this.nextClient > 0xffffffff)
            this.nextClient = 1;
        const { orders, rejected } = await this.send(writeOrderPlace(wireOrder(order, clientId)));
        const update = orders.find((u) => u.clientId === clientId);
        if (!update || update.status === 3) {
            throw new Error(`nxaiTick: ${rejected.find((r) => r.tag === 0x63)?.message ?? 'the order was refused'}`);
        }
        return orderOf(update);
    }
    async modify(id, changes) {
        const c = changes ?? {};
        const has = (value) => value !== undefined;
        const flags = (has(c.price) ? 1 : 0) |
            (has(c.trigger) ? 2 : 0) |
            (has(c.qty) ? 4 : 0) |
            (has(c.stopLoss) && c.stopLoss !== null ? 8 : 0) |
            (has(c.takeProfit) && c.takeProfit !== null ? 16 : 0) |
            (c.stopLoss === null ? 32 : 0) |
            (c.takeProfit === null ? 64 : 0);
        const fx = (value, what) => (value === undefined || value === null ? 0n : units(value, what));
        const orders = await this.command(writeOrderModify(BigInt(id), flags, fx(c.price, 'price'), fx(c.trigger, 'trigger'), fx(c.qty, 'qty'), fx(c.stopLoss, 'stop-loss'), fx(c.takeProfit, 'take-profit')), 0x64);
        const update = orders.find((u) => u.orderId === BigInt(id));
        return update ? orderOf(update) : this.orders.get(id);
    }
    async cancel(id) {
        await this.command(writeOrderCancel(id === 'all' ? NO_ORDER : BigInt(id)), 0x65);
    }
    async close(_positionId = 1, qty) {
        const clientId = this.nextClient++;
        await this.command(writePositionClose(qty === undefined ? 0n : units(qty, 'close qty'), clientId), 0x66);
    }
    backtest(options) {
        return (async () => {
            this.alive();
            const [backend] = typeof options?.strategy === 'function' ? [this.pageBackend()] : await this.pool(1);
            return this.run(backend, options);
        })();
    }
    async run(backend, options) {
        if (options === null || typeof options !== 'object')
            throw new Error('nxaiTick: a backtest needs { strategy, bars }');
        const { strategy, params = {}, config = {}, range = {} } = options;
        const host = typeof strategy === 'function' ? strategy : undefined;
        let name;
        let json;
        const strings = {};
        if (host) {
            for (const [key, value] of Object.entries(params))
                strings[key] = String(value);
            name = 'host';
            json = JSON.stringify({ name: options.name ?? 'host', params: strings });
        }
        else if (typeof strategy === 'string') {
            name = strategy;
            json = `{${Object.entries(params)
                .map(([key, value]) => `${JSON.stringify(key)}:${jsonNumber(value, key)}`)
                .join(',')}}`;
        }
        else
            throw new Error(`nxaiTick: strategy ${String(strategy)} is not a name nor a function`);
        const bound = (value, fallback, what) => {
            if (value === undefined)
                return fallback;
            if (!Number.isSafeInteger(value))
                throw new Error(`nxaiTick: range ${what} ${value} is not a time in milliseconds`);
            return BigInt(value);
        };
        const ppy = config.periodsPerYear ?? 0;
        if (!Number.isSafeInteger(ppy) || ppy < 0)
            throw new Error(`nxaiTick: periodsPerYear ${ppy} is not a whole number`);
        const requestId = this.nextRequest++;
        let input = join([
            writeSimConfigure(wireConfig(config)),
            writeSimBars(0, options.bars),
            writeBacktestRun(requestId, !!config.closeAtEnd, bound(range.from, I64_MIN, 'from'), bound(range.to, I64_MAX, 'to'), BigInt(ppy), encoder.encode(name), encoder.encode(json)),
        ]);
        const engine = await backend.open();
        const state = {};
        let rested = now();
        try {
            for (;;) {
                const events = await backend.run(engine, input, host ? 0 : STEP_BARS);
                let result;
                let call;
                let refused;
                readSimEvents(events, {
                    progress: (request, done, total) => {
                        const progress = { requestId: request, done: Number(done), total: Number(total) };
                        options.onProgress?.(progress);
                        this.emit('progress', progress);
                    },
                    result: (_request, status, text) => (result = [status, text]),
                    call: (c) => (call = c),
                    rejected: (r) => {
                        if (r.tag === 0x60 || r.tag === 0x61)
                            refused ??= r;
                        else
                            this.emit('rejected', { ...r });
                    },
                });
                if (refused)
                    throw new Error(`nxaiTick: ${refused.message}`);
                if (result) {
                    if (result[0] !== 0)
                        throw new Error(`nxaiTick: the backtest ${result[0] === 2 ? 'was cancelled' : 'failed'}: ${result[1]}`);
                    return reportOf(result[1]);
                }
                input = new Uint8Array(0);
                if (call && host) {
                    const c = call;
                    input = writeStrategyReply(c.requestId, c.barIndex, actionsOf(host(contextOf(c, strings, state)), c.barIndex));
                    if (now() - rested > YIELD_MS) {
                        await new Promise((resolve) => setTimeout(resolve, 0));
                        rested = now();
                    }
                }
                this.alive();
            }
        }
        finally {
            backend.close(engine);
        }
    }
    async sweep(grid, options) {
        this.alive();
        if (grid === null || typeof grid !== 'object')
            throw new Error('nxaiTick: a grid is an object of axes such as { fast: [5, 10], slow: [20, 30] }');
        const axes = Object.entries(grid);
        for (const [key, values] of axes)
            if (!Array.isArray(values))
                throw new Error(`nxaiTick: grid axis ${key} is not a list of values`);
        const count = axes.reduce((n, [, values]) => n * values.length, 1);
        const point = (index) => {
            const values = {};
            for (let k = axes.length - 1; k >= 0; k--) {
                const list = axes[k][1];
                values[axes[k][0]] = list[index % list.length];
                index = Math.floor(index / list.length);
            }
            return Object.fromEntries(axes.map(([key]) => [key, values[key]]));
        };
        const backends = typeof options?.strategy === 'function' ? [this.pageBackend()] : await this.pool(options?.workers ?? this.maxWorkers);
        const rows = new Array(count);
        let next = 0;
        await Promise.all(backends.map(async (backend) => {
            while (next < count) {
                const index = next++;
                const params = point(index);
                const report = await this.run(backend, { ...options, params: { ...options.params, ...params } });
                rows[index] = { index, params, metrics: report.metrics, report };
            }
        }));
        return rows;
    }
    destroy() {
        if (this.destroyed)
            return;
        this.destroyed = true;
        for (const worker of this.workers)
            worker.terminate();
        this.workers.length = 0;
        this.handlers.clear();
    }
}
export function createSim(options = {}) {
    return new Simulator(options);
}
const LINE_KINDS = { market: 'market', limit: 'limit', stop: 'stop', 'stop-limit': 'stop-limit' };
const LAST_LINE = 0xffff_fffe;
const SHORT = { market: 'MKT', limit: 'LMT', stop: 'STP', 'stop-limit': 'STP LMT' };
const qtyText = (qty) => decimal(units(Math.abs(qty), 'qty'));
export function connectSim(chart, sim) {
    const lines = new Set();
    const since = new Map();
    const show = (order) => {
        const exit = order.role === 'stop-loss' || order.role === 'take-profit';
        if (order.id === null || (order.role !== 'entry' && !exit) || order.id >= LAST_LINE)
            return;
        const line = order.id + 1;
        if (order.status !== 'working') {
            since.delete(line);
            if (lines.delete(line))
                chart.trading.removeOrder(line);
            return;
        }
        lines.add(line);
        if (!since.has(line))
            since.set(line, sim.time ?? undefined);
        const stopLimit = order.type === 'stop-limit';
        chart.trading.setOrder({
            id: line,
            side: order.side,
            kind: order.role === 'take-profit' ? 'take-profit' : LINE_KINDS[order.type],
            price: order.price,
            price2: stopLimit && order.trigger !== null ? order.trigger : undefined,
            qty: qtyText(order.qty),
            label: exit ? (order.role === 'stop-loss' ? 'SL' : 'TP') : SHORT[order.type],
            draggable: order.type !== 'market',
            since: since.get(line),
        });
    };
    const showPosition = (p) => {
        if (p.qty === 0)
            return chart.trading.removePosition(1);
        chart.trading.setPosition({
            id: 1,
            side: p.qty > 0 ? 'long' : 'short',
            price: p.avgPrice,
            qty: qtyText(p.qty),
            pnl: p.unrealized,
        });
    };
    const report = (error) => console.warn(error instanceof Error ? error.message : error);
    const off = [
        sim.on('order', show),
        sim.on('position', showPosition),
        sim.on('rejected', (r) => {
            if (r.tag === 0x64)
                for (const order of sim.orders.values())
                    show(order);
            if (r.tag === 0x64)
                showPosition(sim.position);
        }),
        chart.on('order:drag', ({ id, which, price, phase }) => {
            if (phase === 'done' && lines.has(id))
                sim.modify(id - 1, which === 'price2' ? { trigger: price } : { price }).catch(report);
        }),
        chart.on('order:cancel', ({ id }) => lines.has(id) && sim.cancel(id - 1).catch(report)),
        chart.on('position:close', () => sim.close(1).catch(report)),
    ];
    for (const order of sim.orders.values())
        show(order);
    showPosition(sim.position);
    return () => {
        for (const stop of off)
            stop();
        for (const id of lines)
            chart.trading.removeOrder(id);
        lines.clear();
        since.clear();
        chart.trading.removePosition(1);
    };
}

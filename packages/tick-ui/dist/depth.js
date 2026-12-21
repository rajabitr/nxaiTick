import { define, h, rove, UiElement } from './dom.js';
import { digits, en, t } from './i18n.js';
Object.assign(en, {
    'dom.title': 'Depth of market',
    'dom.price': 'Price',
    'dom.size': 'Size',
    'dom.total': 'Total',
    'dom.group': 'Grouping',
    'dom.spread': 'Spread',
    'dom.bid': 'Bid {price}, size {size}, total {total}',
    'dom.ask': 'Ask {price}, size {size}, total {total}',
    'dom.empty': 'No orders',
});
const GROUPS = [1, 2, 5, 10, 25, 50, 100, 250, 500, 1000];
export function decimalsOf(x) {
    const [m, e] = String(Math.abs(+x.toPrecision(12))).split('e');
    return Math.max(0, Math.min(12, (m.split('.')[1] ?? '').length - (Number(e) || 0)));
}
export function quantity(n) {
    const a = Math.abs(n);
    return a >= 1e6 ? `${(n / 1e6).toFixed(2)}M` : a >= 1e4 ? `${(n / 1e3).toFixed(1)}K` : n.toFixed(a >= 1000 ? 1 : a >= 10 ? 3 : a >= 1 ? 4 : 5);
}
export function ladder(levels, bid, tick, group, count) {
    const sums = new Map();
    for (const [price, size] of levels) {
        const k = Math.round(price / tick);
        const g = (bid ? Math.floor(k / group) : Math.ceil(k / group)) * group;
        sums.set(g, (sums.get(g) ?? 0) + size);
    }
    const sorted = [...sums].sort((a, b) => (bid ? b[0] - a[0] : a[0] - b[0])).slice(0, count);
    let total = 0;
    return sorted.map(([k, size]) => [k, size, (total += size)]);
}
const CSS = `
:host{--up:var(--nxt-ui-up,#22ab94);--down:var(--nxt-ui-down,#f23645);display:flex;flex-direction:column;min-block-size:0;
background:var(--panel);font-variant-numeric:tabular-nums;--row:var(--nxt-dom-row,20px)}
.hd{display:flex;align-items:center;gap:8px;padding:6px 10px;border-block-end:1px solid var(--line)}
.hd b{flex:1;font-weight:600}
.hd select{block-size:26px;font-size:12px}
.cols,.r{display:grid;grid-template-columns:1fr 1fr 1fr;align-items:center;column-gap:6px;padding:0 10px}
.cols{block-size:24px;color:var(--mute);font-size:11px;border-block-end:1px solid var(--line)}
.cols span+span,.r .s,.r .c{text-align:end}
.lst{display:flex;flex-direction:column;flex:1;min-block-size:0;justify-content:flex-end;overflow:hidden}
.bids{justify-content:flex-start}
.r{position:relative;block-size:var(--row);inline-size:100%;border:0;background:transparent;color:var(--fg);cursor:pointer;font-size:12px;text-align:start;isolation:isolate}
.r:disabled{cursor:default}
.r:not(:disabled):hover{background:var(--hover)}
.r span{position:relative;white-space:nowrap;overflow:hidden}
.bar{position:absolute!important;inset-block:1px;inset-inline-end:0;z-index:-1;transition:inline-size .12s linear}
.ask .p{color:var(--down)}
.bid .p{color:var(--up)}
.ask .cb{background:color-mix(in srgb,var(--down) 13%,transparent)}
.bid .cb{background:color-mix(in srgb,var(--up) 13%,transparent)}
.ask .lb{background:color-mix(in srgb,var(--down) 30%,transparent)}
.bid .lb{background:color-mix(in srgb,var(--up) 30%,transparent)}
.best .p{font-weight:700}
.best.ask{box-shadow:inset 0 -1px color-mix(in srgb,var(--down) 55%,transparent)}
.best.bid{box-shadow:inset 0 1px color-mix(in srgb,var(--up) 55%,transparent)}
.mid{display:flex;align-items:baseline;gap:10px;padding:5px 10px;border-block:1px solid var(--line);background:var(--raise)}
.mid b{font-size:15px}
.mid span{color:var(--mute);font-size:11px}
.empty{padding:16px 10px;color:var(--mute);text-align:center}
`;
export class NxtDom extends UiElement {
    static observedAttributes = ['rows', 'group', 'tick'];
    css = CSS;
    bids = new Map();
    asks = new Map();
    queued = false;
    inferred = 0;
    rowEls = [];
    midEl;
    shown = [];
    get rows() {
        return Math.max(1, Math.min(100, Number(this.getAttribute('rows')) || 12));
    }
    set rows(n) {
        this.setAttribute('rows', String(n));
    }
    get tick() {
        return Number(this.getAttribute('tick')) || this.inferred || 0.01;
    }
    set tick(n) {
        this.setAttribute('tick', String(n));
    }
    get group() {
        return Math.max(1, Math.round(Number(this.getAttribute('group')) || 1));
    }
    set group(n) {
        this.setAttribute('group', String(n));
    }
    attributeChangedCallback(name) {
        if (!this.root)
            return;
        if (name !== 'group')
            this.relocale();
        else {
            const select = this.root.querySelector('select');
            if (select)
                select.value = String(this.group);
            this.schedule();
        }
    }
    setBook(book) {
        this.bids.clear();
        this.asks.clear();
        this.inferred = 0;
        this.updateBook(book);
    }
    updateBook(book) {
        let places = decimalsOf(this.inferred || 1);
        for (const [side, levels] of [[this.bids, book.bids], [this.asks, book.asks]]) {
            for (const [p, s] of levels ?? []) {
                const price = +p;
                const size = +s;
                if (!Number.isFinite(price) || !Number.isFinite(size))
                    continue;
                if (size > 0)
                    side.set(price, size);
                else
                    side.delete(price);
                if (!this.hasAttribute('tick'))
                    places = Math.max(places, decimalsOf(price));
            }
        }
        const inferred = this.hasAttribute('tick') ? 0 : 10 ** -places;
        if (inferred !== this.inferred) {
            this.inferred = inferred;
            if (this.root)
                this.relocale();
        }
        this.schedule();
    }
    get best() {
        let bid;
        let ask;
        for (const p of this.bids.keys())
            if (bid === undefined || p > bid)
                bid = p;
        for (const p of this.asks.keys())
            if (ask === undefined || p < ask)
                ask = p;
        return { bid, ask };
    }
    render() {
        const n = this.rows;
        const row = (side, i) => h('button', { type: 'button', class: `r ${side}`, 'data-i': i, 'data-rove': '', tabindex: -1 }, h('span', { class: 'bar cb' }), h('span', { class: 'bar lb' }), h('span', { class: 'p' }), h('span', { class: 's' }), h('span', { class: 'c' }));
        const asks = Array.from({ length: n }, (_, i) => row('ask', i));
        const bids = Array.from({ length: n }, (_, i) => row('bid', n + i));
        this.rowEls = [...asks, ...bids];
        this.midEl = h('div', { class: 'mid' });
        const select = h('select', { 'data-k': 'group', 'aria-label': t('dom.group'), title: t('dom.group'), onchange: (e) => (this.group = +e.target.value) }, GROUPS.map((g) => h('option', { value: g, '.selected': g === this.group }, digits(String(+(g * this.tick).toPrecision(12))))));
        const body = h('div', { class: 'body', role: 'group', 'aria-label': t('dom.title'), style: 'display:flex;flex-direction:column;flex:1;min-block-size:0', onclick: (e) => this.press(e) }, h('div', { class: 'lst asks' }, asks), this.midEl, h('div', { class: 'lst bids' }, bids));
        rove(body, true);
        this.root.append(h('div', { class: 'hd' }, h('b', null, t('dom.title')), select), h('div', { class: 'cols', 'aria-hidden': 'true' }, h('span', null, t('dom.price')), h('span', null, t('dom.size')), h('span', null, t('dom.total'))), body);
        this.paint();
    }
    press(e) {
        const el = e.target.closest?.('.r');
        const level = el && this.shown[+el.dataset.i];
        if (level)
            this.dispatchEvent(new CustomEvent('nxt-level', { detail: level, bubbles: true, composed: true }));
    }
    schedule() {
        if (this.queued || !this.root)
            return;
        if (typeof requestAnimationFrame !== 'function')
            return this.paint();
        this.queued = true;
        requestAnimationFrame(() => {
            this.queued = false;
            this.paint();
        });
    }
    paint() {
        const n = this.rows;
        if (this.rowEls.length !== 2 * n)
            return;
        const tick = this.tick;
        const group = this.group;
        const step = +(tick * group).toPrecision(12);
        const places = decimalsOf(step);
        const asks = ladder(this.asks, false, tick, group, n);
        const bids = ladder(this.bids, true, tick, group, n);
        const most = Math.max(asks.at(-1)?.[2] ?? 0, bids.at(-1)?.[2] ?? 0) || 1;
        const biggest = Math.max(...asks.map((l) => l[1]), ...bids.map((l) => l[1]), 0) || 1;
        const price = (k) => digits((k * tick).toFixed(places));
        const fill = (el, side, level, best, i) => {
            const [cb, lb, p, s, c] = el.children;
            this.shown[i] = level && { price: +(level[0] * tick).toFixed(places), side, size: level[1], total: level[2] };
            el.disabled = !level;
            el.classList.toggle('best', best && !!level);
            p.textContent = level ? price(level[0]) : '';
            s.textContent = level ? digits(quantity(level[1])) : '';
            c.textContent = level ? digits(quantity(level[2])) : '';
            cb.style.inlineSize = level ? `${(100 * level[2]) / most}%` : '0';
            lb.style.inlineSize = level ? `${(100 * level[1]) / biggest}%` : '0';
            if (level)
                el.setAttribute('aria-label', t(side === 'ask' ? 'dom.ask' : 'dom.bid', { price: p.textContent, size: s.textContent, total: c.textContent }));
            else
                el.removeAttribute('aria-label');
        };
        for (let i = 0; i < n; i++)
            fill(this.rowEls[i], 'ask', asks[n - 1 - i], i === n - 1, i);
        for (let i = 0; i < n; i++)
            fill(this.rowEls[n + i], 'bid', bids[i], i === 0, n + i);
        if (!this.rowEls.some((el) => el.getAttribute('tabindex') === '0')) {
            const first = this.rowEls[n - 1];
            first.setAttribute('tabindex', '0');
        }
        const mid = this.midEl;
        if (asks.length && bids.length) {
            const a = asks[0][0] * tick;
            const b = bids[0][0] * tick;
            const spread = Math.max(0, a - b);
            const m = (a + b) / 2;
            const midText = digits(m.toFixed(Math.min(12, places + 1)));
            const spreadText = `${t('dom.spread')} ${digits(spread.toFixed(places))} (${digits(((100 * spread) / m).toFixed(3))}%)`;
            if (mid.firstChild?.textContent !== midText || mid.lastChild?.textContent !== spreadText)
                mid.replaceChildren(h('b', null, midText), h('span', null, spreadText));
        }
        else if (mid.textContent !== t('dom.empty'))
            mid.replaceChildren(h('span', null, t('dom.empty')));
    }
}
define('nxt-dom', NxtDom);

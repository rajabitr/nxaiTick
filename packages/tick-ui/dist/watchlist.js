import { define, h, iconButton, rove, roveStart, UiElement } from './dom.js';
import { digits, en, isRtl, t } from './i18n.js';
Object.assign(en, {
    'wl.title': 'Watchlist',
    'wl.symbol': 'Symbol',
    'wl.last': 'Last',
    'wl.change': 'Chg',
    'wl.changePct': 'Chg %',
    'wl.trend': 'Trend',
    'wl.add': 'Add symbol',
    'wl.remove': 'Remove {symbol}',
    'wl.empty': 'No symbols yet',
    'wl.row': '{symbol}, last {last}, change {pct}',
});
const placesFor = (x) => (Math.abs(x) >= 1000 ? 2 : Math.abs(x) >= 1 ? 4 : Math.abs(x) >= 0.01 ? 6 : 8);
const CSS = `
:host{--up:var(--nxt-ui-up,#22ab94);--down:var(--nxt-ui-down,#f23645);display:flex;flex-direction:column;min-block-size:0;background:var(--panel);font-variant-numeric:tabular-nums;container-type:inline-size}
@container (max-width:340px){.chg{display:none}td.sp{inline-size:56px}canvas{inline-size:48px}}
.hd{display:flex;align-items:center;gap:8px;padding:8px 10px;border-block-end:1px solid var(--line)}
.hd b{flex:1;font-weight:600}
.hd span{color:var(--mute);font-size:12px}
.bd{flex:1;overflow:auto;min-block-size:0}
table{inline-size:100%;border-collapse:collapse;font-size:12px}
th{position:sticky;inset-block-start:0;background:var(--panel);z-index:1;padding:0;font-weight:500;color:var(--mute);text-align:end;border-block-end:1px solid var(--line)}
th button{inline-size:100%;block-size:26px;padding:0 8px;border:0;background:transparent;color:inherit;cursor:pointer;text-align:inherit;font-size:11px;white-space:nowrap}
th button:hover{color:var(--fg)}
th[aria-sort=ascending] button::after{content:" ▲";font-size:8px}
th[aria-sort=descending] button::after{content:" ▼";font-size:8px}
th:first-child,td:first-child{text-align:start}
td{padding:0 8px;block-size:30px;text-align:end;white-space:nowrap;border-block-end:1px solid color-mix(in srgb,var(--line) 55%,transparent)}
tr[data-s]{cursor:pointer}
tr[data-s]:hover{background:var(--hover)}
tr[aria-selected=true]{background:var(--acc-soft)}
tr[aria-selected=true] td:first-child{box-shadow:inset 2px 0 var(--acc)}
:host([dir=rtl]) tr[aria-selected=true] td:first-child{box-shadow:inset -2px 0 var(--acc)}
.sym{font-weight:600}
.up{color:var(--up)}
.down{color:var(--down)}
td.sp{padding:0 4px;inline-size:72px}
canvas{display:block;inline-size:64px;block-size:20px}
td.x{padding:0 2px;inline-size:28px}
td.x .ib{min-width:24px;inline-size:24px;block-size:24px;padding:0;opacity:0;color:var(--mute)}
tr:hover td.x .ib,td.x .ib:focus-visible{opacity:1}
.fu{animation:fu .9s ease-out}
.fd{animation:fd .9s ease-out}
@keyframes fu{from{background:color-mix(in srgb,var(--up) 38%,transparent)}}
@keyframes fd{from{background:color-mix(in srgb,var(--down) 38%,transparent)}}
form{display:flex;gap:6px;padding:8px 10px;border-block-start:1px solid var(--line)}
form input{flex:1;text-transform:uppercase}
form .ib{border:1px solid var(--line)}
.empty{padding:18px 10px;color:var(--mute);text-align:center}
`;
export class NxtWatchlist extends UiElement {
    css = CSS;
    rowsBy = new Map();
    order = [];
    removed = new Set();
    sortKey;
    sortDir = 1;
    queued = false;
    tbody;
    countEl;
    get symbols() {
        return [...this.order];
    }
    set symbols(list) {
        this.order = [];
        this.removed.clear();
        const old = this.rowsBy;
        this.rowsBy = new Map();
        for (const symbol of list)
            if (!this.rowsBy.has(symbol))
                this.rowsBy.set(symbol, old.get(symbol) ?? { symbol, trail: [] }), this.order.push(symbol);
        for (const row of old.values())
            if (!this.rowsBy.has(row.symbol))
                row.el?.remove();
        this.schedule();
    }
    get selected() {
        return this.getAttribute('selected');
    }
    set selected(symbol) {
        if (symbol == null)
            this.removeAttribute('selected');
        else
            this.setAttribute('selected', symbol);
        this.schedule();
    }
    get sort() {
        return this.sortKey && { key: this.sortKey, dir: this.sortDir };
    }
    set sort(sort) {
        this.sortKey = sort?.key;
        this.sortDir = sort?.dir ?? 1;
        if (this.root)
            this.relocale();
    }
    addSymbol(symbol) {
        this.removed.delete(symbol);
        if (this.rowsBy.has(symbol))
            return;
        this.rowsBy.set(symbol, { symbol, trail: [] });
        this.order.push(symbol);
        this.schedule();
    }
    removeSymbol(symbol) {
        const row = this.rowsBy.get(symbol);
        this.removed.add(symbol);
        if (!row)
            return;
        row.el?.remove();
        this.rowsBy.delete(symbol);
        this.order = this.order.filter((s) => s !== symbol);
        if (this.selected === symbol)
            this.removeAttribute('selected');
        this.schedule();
    }
    setQuotes(quotes) {
        for (const quote of quotes) {
            if (!quote || this.removed.has(quote.symbol) || !Number.isFinite(quote.last))
                continue;
            let row = this.rowsBy.get(quote.symbol);
            if (!row) {
                row = { symbol: quote.symbol, trail: [] };
                this.rowsBy.set(quote.symbol, row);
                this.order.push(quote.symbol);
            }
            const base = quote.open ?? (quote.change !== undefined ? quote.last - quote.change : undefined);
            row.change = quote.change ?? (quote.open !== undefined ? quote.last - quote.open : undefined);
            row.pct = quote.changePercent ?? (row.change !== undefined && base ? (100 * row.change) / base : undefined);
            row.quote = quote;
            if (!quote.history && row.trail.at(-1) !== quote.last) {
                row.trail.push(quote.last);
                if (row.trail.length > 60)
                    row.trail.shift();
            }
        }
        this.schedule();
    }
    get shown() {
        const key = this.sortKey;
        if (!key)
            return [...this.order];
        const value = (s) => {
            const row = this.rowsBy.get(s);
            return key === 'symbol' ? s : key === 'last' ? row.quote?.last : key === 'change' ? row.change : row.pct;
        };
        return [...this.order].sort((a, b) => {
            const x = value(a);
            const y = value(b);
            if (x === undefined || y === undefined)
                return x === undefined ? (y === undefined ? 0 : 1) : -1;
            return (typeof x === 'string' ? x.localeCompare(y) : x - y) * this.sortDir;
        });
    }
    render() {
        for (const row of this.rowsBy.values())
            row.el = row.drawn = row.shownLast = undefined;
        const header = (key, label, extra) => h('th', { scope: 'col', 'aria-sort': this.sortKey === key ? (this.sortDir > 0 ? 'ascending' : 'descending') : 'none', class: extra }, h('button', { type: 'button', 'data-k': `sort:${key}`, onclick: () => this.toggleSort(key) }, label));
        this.tbody = h('tbody');
        rove(this.tbody, true);
        this.countEl = h('span');
        const input = h('input', { type: 'text', 'data-k': 'add', placeholder: t('wl.add'), 'aria-label': t('wl.add'), autocomplete: 'off', spellcheck: 'false' });
        const submit = (e) => {
            e.preventDefault();
            const symbol = input.value.trim().toUpperCase();
            if (!symbol)
                return;
            input.value = '';
            const known = this.rowsBy.has(symbol);
            this.addSymbol(symbol);
            if (!known)
                this.dispatchEvent(new CustomEvent('nxt-add', { detail: { symbol }, bubbles: true, composed: true }));
        };
        this.root.append(h('div', { class: 'hd' }, h('b', null, t('wl.title')), this.countEl), h('div', { class: 'bd' }, h('table', { 'aria-label': t('wl.title') }, h('thead', null, h('tr', null, header('symbol', t('wl.symbol')), h('th', { scope: 'col', class: 'sp' }, h('span', { class: 'sr', style: 'position:absolute;clip-path:inset(50%)' }, t('wl.trend'))), header('last', t('wl.last')), header('change', t('wl.change'), 'chg'), header('pct', t('wl.changePct')), h('th', { class: 'x' }))), this.tbody)), h('form', { onsubmit: submit }, input, h('button', { type: 'submit', class: 'ib', title: t('wl.add'), 'aria-label': t('wl.add') }, '+')));
        this.paint();
    }
    toggleSort(key) {
        const first = key === 'symbol' ? 1 : -1;
        if (this.sortKey !== key)
            this.sort = { key, dir: first };
        else if (this.sortDir === first)
            this.sort = { key, dir: -first };
        else
            this.sort = undefined;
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
    rowEl(row) {
        const select = () => {
            this.selected = row.symbol;
            this.dispatchEvent(new CustomEvent('nxt-symbol', { detail: { symbol: row.symbol }, bubbles: true, composed: true }));
        };
        const remove = iconButton('close', t('wl.remove', { symbol: row.symbol }), {
            tabindex: -1,
            onclick: (e) => {
                e.stopPropagation();
                this.removeSymbol(row.symbol);
                this.dispatchEvent(new CustomEvent('nxt-remove', { detail: { symbol: row.symbol }, bubbles: true, composed: true }));
            },
        });
        return h('tr', {
            'data-s': row.symbol,
            'data-rove': '',
            tabindex: -1,
            onclick: select,
            onkeydown: (e) => {
                if (e.key === 'Enter' || e.key === ' ')
                    (e.preventDefault(), select());
                else if (e.key === 'Delete' || e.key === 'Backspace')
                    remove.click();
            },
        }, h('td', { class: 'sym' }, row.symbol), h('td', { class: 'sp' }, h('canvas', { width: 128, height: 40, 'aria-hidden': 'true' })), h('td', { class: 'last' }), h('td', { class: 'chg' }), h('td', { class: 'pct' }), h('td', { class: 'x' }, remove));
    }
    paint() {
        const body = this.tbody;
        if (!body)
            return;
        const shown = this.shown;
        const rtl = isRtl();
        this.countEl.textContent = digits(shown.length);
        let at = 0;
        for (const symbol of shown) {
            const row = this.rowsBy.get(symbol);
            const el = (row.el ??= this.rowEl(row));
            if (body.children[at] !== el)
                body.insertBefore(el, body.children[at] ?? null);
            at++;
            el.setAttribute('aria-selected', String(this.selected === symbol));
            const q = row.quote;
            const [, sp, last, chg, pct] = el.children;
            const places = q?.precision ?? placesFor(q?.last ?? 0);
            const sign = (row.change ?? 0) > 0 ? 'up' : (row.change ?? 0) < 0 ? 'down' : '';
            const signed = (x, d, suffix = '') => x === undefined ? '—' : (rtl ? '\u2066' : '') + digits(`${x > 0 ? '+' : ''}${x.toFixed(d)}${suffix}`) + (rtl ? '\u2069' : '');
            last.textContent = q ? digits(q.last.toFixed(places)) : '—';
            chg.textContent = signed(row.change, places);
            pct.textContent = signed(row.pct, 2, '%');
            chg.className = `chg ${sign}`;
            pct.className = `pct ${sign}`;
            el.setAttribute('aria-label', t('wl.row', { symbol, last: last.textContent, pct: pct.textContent }));
            if (q && row.shownLast !== undefined && q.last !== row.shownLast) {
                last.classList.remove('fu', 'fd');
                void last.offsetWidth;
                last.classList.add(q.last > row.shownLast ? 'fu' : 'fd');
            }
            row.shownLast = q?.last;
            this.spark(row, sp.firstChild);
        }
        roveStart(body);
        if (!shown.length)
            body.replaceChildren(h('tr', null, h('td', { colspan: 6, class: 'empty' }, t('wl.empty'))));
        else
            body.querySelector('.empty')?.parentElement?.remove();
    }
    spark(row, canvas) {
        const values = row.quote?.history ?? row.trail;
        const key = `${values.length}:${values[0]}:${values.at(-1)}:${this.getAttribute('theme')}`;
        const ctx = row.drawn === key ? null : canvas.getContext?.('2d');
        if (!ctx)
            return;
        row.drawn = key;
        const { width: w, height: hh } = canvas;
        ctx.clearRect(0, 0, w, hh);
        if (values.length < 2)
            return;
        let lo = Infinity;
        let hi = -Infinity;
        for (const v of values)
            (lo = Math.min(lo, v)), (hi = Math.max(hi, v));
        const span = hi - lo || 1;
        const x = (i) => (i / (values.length - 1)) * (w - 4) + 2;
        const y = (v) => hh - 3 - ((v - lo) / span) * (hh - 6);
        const style = getComputedStyle(this);
        const color = style.getPropertyValue?.(values.at(-1) >= values[0] ? '--up' : '--down').trim() || (values.at(-1) >= values[0] ? '#22ab94' : '#f23645');
        ctx.beginPath();
        values.forEach((v, i) => (i ? ctx.lineTo(x(i), y(v)) : ctx.moveTo(x(i), y(v))));
        ctx.lineWidth = 2;
        ctx.lineJoin = 'round';
        ctx.strokeStyle = color;
        ctx.stroke();
        ctx.lineTo(x(values.length - 1), hh);
        ctx.lineTo(x(0), hh);
        ctx.globalAlpha = 0.14;
        ctx.fillStyle = color;
        ctx.fill();
        ctx.globalAlpha = 1;
    }
}
define('nxt-watchlist', NxtWatchlist);

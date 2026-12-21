// `<nxt-dom>`: a depth-of-market ladder. The host feeds it the order book, `setBook` with a
// whole book and then `updateBook` with the levels that changed (size 0 removes a level); the
// chart core is not involved. Asks are above, bids below, either side of the mid and the
// spread. Each level shows its size and the size from the best price to it, with a bar for
// each. Levels group into multiples of the tick. A press on a level fires `nxt-level` with
// `{ price, side, size, total }`, for placing an order there. However often the book changes,
// the ladder is painted at most once per animation frame, into the same elements.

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

/** A level of the book: its price and the size resting there, as numbers or decimal strings. */
export type Level = readonly [price: number | string, size: number | string];

export interface Book {
  bids?: readonly Level[];
  asks?: readonly Level[];
}

/** The detail of `nxt-level`. */
export interface LevelDetail {
  /** The level's price; grouped, the price of its group. */
  price: number;
  side: 'bid' | 'ask';
  size: number;
  /** The size from the best price to this level. */
  total: number;
}

/** The grouping steps offered, in ticks. */
const GROUPS = [1, 2, 5, 10, 25, 50, 100, 250, 500, 1000];

/** The decimals of `x` as JavaScript writes it at its shortest (0.1 + 0.2 is taken as 0.3), up to 12. */
export function decimalsOf(x: number): number {
  const [m, e] = String(Math.abs(+x.toPrecision(12))).split('e');
  return Math.max(0, Math.min(12, (m.split('.')[1] ?? '').length - (Number(e) || 0)));
}

/** A size written short: 1.23456, 12.345, 1,234.5, 12.3K, 1.23M. */
export function quantity(n: number): string {
  const a = Math.abs(n);
  return a >= 1e6 ? `${(n / 1e6).toFixed(2)}M` : a >= 1e4 ? `${(n / 1e3).toFixed(1)}K` : n.toFixed(a >= 1000 ? 1 : a >= 10 ? 3 : a >= 1 ? 4 : 5);
}

/**
 * The `count` best levels of one side, grouped into steps of `group` ticks, best first. A bid
 * goes to the group at or below it, an ask to the group at or above it, so grouping never
 * makes the two sides meet. Each entry is `[price in ticks, size, total]`.
 */
export function ladder(levels: ReadonlyMap<number, number>, bid: boolean, tick: number, group: number, count: number): [number, number, number][] {
  const sums = new Map<number, number>();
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
  protected readonly css = CSS;
  private bids = new Map<number, number>();
  private asks = new Map<number, number>();
  private queued = false;
  private inferred = 0;
  private rowEls: HTMLButtonElement[] = [];
  private midEl?: HTMLElement;
  private shown: (LevelDetail | undefined)[] = [];

  /** Levels on each side. Attribute `rows`; default 12. */
  get rows(): number {
    return Math.max(1, Math.min(100, Number(this.getAttribute('rows')) || 12));
  }
  set rows(n: number) {
    this.setAttribute('rows', String(n));
  }

  /** The price increment. Attribute `tick`; left out, the finest step the prices show. */
  get tick(): number {
    return Number(this.getAttribute('tick')) || this.inferred || 0.01;
  }
  set tick(n: number) {
    this.setAttribute('tick', String(n));
  }

  /** The grouping: levels are summed into steps of this many ticks. Attribute `group`; default 1. */
  get group(): number {
    return Math.max(1, Math.round(Number(this.getAttribute('group')) || 1));
  }
  set group(n: number) {
    this.setAttribute('group', String(n));
  }

  attributeChangedCallback(name: string): void {
    if (!this.root) return;
    if (name !== 'group') this.relocale();
    else {
      const select = this.root.querySelector('select');
      if (select) select.value = String(this.group);
      this.schedule();
    }
  }

  /** Replaces the whole book. */
  setBook(book: Book): void {
    this.bids.clear();
    this.asks.clear();
    this.inferred = 0;
    this.updateBook(book);
  }

  /** Changes the levels given; a size of 0 removes a level. */
  updateBook(book: Book): void {
    let places = decimalsOf(this.inferred || 1);
    for (const [side, levels] of [[this.bids, book.bids], [this.asks, book.asks]] as const) {
      for (const [p, s] of levels ?? []) {
        const price = +p;
        const size = +s;
        if (!Number.isFinite(price) || !Number.isFinite(size)) continue;
        if (size > 0) side.set(price, size);
        else side.delete(price);
        if (!this.hasAttribute('tick')) places = Math.max(places, decimalsOf(price));
      }
    }
    const inferred = this.hasAttribute('tick') ? 0 : 10 ** -places;
    if (inferred !== this.inferred) {
      // The grouping steps are written in prices: write them again.
      this.inferred = inferred;
      if (this.root) this.relocale();
    }
    this.schedule();
  }

  /** The best bid and ask, when there are both. */
  get best(): { bid?: number; ask?: number } {
    let bid: number | undefined;
    let ask: number | undefined;
    for (const p of this.bids.keys()) if (bid === undefined || p > bid) bid = p;
    for (const p of this.asks.keys()) if (ask === undefined || p < ask) ask = p;
    return { bid, ask };
  }

  protected render(): void {
    const n = this.rows;
    const row = (side: 'ask' | 'bid', i: number) => h('button', { type: 'button', class: `r ${side}`, 'data-i': i, 'data-rove': '', tabindex: -1 }, h('span', { class: 'bar cb' }), h('span', { class: 'bar lb' }), h('span', { class: 'p' }), h('span', { class: 's' }), h('span', { class: 'c' }));
    const asks = Array.from({ length: n }, (_, i) => row('ask', i));
    const bids = Array.from({ length: n }, (_, i) => row('bid', n + i));
    this.rowEls = [...asks, ...bids];
    this.midEl = h('div', { class: 'mid' });
    const select = h(
      'select',
      { 'data-k': 'group', 'aria-label': t('dom.group'), title: t('dom.group'), onchange: (e: Event) => (this.group = +(e.target as HTMLSelectElement).value) },
      GROUPS.map((g) => h('option', { value: g, '.selected': g === this.group }, digits(String(+(g * this.tick).toPrecision(12))))),
    );
    const body = h('div', { class: 'body', role: 'group', 'aria-label': t('dom.title'), style: 'display:flex;flex-direction:column;flex:1;min-block-size:0', onclick: (e: Event) => this.press(e) },
      h('div', { class: 'lst asks' }, asks),
      this.midEl,
      h('div', { class: 'lst bids' }, bids),
    );
    rove(body, true);
    this.root.append(
      h('div', { class: 'hd' }, h('b', null, t('dom.title')), select),
      h('div', { class: 'cols', 'aria-hidden': 'true' }, h('span', null, t('dom.price')), h('span', null, t('dom.size')), h('span', null, t('dom.total'))),
      body,
    );
    this.paint();
  }

  private press(e: Event): void {
    const el = (e.target as HTMLElement).closest?.('.r') as HTMLElement | null;
    const level = el && this.shown[+el.dataset.i!];
    if (level) this.dispatchEvent(new CustomEvent<LevelDetail>('nxt-level', { detail: level, bubbles: true, composed: true }));
  }

  private schedule(): void {
    if (this.queued || !this.root) return;
    if (typeof requestAnimationFrame !== 'function') return this.paint();
    this.queued = true;
    requestAnimationFrame(() => {
      this.queued = false;
      this.paint();
    });
  }

  /** Writes the book into the rows. */
  private paint(): void {
    const n = this.rows;
    if (this.rowEls.length !== 2 * n) return;
    const tick = this.tick;
    const group = this.group;
    const step = +(tick * group).toPrecision(12);
    const places = decimalsOf(step);
    const asks = ladder(this.asks, false, tick, group, n);
    const bids = ladder(this.bids, true, tick, group, n);
    const most = Math.max(asks.at(-1)?.[2] ?? 0, bids.at(-1)?.[2] ?? 0) || 1;
    const biggest = Math.max(...asks.map((l) => l[1]), ...bids.map((l) => l[1]), 0) || 1;
    const price = (k: number) => digits((k * tick).toFixed(places));
    const fill = (el: HTMLButtonElement, side: 'ask' | 'bid', level: [number, number, number] | undefined, best: boolean, i: number) => {
      const [cb, lb, p, s, c] = el.children as unknown as HTMLElement[];
      this.shown[i] = level && { price: +(level[0] * tick).toFixed(places), side, size: level[1], total: level[2] };
      el.disabled = !level;
      el.classList.toggle('best', best && !!level);
      p.textContent = level ? price(level[0]) : '';
      s.textContent = level ? digits(quantity(level[1])) : '';
      c.textContent = level ? digits(quantity(level[2])) : '';
      cb.style.inlineSize = level ? `${(100 * level[2]) / most}%` : '0';
      lb.style.inlineSize = level ? `${(100 * level[1]) / biggest}%` : '0';
      if (level) el.setAttribute('aria-label', t(side === 'ask' ? 'dom.ask' : 'dom.bid', { price: p.textContent!, size: s.textContent!, total: c.textContent! }));
      else el.removeAttribute('aria-label');
    };
    // The asks read upwards from the best one, just above the mid.
    for (let i = 0; i < n; i++) fill(this.rowEls[i], 'ask', asks[n - 1 - i], i === n - 1, i);
    for (let i = 0; i < n; i++) fill(this.rowEls[n + i], 'bid', bids[i], i === 0, n + i);
    if (!this.rowEls.some((el) => el.getAttribute('tabindex') === '0')) {
      const first = this.rowEls[n - 1];
      first.setAttribute('tabindex', '0');
    }
    const mid = this.midEl!;
    if (asks.length && bids.length) {
      const a = asks[0][0] * tick;
      const b = bids[0][0] * tick;
      const spread = Math.max(0, a - b);
      const m = (a + b) / 2;
      const midText = digits(m.toFixed(Math.min(12, places + 1)));
      const spreadText = `${t('dom.spread')} ${digits(spread.toFixed(places))} (${digits(((100 * spread) / m).toFixed(3))}%)`;
      if (mid.firstChild?.textContent !== midText || mid.lastChild?.textContent !== spreadText) mid.replaceChildren(h('b', null, midText), h('span', null, spreadText));
    } else if (mid.textContent !== t('dom.empty')) mid.replaceChildren(h('span', null, t('dom.empty')));
  }
}

define('nxt-dom', NxtDom);

declare global {
  interface HTMLElementTagNameMap {
    'nxt-dom': NxtDom;
  }
  interface HTMLElementEventMap {
    'nxt-level': CustomEvent<LevelDetail>;
  }
}

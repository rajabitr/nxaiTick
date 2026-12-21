// `<nxt-top-bar>`: symbol search, interval and chart-type selectors, indicators, undo and redo,
// layout, object tree, settings, screenshot and full screen. Each button fires a cancelable
// `nxt-action` event first (`detail: { action, value }`); unless it is cancelled, the bar does
// the action itself through the session.

import type { ChartType } from '@nxai/tick';
import { closeMenu, define, h, iconButton, load, menuItem, popup, rove, roveStart, save, UiElement } from './dom.js';
import { icon } from './icons.js';
import { digits, t } from './i18n.js';
import { download } from './screenshot.js';
import type { Session } from './session.js';

/** A symbol the search found. */
export interface SymbolResult {
  name: string;
  description?: string;
}

export const CHART_TYPES: readonly ChartType[] = [
  'candles',
  'hollow-candles',
  'bars',
  'heikin-ashi',
  'line',
  'step-line',
  'area',
  'baseline',
  'high-low',
  'columns',
  'renko',
  'kagi',
  'line-break',
  'point-figure',
];
const DERIVED = ['renko', 'kagi', 'line-break', 'point-figure'];

export const DEFAULT_INTERVALS = ['1m', '3m', '5m', '15m', '30m', '1h', '2h', '4h', '6h', '12h', '1d', '3d', '1w', '1M'];
export const LAYOUTS = ['1', '2h', '2v', '3', '4', '6', '8'];
const UNITS = 'smhdwM';

/** `'15m'` → `[15, 'm']`; undefined for a name that is not a count and a unit. */
export function parseIntervalName(name: string): [number, string] | undefined {
  const m = name
    .trim()
    .replace(/^(\d+)([DW])$/, (_, n, u) => n + u.toLowerCase())
    .match(/^(\d+)([smhdwM])$/);
  return m && +m[1] > 0 ? [+m[1], m[2]] : undefined;
}

/** How an interval is written on the button: `15m`, `4h`, `1D`, or in Persian `۱۵ دقیقه`. */
export function intervalLabel(name: string, long = false): string {
  const p = parseIntervalName(name);
  if (!p) return name;
  const [n, unit] = p;
  return long ? `${digits(n)} ${t(n === 1 ? `ui.unit.${unit}` : `ui.units.${unit}`)}` : t('ui.ivShort', { n, u: t(`ui.short.${unit}`) });
}

const CSS = `
:host{display:block;background:var(--panel);border-block-end:1px solid var(--line);user-select:none;-webkit-user-select:none;position:relative}
.bar{display:flex;align-items:center;gap:2px;padding:4px 8px;min-block-size:44px;overflow-x:auto;scrollbar-width:none}
.sym{position:relative;display:flex;align-items:center;gap:6px;block-size:32px;padding:0 8px;border-radius:var(--radius);
background:var(--bg);border:1px solid var(--line);margin-inline-end:6px}
.sym:focus-within{border-color:var(--acc)}
.sym svg{color:var(--mute)}
.sym input{border:0;background:transparent;inline-size:110px;block-size:28px;padding:0;font-weight:600;text-transform:uppercase}
.sym input:focus{outline:0}
.grow{flex:1}
.ib.txt{font-weight:600;min-width:40px}
.list{min-inline-size:260px}
.opt{display:flex;gap:12px;align-items:baseline}
.opt b{font-weight:600}
.opt span{color:var(--mute);overflow:hidden;text-overflow:ellipsis}
.opt[aria-selected=true]{background:var(--hover)}
.form{display:grid;gap:8px;padding:10px;min-inline-size:250px}
.form label{display:flex;align-items:center;justify-content:space-between;gap:12px}
.form input[type=number]{inline-size:90px}
.form .err{color:var(--danger);font-size:12px;max-inline-size:250px}
.form .err:empty{display:none}
.act{display:flex;justify-content:flex-end;gap:6px}
.btn{block-size:30px;padding:0 14px;border-radius:var(--radius);border:1px solid var(--line);background:var(--raise);cursor:pointer}
.btn:hover{background:var(--hover)}
.btn.pri{background:var(--acc);border-color:var(--acc);color:var(--acc-fg)}
.cust{display:flex;gap:6px;padding:6px;border-block-start:1px solid var(--line);margin-block-start:4px}
.cust input{inline-size:110px}
.menu .sep{inline-size:auto;block-size:1px;margin:4px 6px}
`;

const event = (action: string, value?: unknown) => new CustomEvent('nxt-action', { detail: { action, value }, bubbles: true, composed: true, cancelable: true });

export class NxtTopBar extends UiElement {
  protected readonly css = CSS;
  /** Finds symbols for the search field; left out, the field takes what is typed. */
  search: ((query: string) => Promise<SymbolResult[]>) | undefined;
  /** The intervals offered. */
  intervals: string[] = DEFAULT_INTERVALS;
  /** Which layouts the layout menu offers; empty hides it. */
  layouts: string[] = LAYOUTS;
  private bar!: HTMLElement;
  private input!: HTMLInputElement;
  private custom: string[] = load<string[]>('nxt-ui-intervals') ?? [];
  private timer: ReturnType<typeof setTimeout> | undefined;

  protected render(): void {
    const s = this.session;
    const act = (action: string) => () => this.action(action);
    const open = (method: (anchor: HTMLElement) => void) => (e: Event) => method.call(this, e.currentTarget as HTMLElement);
    this.input = h('input', {
      type: 'text',
      role: 'combobox',
      'aria-autocomplete': 'list',
      'aria-expanded': 'false',
      'aria-label': t('ui.symbolSearch'),
      placeholder: t('ui.symbol'),
      spellcheck: 'false',
      autocomplete: 'off',
      'data-k': 'symbol',
      onfocus: () => this.input.select(),
      oninput: () => {
        clearTimeout(this.timer);
        this.timer = setTimeout(() => void this.find(), 150);
      },
      onkeydown: (e: KeyboardEvent) => this.symbolKey(e),
    });
    const menuButton = (name: string, label: string, k: string, onclick: (e: Event) => void, text?: string) =>
      iconButton(name, label, { 'data-rove': '', 'data-k': k, 'aria-haspopup': 'menu', 'aria-expanded': 'false', onclick }, text);
    this.bar = h(
      'div',
      { class: 'bar', role: 'toolbar', 'aria-label': t('ui.topBar') },
      h('div', { class: 'sym' }, icon('search', 16), this.input),
      h('button', {
        type: 'button',
        class: 'ib txt',
        'data-rove': '',
        'data-k': 'interval',
        'aria-haspopup': 'menu',
        'aria-expanded': 'false',
        'aria-label': t('ui.interval'),
        title: t('ui.interval'),
        onclick: open(this.openIntervals),
      }),
      h('div', { class: 'sep', role: 'separator' }),
      menuButton('candles', t('ui.chartType'), 'type', open(this.openTypes)),
      iconButton('fx', t('ui.indicators'), { 'data-rove': '', 'data-k': 'indicators', 'aria-haspopup': 'dialog', onclick: act('indicators') }, t('ui.indicators')),
      h('div', { class: 'sep', role: 'separator' }),
      iconButton('undo', `${t('ui.undo')} (Ctrl+Z)`, { 'data-rove': '', 'data-k': 'undo', onclick: () => s?.undo() }),
      iconButton('redo', `${t('ui.redo')} (Ctrl+Y)`, { 'data-rove': '', 'data-k': 'redo', onclick: () => s?.redo() }),
      h('div', { class: 'grow' }),
      this.layouts.length ? menuButton('layout1', t('ui.layout'), 'layout', open(this.openLayouts)) : null,
      iconButton('tree', t('ui.objects'), { 'data-rove': '', 'data-k': 'objects', onclick: act('objects') }),
      iconButton('gear', t('ui.settings'), { 'data-rove': '', 'data-k': 'settings', 'aria-haspopup': 'dialog', onclick: act('settings') }),
      iconButton('camera', t('ui.screenshot'), { 'data-rove': '', 'data-k': 'screenshot', onclick: act('screenshot') }),
      iconButton('fullscreen', t('ui.fullscreen'), { 'data-rove': '', 'data-k': 'fullscreen', onclick: act('fullscreen') }),
    );
    rove(this.bar, false);
    this.root.append(this.bar);
    this.refresh();
  }

  protected bind(): void {
    const s = this.session;
    if (!s) return;
    this.followTheme(s);
    this.offs.push(
      s.on('change', () => this.refresh()),
      s.on('active', () => this.refresh()),
    );
    this.refresh();
  }

  /** Brings the selectors up to date with the active chart. */
  refresh(): void {
    const s = this.session;
    if (!this.bar || !s) return;
    const state = s.state();
    if (this.root.activeElement !== this.input) this.input.value = state.symbol ?? '';
    const interval = this.bar.querySelector<HTMLElement>('[data-k=interval]')!;
    interval.textContent = state.interval ? intervalLabel(state.interval) : '—';
    const type = this.bar.querySelector<HTMLElement>('[data-k=type]')!;
    type.replaceChildren(icon(state.type));
    type.title = `${t('ui.chartType')}: ${t(`type.${state.type}`)}`;
    this.bar.querySelector('[data-k=layout]')?.replaceChildren(icon(`layout${s.layoutName}`));
    this.bar.querySelector('[data-k=objects]')?.setAttribute('aria-pressed', String(this.hasAttribute('objects-open')));
    roveStart(this.bar);
  }

  /** Fires `nxt-action`, then does the action unless a listener cancelled it. */
  action(action: string, value?: unknown): void {
    const e = event(action, value);
    if (!this.dispatchEvent(e) || e.defaultPrevented) return;
    const s = this.session;
    if (!s) return;
    if (action === 'indicators') void import('./indicator-dialog.js').then((m) => m.openIndicatorDialog(s));
    else if (action === 'settings') void import('./settings-dialog.js').then((m) => m.openSettingsDialog(s));
    else if (action === 'screenshot')
      void (s.shoot?.() ?? s.active?.screenshot())?.then(
        (blob) => {
          download(blob, s.state().symbol);
          s.toast(t('ui.saved'));
        },
        (error) => s.toast(t('ui.error', { message: String(error?.message ?? error) })),
      );
    else if (action === 'objects') {
      // The object trees of this session on the page; the terminal handles its own and cancels.
      const trees = [...document.querySelectorAll('nxt-object-tree')].filter((tree) => (tree as unknown as { session?: Session }).session === s) as HTMLElement[];
      if (!trees.length) return;
      const open = trees[0].hidden;
      for (const tree of trees) tree.hidden = !open;
      this.toggleAttribute('objects-open', open);
      this.refresh();
    } else if (action === 'layout') s.relayout?.(value as string);
    else if (action === 'symbol') void s.setSymbol(value as string);
    else if (action === 'interval') void s.setInterval(value as string);
    else if (action === 'fullscreen') {
      const target = (this.closest('.nxt-terminal') as HTMLElement | null) ?? document.documentElement;
      if (document.fullscreenElement) void document.exitFullscreen?.();
      else void target.requestFullscreen?.();
    }
  }

  // ---- Symbol ----

  private async find(): Promise<void> {
    const query = this.input.value.trim();
    if (!query || !this.search) return closeMenu();
    let results: SymbolResult[];
    try {
      results = (await this.search(query)).slice(0, 30);
    } catch {
      results = [];
    }
    if (this.input.value.trim() !== query || this.root.activeElement !== this.input) return;
    const list = h(
      'div',
      { class: 'menu list', role: 'listbox', id: 'symbols', 'aria-label': t('ui.symbol') },
      results.length
        ? results.map((r, i) =>
            h(
              'div',
              {
                class: 'mi opt',
                role: 'option',
                id: `o${i}`,
                'aria-selected': String(i === 0),
                onpointerdown: (e: Event) => e.preventDefault(),
                onclick: () => this.choose(r.name),
              },
              h('b', null, r.name),
              r.description ? h('span', null, r.description) : null,
            ),
          )
        : h('div', { class: 'mh' }, t('ui.noResults')),
    );
    popup(this.root, this.input.parentElement!, list);
    this.input.focus(); // The list is browsed with the arrows from the field.
    this.input.setAttribute('aria-controls', 'symbols');
    this.input.setAttribute('aria-expanded', 'true');
  }

  private symbolKey(e: KeyboardEvent): void {
    const options = [...this.root.querySelectorAll<HTMLElement>('#symbols [role=option]')];
    const at = options.findIndex((o) => o.getAttribute('aria-selected') === 'true');
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      e.preventDefault();
      if (!options.length) return;
      const next = (at + (e.key === 'ArrowDown' ? 1 : options.length - 1)) % options.length;
      options.forEach((o, i) => o.setAttribute('aria-selected', String(i === next)));
      this.input.setAttribute('aria-activedescendant', options[next].id);
    } else if (e.key === 'Enter') {
      e.preventDefault();
      const chosen = options[at]?.querySelector('b')?.textContent ?? this.input.value.trim().toUpperCase();
      if (chosen) this.choose(chosen);
    } else if (e.key === 'Escape') {
      closeMenu();
      this.input.value = this.session?.state().symbol ?? '';
      this.input.blur();
    }
  }

  private choose(symbol: string): void {
    closeMenu();
    this.input.setAttribute('aria-expanded', 'false');
    this.input.removeAttribute('aria-activedescendant');
    this.input.value = symbol;
    this.input.blur();
    this.action('symbol', symbol);
  }

  // ---- Interval ----

  private openIntervals(anchor: HTMLElement): void {
    const s = this.session;
    if (!s || anchor.getAttribute('aria-expanded') === 'true') return closeMenu();
    const current = s.state().interval;
    const all = [...new Set([...this.intervals, ...this.custom])];
    const sections = [...UNITS].flatMap((unit) => {
      const names = all.filter((name) => parseIntervalName(name)?.[1] === unit).sort((a, b) => parseIntervalName(a)![0] - parseIntervalName(b)![0]);
      return names.length
        ? [
            h('div', { class: 'mh', 'aria-hidden': 'true' }, t(`ui.units.${unit}`)),
            ...names.map((name) => menuItem(intervalLabel(name, true), () => this.action('interval', name), { checked: name === current })),
          ]
        : [];
    });
    const field = h('input', { type: 'text', placeholder: '7m, 2h…', 'aria-label': t('ui.customInterval'), title: t('ui.customInterval') });
    const add = () => {
      const p = parseIntervalName(field.value);
      if (!p) return field.setAttribute('aria-invalid', 'true');
      const name = `${p[0]}${p[1]}`;
      if (!all.includes(name)) {
        this.custom.push(name);
        save('nxt-ui-intervals', this.custom);
      }
      closeMenu();
      this.action('interval', name);
    };
    field.addEventListener('keydown', (e) => {
      if (e.key === 'Enter') add();
    });
    const menu = h(
      'div',
      { class: 'menu', 'aria-label': t('ui.interval') },
      sections,
      h('div', { class: 'cust' }, field, h('button', { type: 'button', class: 'btn', onclick: add }, t('ui.add'))),
    );
    popup(this.root, anchor, menu);
  }

  // ---- Chart type ----

  private openTypes(anchor: HTMLElement): void {
    const s = this.session;
    if (!s || anchor.getAttribute('aria-expanded') === 'true') return closeMenu();
    const current = s.state().type;
    const menu = h(
      'div',
      { class: 'menu', 'aria-label': t('ui.chartType') },
      CHART_TYPES.flatMap((type, i) => [
        i === 10 ? h('div', { class: 'sep', role: 'separator' }) : null,
        menuItem(t(`type.${type}`) + (DERIVED.includes(type) ? '…' : ''), () => (DERIVED.includes(type) ? this.openTypeOptions(anchor, type) : this.setType(type)), {
          icon: type,
          checked: type === current,
        }),
      ]),
    );
    popup(this.root, anchor, menu);
  }

  private setType(type: ChartType, options?: unknown): string | undefined {
    try {
      this.session?.setType(type, options);
      return undefined;
    } catch (error) {
      return String((error as Error).message ?? error).replace(/^nxaiTick: /, '');
    }
  }

  /** The form of a type that builds its own elements (loaded on first use); it opens where the type menu was. */
  openTypeOptions(anchor: HTMLElement, type: ChartType): void {
    const s = this.session;
    if (s) void import('./type-options.js').then(({ typeOptionsForm }) => popup(this.root, anchor, typeOptionsForm(s, type, (options) => this.setType(type, options))));
  }

  // ---- Layout ----

  private openLayouts(anchor: HTMLElement): void {
    const s = this.session;
    if (!s || anchor.getAttribute('aria-expanded') === 'true') return closeMenu();
    const menu = h(
      'div',
      { class: 'menu', 'aria-label': t('ui.layout') },
      this.layouts.map((name) => menuItem(t(`layout.${name}`), () => this.action('layout', name), { icon: `layout${name}`, checked: name === s.layoutName })),
    );
    popup(this.root, anchor, menu);
  }
}

define('nxt-top-bar', NxtTopBar);

declare global {
  interface HTMLElementTagNameMap {
    'nxt-top-bar': NxtTopBar;
  }
}

// Small DOM helpers shared by the elements: building elements, icons, the theme tokens, the
// base class of the elements and a popup menu. No framework.

import type { Chart } from '@nxai/tick';
import { icon } from './icons.js';
import { getLocale, isRtl, onLocaleChange } from './i18n.js';
import { Session } from './session.js';

type Child = Node | string | number | null | undefined | false;
/** Attributes, `on<event>` listeners, and `.prop` for properties (`'.value'`, `'.checked'`). */
export type Props = Record<string, unknown>;

/** An element with attributes, listeners and children. */
export function h<K extends keyof HTMLElementTagNameMap>(tag: K, props?: Props | null, ...children: (Child | Child[])[]): HTMLElementTagNameMap[K] {
  const el = document.createElement(tag);
  for (const key in props ?? {}) {
    const value = props![key];
    if (key[0] === '.') (el as unknown as Record<string, unknown>)[key.slice(1)] = value;
    else if (value == null || value === false) continue;
    else if (key.startsWith('on')) el.addEventListener(key.slice(2), value as EventListener);
    else el.setAttribute(key, value === true ? '' : String(value));
  }
  for (const child of children.flat()) if (child != null && child !== false) el.append(typeof child === 'number' ? String(child) : child);
  return el;
}

/** A button with an icon, an accessible name and a tooltip. */
export function iconButton(name: string, label: string, props: Props = {}, text?: string): HTMLButtonElement {
  const b = h('button', { type: 'button', class: 'ib', title: label, 'aria-label': label, ...props }, icon(name));
  if (text) b.append(h('span', { class: 'lbl' }, text));
  return b;
}

/** The colours of the chrome. Each is a CSS variable an application can override. */
export const TOKENS = `
:host{--bg:var(--nxt-ui-bg,#0f131a);--panel:var(--nxt-ui-panel,#141a24);--raise:var(--nxt-ui-raise,#1a212d);
--line:var(--nxt-ui-border,#252d3b);--fg:var(--nxt-ui-fg,#d5dce6);--mute:var(--nxt-ui-muted,#8a95a8);
--hover:var(--nxt-ui-hover,#202836);--acc:var(--nxt-ui-accent,#3d7cf5);--acc-fg:var(--nxt-ui-accent-fg,#fff);
--acc-soft:var(--nxt-ui-accent-soft,rgba(61,124,245,.16));--danger:var(--nxt-ui-danger,#f05252);
--shadow:var(--nxt-ui-shadow,0 8px 28px rgba(0,0,0,.45));--radius:var(--nxt-ui-radius,6px);
--font:var(--nxt-ui-font,13px/1.35 system-ui,-apple-system,"Segoe UI",Roboto,Tahoma,sans-serif);
color-scheme:dark;font:var(--font);color:var(--fg);box-sizing:border-box}
:host([theme=light]){--bg:var(--nxt-ui-bg,#fbfcfd);--panel:var(--nxt-ui-panel,#f6f7f9);--raise:var(--nxt-ui-raise,#fff);
--line:var(--nxt-ui-border,#e0e4eb);--fg:var(--nxt-ui-fg,#1b2230);--mute:var(--nxt-ui-muted,#687287);
--hover:var(--nxt-ui-hover,#edf0f5);--acc:var(--nxt-ui-accent,#2563eb);--acc-soft:var(--nxt-ui-accent-soft,rgba(37,99,235,.12));
--shadow:var(--nxt-ui-shadow,0 8px 28px rgba(20,30,50,.18));color-scheme:light}
:host([hidden]){display:none!important}
*,*::before,*::after{box-sizing:border-box}
svg{display:block;flex:none}
button,input,select{font:inherit;color:inherit}
.ib{display:inline-flex;align-items:center;justify-content:center;gap:6px;min-width:32px;height:32px;padding:0 6px;
border:0;border-radius:var(--radius);background:transparent;color:var(--fg);cursor:pointer;white-space:nowrap}
.ib:hover{background:var(--hover)}
.ib[aria-pressed=true],.ib.on{background:var(--acc-soft);color:var(--acc)}
.ib:disabled{opacity:.4;cursor:default;background:transparent}
:focus-visible{outline:2px solid var(--acc);outline-offset:-2px}
.sep{flex:none;background:var(--line);inline-size:1px;block-size:20px;margin:0 4px}
.menu{position:absolute;z-index:20;min-inline-size:180px;max-block-size:70vh;overflow:auto;padding:4px;margin:0;
background:var(--raise);border:1px solid var(--line);border-radius:var(--radius);box-shadow:var(--shadow);list-style:none}
.mi{display:flex;align-items:center;gap:10px;inline-size:100%;padding:6px 10px;border:0;border-radius:4px;
background:transparent;color:var(--fg);cursor:pointer;text-align:start;white-space:nowrap}
.mi:hover,.mi:focus-visible{background:var(--hover);outline:0}
.mi[aria-checked=true]{color:var(--acc)}
.mh{padding:8px 10px 4px;color:var(--mute);font-size:11px;text-transform:uppercase;letter-spacing:.04em}
input[type=text],input[type=number],input[type=search],select{block-size:30px;padding:0 8px;border:1px solid var(--line);
border-radius:4px;background:var(--bg);min-inline-size:0}
input:focus,select:focus{border-color:var(--acc);outline:0}
input:disabled,select:disabled{opacity:.45;cursor:default}
input[type=color]{inline-size:30px;block-size:26px;padding:0 2px;border:1px solid var(--line);border-radius:4px;background:var(--bg);cursor:pointer}
`;

let sheets: Map<string, CSSStyleSheet> | undefined;

/** Puts `css` in a shadow root: a shared constructed sheet where the browser has them, or a `<style>`. */
export function adopt(root: ShadowRoot, css: string): void {
  if (typeof CSSStyleSheet === 'function' && 'adoptedStyleSheets' in root) {
    sheets ??= new Map();
    let sheet = sheets.get(css);
    if (!sheet) {
      sheet = new CSSStyleSheet();
      sheet.replaceSync(css);
      sheets.set(css, sheet);
    }
    root.adoptedStyleSheets = [sheet];
  } else root.append(h('style', null, css));
}

/** Something with a theme the elements follow. */
export interface Themed {
  readonly theme: 'dark' | 'light';
  on(name: 'theme', handler: () => void): () => void;
}

/**
 * The base of the elements: an open shadow root with the tokens and the element's styles, the
 * theme of its session as a `theme` attribute, and the locale's direction as `dir`. `render`
 * builds the content again; it runs on connect and after a locale change, and keeps the focus
 * on the control with the same `data-k`.
 */
export abstract class UiElement extends HTMLElement {
  protected abstract readonly css: string;
  protected offs: (() => void)[] = [];
  protected root!: ShadowRoot;
  private own: Session | undefined;

  /** The session the element works on. Setting it again re-binds a connected element. */
  get session(): Session | undefined {
    return this.own;
  }
  set session(session: Session | undefined) {
    this.own = session;
    if (this.isConnected) {
      this.disconnectedCallback();
      this.connectedCallback();
    }
  }

  /** A chart to work on alone: the element makes a session for it. */
  set chart(chart: Chart) {
    this.session = new Session(chart);
  }

  connectedCallback(): void {
    if (!this.root) {
      this.root = this.attachShadow({ mode: 'open' });
      adopt(this.root, TOKENS + this.css);
    }
    this.offs.push(onLocaleChange(() => this.relocale()));
    this.relocale();
    this.bind();
  }

  disconnectedCallback(): void {
    for (const off of this.offs.splice(0)) off();
    this.unbind();
  }

  /** Follows the theme of `source`. */
  protected followTheme(source: Themed | undefined): void {
    if (!source) return;
    const apply = () => this.setAttribute('theme', source.theme);
    apply();
    this.offs.push(source.on('theme', apply));
  }

  protected relocale(): void {
    this.setAttribute('dir', isRtl() ? 'rtl' : 'ltr');
    this.setAttribute('lang', getLocale());
    const active = this.root.activeElement as HTMLElement | null;
    const key = active?.dataset?.k;
    this.root.replaceChildren(...this.root.querySelectorAll('style'));
    this.render();
    const next = key ? this.root.querySelector<HTMLInputElement>(`[data-k="${key}"]`) : null;
    next?.focus();
    if (next?.tagName === 'INPUT' && /^(text|search)$/.test(next.type)) next.setSelectionRange?.(next.value.length, next.value.length);
  }

  /** Subscribes to the session; called on connect, after the first render. */
  protected bind(): void {}
  protected unbind(): void {}
  protected abstract render(): void;
}

/** Registers element `name` once. */
export function define(name: string, constructor: CustomElementConstructor): void {
  if (typeof customElements !== 'undefined' && !customElements.get(name)) customElements.define(name, constructor);
}

// ---- Popup menus ----

let openMenu: { el: HTMLElement; close: () => void } | undefined;

/** Closes the menu that is open, if any. */
export function closeMenu(): void {
  openMenu?.close();
}

/**
 * Opens `menu` (an element with class `menu`) in `parent`, under or beside `anchor`. It closes on
 * a press outside, Escape, or `closeMenu`; arrow keys move between its `.mi` items. The focus
 * goes to the first checked item or the first item, and back to `anchor` on Escape.
 */
export function popup(parent: HTMLElement | ShadowRoot, anchor: HTMLElement, menu: HTMLElement, side: 'below' | 'beside' = 'below'): void {
  closeMenu();
  menu.setAttribute('role', menu.getAttribute('role') ?? 'menu');
  const place = () => {
    const a = anchor.getBoundingClientRect?.();
    const host = ((parent as ShadowRoot).host ?? parent) as HTMLElement;
    const p = host.getBoundingClientRect?.();
    if (!a || !p) return;
    const rtl = isRtl();
    if (side === 'below') {
      menu.style.top = `${a.bottom - p.top + 4}px`;
      const start = rtl ? p.right - a.right : a.left - p.left;
      menu.style.insetInlineStart = `${Math.max(0, start)}px`;
    } else {
      menu.style.insetInlineStart = `${rtl ? p.right - a.left + 4 : a.right - p.left + 4}px`;
      const height = menu.getBoundingClientRect?.().height ?? 0;
      const bottom = (globalThis.innerHeight || 1e9) - 8;
      menu.style.top = `${Math.max(-p.top + 8, Math.min(a.top, bottom - height) - p.top)}px`;
    }
  };
  parent.append(menu);
  place();
  const items = () => [...menu.querySelectorAll<HTMLElement>('.mi,input,select')];
  const onDown = (event: Event) => {
    const path = event.composedPath?.() ?? [];
    if (!path.includes(menu) && !path.includes(anchor)) close();
  };
  const onKey = (event: KeyboardEvent) => {
    const list = items();
    const at = list.indexOf((event.target as HTMLElement) ?? null);
    if (event.key === 'Escape') {
      event.preventDefault();
      event.stopPropagation();
      close();
      anchor.focus();
    } else if ((event.key === 'ArrowDown' || event.key === 'ArrowUp') && (event.target as HTMLElement)?.tagName !== 'SELECT') {
      event.preventDefault();
      const next = list[(at + (event.key === 'ArrowDown' ? 1 : list.length - 1)) % list.length];
      next?.focus();
    }
  };
  const close = () => {
    menu.remove();
    document.removeEventListener('pointerdown', onDown, true);
    anchor.setAttribute('aria-expanded', 'false');
    if (openMenu?.el === menu) openMenu = undefined;
  };
  menu.addEventListener('keydown', onKey);
  document.addEventListener('pointerdown', onDown, true);
  anchor.setAttribute('aria-expanded', 'true');
  openMenu = { el: menu, close };
  const first = menu.querySelector<HTMLElement>('[aria-checked=true]') ?? items()[0];
  first?.focus();
}

/** A menu item: a button with role `menuitem` (or `menuitemradio` when `checked` is given). */
export function menuItem(label: string | Node, action: () => void, options: { icon?: string; checked?: boolean; key?: string; extra?: Node } = {}): HTMLButtonElement {
  const radio = options.checked !== undefined;
  const b = h(
    'button',
    {
      type: 'button',
      class: 'mi',
      role: radio ? 'menuitemradio' : 'menuitem',
      'aria-checked': radio ? String(options.checked) : null,
      'data-k': options.key,
      onclick: () => {
        closeMenu();
        action();
      },
    },
    options.icon ? icon(options.icon) : null,
    h('span', { style: 'flex:1' }, label),
    options.extra,
  );
  return b;
}

/** Arrow keys move the focus between the `[data-rove]` controls of `container`; one of them is in the tab order. */
export function rove(container: HTMLElement, vertical: boolean): void {
  container.addEventListener('keydown', (event) => {
    const keys = vertical ? ['ArrowUp', 'ArrowDown'] : isRtl() ? ['ArrowRight', 'ArrowLeft'] : ['ArrowLeft', 'ArrowRight'];
    const step = event.key === keys[0] ? -1 : event.key === keys[1] ? 1 : 0;
    const list = [...container.querySelectorAll<HTMLElement>('[data-rove]')].filter((el) => !(el as HTMLButtonElement).disabled);
    if (!step && event.key !== 'Home' && event.key !== 'End') return;
    const at = list.indexOf(event.target as HTMLElement);
    if (at < 0) return;
    event.preventDefault();
    const next = event.key === 'Home' ? list[0] : event.key === 'End' ? list.at(-1)! : list[(at + step + list.length) % list.length];
    for (const el of list) el.setAttribute('tabindex', el === next ? '0' : '-1');
    next.focus();
  });
}

/** Makes the first `[data-rove]` of `container` the one in the tab order, unless one already is. */
export function roveStart(container: ParentNode): void {
  const list = [...container.querySelectorAll<HTMLElement>('[data-rove]')];
  if (!list.some((el) => el.getAttribute('tabindex') === '0')) list.forEach((el, i) => el.setAttribute('tabindex', i ? '-1' : '0'));
}

/** Reads a stored JSON value; undefined where there is no storage or no value. */
export function load<T>(key: string): T | undefined {
  try {
    const text = globalThis.localStorage?.getItem(key);
    return text ? (JSON.parse(text) as T) : undefined;
  } catch {
    return undefined;
  }
}

export function save(key: string, value: unknown): void {
  try {
    globalThis.localStorage?.setItem(key, JSON.stringify(value));
  } catch {
    // Storage is full or forbidden: the setting lives until the page is closed.
  }
}

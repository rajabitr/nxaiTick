// `<nxt-dialog>`: a modal dialog over the page. It keeps the focus inside, closes with Escape,
// the close button or a press outside it, and gives the focus back to where it was.

import { define, h, iconButton, UiElement } from './dom.js';
import { t } from './i18n.js';
import type { Session } from './session.js';

const CSS = `
:host{position:fixed;inset:0;z-index:1000;display:flex;align-items:center;justify-content:center}
.ov{position:absolute;inset:0;background:rgba(5,8,14,.55)}
:host([theme=light]) .ov{background:rgba(20,30,50,.28)}
.dlg{position:relative;display:flex;flex-direction:column;inline-size:min(560px,calc(100vw - 32px));max-block-size:calc(100vh - 48px);
background:var(--raise);border:1px solid var(--line);border-radius:10px;box-shadow:var(--shadow)}
:host([wide]) .dlg{inline-size:min(760px,calc(100vw - 32px));block-size:min(560px,calc(100vh - 48px))}
.hd{display:flex;align-items:center;gap:8px;padding:12px 12px 12px 18px;border-block-end:1px solid var(--line)}
:host([dir=rtl]) .hd{padding:12px 18px 12px 12px}
h2{flex:1;margin:0;font-size:15px;font-weight:600}
.bd{flex:1;min-block-size:0;overflow:auto}
.ft{display:flex;justify-content:flex-end;gap:8px;padding:12px 18px;border-block-start:1px solid var(--line)}
.ft:empty{display:none}
.btn{block-size:32px;padding:0 16px;border-radius:var(--radius);border:1px solid var(--line);background:var(--raise);cursor:pointer}
.btn:hover{background:var(--hover)}
.btn.pri{background:var(--acc);border-color:var(--acc);color:var(--acc-fg)}
.btn.pri:hover{filter:brightness(1.08)}
.btn.danger{color:var(--danger)}
`;

const FOCUSABLE = 'button,input,select,textarea,[tabindex]:not([tabindex="-1"])';

export class NxtDialog extends UiElement {
  protected readonly css: string = CSS;
  heading = '';
  /** Builds the body and the footer; called again after a locale change. */
  build: (dialog: NxtDialog) => { body: Node; footer?: Node[]; title?: string } = () => ({ body: h('div') });
  onClose: (() => void) | undefined;
  private back: HTMLElement | null = null;
  /** Extra CSS of the content. */
  extraCss = '';

  connectedCallback(): void {
    if (!this.back) {
      const active = document.activeElement as HTMLElement | null;
      this.back = (active?.shadowRoot?.activeElement as HTMLElement | null) ?? active;
    }
    super.connectedCallback();
    this.root.addEventListener('keydown', this.onKey as EventListener);
    queueMicrotask(() => this.focusFirst());
  }

  protected render(): void {
    if (this.extraCss && !this.root.querySelector('style[data-extra]')) this.root.append(h('style', { 'data-extra': '' }, this.extraCss));
    const { body, footer = [], title } = this.build(this);
    if (title) this.heading = title;
    this.root.append(
      h('div', { class: 'ov', onclick: () => this.close() }),
      h(
        'div',
        { class: 'dlg', role: 'dialog', 'aria-modal': 'true', 'aria-labelledby': 'ttl' },
        h('div', { class: 'hd' }, h('h2', { id: 'ttl' }, this.heading), iconButton('close', t('ui.close'), { 'data-k': 'close', onclick: () => this.close() })),
        h('div', { class: 'bd' }, body),
        h('div', { class: 'ft' }, ...footer),
      ),
    );
  }

  protected bind(): void {
    this.followTheme(this.session);
  }

  /** Builds the content again, keeping the focus where it can. */
  rebuild(): void {
    this.relocale();
  }

  private focusFirst(): void {
    const target = this.root.querySelector<HTMLElement>('[autofocus]') ?? this.root.querySelector<HTMLElement>(`.bd ${FOCUSABLE.split(',').join(',.bd ')}`);
    (target ?? this.root.querySelector<HTMLElement>('[data-k=close]'))?.focus();
  }

  private onKey = (event: KeyboardEvent) => {
    if (event.key === 'Escape') {
      if (event.defaultPrevented) return;
      event.preventDefault();
      event.stopPropagation();
      this.close();
    } else if (event.key === 'Tab') {
      const list = [...this.root.querySelectorAll<HTMLElement>(FOCUSABLE)].filter((el) => !(el as HTMLButtonElement).disabled && !el.closest('[hidden]'));
      if (!list.length) return;
      const at = list.indexOf(this.root.activeElement as HTMLElement);
      const next = event.shiftKey ? (at <= 0 ? list.length - 1 : -1) : at === list.length - 1 || at < 0 ? 0 : -1;
      if (next >= 0) {
        event.preventDefault();
        list[next].focus();
      }
    }
    // Keys stay in the dialog: the chart's shortcuts do not see them.
    event.stopPropagation();
  };

  close(): void {
    if (!this.isConnected) return;
    this.remove();
    this.onClose?.();
    this.back?.focus?.();
  }
}

define('nxt-dialog', NxtDialog);

/** Opens a dialog in the session's root (or the page's body). */
export function openDialog(session: Session, setup: Partial<Pick<NxtDialog, 'heading' | 'build' | 'onClose' | 'extraCss'>> & { wide?: boolean }): NxtDialog {
  const dialog = document.createElement('nxt-dialog') as NxtDialog;
  Object.assign(dialog, setup);
  dialog.toggleAttribute('wide', !!setup.wide);
  dialog.session = session;
  (session.root ?? document.body).append(dialog);
  return dialog;
}

declare global {
  interface HTMLElementTagNameMap {
    'nxt-dialog': NxtDialog;
  }
}

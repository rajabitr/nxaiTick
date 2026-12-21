import { define, h, iconButton, UiElement } from './dom.js';
import { t } from './i18n.js';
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
    css = CSS;
    heading = '';
    build = () => ({ body: h('div') });
    onClose;
    back = null;
    extraCss = '';
    connectedCallback() {
        if (!this.back) {
            const active = document.activeElement;
            this.back = active?.shadowRoot?.activeElement ?? active;
        }
        super.connectedCallback();
        this.root.addEventListener('keydown', this.onKey);
        queueMicrotask(() => this.focusFirst());
    }
    render() {
        if (this.extraCss && !this.root.querySelector('style[data-extra]'))
            this.root.append(h('style', { 'data-extra': '' }, this.extraCss));
        const { body, footer = [], title } = this.build(this);
        if (title)
            this.heading = title;
        this.root.append(h('div', { class: 'ov', onclick: () => this.close() }), h('div', { class: 'dlg', role: 'dialog', 'aria-modal': 'true', 'aria-labelledby': 'ttl' }, h('div', { class: 'hd' }, h('h2', { id: 'ttl' }, this.heading), iconButton('close', t('ui.close'), { 'data-k': 'close', onclick: () => this.close() })), h('div', { class: 'bd' }, body), h('div', { class: 'ft' }, ...footer)));
    }
    bind() {
        this.followTheme(this.session);
    }
    rebuild() {
        this.relocale();
    }
    focusFirst() {
        const target = this.root.querySelector('[autofocus]') ?? this.root.querySelector(`.bd ${FOCUSABLE.split(',').join(',.bd ')}`);
        (target ?? this.root.querySelector('[data-k=close]'))?.focus();
    }
    onKey = (event) => {
        if (event.key === 'Escape') {
            if (event.defaultPrevented)
                return;
            event.preventDefault();
            event.stopPropagation();
            this.close();
        }
        else if (event.key === 'Tab') {
            const list = [...this.root.querySelectorAll(FOCUSABLE)].filter((el) => !el.disabled && !el.closest('[hidden]'));
            if (!list.length)
                return;
            const at = list.indexOf(this.root.activeElement);
            const next = event.shiftKey ? (at <= 0 ? list.length - 1 : -1) : at === list.length - 1 || at < 0 ? 0 : -1;
            if (next >= 0) {
                event.preventDefault();
                list[next].focus();
            }
        }
        event.stopPropagation();
    };
    close() {
        if (!this.isConnected)
            return;
        this.remove();
        this.onClose?.();
        this.back?.focus?.();
    }
}
define('nxt-dialog', NxtDialog);
export function openDialog(session, setup) {
    const dialog = document.createElement('nxt-dialog');
    Object.assign(dialog, setup);
    dialog.toggleAttribute('wide', !!setup.wide);
    dialog.session = session;
    (session.root ?? document.body).append(dialog);
    return dialog;
}

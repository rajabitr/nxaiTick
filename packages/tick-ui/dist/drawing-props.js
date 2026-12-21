import { closeMenu, define, h, iconButton, popup, rove, roveStart, UiElement } from './dom.js';
import { digits, en, t } from './i18n.js';
Object.assign(en, {
    'ui.clone': 'Clone',
    'ui.delete': 'Delete',
    'ui.text': 'Text',
    'ui.textColor': 'Text colour',
    'ui.fill': 'Fill',
    'ui.fontSize': 'Font size',
    'ui.levels': 'Levels',
    'ui.addLevel': 'Add level',
    'ui.extendLeft': 'Extend left',
    'ui.extendRight': 'Extend right',
    'ui.showLabels': 'Labels',
    'ui.drawing': 'Drawing: {name}',
});
const CSS = `
:host{position:absolute;z-index:7;transform:translateX(-50%);display:block}
.bar{display:flex;align-items:center;gap:2px;padding:4px;background:var(--raise);border:1px solid var(--line);border-radius:8px;box-shadow:var(--shadow)}
.name{padding:0 8px;color:var(--mute);font-size:12px;white-space:nowrap;max-inline-size:160px;overflow:hidden;text-overflow:ellipsis}
.sw{position:relative;display:flex;align-items:center;justify-content:center;inline-size:32px;block-size:32px;border-radius:var(--radius);cursor:pointer}
.sw:hover{background:var(--hover)}
.sw input{position:absolute;inset:0;inline-size:100%;block-size:100%;opacity:0;cursor:pointer}
.sw i{inline-size:18px;block-size:18px;border-radius:4px;border:1px solid var(--line)}
.sw.fill i{border-radius:50%}
.sw.txt i{block-size:6px;margin-block-start:10px}
select{block-size:30px;border-color:transparent;background:transparent}
select:hover{background:var(--hover)}
.tx{inline-size:140px}
.danger:hover{color:var(--danger)}
.lv{display:grid;grid-template-columns:20px 80px 34px;gap:6px 8px;align-items:center;padding:8px}
.lv input[type=number]{inline-size:80px}
.lvf{padding:4px 8px 8px}
`;
const COLOR_KEYS = ['lineColor', 'fillColor', 'textColor', 'backgroundColor', 'borderColor'];
const LABEL = { lineColor: 'ui.color', fillColor: 'ui.fill', textColor: 'ui.textColor', backgroundColor: 'ui.background', borderColor: 'ui.color' };
const hex = (color) => (typeof color === 'string' && /^#[0-9a-f]{6}/i.test(color) ? color.slice(0, 7) : '#3d7cf5');
const withAlpha = (value, old) => value + (typeof old === 'string' && old.length === 9 ? old.slice(7) : '');
export class NxtDrawingProps extends UiElement {
    css = CSS;
    cellOf;
    shownId = null;
    key = '';
    get drawing() {
        const state = this.session?.state();
        return state && state.selection !== null ? state.drawings.get(state.selection) : undefined;
    }
    update(style) {
        const d = this.drawing;
        if (d)
            this.session.active.drawings.get(d.id).update(null, style);
    }
    bind() {
        const s = this.session;
        if (!s)
            return;
        this.followTheme(s);
        this.offs.push(s.on('change', () => this.sync()), s.on('active', () => this.sync()));
        this.sync();
    }
    sync() {
        const d = this.drawing;
        this.hidden = !d;
        if (!d) {
            if (this.shownId !== null)
                closeMenu();
            this.shownId = null;
            return;
        }
        const key = `${d.id}:${d.locked}:${Object.keys(d.style).join()}`;
        if (key !== this.key) {
            this.key = key;
            this.shownId = d.id;
            this.relocale();
        }
        else
            this.values(d);
        const cell = this.session?.active && this.cellOf?.(this.session.active);
        if (cell) {
            this.style.left = `${cell.offsetLeft + cell.offsetWidth / 2}px`;
            this.style.top = `${cell.offsetTop + 34}px`;
        }
    }
    values(d) {
        const focused = this.root.activeElement;
        for (const el of this.root.querySelectorAll('[name]')) {
            if (el === focused)
                continue;
            const value = d.style[el.name];
            if (el.type === 'color') {
                el.value = hex(value);
                el.previousElementSibling?.style.setProperty('background', String(value ?? ''));
            }
            else if (value !== undefined)
                el.value = String(value);
        }
    }
    render() {
        const d = this.drawing;
        const s = this.session;
        if (!d || !s)
            return;
        const style = d.style;
        const has = (key) => key in style;
        const swatch = (key) => h('label', { class: `sw${key === 'fillColor' || key === 'backgroundColor' ? ' fill' : key === 'textColor' ? ' txt' : ''}`, title: t(LABEL[key]) }, h('i', { style: `background:${style[key]}` }), h('input', {
            type: 'color',
            name: key,
            'aria-label': t(LABEL[key]),
            'data-k': key,
            '.value': hex(style[key]),
            oninput: (e) => {
                const v = withAlpha(e.target.value, this.drawing?.style[key]);
                e.target.previousElementSibling.style.background = v;
                this.update({ [key]: v });
            },
        }));
        const select = (key, label, options, text) => h('select', { name: key, 'aria-label': label, title: label, 'data-k': key, onchange: (e) => this.update({ [key]: isNaN(+e.target.value) ? e.target.value : +e.target.value }) }, [...new Set([...options, style[key]])].map((v) => h('option', { value: v, selected: v === style[key] }, text(v))));
        const toggle = (key, iconName, label) => iconButton(iconName, label, { 'data-rove': '', 'data-k': key, 'aria-pressed': String(!!style[key]), onclick: () => this.update({ [key]: !this.drawing?.style[key] }) });
        const bar = h('div', { class: 'bar', role: 'toolbar', 'aria-label': t('ui.drawing', { name: t(`tool.${d.tool}`) }) }, h('span', { class: 'name' }, t(`tool.${d.tool}`)), COLOR_KEYS.filter(has).map(swatch), has('lineWidth') ? select('lineWidth', t('ui.width'), [1, 2, 3, 4], (v) => `${digits(v)}px`) : null, has('lineDash') ? select('lineDash', t('ui.lineStyle'), ['solid', 'dashed', 'dotted'], (v) => t(`ui.${v}`)) : null, has('fontSize') ? select('fontSize', t('ui.fontSize'), [10, 12, 14, 16, 20, 24, 32], (v) => digits(v)) : null, has('text')
            ? h('input', {
                type: 'text',
                class: 'tx',
                name: 'text',
                'data-k': 'text',
                'aria-label': t('ui.text'),
                placeholder: t('ui.text'),
                '.value': String(style.text ?? ''),
                onchange: (e) => this.update({ text: e.target.value }),
            })
            : null, has('extendLeft') ? toggle('extendLeft', 'arrow_left', t('ui.extendLeft')) : null, has('extendRight') ? toggle('extendRight', 'arrow_right', t('ui.extendRight')) : null, has('showLabels') ? toggle('showLabels', 'text', t('ui.showLabels')) : null, Array.isArray(style.levels)
            ? iconButton('fib_retracement', t('ui.levels'), { 'data-rove': '', 'data-k': 'levels', 'aria-haspopup': 'dialog', onclick: (e) => this.openLevels(e.currentTarget) })
            : null, h('div', { class: 'sep', role: 'separator' }), iconButton(d.locked ? 'lock' : 'unlock', t(d.locked ? 'ui.unlock' : 'ui.lock'), {
            'data-rove': '',
            'data-k': 'lock',
            'aria-pressed': String(d.locked),
            onclick: () => s.active?.drawings.get(d.id).lock(!d.locked),
        }), iconButton('clone', `${t('ui.clone')} (Ctrl+D)`, { 'data-rove': '', 'data-k': 'clone', onclick: () => s.clone(d.id) }), iconButton('trash', `${t('ui.delete')} (Del)`, { 'data-rove': '', 'data-k': 'delete', class: 'ib danger', disabled: d.locked, onclick: () => s.active?.drawings.remove(d.id) }));
        rove(bar, false);
        roveStart(bar);
        this.root.append(bar);
    }
    openLevels(anchor) {
        if (anchor.getAttribute('aria-expanded') === 'true')
            return closeMenu();
        const levels = (this.drawing?.style.levels ?? []).map((l) => ({ ...l }));
        const write = () => this.update({ levels: levels.map((l) => ({ ...l })) });
        const grid = h('div', { class: 'lv', role: 'group', 'aria-label': t('ui.levels') });
        const rows = () => grid.replaceChildren(...levels.flatMap((level, i) => [
            h('input', {
                type: 'checkbox',
                'aria-label': `${t('ui.visible')} ${level.ratio}`,
                '.checked': level.visible !== false,
                onchange: (e) => ((level.visible = e.target.checked), write()),
            }),
            h('input', { type: 'number', step: 'any', 'aria-label': t('ui.levels'), '.value': String(level.ratio), onchange: (e) => ((level.ratio = +e.target.value), write()) }),
            h('input', {
                type: 'color',
                'aria-label': t('ui.color'),
                '.value': hex(level.color),
                onchange: (e) => ((level.color = withAlpha(e.target.value, level.color)), write()),
            }),
        ]));
        rows();
        const menu = h('div', { class: 'menu', role: 'dialog', 'aria-label': t('ui.levels') }, h('div', { class: 'mh' }, t('ui.levels')), grid, h('div', { class: 'lvf' }, h('button', {
            type: 'button',
            class: 'mi',
            onclick: () => {
                const last = levels.at(-1);
                levels.push({ ratio: last ? +(last.ratio + 0.618).toFixed(3) : 1, color: last?.color ?? '#3d7cf5', visible: true });
                rows();
                write();
            },
        }, t('ui.addLevel'))));
        popup(this.root, anchor, menu);
    }
}
define('nxt-drawing-props', NxtDrawingProps);

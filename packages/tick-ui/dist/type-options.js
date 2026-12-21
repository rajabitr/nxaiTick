import { closeMenu, h } from './dom.js';
import { en, t } from './i18n.js';
Object.assign(en, {
    'ui.box': 'Box size',
    'ui.atr': 'ATR length',
    'ui.price': 'Price',
    'ui.percent': 'Percent',
    'ui.wicks': 'Wicks',
    'ui.reversal': 'Reversal',
    'ui.lines': 'Lines',
    'ui.reversalBoxes': 'Reversal, in boxes',
    'ui.options': '{name} options',
});
export function typeOptionsForm(session, type, apply) {
    const state = session.state();
    const previous = (state.type === type ? state.typeOptions : undefined);
    const num = (name, label, value, step = 'any') => h('label', null, label, h('input', { type: 'number', name, step, min: 0, '.value': String(value) }));
    const sizeField = (name, label, value, modes) => {
        const v = value;
        const mode = typeof v === 'number' ? 'price' : v?.percent !== undefined ? 'percent' : 'atr';
        const amount = typeof v === 'number' ? v : (v?.percent ?? v?.atr ?? 14);
        const select = h('select', { name: `${name}Mode`, 'aria-label': label }, modes.map((m) => h('option', { value: m, selected: m === mode }, t(`ui.${m}`))));
        return h('label', null, label, h('span', { style: 'display:flex;gap:6px' }, select, h('input', { type: 'number', name, step: 'any', min: 0, '.value': String(amount), 'aria-label': label })));
    };
    const fields = type === 'renko'
        ? [sizeField('box', t('ui.box'), previous?.box, ['atr', 'price']), h('label', null, t('ui.wicks'), h('input', { type: 'checkbox', name: 'wicks', '.checked': !!previous?.wicks }))]
        : type === 'kagi'
            ? [sizeField('reversal', t('ui.reversal'), previous?.reversal, ['atr', 'percent', 'price'])]
            : type === 'line-break'
                ? [num('lines', t('ui.lines'), previous?.lines ?? 3, '1')]
                : [num('box', t('ui.box'), previous?.box ?? 1), num('reversal', t('ui.reversalBoxes'), previous?.reversal ?? 3, '1')];
    const err = h('div', { class: 'err', role: 'alert' });
    const title = t('ui.options', { name: t(`type.${type}`) });
    const form = h('form', { class: 'menu form', role: 'dialog', 'aria-label': title }, h('div', { class: 'mh' }, title), fields, err, h('div', { class: 'act' }, h('button', { type: 'button', class: 'btn', onclick: () => closeMenu() }, t('ui.cancel')), h('button', { type: 'submit', class: 'btn pri' }, t('ui.apply'))));
    if (type === 'point-figure' && previous === undefined)
        void session.active?.values().then((v) => {
            const close = v[3]?.at(-1);
            const box = form.querySelector('[name=box]');
            if (close && box)
                box.value = String(+(close * 0.005).toPrecision(2));
        });
    form.addEventListener('submit', (e) => {
        e.preventDefault();
        const value = (name) => +(form.querySelector(`[name=${name}]`)?.value ?? NaN);
        const size = (name) => {
            const mode = form.querySelector(`[name=${name}Mode]`).value;
            return mode === 'price' ? value(name) : { [mode]: value(name) };
        };
        const options = type === 'renko'
            ? { box: size('box'), wicks: form.querySelector('[name=wicks]').checked }
            : type === 'kagi'
                ? { reversal: size('reversal') }
                : type === 'line-break'
                    ? { lines: value('lines') }
                    : { box: value('box'), reversal: value('reversal') };
        const message = apply(options);
        if (message)
            err.textContent = message;
        else
            closeMenu();
    });
    return form;
}

// The form of the chart types that build their own elements (Renko, Kagi, Line Break, Point &
// Figure). Loaded when one of them is chosen.

import type { ChartType } from '@nxai/tick';
import { closeMenu, h } from './dom.js';
import { en, t } from './i18n.js';
import type { Session } from './session.js';

// English messages of the form.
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

/**
 * The options form of `type`, filled with the options the active chart has for it. `apply`
 * sets the type and returns the chart's message when it refuses them.
 */
export function typeOptionsForm(session: Session, type: ChartType, apply: (options: unknown) => string | undefined): HTMLFormElement {
  const state = session.state();
  const previous = (state.type === type ? state.typeOptions : undefined) as Record<string, unknown> | undefined;
  const num = (name: string, label: string, value: number, step = 'any') => h('label', null, label, h('input', { type: 'number', name, step, min: 0, '.value': String(value) }));
  const sizeField = (name: string, label: string, value: unknown, modes: string[]) => {
    const v = value as number | { atr?: number; percent?: number } | undefined;
    const mode = typeof v === 'number' ? 'price' : v?.percent !== undefined ? 'percent' : 'atr';
    const amount = typeof v === 'number' ? v : (v?.percent ?? v?.atr ?? 14);
    const select = h('select', { name: `${name}Mode`, 'aria-label': label }, modes.map((m) => h('option', { value: m, selected: m === mode }, t(`ui.${m}`))));
    return h('label', null, label, h('span', { style: 'display:flex;gap:6px' }, select, h('input', { type: 'number', name, step: 'any', min: 0, '.value': String(amount), 'aria-label': label })));
  };
  const fields =
    type === 'renko'
      ? [sizeField('box', t('ui.box'), previous?.box, ['atr', 'price']), h('label', null, t('ui.wicks'), h('input', { type: 'checkbox', name: 'wicks', '.checked': !!previous?.wicks }))]
      : type === 'kagi'
        ? [sizeField('reversal', t('ui.reversal'), previous?.reversal, ['atr', 'percent', 'price'])]
        : type === 'line-break'
          ? [num('lines', t('ui.lines'), (previous?.lines as number) ?? 3, '1')]
          : [num('box', t('ui.box'), (previous?.box as number) ?? 1), num('reversal', t('ui.reversalBoxes'), (previous?.reversal as number) ?? 3, '1')];
  const err = h('div', { class: 'err', role: 'alert' });
  const title = t('ui.options', { name: t(`type.${type}`) });
  const form = h(
    'form',
    { class: 'menu form', role: 'dialog', 'aria-label': title },
    h('div', { class: 'mh' }, title),
    fields,
    err,
    h('div', { class: 'act' }, h('button', { type: 'button', class: 'btn', onclick: () => closeMenu() }, t('ui.cancel')), h('button', { type: 'submit', class: 'btn pri' }, t('ui.apply'))),
  );
  // A Point & Figure box of 1 is useless for most prices: start from half a percent of the last close.
  if (type === 'point-figure' && previous === undefined)
    void session.active?.values().then((v) => {
      const close = v[3]?.at(-1);
      const box = form.querySelector<HTMLInputElement>('[name=box]');
      if (close && box) box.value = String(+(close * 0.005).toPrecision(2));
    });
  form.addEventListener('submit', (e) => {
    e.preventDefault();
    const value = (name: string) => +(form.querySelector<HTMLInputElement>(`[name=${name}]`)?.value ?? NaN);
    const size = (name: string) => {
      const mode = form.querySelector<HTMLSelectElement>(`[name=${name}Mode]`)!.value;
      return mode === 'price' ? value(name) : { [mode]: value(name) };
    };
    const options =
      type === 'renko'
        ? { box: size('box'), wicks: form.querySelector<HTMLInputElement>('[name=wicks]')!.checked }
        : type === 'kagi'
          ? { reversal: size('reversal') }
          : type === 'line-break'
            ? { lines: value('lines') }
            : { box: value('box'), reversal: value('reversal') };
    const message = apply(options);
    if (message) err.textContent = message;
    else closeMenu();
  });
  return form;
}

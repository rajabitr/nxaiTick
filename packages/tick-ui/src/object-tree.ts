// `<nxt-object-tree>`: the drawings and indicators of the active chart, each with show/hide,
// lock and remove. A press on a drawing selects it; on an indicator, opens its settings. Fires
// `nxt-close` when its close button is pressed.

import { define, h, iconButton, UiElement } from './dom.js';
import { icon } from './icons.js';
import { digits, en, t } from './i18n.js';
import { indicatorTitle } from './session.js';
import { INDICATORS } from '@nxai/tick/studies';

// English messages of the panel.
Object.assign(en, {
  'ui.show': 'Show',
  'ui.hide': 'Hide',
  'ui.lock': 'Lock',
  'ui.unlock': 'Unlock',
  'ui.empty': 'Nothing on the chart yet',
  'ui.drawings': 'Drawings',
});

const CSS = `
:host{display:flex;flex-direction:column;background:var(--panel);border-inline-start:1px solid var(--line);min-block-size:0}
.hd{display:flex;align-items:center;gap:6px;padding:6px 6px 6px 12px;border-block-end:1px solid var(--line);font-weight:600}
:host([dir=rtl]) .hd{padding:6px 12px 6px 6px}
.hd span{flex:1}
.bd{flex:1;overflow:auto;padding:4px 0}
h3{display:flex;justify-content:space-between;margin:10px 12px 4px;font-size:11px;font-weight:600;color:var(--mute);text-transform:uppercase;letter-spacing:.04em}
ul{list-style:none;margin:0;padding:0 4px}
li{display:flex;align-items:center;gap:2px;border-radius:4px;padding-inline-end:2px}
li:hover,li.sel{background:var(--hover)}
li.sel{box-shadow:inset 2px 0 var(--acc)}
:host([dir=rtl]) li.sel{box-shadow:inset -2px 0 var(--acc)}
li.off .go{opacity:.45}
.go{flex:1;display:flex;align-items:center;gap:8px;min-inline-size:0;padding:5px 8px;border:0;background:transparent;cursor:pointer;text-align:start}
.go span{overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
.go svg{color:var(--mute)}
li .ib{min-width:26px;inline-size:26px;block-size:26px;padding:0;opacity:.75}
li .ib:hover{opacity:1}
.empty{padding:20px 12px;color:var(--mute)}
`;

export class NxtObjectTree extends UiElement {
  protected readonly css = CSS;

  protected bind(): void {
    const s = this.session;
    if (!s) return;
    this.followTheme(s);
    const redraw = () => this.relocale();
    this.offs.push(s.on('change', redraw), s.on('active', redraw));
  }

  protected render(): void {
    const s = this.session;
    const state = s?.state();
    const drawings = state ? [...state.drawings.values()].sort((a, b) => b.z - a.z || b.id - a.id) : [];
    const indicators = state?.indicators ?? [];
    const chart = s?.active;
    const section = (title: string, count: number, items: HTMLElement[]) =>
      count ? [h('h3', null, h('span', null, title), h('span', null, digits(count))), h('ul', { role: 'list' }, items)] : [];
    this.root.append(
      h(
        'div',
        { class: 'hd' },
        h('span', { role: 'heading', 'aria-level': '2' }, t('ui.objects')),
        iconButton('close', t('ui.close'), { 'data-k': 'close', onclick: () => this.dispatchEvent(new CustomEvent('nxt-close', { bubbles: true, composed: true })) }),
      ),
      h(
        'div',
        { class: 'bd' },
        !drawings.length && !indicators.length ? h('div', { class: 'empty' }, t('ui.empty')) : null,
        section(
          t('ui.indicators'),
          indicators.length,
          indicators.map((e) =>
            h(
              'li',
              { class: e.hidden ? 'off' : '' },
              h(
                'button',
                {
                  type: 'button',
                  class: 'go',
                  'data-k': `i:${e.key}`,
                  onclick: () => s && void import('./indicator-dialog.js').then((m) => m.openIndicatorDialog(s, e)),
                },
                icon('fx', 16),
                h('span', null, indicatorTitle(e.name, e.params)),
              ),
              iconButton(e.hidden ? 'eyeOff' : 'eye', t(e.hidden ? 'ui.show' : 'ui.hide'), {
                'data-k': `iv:${e.key}`,
                'aria-pressed': String(e.hidden),
                onclick: () => s?.setIndicatorHidden(e, !e.hidden, plotsOf(e.name)),
              }),
              iconButton('trash', t('ui.remove'), { 'data-k': `ir:${e.key}`, onclick: () => s?.removeIndicator(e) }),
            ),
          ),
        ),
        section(
          t('ui.drawings'),
          drawings.length,
          drawings.map((d) =>
            h(
              'li',
              { class: `${d.hidden ? 'off' : ''}${d.id === state?.selection ? ' sel' : ''}` },
              h(
                'button',
                { type: 'button', class: 'go', 'data-k': `d:${d.id}`, 'aria-current': d.id === state?.selection ? 'true' : null, onclick: () => chart?.drawings.get(d.id).select() },
                icon(String(d.tool), 16),
                h('span', null, t(`tool.${d.tool}`)),
              ),
              iconButton(d.hidden ? 'eyeOff' : 'eye', t(d.hidden ? 'ui.show' : 'ui.hide'), {
                'data-k': `dv:${d.id}`,
                'aria-pressed': String(d.hidden),
                onclick: () => chart?.drawings.get(d.id).hide(!d.hidden),
              }),
              iconButton(d.locked ? 'lock' : 'unlock', t(d.locked ? 'ui.unlock' : 'ui.lock'), {
                'data-k': `dl:${d.id}`,
                'aria-pressed': String(d.locked),
                onclick: () => chart?.drawings.get(d.id).lock(!d.locked),
              }),
              iconButton('trash', t('ui.remove'), { 'data-k': `dr:${d.id}`, onclick: () => chart?.drawings.remove(d.id) }),
            ),
          ),
        ),
      ),
    );
  }
}

/** The plot names of a built-in indicator; none for a custom one. */
const plotsOf = (name: string): string[] => INDICATORS.find((i) => i.name === name)?.plots ?? [];

define('nxt-object-tree', NxtObjectTree);

declare global {
  interface HTMLElementTagNameMap {
    'nxt-object-tree': NxtObjectTree;
  }
}

// `<nxt-toolbar>`: the drawing tools in ten groups, favourites, magnet, keep-tool, lock, hide
// and remove-all. Give it a session (`el.session = …`) or a chart (`el.chart = chart`).

import { closeMenu, define, h, iconButton, menuItem, popup, rove, roveStart, UiElement } from './dom.js';
import { icon } from './icons.js';
import { t } from './i18n.js';
import { TOOL_GROUPS, keyOfTool } from './tools.js';

/** The name of a tool in the current locale, with its shortcut: `Trend line (Alt+T)`. */
export const toolLabel = (tool: string): string => {
  const key = keyOfTool(tool);
  return t(`tool.${tool}`) + (key ? ` (${key})` : '');
};

const CSS = `
:host{display:block;position:relative;inline-size:46px;background:var(--panel);border-inline-end:1px solid var(--line);user-select:none;-webkit-user-select:none}
.bar{display:flex;flex-direction:column;align-items:center;gap:2px;padding:6px 0;block-size:100%;overflow:auto;scrollbar-width:none}
.grp{position:relative;display:flex}
.grp>.ib{inline-size:36px;block-size:34px}
.more{position:absolute;inset-inline-end:-5px;inset-block-end:1px;display:flex;align-items:center;justify-content:center;inline-size:11px;block-size:16px;
padding:0;border:0;border-radius:3px;background:transparent;color:var(--mute);cursor:pointer;opacity:0}
.grp:hover .more,.more:focus-visible,.more[aria-expanded=true]{opacity:1}
.more:hover{color:var(--fg);background:var(--hover)}
.more svg{transform:rotate(-90deg)}
:host([dir=rtl]) .more svg{transform:rotate(90deg)}
.sep{inline-size:26px;block-size:1px;margin:5px 0}
.fav .ib{inline-size:36px;block-size:32px}
.danger:hover{color:var(--danger)}
.row{display:flex;align-items:center;gap:2px}
.row .mi{flex:1 1 auto;inline-size:auto}
.key{color:var(--mute);font-size:11px;margin-inline-start:auto;padding-inline-start:16px}
.row .star{flex:none;inline-size:28px;block-size:28px;padding:0;justify-content:center;color:var(--mute)}
.row .star[aria-pressed=true]{color:#f2b01e;background:transparent}
`;

export class NxtToolbar extends UiElement {
  protected readonly css = CSS;
  /** The tool each group shows: the last one used from it. */
  private shown: Record<string, string> = Object.fromEntries(TOOL_GROUPS.map((g) => [g.id, g.tools[0]]));
  private bar!: HTMLElement;

  protected render(): void {
    const s = this.session;
    this.bar = h('div', { class: 'bar', role: 'toolbar', 'aria-orientation': 'vertical', 'aria-label': t('ui.tools') });
    for (const group of TOOL_GROUPS) {
      const tool = this.shown[group.id];
      const main = iconButton(tool, toolLabel(tool), {
        'data-rove': '',
        'data-k': `g:${group.id}`,
        'data-group': group.id,
        onclick: () => this.arm(this.shown[group.id]),
      });
      const more = h(
        'button',
        {
          type: 'button',
          class: 'more',
          tabindex: -1,
          'aria-haspopup': 'menu',
          'aria-expanded': 'false',
          'aria-label': t('ui.more', { name: t(`group.${group.id}`) }),
          title: t(`group.${group.id}`),
          'data-k': `m:${group.id}`,
          onclick: (event: Event) => this.openGroup(group.id, event.currentTarget as HTMLElement),
        },
        icon('chevron', 10),
      );
      // ArrowRight (ArrowLeft right to left) or Enter with Alt opens the group from the keyboard.
      main.addEventListener('keydown', (event) => {
        if (event.key === (this.getAttribute('dir') === 'rtl' ? 'ArrowLeft' : 'ArrowRight')) {
          event.preventDefault();
          this.openGroup(group.id, more);
        }
      });
      this.bar.append(h('div', { class: 'grp' }, main, more));
      if (group.id === 'cursors') this.bar.append(h('div', { class: 'sep', role: 'separator' }));
    }
    this.bar.append(h('div', { class: 'sep', role: 'separator' }), h('div', { class: 'fav', role: 'group', 'aria-label': t('ui.favourites') }));
    this.bar.append(
      h('div', { class: 'sep', role: 'separator' }),
      iconButton('magnet', t('ui.magnet'), {
        'data-rove': '',
        'data-k': 'magnet',
        'aria-haspopup': 'menu',
        onclick: (event: Event) => this.openMagnet(event.currentTarget as HTMLElement),
      }),
      iconButton('keep', t('ui.keepTool'), { 'data-rove': '', 'data-k': 'keep', onclick: () => s?.setKeepTool(!s.keepTool) }),
      iconButton('lock', t('ui.lockAll'), { 'data-rove': '', 'data-k': 'lock', onclick: () => s?.lockAll(!s.locked) }),
      iconButton('eyeOff', t('ui.hideAll'), { 'data-rove': '', 'data-k': 'hide', onclick: () => s?.hideAll(!s.hidden) }),
      iconButton('trash', t('ui.removeAll'), { 'data-rove': '', 'data-k': 'clear', class: 'ib danger', onclick: () => s?.removeAll() }),
    );
    rove(this.bar, true);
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

  private arm(tool: string): void {
    const s = this.session;
    if (!s) return;
    const group = TOOL_GROUPS.find((g) => g.tools.includes(tool));
    if (group) this.shown[group.id] = tool;
    // A second press on the armed tool disarms it.
    s.setTool(s.state().tool === tool && tool !== 'cursor' ? 'cursor' : tool);
    this.refresh();
  }

  private openGroup(id: string, anchor: HTMLElement): void {
    if (anchor.getAttribute('aria-expanded') === 'true') return closeMenu();
    const s = this.session;
    const group = TOOL_GROUPS.find((g) => g.id === id)!;
    const armed = s?.state().tool;
    const menu = h(
      'div',
      { class: 'menu', 'aria-label': t(`group.${id}`) },
      h('div', { class: 'mh', 'aria-hidden': 'true' }, t(`group.${id}`)),
      group.tools.map((tool) => {
        const fav = !!s?.favourites.includes(tool);
        const key = keyOfTool(tool);
        return h(
          'div',
          { class: 'row' },
          menuItem(t(`tool.${tool}`), () => this.arm(tool), {
            icon: tool,
            checked: tool === armed,
            key: `t:${tool}`,
            extra: key ? h('span', { class: 'key' }, key) : undefined,
          }),
          h(
            'button',
            {
              type: 'button',
              class: 'ib star mi',
              'aria-pressed': String(fav),
              'aria-label': t(fav ? 'ui.favRemove' : 'ui.favAdd'),
              title: t(fav ? 'ui.favRemove' : 'ui.favAdd'),
              onclick: (event: Event) => {
                s?.toggleFavourite(tool);
                const b = event.currentTarget as HTMLElement;
                const on = !!s?.favourites.includes(tool);
                b.setAttribute('aria-pressed', String(on));
                b.replaceChildren(icon(on ? 'starred' : 'star', 16));
              },
            },
            icon(fav ? 'starred' : 'star', 16),
          ),
        );
      }),
    );
    popup(this.root, anchor, menu, 'beside');
  }

  private openMagnet(anchor: HTMLElement): void {
    const s = this.session;
    if (!s || anchor.getAttribute('aria-expanded') === 'true') return closeMenu();
    const menu = h(
      'div',
      { class: 'menu', 'aria-label': t('ui.magnet') },
      (['off', 'weak', 'strong'] as const).map((mode) => menuItem(t(`ui.magnet.${mode}`), () => s.setMagnet(mode), { checked: s.magnet === mode, icon: mode === 'off' ? 'cursor' : 'magnet' })),
    );
    popup(this.root, anchor, menu, 'beside');
  }

  /** Brings the buttons up to date with the session. */
  refresh(): void {
    const s = this.session;
    if (!this.bar || !s) return;
    const armed = s.state().tool;
    for (const main of this.bar.querySelectorAll<HTMLElement>('[data-group]')) {
      const group = TOOL_GROUPS.find((g) => g.id === main.dataset.group)!;
      if (group.tools.includes(armed)) this.shown[group.id] = armed;
      const tool = this.shown[group.id];
      if (main.dataset.tool !== tool) {
        main.dataset.tool = tool;
        main.replaceChildren(icon(tool));
        main.title = toolLabel(tool);
        main.setAttribute('aria-label', toolLabel(tool));
      }
      main.setAttribute('aria-pressed', String(group.tools.includes(armed) && (armed !== 'cursor' || group.id === 'cursors')));
    }
    const fav = this.bar.querySelector('.fav')!;
    const favs = s.favourites;
    if (fav.getAttribute('data-list') !== favs.join()) {
      fav.setAttribute('data-list', favs.join());
      fav.replaceChildren(...favs.map((tool) => iconButton(tool, toolLabel(tool), { 'data-rove': '', 'data-k': `f:${tool}`, 'data-tool': tool, onclick: () => this.arm(tool) })));
    }
    (fav as HTMLElement).hidden = !favs.length;
    (fav.previousElementSibling as HTMLElement).hidden = !favs.length;
    for (const b of fav.querySelectorAll<HTMLElement>('[data-tool]')) b.setAttribute('aria-pressed', String(b.dataset.tool === armed));
    const toggle = (k: string, on: boolean) => this.bar.querySelector(`[data-k=${k}]`)!.setAttribute('aria-pressed', String(on));
    toggle('magnet', s.magnet !== 'off');
    toggle('keep', s.keepTool);
    toggle('lock', s.locked);
    toggle('hide', s.hidden);
    roveStart(this.bar);
  }
}

define('nxt-toolbar', NxtToolbar);

declare global {
  interface HTMLElementTagNameMap {
    'nxt-toolbar': NxtToolbar;
  }
}

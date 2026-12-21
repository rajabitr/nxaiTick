// The settings dialog: theme, colours, time zone, price precision, calendar, price axis side,
// crosshair mode, language and digits. Each change applies at once to every chart of the
// session. Options the chart does not offer (older `@nxai/tick`) are shown disabled.
// Loaded on first use.

import type { StyleColors, Theme } from '@nxai/tick';
import { h } from './dom.js';
import { en, getLocale, nativeDigits, setLocale, t } from './i18n.js';
import { can, type NAMES } from './compat.js';
import { NxtDialog, openDialog } from './dialog.js';
import type { Session, UiSettings } from './session.js';

// English messages of this dialog.
Object.assign(en, {
  'ui.reset': 'Reset',
  'ui.notSupported': 'This chart version does not offer this option',
  'ui.settingsTitle': 'Chart settings',
  'ui.appearance': 'Appearance',
  'ui.theme': 'Theme',
  'ui.dark': 'Dark',
  'ui.light': 'Light',
  'ui.colors': 'Colours',
  'ui.up': 'Up',
  'ui.down': 'Down',
  'ui.grid': 'Grid',
  'ui.scales': 'Scales and time',
  'ui.timezone': 'Time zone',
  'ui.local': 'Local',
  'ui.precision': 'Price precision',
  'ui.auto': 'Auto',
  'ui.calendar': 'Calendar',
  'ui.gregorian': 'Gregorian',
  'ui.jalali': 'Solar Hijri (Jalali)',
  'ui.axisSide': 'Price axis',
  'ui.right': 'Right',
  'ui.left': 'Left',
  'ui.crosshair': 'Crosshair',
  'ui.crosshair.normal': 'Free',
  'ui.crosshair.magnet': 'Snap to price',
  'ui.crosshair.hidden': 'Hidden',
  'ui.language': 'Language',
  'ui.persianDigits': 'Persian digits',
});

/** The colours of the core's palettes, shown until the user picks others. */
export const THEME_COLORS: Record<Theme, Required<Pick<StyleColors, 'up' | 'down' | 'background' | 'grid' | 'text'>>> = {
  dark: { up: '#34c98e', down: '#f2637e', background: '#0f131a', grid: '#1d2430', text: '#9ba6b7' },
  light: { up: '#0a8f66', down: '#d63a57', background: '#fbfcfd', grid: '#e8ecf1', text: '#556070' },
};

export const TIME_ZONES = ['UTC', 'local', 'Asia/Tehran', 'Asia/Dubai', 'Europe/London', 'Europe/Berlin', 'America/New_York', 'America/Chicago', 'Asia/Tokyo', 'Asia/Hong_Kong', 'Australia/Sydney'];
export const LANGUAGES: Record<string, string> = { en: 'English', fa: 'فارسی' };

const CSS = `
.set{padding:4px 18px 18px}
fieldset{border:0;margin:0;padding:0}
legend{padding:14px 0 8px;font-size:12px;font-weight:600;color:var(--mute);text-transform:uppercase;letter-spacing:.04em}
.row{display:flex;align-items:center;justify-content:space-between;gap:16px;min-block-size:38px}
.row select{min-inline-size:200px}
.seg{display:inline-flex;border:1px solid var(--line);border-radius:var(--radius);overflow:hidden}
.seg label{display:flex;align-items:center;padding:0 14px;block-size:30px;cursor:pointer}
.seg input{position:absolute;opacity:0;pointer-events:none}
.seg label:has(input:checked){background:var(--acc-soft);color:var(--acc)}
.seg label:has(input:focus-visible){outline:2px solid var(--acc);outline-offset:-2px}
.colors{display:flex;flex-wrap:wrap;gap:10px 18px}
.colors label{display:flex;align-items:center;gap:8px}
.note{color:var(--mute);font-size:12px}
`;

/** Opens the settings dialog of the session. */
export function openSettingsDialog(session: Session): NxtDialog {
  const s = session.settings;
  const chart = session.active;
  const apply = (what: keyof UiSettings) => session.applySettings(undefined, what);

  const row = (key: string, labelText: string, control: HTMLElement, supported = true) =>
    h(
      'div',
      { class: 'row' },
      h('label', { for: key }, labelText, supported ? null : h('div', { class: 'note' }, t('ui.notSupported'))),
      Object.assign(control, { id: key, disabled: !supported }),
    );
  const select = (key: string, options: [string, string][], value: string, change: (value: string) => void) =>
    h(
      'select',
      { 'data-k': key, onchange: (e: Event) => change((e.target as HTMLSelectElement).value) },
      options.map(([v, text]) => h('option', { value: v, selected: v === value }, text)),
    );
  const segmented = (name: string, options: [string, string][], value: string, change: (value: string) => void) =>
    h(
      'div',
      { class: 'seg', role: 'radiogroup', 'aria-label': t(`ui.${name}`) },
      options.map(([v, text]) =>
        h('label', null, h('input', { type: 'radio', name, value: v, 'data-k': `${name}:${v}`, '.checked': v === value, onchange: () => change(v) }), text),
      ),
    );
  const supported = (what: keyof typeof NAMES) => can(chart, what);

  const build = (dialog: NxtDialog) => {
    const defaults = THEME_COLORS[session.theme];
    const color = (key: keyof typeof defaults) =>
      h(
        'label',
        null,
        h('input', {
          type: 'color',
          'data-k': `color:${key}`,
          '.value': String(s.colors[key] ?? defaults[key]).slice(0, 7),
          oninput: (e: Event) => {
            s.colors = { ...s.colors, [key]: (e.target as HTMLInputElement).value };
            apply('colors');
          },
        }),
        t(`ui.${key === 'text' ? 'text' : key}`),
      );
    return {
      title: t('ui.settingsTitle'),
      body: h(
        'div',
        { class: 'set' },
        h(
          'fieldset',
          null,
          h('legend', null, t('ui.appearance')),
          h(
            'div',
            { class: 'row' },
            h('span', null, t('ui.theme')),
            segmented('theme', [['dark', t('ui.dark')], ['light', t('ui.light')]], session.theme, (v) => {
              s.colors = {};
              session.setTheme(v as Theme);
              dialog.rebuild();
            }),
          ),
          h('div', { class: 'row' }, h('span', null, t('ui.colors')), h('div', { class: 'colors' }, (['up', 'down', 'background', 'grid', 'text'] as const).map(color))),
          h(
            'div',
            { class: 'row' },
            h('span'),
            h(
              'button',
              {
                type: 'button',
                class: 'btn',
                'data-k': 'reset',
                onclick: () => {
                  s.colors = {};
                  session.setTheme(session.theme);
                  dialog.rebuild();
                },
              },
              t('ui.reset'),
            ),
          ),
        ),
        h(
          'fieldset',
          null,
          h('legend', null, t('ui.scales')),
          row(
            'tz',
            t('ui.timezone'),
            select('tz', TIME_ZONES.map((z) => [z, z === 'local' ? t('ui.local') : z]), s.timeZone ?? 'UTC', (v) => {
              s.timeZone = v;
              apply('timeZone');
            }),
          ),
          row(
            'precision',
            t('ui.precision'),
            select('precision', [['auto', t('ui.auto')], ...[0, 1, 2, 3, 4, 5, 6, 8].map((n): [string, string] => [String(n), (0.1 ** n).toFixed(n)])], String(s.precision ?? 'auto'), (v) => {
              s.precision = v === 'auto' ? undefined : +v;
              apply('precision');
            }),
            supported('precision'),
          ),
          row(
            'calendar',
            t('ui.calendar'),
            select('calendar', [['gregorian', t('ui.gregorian')], ['jalali', t('ui.jalali')]], s.calendar ?? 'gregorian', (v) => {
              s.calendar = v as 'gregorian' | 'jalali';
              apply('calendar');
            }),
            supported('calendar'),
          ),
          row(
            'side',
            t('ui.axisSide'),
            select('side', [['right', t('ui.right')], ['left', t('ui.left')]], s.axisSide ?? 'right', (v) => {
              s.axisSide = v as 'left' | 'right';
              apply('axisSide');
            }),
            supported('axisSide'),
          ),
          row(
            'crosshair',
            t('ui.crosshair'),
            select('crosshair', ['normal', 'magnet', 'hidden'].map((m) => [m, t(`ui.crosshair.${m}`)]), s.crosshairMode ?? 'normal', (v) => {
              s.crosshairMode = v;
              apply('crosshairMode');
            }),
            supported('crosshairMode'),
          ),
        ),
        h(
          'fieldset',
          null,
          h('legend', null, t('ui.language')),
          row(
            'lang',
            t('ui.language'),
            select('lang', Object.entries(LANGUAGES), getLocale(), (v) => void setLocale(v)),
          ),
          h(
            'div',
            { class: 'row' },
            h('label', { for: 'digits' }, t('ui.persianDigits')),
            h('input', {
              type: 'checkbox',
              id: 'digits',
              'data-k': 'digits',
              '.checked': nativeDigits(),
              disabled: getLocale() !== 'fa',
              onchange: (e: Event) => void setLocale(getLocale(), { digits: (e.target as HTMLInputElement).checked ? 'native' : 'latin' }),
            }),
          ),
        ),
      ),
      footer: [h('button', { type: 'button', class: 'btn pri', 'data-k': 'done', onclick: () => dialog.close() }, t('ui.ok'))],
    };
  };

  return openDialog(session, { extraCss: CSS, heading: t('ui.settingsTitle'), build });
}

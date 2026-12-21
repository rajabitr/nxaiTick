// The indicator dialog: search, categories, add, and a settings form made from each
// indicator's parameter table (numbers, choices such as the source), its plots (colour, width,
// line style, visible) and its pane. Loaded on first use.

import type { PlotStyle } from '@nxai/tick';
import { INDICATORS, type IndicatorInfo } from '@nxai/tick/studies';
import { h, iconButton } from './dom.js';
import { icon } from './icons.js';
import { en, has, t } from './i18n.js';
import { NxtDialog, openDialog } from './dialog.js';
import { indicatorTitle, type IndicatorEntry, type Placement, type Session } from './session.js';

// English messages of this dialog.
Object.assign(en, {
  'ui.edit': 'Settings of {name}',
  'ui.search': 'Search',
  'ui.inputs': 'Inputs',
  'ui.style': 'Style',
  'ui.pane': 'Pane',
  'ui.overlay': 'Over the price',
  'ui.newPane': 'New pane',
  'ui.paneOf': 'With {name}',
  'ui.added': '{name} added',
  'ui.onChart': 'On the chart',
  'ind.sma': 'Moving average, simple',
  'ind.ema': 'Moving average, exponential',
  'ind.wma': 'Moving average, weighted',
  'ind.vwap': 'Volume-weighted average price',
  'ind.bb': 'Bollinger Bands',
  'ind.ichimoku': 'Ichimoku cloud',
  'ind.supertrend': 'Supertrend',
  'ind.psar': 'Parabolic SAR',
  'ind.donchian': 'Donchian channels',
  'ind.keltner': 'Keltner channels',
  'ind.pivots': 'Pivot points',
  'ind.vp': 'Volume profile',
  'ind.volume': 'Volume',
  'ind.rsi': 'Relative strength index',
  'ind.macd': 'MACD',
  'ind.stoch': 'Stochastic',
  'ind.atr': 'Average true range',
  'ind.adx': 'Average directional index',
  'ind.cci': 'Commodity channel index',
  'ind.obv': 'On-balance volume',
  'ind.mfi': 'Money flow index',
  'ind.willr': 'Williams %R',
  'ind.stochrsi': 'Stochastic RSI',
  'cat.all': 'All',
  'cat.ma': 'Moving averages',
  'cat.trend': 'Trend',
  'cat.bands': 'Bands and channels',
  'cat.oscillators': 'Oscillators',
  'cat.volatility': 'Volatility',
  'cat.volume': 'Volume',
  'cat.levels': 'Levels',
  'cat.custom': 'Custom',
  'param.mult': 'Multiplier',
  'param.span_b': 'Span B',
  'param.atr_length': 'ATR length',
  'param.value_area': 'Value area, %',
  'param.ma_length': 'MA length',
  'param.k_length': '%K length',
  'param.k_smooth': '%K smoothing',
  'param.d_length': '%D length',
  'param.di_length': 'DI length',
  'param.adx_length': 'ADX length',
});

/** Which built-in indicators each category shows. */
export const CATEGORIES: Record<string, string> = {
  ma: 'sma ema wma vwap',
  trend: 'supertrend psar ichimoku adx',
  bands: 'bb keltner donchian',
  oscillators: 'rsi macd stoch stochrsi cci mfi willr',
  volatility: 'atr bb keltner donchian',
  volume: 'volume obv vp vwap mfi',
  levels: 'pivots vp',
};

const PALETTE = ['#3d7cf5', '#f5a524', '#22c55e', '#ef4444', '#a855f7', '#06b6d4', '#eab308', '#ec4899'];
const ACRONYMS = /^(sma|ema|wma|vwap|sar|rsi|macd|atr|adx|cci|obv|mfi|poc|vah|val|ma|hl2|hlc3|ohlc4|hlcc4|p|[rs]\d)$/;
const SYMBOLS: Record<string, string> = { k: '%K', d: '%D', r: '%R', plus_di: '+DI', minus_di: '−DI', span_a: 'Span A', span_b: 'Span B' };

/** The label of a plot, a parameter or a choice. */
export const label = (kind: 'plot' | 'param' | 'choice', name: string): string =>
  has(`${kind}.${name}`) ? t(`${kind}.${name}`) : (SYMBOLS[name] ?? (ACRONYMS.test(name) ? name.toUpperCase() : t(`${kind}.${name}`)));

const CSS = `
.ind{display:flex;flex-direction:column;block-size:100%}
.search{display:flex;align-items:center;gap:8px;margin:12px 18px;padding:0 10px;border:1px solid var(--line);border-radius:var(--radius);background:var(--bg)}
.search:focus-within{border-color:var(--acc)}
.search svg{color:var(--mute)}
.search input[type=search]{flex:1;border:0;background:transparent;block-size:34px;padding:0;outline:0}
.search input[type=search]:focus,.search input[type=search]:focus-visible{outline:0;border:0}
.cols{flex:1;display:flex;min-block-size:0;border-block-start:1px solid var(--line)}
.cats{flex:none;inline-size:190px;padding:8px;border-inline-end:1px solid var(--line);overflow:auto}
.cat{display:flex;justify-content:space-between;inline-size:100%;padding:7px 10px;border:0;border-radius:4px;background:transparent;cursor:pointer;text-align:start}
.cat:hover{background:var(--hover)}
.cat[aria-selected=true]{background:var(--acc-soft);color:var(--acc)}
.cat .n{color:var(--mute)}
.list{flex:1;overflow:auto;padding:6px 8px}
.item{display:flex;align-items:center;gap:8px;padding:2px 4px;border-radius:4px}
.item:hover{background:var(--hover)}
.add{flex:1;display:flex;align-items:center;gap:10px;padding:7px 6px;border:0;background:transparent;cursor:pointer;text-align:start;min-inline-size:0}
.add .nm{flex:1;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
.tag{color:var(--mute);font-size:12px}
.badge{min-inline-size:20px;padding:1px 6px;border-radius:10px;background:var(--acc-soft);color:var(--acc);font-size:11px;text-align:center}
.empty{padding:24px;color:var(--mute);text-align:center}
.status{min-block-size:20px;margin:0 18px 10px;color:var(--mute);font-size:12px}
.edit{padding:6px 18px 18px}
.edit h3{margin:14px 0 8px;font-size:12px;font-weight:600;color:var(--mute);text-transform:uppercase;letter-spacing:.04em}
.grid{display:grid;grid-template-columns:minmax(120px,1fr) 2fr;gap:8px 16px;align-items:center}
.grid input[type=number],.grid select{inline-size:100%}
.plot{display:grid;grid-template-columns:24px minmax(90px,1fr) auto 70px 100px;gap:8px;align-items:center;margin-block-end:6px}
.ft-sp{flex:1}
`;

/**
 * Opens the indicator dialog on the session's active chart; with `entry`, at the settings of
 * that indicator.
 */
export function openIndicatorDialog(session: Session, entry?: IndicatorEntry): NxtDialog {
  let editing: IndicatorEntry | undefined = entry;
  let query = '';
  let category = 'all';
  let status = '';
  const info = (name: string): IndicatorInfo | undefined => INDICATORS.find((i) => i.name === name);
  const custom = () => session.customIndicators;

  const browse = (dialog: NxtDialog) => {
    const onChart = session.state().indicators;
    const counts = new Map<string, number>();
    for (const e of onChart) counts.set(e.name, (counts.get(e.name) ?? 0) + 1);
    const all = [
      ...INDICATORS.map((i) => ({ name: i.name, title: t(`ind.${i.name}`) })),
      ...custom().map((c) => ({ name: c.name, title: c.title ?? c.name })),
    ];
    const q = query.trim().toLowerCase();
    const shown =
      category === 'chart'
        ? []
        : all.filter(
            (i) =>
              (category === 'all' ||
                (category === 'custom' ? custom().some((c) => c.name === i.name) : CATEGORIES[category]?.split(' ').includes(i.name))) &&
              (!q || i.title.toLowerCase().includes(q) || i.name.includes(q) || indicatorTitle(i.name).toLowerCase().includes(q)),
          );
    const cats = ['all', ...Object.keys(CATEGORIES), ...(custom().length ? ['custom'] : []), 'chart'];
    const field = h('input', {
      type: 'search',
      'aria-label': t('ui.search'),
      placeholder: t('ui.search'),
      autofocus: true,
      'data-k': 'search',
      '.value': query,
      oninput: (e: Event) => {
        query = (e.target as HTMLInputElement).value;
        // A search looks through every indicator, whatever the category was.
        if (query.trim()) category = 'all';
        dialog.rebuild();
      },
    });
    const list =
      category === 'chart'
        ? onChart.map((e) =>
            h(
              'div',
              { class: 'item' },
              h('span', { class: 'add', style: 'cursor:default' }, h('span', { class: 'nm' }, indicatorTitle(e.name, e.params))),
              iconButton('gear', t('ui.edit', { name: indicatorTitle(e.name) }), {
                'data-k': `e:${e.key}`,
                onclick: () => {
                  editing = e;
                  dialog.rebuild();
                },
              }),
              iconButton('trash', t('ui.remove'), {
                'data-k': `r:${e.key}`,
                onclick: () => {
                  session.removeIndicator(e);
                  dialog.rebuild();
                },
              }),
            ),
          )
        : shown.map((i) =>
            h(
              'div',
              { class: 'item' },
              h(
                'button',
                {
                  type: 'button',
                  class: 'add',
                  'data-k': `a:${i.name}`,
                  'data-name': i.name,
                  onclick: () => {
                    const added = session.addIndicator(i.name);
                    status = added ? t('ui.added', { name: indicatorTitle(i.name, added.params) }) : '';
                    dialog.rebuild();
                  },
                },
                h('span', { class: 'nm' }, i.title),
                h('span', { class: 'tag' }, indicatorTitle(i.name)),
                counts.get(i.name) ? h('span', { class: 'badge', 'aria-label': t('ui.onChart') }, counts.get(i.name)!) : null,
              ),
              iconButton('plus', `${t('ui.add')}: ${i.title}`, { tabindex: -1, 'aria-hidden': 'true', onclick: () => session.addIndicator(i.name) && dialog.rebuild() }),
            ),
          );
    return {
      title: t('ui.indicators'),
      body: h(
        'div',
        { class: 'ind' },
        h('div', { class: 'search' }, icon('search', 16), field),
        h(
          'div',
          { class: 'cols' },
          h(
            'div',
            { class: 'cats', role: 'tablist', 'aria-orientation': 'vertical', 'aria-label': t('ui.indicators') },
            cats.map((c) =>
              h(
                'button',
                {
                  type: 'button',
                  class: 'cat',
                  role: 'tab',
                  'data-k': `c:${c}`,
                  'aria-selected': String(c === category),
                  onclick: () => {
                    category = c;
                    dialog.rebuild();
                  },
                },
                c === 'chart' ? t('ui.onChart') : t(`cat.${c}`),
                c === 'chart' ? h('span', { class: 'n' }, onChart.length) : null,
              ),
            ),
          ),
          h('div', { class: 'list', role: 'tabpanel' }, list.length ? list : h('div', { class: 'empty' }, t(category === 'chart' ? 'ui.empty' : 'ui.noResults'))),
        ),
        h('div', { class: 'status', role: 'status' }, status),
      ),
    };
  };

  const edit = (dialog: NxtDialog, e: IndicatorEntry) => {
    const meta = info(e.name);
    const form = h('form', { class: 'edit', onsubmit: (ev: Event) => ev.preventDefault() });
    const changed = new Set<string>();
    const mark = (key: string) => () => changed.add(key);
    // Inputs
    if (meta?.params.length) {
      form.append(
        h('h3', null, t('ui.inputs')),
        h(
          'div',
          { class: 'grid' },
          meta.params.flatMap((p) => {
            const value = e.params[p.name] ?? (p.choices ? p.choices[p.value] : p.value);
            const id = `p-${p.name}`;
            const control = p.choices
              ? h(
                  'select',
                  { id, name: p.name, onchange: mark(`p:${p.name}`) },
                  p.choices.map((c, i) => h('option', { value: c, selected: c === value || i === value }, label('choice', c))),
                )
              : h('input', { id, name: p.name, type: 'number', min: p.min, max: p.max, step: p.integer ? 1 : 'any', '.value': String(value), oninput: mark(`p:${p.name}`) });
            return [h('label', { for: id }, label('param', p.name)), control];
          }),
        ),
      );
    }
    // Style
    const plots = meta?.plots ?? [];
    if (plots.length) {
      form.append(
        h('h3', null, t('ui.style')),
        ...plots.map((plot, i) => {
          const style = e.styles[plot] ?? {};
          const color = typeof style.color === 'string' && /^#[0-9a-f]{6}/i.test(style.color) ? style.color.slice(0, 7) : PALETTE[i % PALETTE.length];
          const line = meta!.roles[i] === -1;
          return h(
            'div',
            { class: 'plot', 'data-plot': plot },
            h('input', { type: 'checkbox', name: 'visible', 'aria-label': `${t('ui.visible')}: ${label('plot', plot)}`, '.checked': !style.hidden, onchange: mark(`s:${plot}:hidden`) }),
            h('span', null, label('plot', plot)),
            h('input', { type: 'color', name: 'color', 'aria-label': `${t('ui.color')}: ${label('plot', plot)}`, '.value': color, oninput: mark(`s:${plot}:color`) }),
            line
              ? h(
                  'select',
                  { name: 'width', 'aria-label': t('ui.width'), onchange: mark(`s:${plot}:width`) },
                  [1, 2, 3, 4].map((w) => h('option', { value: w, selected: (style.width ?? 1) === w }, `${w}px`)),
                )
              : h('span'),
            line
              ? h(
                  'select',
                  { name: 'dash', 'aria-label': t('ui.lineStyle'), onchange: mark(`s:${plot}:dash`) },
                  ['solid', 'dashed', 'dotted'].map((d) => h('option', { value: d, selected: (style.dash ?? 'solid') === d }, t(`ui.${d}`))),
                )
              : h('span'),
          );
        }),
      );
    }
    // Pane
    const panes = new Map<number, string>();
    for (const other of session.state(e.chart).indicators) {
      const pane = other.handle.pane;
      if (other !== e && pane && !panes.has(pane)) panes.set(pane, indicatorTitle(other.name, other.params));
    }
    const placement = e.placement ?? (meta?.overlay === false ? 'new' : 'overlay');
    form.append(
      h('h3', null, t('ui.pane')),
      h(
        'div',
        { class: 'grid' },
        h('label', { for: 'pane' }, t('ui.pane')),
        h(
          'select',
          { id: 'pane', name: 'pane', onchange: mark('pane') },
          h('option', { value: 'overlay', selected: placement === 'overlay' }, t('ui.overlay')),
          h('option', { value: 'new', selected: placement === 'new' }, t('ui.newPane')),
          [...panes].map(([pane, name]) => h('option', { value: pane, selected: placement === pane }, t('ui.paneOf', { name }))),
        ),
      ),
    );

    const apply = () => {
      const params: Record<string, number | string> = {};
      for (const p of meta?.params ?? []) {
        if (!changed.has(`p:${p.name}`)) continue;
        const el = form.querySelector<HTMLInputElement | HTMLSelectElement>(`[name="${p.name}"]`)!;
        params[p.name] = p.choices ? el.value : +el.value;
      }
      const styles: Record<string, PlotStyle> = {};
      for (const row of form.querySelectorAll<HTMLElement>('[data-plot]')) {
        const plot = row.dataset.plot!;
        const style: PlotStyle = {};
        const field = (name: string) => row.querySelector<HTMLInputElement>(`[name=${name}]`)!;
        if (changed.has(`s:${plot}:hidden`)) style.hidden = !field('visible').checked;
        if (changed.has(`s:${plot}:color`)) style.color = field('color').value;
        if (changed.has(`s:${plot}:width`)) style.width = +field('width').value;
        if (changed.has(`s:${plot}:dash`)) style.dash = field('dash').value as PlotStyle['dash'];
        if (Object.keys(style).length) styles[plot] = style;
      }
      const paneValue = form.querySelector<HTMLSelectElement>('[name=pane]')!.value;
      const next: Placement | undefined = changed.has('pane') ? (paneValue === 'overlay' || paneValue === 'new' ? paneValue : +paneValue) : undefined;
      session.updateIndicator(e, { params: Object.keys(params).length ? params : undefined, styles, placement: next });
      changed.clear();
    };
    const back = () => {
      editing = undefined;
      status = '';
      dialog.rebuild();
    };
    return {
      title: t('ui.edit', { name: indicatorTitle(e.name, e.params) }),
      body: form,
      footer: [
        h('button', { type: 'button', class: 'btn danger', 'data-k': 'remove', onclick: () => (session.removeIndicator(e), back()) }, t('ui.remove')),
        h('span', { class: 'ft-sp' }),
        h('button', { type: 'button', class: 'btn', 'data-k': 'back', onclick: back }, t('ui.cancel')),
        h('button', { type: 'button', class: 'btn', 'data-k': 'apply', onclick: () => (apply(), dialog.rebuild()) }, t('ui.apply')),
        h('button', { type: 'button', class: 'btn pri', 'data-k': 'ok', onclick: () => (apply(), entry ? dialog.close() : back()) }, t('ui.ok')),
      ],
    };
  };

  return openDialog(session, {
    wide: true,
    extraCss: CSS,
    heading: t('ui.indicators'),
    build: (dialog) => (editing ? edit(dialog, editing) : browse(dialog)),
  });
}

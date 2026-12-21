// `mountTerminal`: the top bar, the drawing toolbar, one or more charts, the drawing
// properties, the object tree and the dialogs, in one call.

import type { Chart, ChartOptions } from '@nxai/tick';
import { TOKENS, h } from './dom.js';
import { isRtl, onLocaleChange, setLocale } from './i18n.js';
import { installShortcuts } from './keyboard.js';
import { mountLayout, type Layout, type LayoutName, type LinkOptions } from './layout.js';
import { Session, type CustomIndicator } from './session.js';
import { NxtToolbar } from './toolbar.js';
import { NxtTopBar, type SymbolResult } from './top-bar.js';
import type { Bars } from '@nxai/tick';

export interface TerminalOptions extends ChartOptions {
  /** `'en'` (default), `'fa'` or a locale given to `registerLocale`. */
  locale?: string;
  /** `'native'`: Persian digits in the chrome with `fa`. */
  digits?: 'native' | 'latin';
  layout?: LayoutName;
  link?: LinkOptions;
  /** Finds symbols for the search field. Default the feed's `searchSymbols`, if it has one. */
  search?: (query: string) => Promise<SymbolResult[]>;
  /** The intervals offered. */
  intervals?: string[];
  /** Bars for every chart, when there is no feed. */
  data?: Bars;
  /** Indicators made with `registerIndicator`, offered in the indicator dialog. */
  customIndicators?: CustomIndicator[];
  /** Open the object tree at first. */
  objectTree?: boolean;
  /**
   * Charts for Persian readers: the Jalali calendar and the price axis on the left, unless
   * `calendar` or `priceAxis` say otherwise. The digits drawn on the chart stay Latin; the
   * chrome's follow `digits`.
   */
  persianChart?: boolean;
  /** Makes a chart; default `createChart` of `@nxai/tick`. */
  createChart?: (container: HTMLElement, options: ChartOptions) => Chart;
}

export interface Terminal {
  readonly element: HTMLElement;
  readonly session: Session;
  readonly layout: Layout;
  readonly topBar: NxtTopBar;
  readonly toolbar: NxtToolbar;
  /** The charts, in layout order. */
  readonly charts: readonly Chart[];
  /** Switches the locale of every element (all terminals on the page). */
  setLocale(name: string, options?: { digits?: 'native' | 'latin' }): Promise<void>;
  /** Shows or hides the object tree. */
  toggleObjectTree(open?: boolean): Promise<void>;
  destroy(): void;
}

/** The declarations of the block of `selector` in the tokens. */
const block = (selector: string): string => {
  const at = TOKENS.indexOf(selector);
  return TOKENS.slice(TOKENS.indexOf('{', at) + 1, TOKENS.indexOf('}', at));
};

const CSS = `
.nxt-terminal{${block(':host{')}}
.nxt-terminal[theme=light]{${block(':host([theme=light])')}}
.nxt-terminal{display:flex;flex-direction:column;block-size:100%;inline-size:100%;overflow:hidden;background:var(--bg);position:relative}
.nxt-terminal:fullscreen{block-size:100vh}
.nxt-body{flex:1;display:flex;min-block-size:0;position:relative}
.nxt-body>nxt-toolbar{flex:none;z-index:6}
.nxt-main{flex:1;position:relative;min-inline-size:0}
.nxt-body>nxt-object-tree{flex:none;inline-size:260px;z-index:6}
.nxt-toast{position:absolute;inset-block-end:24px;inset-inline-start:50%;transform:translateX(-50%);z-index:9;padding:8px 14px;
border-radius:var(--radius);background:var(--raise);color:var(--fg);border:1px solid var(--line);box-shadow:var(--shadow);font:var(--font);
opacity:0;transition:opacity .2s;pointer-events:none;max-inline-size:80%}
[dir=rtl] .nxt-toast{transform:translateX(50%)}
.nxt-toast.on{opacity:1}`;

/**
 * Builds a full charting screen in `container` (give it a height): the top bar, the drawing
 * toolbar, the charts of `layout`, and on demand the indicator and settings dialogs, the
 * drawing properties and the object tree. Chart options (`feed`, `symbol`, `interval`,
 * `theme`, …) go to every chart.
 */
export function mountTerminal(container: HTMLElement, options: TerminalOptions = {}): Terminal {
  const { locale, digits, search, intervals, customIndicators, objectTree, persianChart, ...rest } = options;
  if (persianChart) {
    rest.calendar ??= 'jalali';
    rest.priceAxis ??= 'left';
  }
  const element = h('div', { class: 'nxt-terminal' }, h('style', null, CSS));
  const session = new Session([], { theme: options.theme, root: element });
  session.customIndicators = customIndicators ?? [];
  // The settings dialog shows what the charts were made with.
  if (rest.calendar) session.settings.calendar = rest.calendar as 'gregorian' | 'jalali';
  if (rest.priceAxis) session.settings.axisSide = rest.priceAxis;
  const topBar = document.createElement('nxt-top-bar') as NxtTopBar;
  const toolbar = document.createElement('nxt-toolbar') as NxtToolbar;
  topBar.session = session;
  toolbar.session = session;
  const feedSearch = options.feed?.searchSymbols?.bind(options.feed);
  topBar.search = search ?? (feedSearch && ((query: string) => feedSearch(query)));
  if (intervals) topBar.intervals = intervals;
  const main = h('div', { class: 'nxt-main' });
  const toast = h('div', { class: 'nxt-toast', role: 'status', 'aria-live': 'polite' });
  const body = h('div', { class: 'nxt-body' }, toolbar, main);
  element.append(topBar, body);
  container.append(element);
  const layout = mountLayout(main, { ...rest, session });
  main.append(toast);

  const offs: (() => void)[] = [];
  const theme = () => element.setAttribute('theme', session.theme);
  const direction = () => element.setAttribute('dir', isRtl() ? 'rtl' : 'ltr');
  theme();
  direction();
  let toastTimer: ReturnType<typeof setTimeout> | undefined;
  offs.push(
    session.on('theme', theme),
    onLocaleChange(direction),
    session.on('toast', (message) => {
      toast.textContent = message;
      toast.classList.add('on');
      clearTimeout(toastTimer);
      toastTimer = setTimeout(() => toast.classList.remove('on'), 3200);
    }),
    installShortcuts(element, session, { document: true }),
  );
  session.relayout = (name) => layout.setLayout(name as LayoutName);

  // The drawing properties: loaded with the first selection.
  let props: Promise<unknown> | undefined;
  offs.push(
    session.on('change', (kind) => {
      if (kind !== 'selection' || props || session.state().selection === null) return;
      props = import('./drawing-props.js').then(({ NxtDrawingProps }) => {
        const el = document.createElement('nxt-drawing-props') as InstanceType<typeof NxtDrawingProps>;
        el.cellOf = (chart) => layout.element.children[layout.charts.indexOf(chart)] as HTMLElement | undefined;
        el.session = session;
        main.append(el);
      });
    }),
  );

  let tree: HTMLElement | undefined;
  const toggleObjectTree = async (open?: boolean) => {
    if (!tree) {
      await import('./object-tree.js');
      tree = document.createElement('nxt-object-tree');
      (tree as unknown as { session: Session }).session = session;
      tree.hidden = true;
      tree.addEventListener('nxt-close', () => toggleObjectTree(false));
      body.append(tree);
    }
    tree.hidden = !(open ?? tree.hidden);
    topBar.toggleAttribute('objects-open', !tree.hidden);
    topBar.refresh();
  };
  topBar.addEventListener('nxt-action', (event) => {
    const { action } = (event as CustomEvent<{ action: string }>).detail;
    if (action !== 'objects') return;
    event.preventDefault();
    void toggleObjectTree();
  });
  if (objectTree) void toggleObjectTree(true);
  if (locale && locale !== 'en') void setLocale(locale, { digits });
  else if (digits) void setLocale('en', { digits });

  return {
    element,
    session,
    layout,
    topBar,
    toolbar,
    get charts() {
      return layout.charts;
    },
    setLocale: (name, o) => setLocale(name, o),
    toggleObjectTree,
    destroy() {
      for (const off of offs) off();
      clearTimeout(toastTimer);
      layout.destroy();
      session.destroy();
      element.remove();
    },
  };
}

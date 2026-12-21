import { TOKENS, h } from './dom.js';
import { isRtl, onLocaleChange, setLocale } from './i18n.js';
import { installShortcuts } from './keyboard.js';
import { mountLayout } from './layout.js';
import { Session } from './session.js';
const block = (selector) => {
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
export function mountTerminal(container, options = {}) {
    const { locale, digits, search, intervals, customIndicators, objectTree, persianChart, ...rest } = options;
    if (persianChart) {
        rest.calendar ??= 'jalali';
        rest.priceAxis ??= 'left';
    }
    const element = h('div', { class: 'nxt-terminal' }, h('style', null, CSS));
    const session = new Session([], { theme: options.theme, root: element });
    session.customIndicators = customIndicators ?? [];
    if (rest.calendar)
        session.settings.calendar = rest.calendar;
    if (rest.priceAxis)
        session.settings.axisSide = rest.priceAxis;
    const topBar = document.createElement('nxt-top-bar');
    const toolbar = document.createElement('nxt-toolbar');
    topBar.session = session;
    toolbar.session = session;
    const feedSearch = options.feed?.searchSymbols?.bind(options.feed);
    topBar.search = search ?? (feedSearch && ((query) => feedSearch(query)));
    if (intervals)
        topBar.intervals = intervals;
    const main = h('div', { class: 'nxt-main' });
    const toast = h('div', { class: 'nxt-toast', role: 'status', 'aria-live': 'polite' });
    const body = h('div', { class: 'nxt-body' }, toolbar, main);
    element.append(topBar, body);
    container.append(element);
    const layout = mountLayout(main, { ...rest, session });
    main.append(toast);
    const offs = [];
    const theme = () => element.setAttribute('theme', session.theme);
    const direction = () => element.setAttribute('dir', isRtl() ? 'rtl' : 'ltr');
    theme();
    direction();
    let toastTimer;
    offs.push(session.on('theme', theme), onLocaleChange(direction), session.on('toast', (message) => {
        toast.textContent = message;
        toast.classList.add('on');
        clearTimeout(toastTimer);
        toastTimer = setTimeout(() => toast.classList.remove('on'), 3200);
    }), installShortcuts(element, session, { document: true }));
    session.relayout = (name) => layout.setLayout(name);
    let props;
    offs.push(session.on('change', (kind) => {
        if (kind !== 'selection' || props || session.state().selection === null)
            return;
        props = import('./drawing-props.js').then(({ NxtDrawingProps }) => {
            const el = document.createElement('nxt-drawing-props');
            el.cellOf = (chart) => layout.element.children[layout.charts.indexOf(chart)];
            el.session = session;
            main.append(el);
        });
    }));
    let tree;
    const toggleObjectTree = async (open) => {
        if (!tree) {
            await import('./object-tree.js');
            tree = document.createElement('nxt-object-tree');
            tree.session = session;
            tree.hidden = true;
            tree.addEventListener('nxt-close', () => toggleObjectTree(false));
            body.append(tree);
        }
        tree.hidden = !(open ?? tree.hidden);
        topBar.toggleAttribute('objects-open', !tree.hidden);
        topBar.refresh();
    };
    topBar.addEventListener('nxt-action', (event) => {
        const { action } = event.detail;
        if (action !== 'objects')
            return;
        event.preventDefault();
        void toggleObjectTree();
    });
    if (objectTree)
        void toggleObjectTree(true);
    if (locale && locale !== 'en')
        void setLocale(locale, { digits });
    else if (digits)
        void setLocale('en', { digits });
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
            for (const off of offs)
                off();
            clearTimeout(toastTimer);
            layout.destroy();
            session.destroy();
            element.remove();
        },
    };
}

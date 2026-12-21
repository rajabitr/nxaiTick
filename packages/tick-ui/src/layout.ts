// Several charts in a grid, with linked crosshair, symbol, interval and visible time.

import { createChart as realCreateChart } from '@nxai/tick';
import type { Bars, Chart, ChartOptions, VisibleRange } from '@nxai/tick';
import { Session } from './session.js';
import { setCrosshair, setVisibleRange } from './compat.js';
import { composeScreenshot } from './screenshot.js';

export type LayoutName = '1' | '2h' | '2v' | '3' | '4' | '6' | '8';

/** What the charts of a layout share. Default: all true. */
export interface LinkOptions {
  crosshair?: boolean;
  symbol?: boolean;
  interval?: boolean;
  time?: boolean;
}

export interface LayoutOptions extends ChartOptions {
  /** `'2h'`: two side by side; `'2v'`: one above the other; `'3'`: one large and two small. Default `'1'`. */
  layout?: LayoutName;
  link?: LinkOptions;
  /** Shared with the chrome; made when left out. */
  session?: Session;
  /** Bars for every chart, when there is no feed. */
  data?: Bars;
  /** Options of the chart at each index over the shared ones, such as another symbol. */
  charts?: Partial<ChartOptions>[];
  /** Makes a chart; default `createChart` of `@nxai/tick`. */
  createChart?: (container: HTMLElement, options: ChartOptions) => Chart;
}

export interface Layout {
  readonly element: HTMLElement;
  readonly session: Session;
  readonly name: LayoutName;
  readonly charts: readonly Chart[];
  readonly link: Required<LinkOptions>;
  /** Changes the grid; charts are added or destroyed at the end. */
  setLayout(name: LayoutName): void;
  setLink(link: LinkOptions): void;
  /** One PNG of every chart, in their places. */
  screenshot(options?: { scale?: number }): Promise<Blob>;
  destroy(): void;
}

/** Columns, rows and number of charts of each layout. */
export const GRIDS: Record<LayoutName, [string, string, number]> = {
  '1': ['1fr', '1fr', 1],
  '2h': ['1fr 1fr', '1fr', 2],
  '2v': ['1fr', '1fr 1fr', 2],
  '3': ['1fr 1fr', '1fr 1fr', 3],
  '4': ['1fr 1fr', '1fr 1fr', 4],
  '6': ['1fr 1fr 1fr', '1fr 1fr', 6],
  '8': ['1fr 1fr 1fr 1fr', '1fr 1fr', 8],
};

export const LAYOUT_CSS = `
.nxt-layout{display:grid;gap:1px;inline-size:100%;block-size:100%;background:var(--line,var(--nxt-ui-border,#273042));overflow:hidden}
.nxt-cell{position:relative;min-inline-size:0;min-block-size:0;background:var(--bg,var(--nxt-ui-bg,#121722))}
.nxt-cell>.nxt-chart{position:absolute;inset:0}
.nxt-layout.multi>.nxt-cell.active::after{content:"";position:absolute;inset:0;border:1px solid var(--acc,var(--nxt-ui-accent,#3d7cf5));pointer-events:none;z-index:4}
.nxt-layout[data-layout="3"]>.nxt-cell:first-child{grid-row:span 2}
`;

/** About how wide the price axis is, for the crosshair of a chart that cannot be told a time. */
const AXIS = 64;

/**
 * Mounts charts in `container` in a grid. The active chart (the last one pressed) gets the
 * symbol and interval the chrome sets, or all of them when those are linked. With `crosshair`
 * linked, moving over one chart shows the crosshair at the same time on the others; with
 * `time` linked, panning or zooming one shows the same times on the others (where the chart
 * has `setVisibleRange`).
 */
export function mountLayout(container: HTMLElement, options: LayoutOptions = {}): Layout {
  const { layout: initial = '1', link: linkOption, session: given, data, charts: perChart = [], createChart = realCreateChart, ...chartOptions } = options;
  const session = given ?? new Session([], { theme: chartOptions.theme });
  const link: Required<LinkOptions> = { crosshair: true, symbol: true, interval: true, time: true, ...linkOption };
  const element = document.createElement('div');
  element.className = 'nxt-layout';
  const root = container.getRootNode() as Document | ShadowRoot;
  const styles = (root as Document).head ?? root;
  if (!styles.querySelector?.('style[data-nxt-layout]')) {
    const style = document.createElement('style');
    style.dataset.nxtLayout = '';
    style.textContent = LAYOUT_CSS;
    styles.append(style);
  }
  container.append(element);
  const cells: { chart: Chart; element: HTMLElement; offs: (() => void)[]; range?: VisibleRange }[] = [];
  let name: LayoutName = initial;
  /** The chart under the real pointer: the one whose crosshair and range lead. */
  let leader: Chart | undefined;
  let lastPointer: { x: number; y: number } | undefined;
  const SYNTHETIC = Symbol('nxt-synthetic');

  const cellOf = (chart: Chart) => cells.find((c) => c.chart === chart);
  const markActive = () => {
    for (const c of cells) c.element.classList.toggle('active', c.chart === session.active);
  };

  // The chart under the pointer leads; synthetic moves sent to the others are not followed.
  const onPointer = (event: PointerEvent) => {
    if ((event as unknown as Record<symbol, boolean>)[SYNTHETIC]) return;
    const cell = cells.find((c) => c.element.contains(event.target as Node));
    if (!cell) return;
    if (event.type === 'pointerdown') session.setActive(cell.chart);
    leader = cell.chart;
    const r = cell.element.getBoundingClientRect();
    // x as a part of the plot (the cell less the price axis), y as a part of the cell.
    lastPointer = { x: (event.clientX - r.left) / Math.max(1, r.width - AXIS), y: (event.clientY - r.top) / (r.height || 1) };
  };
  const onLeave = () => {
    if (link.crosshair) for (const c of cells) if (c.chart !== leader) moveCrosshair(c, null);
    leader = undefined;
  };
  element.addEventListener('pointermove', onPointer);
  element.addEventListener('pointerdown', onPointer);
  element.addEventListener('pointerleave', onLeave);
  element.addEventListener('focusin', (event) => {
    const cell = cells.find((c) => c.element.contains(event.target as Node));
    if (cell) session.setActive(cell.chart);
  });

  /** Shows the crosshair of `cell` at `time`: through the chart, or by a pointer move at that time's place. */
  const moveCrosshair = (cell: (typeof cells)[number], time: number | null) => {
    if (setCrosshair(cell.chart, time)) return;
    const wrapper = cell.element.querySelector<HTMLElement>('.nxt-chart')?.firstElementChild as HTMLElement | null;
    if (!wrapper || typeof PointerEvent !== 'function') return;
    const r = wrapper.getBoundingClientRect();
    const range = cell.range;
    if (time === null || !range || range.to <= range.from || !lastPointer) {
      const leave = new PointerEvent('pointerleave', { pointerType: 'mouse' });
      (leave as unknown as Record<symbol, boolean>)[SYNTHETIC] = true;
      wrapper.dispatchEvent(leave);
      return;
    }
    const plot = Math.max(1, r.width - AXIS);
    const lead = leader && cellOf(leader)?.range;
    // Showing the same times as the leader: the same place on the plot, which is exact.
    // Otherwise the place of `time` between the first and last bar shown, which is close.
    const same = lead && lead.from === range.from && lead.to === range.to;
    const bar = plot / Math.max(1, range.lastIndex - range.firstIndex + 1);
    const x = same ? r.left + lastPointer.x * plot : r.left + bar / 2 + ((time - range.from) / (range.to - range.from)) * (plot - bar);
    const move = new PointerEvent('pointermove', { clientX: x, clientY: r.top + lastPointer.y * r.height, pointerType: 'mouse', pointerId: 99 });
    (move as unknown as Record<symbol, boolean>)[SYNTHETIC] = true;
    if (x >= r.left && x <= r.left + plot) wrapper.dispatchEvent(move);
  };

  const add = (index: number) => {
    const cell = document.createElement('div');
    cell.className = 'nxt-cell';
    const holder = document.createElement('div');
    holder.className = 'nxt-chart';
    // The chart stays left to right in a right-to-left page: a canvas takes the direction of
    // its element, and numbers such as -595.50 (-1.26%) would be reordered.
    holder.dir = 'ltr';
    cell.append(holder);
    element.append(cell);
    // A new chart starts with what the active one shows, unless it was given its own.
    const from: { symbol?: string; interval?: string } = session.active ? session.state() : {};
    const own = perChart[index] ?? {};
    const symbol = own.symbol ?? from.symbol ?? chartOptions.symbol;
    const interval = own.interval ?? from.interval ?? chartOptions.interval;
    const chart = createChart(holder, { ...chartOptions, ...own, theme: session.theme, ...(chartOptions.feed ? { symbol, interval } : {}) });
    if (data && !chartOptions.feed) chart.setData(data);
    const entry = { chart, element: cell, offs: [] as (() => void)[], range: undefined as VisibleRange | undefined };
    cells.push(entry);
    session.add(chart, { symbol, interval });
    session.applySettings(chart);
    entry.offs.push(
      chart.on('range', (range) => {
        const first = !entry.range;
        entry.range = range;
        if (!link.time) return;
        // A chart that just loaded takes the leader's times; the leader's moves go to all others.
        const lead = leader && leader !== chart ? cellOf(leader)?.range : undefined;
        if (first && lead) {
          if (lead.from !== range.from || lead.to !== range.to) setVisibleRange(chart, lead.from, lead.to);
        } else if (chart === leader) for (const c of cells) if (c.chart !== chart) setVisibleRange(c.chart, range.from, range.to);
      }),
      chart.on('crosshair', ({ time }) => {
        if (!link.crosshair || chart !== leader) return;
        for (const c of cells) if (c.chart !== chart) moveCrosshair(c, time);
      }),
    );
  };

  const remove = () => {
    const cell = cells.pop()!;
    for (const off of cell.offs) off();
    session.remove(cell.chart);
    cell.chart.destroy();
    cell.element.remove();
    if (leader === cell.chart) leader = undefined;
  };

  const apply = (next: LayoutName) => {
    if (!GRIDS[next]) throw new Error(`nxaiTick UI: no layout "${next}"; there are ${Object.keys(GRIDS).join(', ')}`);
    name = next;
    const [columns, rows, count] = GRIDS[next];
    element.style.gridTemplateColumns = columns;
    element.style.gridTemplateRows = rows;
    element.dataset.layout = next;
    element.classList.toggle('multi', count > 1);
    while (cells.length > count) remove();
    while (cells.length < count) add(cells.length);
    session.layoutName = next;
    if (!session.active || !cellOf(session.active)) session.setActive(cells[0].chart);
    markActive();
    session.emit('change', 'charts');
  };

  session.linker = (kind, from) => (link[kind] ? cells.map((c) => c.chart) : [from]);
  const offs = [session.on('active', markActive)];
  const layout: Layout = {
    element,
    session,
    get name() {
      return name;
    },
    get charts() {
      return cells.map((c) => c.chart);
    },
    link,
    setLayout: apply,
    setLink(next) {
      Object.assign(link, next);
    },
    screenshot: (shot = {}) => {
      const background = getComputedStyle?.(element).backgroundColor || '#000';
      return composeScreenshot(element, cells, { ...shot, background });
    },
    destroy() {
      for (const off of offs) off();
      while (cells.length) remove();
      element.remove();
      if (session.shoot === layout.screenshot) session.shoot = undefined;
      if (session.relayout === relayout) session.relayout = undefined;
    },
  };
  // The layout menu of a top bar of the same session changes this grid.
  const relayout = (next: string) => apply(next as LayoutName);
  session.relayout ??= relayout;
  session.shoot = layout.screenshot;
  apply(initial);
  return layout;
}

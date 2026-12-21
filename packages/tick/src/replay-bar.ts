// The replay bar: `import { mountReplayBar } from '@nxai/tick/replay'`. Plain DOM over the
// public API of a chart (`chart.replay`, `on('replay')`, `on('range')`), styled through CSS
// variables.

import type { Chart, VisibleRange } from './index.js';
import type { ReplayStartOptions, ReplayState, SubBarSource } from './replay.js';

export type { Replay, ReplayMode, ReplayStartOptions, ReplayState, SubBarSource, ValuesOptions } from './replay.js';

/** Options of `mountReplayBar`. */
export interface ReplayBarOptions {
  /** The interval of the sub-bar toggle, such as `'5m'`. Left out, there is no toggle. */
  subInterval?: string | number;
  /** Where the sub-bars come from when the chart has no feed. */
  subBars?: SubBarSource;
  /** The speeds offered, in steps per second. Default 0.5, 1, 2, 5, 10, 25 and 100. */
  speeds?: readonly number[];
  /** The speed selected at first. Default 1, or the first speed offered. */
  speed?: number;
  /** How the cursor's time is written. Default UTC, `2026-01-01 00:00`. */
  formatTime?: (time: number) => string;
}

/** A replay bar on the page. */
export interface ReplayBar {
  readonly element: HTMLElement;
  /** Removes the bar and its listeners. The replay itself goes on. */
  destroy(): void;
}

const BAR_CSS =
  'display:flex;align-items:center;gap:4px;padding:4px 6px;box-sizing:border-box;' +
  'background:var(--nxt-replay-bg,#1e222d);color:var(--nxt-replay-fg,#d1d4dc);' +
  'border:1px solid var(--nxt-replay-border,#363a45);border-radius:var(--nxt-replay-radius,4px);' +
  'font:var(--nxt-replay-font,12px system-ui,sans-serif);outline:none';
const CONTROL_CSS =
  'font:inherit;color:inherit;background:transparent;border:1px solid transparent;' +
  'border-radius:var(--nxt-replay-radius,4px);padding:2px 8px;cursor:pointer;min-width:28px';

const utcTime = (time: number): string => new Date(time).toISOString().slice(0, 16).replace('T', ' ');

/**
 * Mounts a replay bar in `container`: pick a start, start at the middle of the visible range
 * (mount it before the chart shows data, or Start picks until the first pan or zoom),
 * play and pause, step back and forward, the speed, sub-bars on or off, and exit. With the bar
 * focused: Space plays or pauses, ← and → step (with Shift, 10 steps), Escape exits.
 *
 * It is plain DOM styled through CSS variables: `--nxt-replay-bg`, `--nxt-replay-fg`,
 * `--nxt-replay-accent`, `--nxt-replay-border`, `--nxt-replay-radius`, `--nxt-replay-font`.
 */
export function mountReplayBar(container: HTMLElement, chart: Chart, options: ReplayBarOptions = {}): ReplayBar {
  const replay = chart.replay;
  const speeds = options.speeds ?? [0.5, 1, 2, 5, 10, 25, 100];
  const format = options.formatTime ?? utcTime;
  const sub = options.subInterval;
  let range: VisibleRange | undefined;

  const element = document.createElement('div');
  element.className = 'nxt-replay-bar';
  element.setAttribute('role', 'toolbar');
  element.setAttribute('aria-label', 'Replay');
  element.tabIndex = 0;
  element.style.cssText = BAR_CSS;

  const button = (text: string, label: string, action: () => void): HTMLButtonElement => {
    const b = document.createElement('button');
    b.type = 'button';
    b.textContent = text;
    b.title = label;
    b.setAttribute('aria-label', label);
    b.style.cssText = CONTROL_CSS;
    // The focus goes to the bar, not the button, so that its keys work after a click.
    b.addEventListener('mousedown', (event) => {
      event.preventDefault();
      element.focus({ preventScroll: true });
    });
    b.addEventListener('click', action);
    element.appendChild(b);
    return b;
  };

  const startOptions = (at: number): ReplayStartOptions => ({ at, subInterval: subToggle?.checked ? sub : undefined, subBars: options.subBars });
  const pick = button('⌖ Pick', 'Pick the start bar', () => replay.pick(!replay.state.picking));
  // The visible range comes with the chart's `range` events. Before the first one (a bar
  // mounted after the data was shown, and not panned since) Start lets the user pick instead.
  const start = button('Start', 'Start at the middle of the visible bars', () => {
    if (range) replay.start(startOptions(Math.round((range.from + range.to) / 2)));
    else replay.pick();
  });
  const back = button('⏴', 'Step back', () => replay.back());
  const play = button('▶', 'Play', () => toggle());
  const forward = button('⏵', 'Step forward', () => replay.step());

  const speed = document.createElement('select');
  speed.title = 'Speed, bars per second';
  speed.setAttribute('aria-label', 'Speed');
  speed.style.cssText = CONTROL_CSS + ';border-color:var(--nxt-replay-border,#363a45);background:var(--nxt-replay-bg,#1e222d)';
  for (const value of speeds) {
    const option = document.createElement('option');
    option.value = String(value);
    option.textContent = `${value}×`;
    speed.appendChild(option);
  }
  speed.value = String(options.speed ?? (speeds.includes(1) ? 1 : speeds[0]));
  speed.addEventListener('change', () => {
    if (replay.state.mode === 'playing') replay.play({ speed: +speed.value });
  });
  element.appendChild(speed);

  let subToggle: HTMLInputElement | undefined;
  if (sub !== undefined) {
    const label = document.createElement('label');
    label.style.cssText = 'display:flex;align-items:center;gap:3px;padding:0 4px;cursor:pointer';
    subToggle = document.createElement('input');
    subToggle.type = 'checkbox';
    label.append(subToggle, `sub-bars ${typeof sub === 'string' ? sub : `${sub} ms`}`);
    subToggle.addEventListener('change', () => {
      const { mode, cursor } = replay.state;
      if (mode !== 'off' && cursor !== null) replay.start(startOptions(cursor));
    });
    element.appendChild(label);
  }

  const stop = button('■ Exit', 'Leave the replay', () => replay.stop());
  const time = document.createElement('span');
  time.style.cssText = 'padding:0 6px;font-variant-numeric:tabular-nums;opacity:.8;white-space:nowrap';
  element.appendChild(time);

  const toggle = (): void => {
    const { mode } = replay.state;
    if (mode === 'playing') replay.pause();
    else if (mode !== 'off') replay.play({ speed: +speed.value });
  };

  const accent = (b: HTMLButtonElement, on: boolean): void => {
    b.setAttribute('aria-pressed', String(on));
    b.style.borderColor = on ? 'var(--nxt-replay-accent,#2962ff)' : 'transparent';
    b.style.color = on ? 'var(--nxt-replay-accent,#2962ff)' : 'inherit';
  };
  const update = (state: ReplayState): void => {
    const on = state.mode !== 'off';
    accent(pick, state.picking);
    for (const b of [back, play, forward, stop]) {
      b.disabled = !on;
      b.style.opacity = on ? '1' : '.4';
    }
    play.textContent = state.mode === 'playing' ? '❚❚' : '▶';
    play.title = state.mode === 'playing' ? 'Pause' : 'Play';
    play.setAttribute('aria-label', play.title);
    accent(play, state.mode === 'playing');
    time.textContent = on && state.cursor !== null ? `${format(state.cursor)}${state.mode === 'ended' ? ' · end' : ''}` : '';
    // A replay the user picked has no sub-bars; with the toggle on, it starts again with them.
    if (subToggle?.checked && on && !state.subBars && state.cursor !== null && state.mode !== 'playing') replay.start(startOptions(state.cursor));
  };

  const keys = (event: KeyboardEvent): void => {
    if ((event.target as HTMLElement)?.tagName === 'SELECT' || event.altKey || event.ctrlKey || event.metaKey) return;
    const n = event.shiftKey ? 10 : 1;
    if (event.key === ' ') toggle();
    else if (event.key === 'ArrowRight') replay.step(n);
    else if (event.key === 'ArrowLeft') replay.back(n);
    else if (event.key === 'Escape') {
      if (replay.state.mode !== 'off') replay.stop();
      else replay.pick(false);
    } else return;
    event.preventDefault();
  };
  element.addEventListener('keydown', keys);

  const offs = [
    chart.on('replay', update),
    chart.on('range', (value) => {
      range = value;
    }),
  ];
  update(replay.state);
  container.appendChild(element);

  return {
    element,
    destroy() {
      for (const off of offs) off();
      element.removeEventListener('keydown', keys);
      element.remove();
    },
  };
}

# Add a replay bar

Put a row of replay controls under your chart: pick, start, play, step, speed, sub-bars and exit.

## Example

<!-- example: examples/guides/replay-bar.tsx -->
```tsx
import { createChart, type Bar } from '@nxai/tick';
import { mountReplayBar } from '@nxai/tick/replay';

declare const candles: Bar[];                                       // your history
declare function fiveMinute(from: number, to: number): Promise<Bar[]>; // your 5-minute bars

const chart = createChart(document.getElementById('chart')!);
chart.setData(candles, { interval: '1h' });
const bar = mountReplayBar(document.getElementById('replay-bar')!, chart, {
  subInterval: '5m',                                                // adds the sub-bars toggle
  subBars: (from, to) => fiveMinute(from, to),                      // no feed: you supply them
  speeds: [1, 5, 25],                                               // bars per second
});
// bar.destroy() removes the bar; the replay goes on.
```

The page mounts the bar in a `div` under the chart, with a sub-bars checkbox for 5-minute bars, and three speeds. `mountReplayBar` is a separate entry of the package, `@nxai/tick/replay`, so a page that does not use it does not load it.

## Result

A toolbar with these controls, left to right:

| Control | Does |
|---|---|
| **⌖ Pick** | Turns picking on or off ([Start a replay](start.md)). Lit while picking. |
| **Start** | Starts a replay at the middle of the visible bars, paused. |
| ⏴ | One step back. |
| ▶ / ❚❚ | Play at the chosen speed, or pause. |
| ⏵ | One step forward. |
| Speed menu | Bars per second. Changing it while playing applies at once; while paused it is used by the next play. |
| sub-bars checkbox | Only with `subInterval`. Starts again at the cursor with or without sub-bars. |
| **■ Exit** | Leaves the replay. |
| Time | The cursor, in UTC as `2026-01-05 21:00`, with ` · end` when the replay has ended. |

Back, play, forward and Exit are dimmed when there is no replay.

## Options

`mountReplayBar(container, chart, options?)` returns `{ element, destroy() }`.

| Option | Default | Meaning |
|---|---|---|
| `subInterval` | none | The sub-bar interval, `'5m'` or milliseconds. Without it, there is no checkbox. |
| `subBars` | none | Where sub-bars come from when the chart has no feed ([Form candles from a lower timeframe](sub-bar.md)). With a feed they come from it. |
| `speeds` | 0.5, 1, 2, 5, 10, 25, 100 | The choices of the speed menu, in steps per second. |
| `speed` | 1, or the first speed | The speed selected at first. |
| `formatTime(ms)` | UTC, `YYYY-MM-DD HH:mm` | How the cursor is written. |

`element` is the bar: a `div` with class `nxt-replay-bar`, `role="toolbar"` and `aria-label="Replay"`. `destroy()` removes it and its listeners; the replay itself goes on.

**Keyboard.** The bar takes focus when you click any of its buttons (or Tab to it). With it focused:

| Key | Does |
|---|---|
| Space | Play or pause |
| → / ← | One step forward or back; with Shift, ten |
| Escape | Leave the replay; with no replay on, turn picking off |

The keys are ignored while the speed menu has the focus, and with Alt, Ctrl or Cmd held.

**Start with the middle.** The bar learns the visible range from the chart's `range` events. Mount it **before** the chart shows data (before `setData`, or before the feed's first load) so that it gets the first one. If you mount it later and the user has not panned or zoomed yet, **Start** turns picking on instead of starting.

**Style.** It is plain DOM with inline styles that read these CSS variables. Set them on the bar or on any parent:

| Variable | Default | Used for |
|---|---|---|
| `--nxt-replay-bg` | `#1e222d` | Background |
| `--nxt-replay-fg` | `#d1d4dc` | Text and icons |
| `--nxt-replay-accent` | `#2962ff` | The lit Pick and Play buttons |
| `--nxt-replay-border` | `#363a45` | The border and the speed menu's border |
| `--nxt-replay-radius` | `4px` | Corners |
| `--nxt-replay-font` | `12px system-ui, sans-serif` | The font shorthand |

```css
.nxt-replay-bar { --nxt-replay-bg: #fff; --nxt-replay-fg: #131722; --nxt-replay-border: #e0e3eb; }
```

## By code and by pointer

The bar is a client of the public API, `chart.replay` and the `replay` and `range` events, so everything it does you can do yourself. Build your own controls if it does not fit.

## Events

None of its own. The chart's `replay` event reports what the buttons do.

## Pitfalls

- **Importing from `@nxai/tick`.** `mountReplayBar` is not in the main entry. Import it from `@nxai/tick/replay`.
- **Mounting after the data is shown.** Start picks until the user pans or zooms.
- **A bar with no focus.** Keys go to the bar only when it has the focus. A click on the page elsewhere takes it away.
- **Expecting speed menu changes to start a replay.** It only changes the speed of a replay that is playing.
- **Using `subInterval` with a chart that has a feed that lacks that interval.** The feed is asked for it; give `subBars` to avoid that.

## Related

- [Start a replay from a chosen bar](start.md)
- [Control a replay by code](control.md)
- [Form candles from a lower timeframe](sub-bar.md)
- [Switch themes](../20-chart/themes.md)

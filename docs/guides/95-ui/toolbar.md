# Add the drawing toolbar to your own page

`<nxt-toolbar>`: all 91 drawing tools in ten groups, favourites, magnet, keep-tool, lock, hide and remove-all, for a chart you made yourself.

## Example

<!-- example: examples/guides/toolbar.tsx -->
```tsx
import { createChart } from '@nxai/tick';
import { Session } from '@nxai/tick-ui'; // importing the package defines <nxt-toolbar> and <nxt-top-bar>

const bars = Array.from({ length: 500 }, (_, i) => {
  const c = 100 + 10 * Math.sin(i / 40);
  return { time: Date.UTC(2026, 0, 1) + i * 3_600_000, open: c - 1, high: c + 2, low: c - 2, close: c + 1, volume: 1000 };
});
const chart = createChart(document.getElementById('chart')!);
chart.setData(bars, { interval: '1h' });
const session = new Session(chart);       // what the elements share: the chart, the tool, favourites, magnet
const toolbar = document.createElement('nxt-toolbar');
toolbar.session = session;                // or: toolbar.chart = chart, and the element makes its own session
document.getElementById('side')!.append(toolbar);
session.setMagnet('weak');                // the magnet button shows it
session.on('change', (kind) => kind === 'tool' && console.log('tool', session.state().tool));
```

**This example is checked for API names only.** The checker confirms that `createChart` is an export of `@nxai/tick` and that `chart.setData` is a method of a chart; it does not check the `@nxai/tick-ui` import or the element. I ran the file in a scratch script (not part of the checker) against a stand-in DOM and a recording chart: it made the session, put the magnet on weak (`drawings.setMagnet` was called on the chart) and no error was thrown. It was not looked at in a browser.

The page needs `<div id="chart" style="height: 400px"></div>` and `<div id="side" style="height: 400px"></div>` beside it. Importing `@nxai/tick-ui` defines the elements `<nxt-toolbar>` and `<nxt-top-bar>`; a `Session` is what they share.

## Result

A column 46 pixels wide with one button for each of the ten groups, a separator, the favourites (when there are any), and the magnet, keep-tool, lock-all, hide-all and remove-all buttons. A press on a group's button arms the tool it shows; the small arrow beside it (shown on hover or focus) opens the group's menu. The magnet button shows that the magnet is on.

## Options

An element takes a session, or a chart:

| Property | Type | Meaning |
|---|---|---|
| `toolbar.session` | `Session` | What the element works on. Set it before or after the element is in the page; setting it again binds the element to the new session. |
| `toolbar.chart = chart` | `Chart` | Shortcut: the element makes its own session for that chart. Two elements given the same chart this way do **not** share state: make one `Session` and give it to both. |

`new Session(charts?, { theme?, root?, symbol?, interval? })`: one chart or a list. `root` is the element where dialogs are put (default the page's body). The symbol and interval of each chart are read from `chart.symbol()` and `chart.interval()`; `symbol` and `interval` give them for charts of static data, which have none. What the toolbar calls on a session:

| Call | Does |
|---|---|
| `session.setTool(tool)` | Arms a tool on the active chart (`chart.drawings.setTool`). `'cursor'` disarms. |
| `session.setMagnet('off' \| 'weak' \| 'strong')` | The magnet of all the session's charts. |
| `session.setKeepTool(boolean)` | Whether a tool stays armed after a drawing. |
| `session.lockAll(boolean)`, `hideAll(boolean)` | Lock or hide every drawing on every chart (new drawings follow while it is on). |
| `session.removeAll()` | Removes every drawing. |
| `session.toggleFavourite(tool)` and `session.favourites` | The favourite tools, shown in their own row. Saved in `localStorage` as `nxt-ui-favourites`. |
| `session.undo()`, `redo()` | Undo and redo on the active chart. |
| `session.state()` | What the chrome knows of the active chart: `tool`, `selection`, `drawings`, `indicators`, `symbol`, `interval`, `type`. |
| `session.on('change', (kind) => …)` | Called after each change. `kind` is one of `'drawings'`, `'selection'`, `'tool'`, `'indicators'`, `'symbol'`, `'interval'`, `'type'`, `'toggles'`, `'charts'`. |

**The groups**, in order, with the number of tools: Cursors 5, Lines 10, Channels 4, Pitchforks 5, Gann and Fibonacci 14, Patterns 6, Elliott waves and cycles 8, Shapes 12, Text and notes 16, Measure and forecast 11. They add up to the 91 tools of the core. The lists are exported as `TOOL_GROUPS`; `toolLabel(tool)` gives a tool's name in the current language with its shortcut, as in `Trend line (Alt+T)`.

**How it behaves.**

- A group's button shows the tool you last used from that group, and arms it on press. A second press on the armed tool disarms it (the cursor returns).
- The group menu lists the tools with their shortcut and a star; the star adds the tool to the favourites row.
- With the keep-tool button on, a tool stays armed after a drawing (`chart.drawings.setTool(tool, { stay: true })`).
- The toolbar follows the chart, not the other way: if code arms a tool or Escape disarms it, the buttons change (they listen to the chart's `tool` event).
- Buttons are reachable with the keyboard: arrows move between them, Home and End jump, and ArrowRight (ArrowLeft in a right-to-left screen) opens the menu of a group ([Use the keyboard](keyboard.md)).
- The toolbar is `display: block`, 46 pixels wide and as high as its container, and scrolls when the container is shorter than the buttons.

## Events

The toolbar fires none. Listen to the chart (`on('tool')`, `on('drawing:created')`…) or to the session (`on('change')`).

## Pitfalls

- **A container with no height.** The column has no height of its own; put it in a box that has one.
- **Two elements, two sessions.** `toolbar.chart = chart` on a toolbar and a top bar gives each its own session; the tool armed from one does not show in the other. Make one `Session` and set `session` on both.
- **Several charts.** The toolbar arms the tool on the session's **active** chart: the one last pressed or focused when you use `mountLayout`, or the first one you gave the session. `session.setActive(chart)` changes it.
- **Import order.** The elements are defined by importing `@nxai/tick-ui` (or `@nxai/tick-ui/toolbar`). `document.createElement('nxt-toolbar')` before that gives an unknown element that does nothing.
- **Favourites are per browser.** They live in `localStorage`, shared by all terminals on the page.

## Related

- [Add the top bar to your own page](top-bar.md)
- [Show the whole terminal in one call](terminal.md)
- [Use the keyboard](keyboard.md)
- [Let the user pick a tool and draw](../40-drawings/draw-by-pointer.md)

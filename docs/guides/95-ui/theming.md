# Change the colors of the chrome

Restyle the top bar, toolbar, menus and dialogs with CSS custom properties, and switch the chrome and the charts between dark and light.

## Example

<!-- example: examples/guides/theming.tsx -->
```tsx
import { mountTerminal } from '@nxai/tick-ui';

const bars = Array.from({ length: 500 }, (_, i) => {
  const c = 100 + 10 * Math.sin(i / 40);
  return { time: Date.UTC(2026, 0, 1) + i * 3_600_000, open: c - 1, high: c + 2, low: c - 2, close: c + 1, volume: 1000 };
});
const app = document.getElementById('app')!;
// The chrome reads CSS custom properties; set them on the container or on :root.
app.style.setProperty('--nxt-ui-accent', '#f59e0b');
app.style.setProperty('--nxt-ui-accent-soft', 'rgba(245, 158, 11, 0.16)');
app.style.setProperty('--nxt-ui-radius', '2px');
const terminal = mountTerminal(app, { data: bars, theme: 'dark' });
terminal.session.setTheme('light');                    // the chrome and every chart
terminal.charts[0].setStyle({ up: '#f59e0b', down: '#6366f1' }); // the candles are the chart's, not the chrome's
```

**This example is checked for API names only.** The checker does not look at the `@nxai/tick-ui` import. I ran the file in a scratch script (not part of the checker) against a stand-in DOM and a recording chart: the three properties were set on the container, `setTheme('light')` was passed to the chart, and `setStyle` got the two candle colors. Colors were not looked at in a browser.

## Result

The terminal opens dark, with an amber accent (the armed tool, the focus ring, the pressed buttons, the active layout border) and square corners. Then `setTheme('light')` makes the chrome and the chart light, and the chart's candles are amber and indigo.

## The custom properties

Set them on the container of the terminal (or on `:root` for everything on the page). Dialogs are placed in the terminal's element, so they follow; outside a terminal, set them on `:root`.

| Property | Dark default | Light default | Colors |
|---|---|---|---|
| `--nxt-ui-bg` | `#0f131a` | `#fbfcfd` | The base: the toolbar and the top bar's background. |
| `--nxt-ui-panel` | `#141a24` | `#f6f7f9` | Panels: the object tree, the properties bar. |
| `--nxt-ui-raise` | `#1a212d` | `#ffffff` | Raised things: menus, dialogs, fields. |
| `--nxt-ui-border` | `#252d3b` | `#e0e4eb` | Lines between parts. |
| `--nxt-ui-fg` | `#d5dce6` | `#1b2230` | Text. |
| `--nxt-ui-muted` | `#8a95a8` | `#687287` | Secondary text and icons. |
| `--nxt-ui-hover` | `#202836` | `#edf0f5` | A button under the pointer. |
| `--nxt-ui-accent` | `#3d7cf5` | `#2563eb` | The armed tool, focus rings, primary buttons. |
| `--nxt-ui-accent-fg` | `#ffffff` | `#ffffff` | Text on the accent. |
| `--nxt-ui-accent-soft` | `rgba(61, 124, 245, 0.16)` | `rgba(37, 99, 235, 0.12)` | The pressed state of a button. |
| `--nxt-ui-danger` | `#f05252` | `#f05252` | Remove buttons, errors. |
| `--nxt-ui-shadow` | `0 8px 28px rgba(0,0,0,.45)` | `0 8px 28px rgba(20,30,50,.18)` | Menus and dialogs. |
| `--nxt-ui-radius` | `6px` | `6px` | Corners. |
| `--nxt-ui-font` | `13px/1.35 system-ui, …` | same | The font shorthand of the chrome. |

## Dark and light

`terminal.session.setTheme('light' | 'dark')` changes the theme of the chrome (the `theme` attribute of the elements) **and** of every chart (`chart.setTheme`), and keeps the colors the user chose in the settings dialog. `mountTerminal({ theme })` sets the start. The session emits `theme`.

Without your own properties, each theme uses its table column. **A property you set wins in both themes**: `--nxt-ui-bg: #000` stays black after `setTheme('light')`. To have your own look in each theme, set the properties from the `theme` event, or with a selector on the `theme` attribute of the terminal's element:

```css
.nxt-terminal[theme='light'] { --nxt-ui-accent: #d97706; }
```

## The chart is the chart's

The properties style the chrome only. The candles, grid, background and text of the chart come from `chart.setStyle` ([Switch themes](../20-chart/themes.md)); the example sets the up and down colors. The settings dialog's color section calls `setStyle` as well, so what a user picks there overrides your choice for that session.

## Events

`session.on('theme', (theme) => …)`.

## Pitfalls

- **Contrast.** Check your accent against `--nxt-ui-accent-fg`: white text on a light amber is hard to read. Set `--nxt-ui-accent-fg` too.
- **A value with spaces in `--nxt-ui-font`.** It is the whole `font` shorthand (size, line height, family). Setting only a family name gives an invalid font and the browser falls back.
- **Setting the properties after the terminal was mounted.** They are CSS custom properties, so they apply at once.
- **Expecting a CSS file.** There is none to import; the styles are inside the elements. Override with the properties above, not with selectors into the elements: their inside is not part of the interface and changes.
- **Dialogs on another root.** If you set `session.root` elsewhere, set the properties there too.

## Related

- [Switch themes](../20-chart/themes.md)
- [Show the whole terminal in one call](terminal.md)
- [Add, change and remove indicators with the dialog](dialogs.md)
- [Show the chrome in another language](locales.md)

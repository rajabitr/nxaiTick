# Add, change and remove indicators with the dialog

Open the indicator dialog and the settings dialog from your own buttons, and know what the drawing properties bar and the object tree do.

## Example

<!-- example: examples/guides/dialogs.tsx -->
```tsx
import { createChart } from '@nxai/tick';
import { Session, openIndicatorDialog, openSettingsDialog } from '@nxai/tick-ui';

const bars = Array.from({ length: 500 }, (_, i) => {
  const c = 100 + 10 * Math.sin(i / 40);
  return { time: Date.UTC(2026, 0, 1) + i * 3_600_000, open: c - 1, high: c + 2, low: c - 2, close: c + 1, volume: 1000 };
});
const chart = createChart(document.getElementById('chart')!);
chart.setData(bars, { interval: '1h' });
const session = new Session(chart);       // dialogs go in the page's body unless session.root is set
document.getElementById('add')!.onclick = () => openIndicatorDialog(session);
document.getElementById('settings')!.onclick = () => openSettingsDialog(session);
const first = () => session.state().indicators[0];   // the first indicator the dialog added
document.getElementById('edit')!.onclick = () => first() && openIndicatorDialog(session, first());
```

**This example is checked for API names only.** The checker confirms that `createChart` is an export of `@nxai/tick` and that `chart.setData` is a method of a chart; it does not check the `@nxai/tick-ui` import. I ran the file in a scratch script (not part of the checker) against a stand-in DOM and a recording chart: it made the session and bound the three buttons without error. The dialogs were opened and used in the package's own tests (`packages/tick-ui/test/panels.test.mjs`), with the same stand-ins; not looked at in a browser for this guide.

The page needs three buttons with the ids `add`, `settings` and `edit`, and `<div id="chart" style="height: 400px"></div>`.

## Result

**Add** opens the indicator dialog over the page. Choose an indicator and it is on the chart at once with its default parameters; the dialog stays open and says `SMA 20 close added`. **Settings** opens the settings dialog. **Edit** opens the dialog at the settings of the first indicator the dialog added (it does nothing before there is one).

## The indicator dialog

`openIndicatorDialog(session, entry?)` returns a promise of the dialog. Without `entry` it opens the list; with an `IndicatorEntry` (what `session.state().indicators` holds, or what `session.addIndicator(name)` returns) it opens that indicator's settings.

- **The list.** A search field, categories (All, Moving averages, Trend, Bands and channels, Oscillators, Volatility, Volume, Levels, and Custom when there are custom indicators) and **On the chart**. Searching looks through every indicator, whatever the category. A press on an indicator adds it with its default parameters; a badge counts how many of it are on the chart. All the built-in indicators of the core are in the list, with the English or Persian name of the dialog's language.
- **On the chart.** The indicators the dialog added, each with a gear (open its settings) and a bin (remove it). Indicators you add by code, with `chart.addIndicator`, are not listed here: the session does not know them.
- **The settings of one indicator.** *Inputs*: a number field for each parameter and a menu for a choice such as the source. *Style*: for each plot a color, a width, a line style and a visible check box. *Pane*: over the price, in a new pane, or in the pane of another indicator on the chart. **Apply** sends the changes you made (only those) to the chart; **OK** applies and goes back to the list (or closes, when the dialog was opened for one indicator); **Remove** removes the indicator and its pane.
- **Custom indicators.** An indicator written with `registerIndicator` ([Write a custom indicator in JavaScript](../30-indicators/custom-js.md)) is listed under *Custom* when you name it in `customIndicators: [{ name, title? }]` of `mountTerminal`, or in `session.customIndicators`. Its parameters come from its definition.

## The settings dialog

`openSettingsDialog(session)` returns a promise of the dialog. It changes the chart and remembers what it set in `session.settings`, so charts added later get the same. Sections:

| Section | Setting | Calls |
|---|---|---|
| Appearance | Theme: dark or light | `session.setTheme(theme)` |
| | Colors: up, down, background, grid, text, and a Reset | `chart.setStyle(colors)` |
| Scales and time | Time zone: UTC, local, and nine named zones (Asia/Tehran, Asia/Dubai, Europe/London, Europe/Berlin, America/New_York, America/Chicago, Asia/Tokyo, Asia/Hong_Kong, Australia/Sydney) | `chart.setTimeZone` |
| | Price precision: auto, or 0, 1, 2, 3, 4, 5, 6 or 8 decimals | `chart.setPrecision` |
| | Calendar: Gregorian or Solar Hijri (Jalali) | `chart.setCalendar` |
| | Price axis: right or left | `chart.setPriceAxisSide` |
| | Crosshair: free, snap to price, hidden | `chart.setCrosshairMode` |
| Language | English or Persian; **Persian digits** (enabled with Persian) | `setLocale` |

A setting the chart has no method for is shown disabled with `This chart version does not offer this option`. With `@nxai/tick` 1.0 every row is enabled: the crosshair row calls `chart.setCrosshairMode`. The language list has only English and Persian: a locale you added with `registerLocale` is not in it (switch to it by code, [Show the chrome in another language](locales.md)). The time-zone list is fixed; for another zone call `chart.setTimeZone` yourself.

## Behavior shared by the dialogs

A dialog is a modal element (`<nxt-dialog>`): it takes the focus when it opens, keeps Tab and Shift+Tab inside it, closes on Escape, on the close button and on a press outside it, and gives the focus back to where it was. Keys typed in it do not reach the chart's shortcuts. It is put in `session.root` (the terminal's element in a terminal) or, if that is not set, in the page's body. `dialog.onClose` is called when it closes. After a change of language it is built again in place.

## The drawing properties bar and the object tree

`mountTerminal` also shows two panels. They are elements you can use on your own page: `<nxt-drawing-props>` (import `@nxai/tick-ui/drawing-props`) and `<nxt-object-tree>` (import `@nxai/tick-ui/object-tree`), each with a `session`.

- **`<nxt-drawing-props>`** floats over the chart while a drawing is selected: colors (line, text, fill), width, line style, text, font size, extensions to the left and right, labels, the levels of the Fibonacci tools, lock, clone and delete. Only the properties that drawing has are shown. It needs `el.cellOf = (chart) => the chart's element` to place itself; the terminal sets it.
- **`<nxt-object-tree>`** lists the drawings and indicators of the active chart, each with show or hide, lock and remove. A press on a drawing selects it; on an indicator it opens its settings. Its close button fires `nxt-close`.

## Events

`dialog.onClose`. The session emits `change` when a dialog adds, edits or removes an indicator (`kind: 'indicators'`) and `theme` when the theme changes; a chart's `on('indicator:added')` and `on('indicator:removed')` fire too.

## Pitfalls

- **Expecting indicators added by code to be in "On the chart".** Only indicators added through the session (`session.addIndicator`, the dialog) are. To manage your own in the dialog, add them with `session.addIndicator(name, params)`.
- **Several charts.** The dialog adds to the session's **active** chart. If your page has several, make the right one active first (`session.setActive(chart)`).
- **A dialog behind your own overlay.** It sits at `z-index` 1000 in the body or in the terminal's element; a page overlay with a higher index covers it.
- **Dialogs and the theme.** A dialog follows its session's theme and the CSS custom properties of where it is put. Outside a terminal, set the properties on `:root` ([Change the colors of the chrome](theming.md)).
- **Reading `session.settings` as the chart's state.** It is what the dialog set. A chart the user changed with the pointer (a time zone set by code) does not update it.

## Related

- [Show the whole terminal in one call](terminal.md)
- [Add the top bar to your own page](top-bar.md)
- [Show the chrome in another language](locales.md)
- [Add an indicator](../30-indicators/add-indicator.md)
- [Change the colors of the chrome](theming.md)

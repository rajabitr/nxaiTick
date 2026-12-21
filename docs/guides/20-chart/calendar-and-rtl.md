# Show Persian dates, a left price axis and a Persian right-to-left screen

Put Jalali (Solar Hijri) dates on the time axis, the price axis on the left, and, with `@nxai/tick-ui`, the whole chrome in Persian, right to left.

## Example

<!-- example: examples/guides/calendar-and-rtl.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const chart = createChart(document.getElementById('chart'), { calendar: 'jalali', priceAxis: 'left', precision: 2 });
  chart.setData(bars(Date.UTC(2026, 0, 10), 3_600_000, 400), { interval: '1h' });
  chart.setTimeZone('Asia/Tehran');                                   // the zone of the dates
  // The same three settings can change later: chart.setCalendar('gregorian'), setPriceAxisSide('right'), setPrecision('auto')
</script>
```

Three options of `createChart`, and a time zone. Each has a method that changes it later: `setCalendar`, `setPriceAxisSide` and `setPrecision`.

## Result

A chart whose time axis shows Jalali days and months, and whose price axis is on the left with two decimals. For the same hourly bars (4 to 10 January 2026), the Gregorian time axis labels days `4` to `10` and the Jalali one `14` to `20` (Dey 1404). The crosshair label for the bar at 15:00 UTC on 30 December 2025 reads `1404-10-09 18:30` in the zone `Asia/Tehran` (UTC+3:30; it would read `15:00` in UTC). The digits are Latin: the chart paints `1404`, not `۱۴۰۴`.

## Options

| Option or call | Values | Default | What it changes |
|---|---|---|---|
| `calendar` / `chart.setCalendar(c)` | `'gregorian'`, `'jalali'` | `'gregorian'` | The dates of the time axis, the crosshair's time label and the readout. Prices and the data do not change. Anything else throws: `nxaiTick: calendar "hijri" is not one of gregorian, jalali`. |
| `priceAxis` / `chart.setPriceAxisSide(s)` | `'right'`, `'left'` | `'right'` | Which side the price axis (and the last-price label) is on. Anything else throws. |
| `precision` / `chart.setPrecision(n)` | 0 to 12, `'auto'` | `'auto'` | Decimals of prices ([Set the visible range](visible-range.md)). |
| `timeZone` / `chart.setTimeZone(name)` | `'UTC'`, `'local'`, an IANA name | the feed's, else `'UTC'` | The zone in which dates are read. A Jalali date is the date in this zone. |

All three view settings are stored in a layout (`calendar`, `priceAxis`, `precision`), and each fires the `layout` event ([Save and load a layout](layouts-save-load.md)). In React they are props of `<NxaiChart>` with the same names.

**What the calendar changes and what not.** Months and days follow the Jalali calendar, with the year of 1404 for early 2026. Time of day, the grid and the bars do not move. The chart does not translate month names or write Persian digits: its axis labels are numbers, and the crosshair label is written `year-month-day hour:minute` with Latin digits. For Persian digits use the chrome of `@nxai/tick-ui` (below), or draw your own readout from the `crosshair` event.

## The Persian screen with `@nxai/tick-ui`

<!-- example: examples/guides/calendar-rtl-ui.tsx -->
```tsx
import { mountTerminal } from '@nxai/tick-ui';

const bars = Array.from({ length: 500 }, (_, i) => {
  const open = 100 + 10 * Math.sin(i / 40), close = open + 3 * Math.sin(i * 1.7);
  return { time: Date.UTC(2026, 0, 1) + i * 3_600_000, open, high: Math.max(open, close) + 1, low: Math.min(open, close) - 1, close, volume: 1000 };
});

mountTerminal(document.getElementById('app')!, {
  data: bars,
  locale: 'fa',               // Persian texts, and the chrome laid out right to left
  digits: 'native',           // ۰۱۲۳۴۵۶۷۸۹ in the chrome
  calendar: 'jalali',         // the chart's dates are not set by the locale: say so
  priceAxis: 'left',          // so is the side of the price axis
  timeZone: 'Asia/Tehran',
});
```

**This example is checked for API names only.** The checker confirms that the imports exist; it does not run `@nxai/tick-ui`. The same calls were run against a stand-in DOM and a stand-in chart in a scratch script (not part of the checker): the terminal passed `calendar: 'jalali'`, `priceAxis: 'left'` and `timeZone: 'Asia/Tehran'` to its chart, set `dir="rtl"` on itself, the top bar and the toolbar, and showed the interval `1h` as `۱ ساعت`. It was not looked at in a browser for this guide.

- `locale: 'fa'` loads the Persian messages (all 231 English keys are translated), and sets `dir="rtl"` on the terminal and on every element. The elements use logical CSS properties (start and end, not left and right), so the toolbar, the top bar, the dialogs and the menus mirror.
- `digits: 'native'` writes the numbers of the chrome (the interval button reads `۱ ساعت` for `1h`; counts and indicator parameters too) with `۰۱۲۳۴۵۶۷۸۹`. `'latin'` keeps `0123456789`. Without `digits` the numbers stay Latin, unless an earlier call chose native digits.
- The locale does not change the chart: `calendar`, `priceAxis` and `timeZone` are separate options, because a Persian screen can show Gregorian dates and a left-to-right one Jalali dates. The settings dialog of the chrome has selects for the calendar and the axis side, a time zone, a precision, a language, and a **Persian digits** check box that is enabled when the language is Persian.
- The chart keeps its own direction, left to right, inside the right-to-left page: a canvas takes the direction of its element, and a number such as `-595.50 (-1.26%)` would be rearranged. The terminal puts each chart in a left-to-right holder.
- The language can change at any time, for all terminals on the page: `terminal.setLocale('fa', { digits: 'native' })` or `setLocale('fa')` ([Show the chrome in another language](../95-ui/locales.md)).

## Events

None of its own. A change of calendar, axis side or precision fires `layout`.

## Pitfalls

- **Expecting `locale: 'fa'` to give Jalali dates and a left axis.** It does not. Pass `calendar` and `priceAxis` too, or let the user choose in the settings dialog.
- **Expecting Persian digits on the chart.** The axis and crosshair labels use Latin digits. Only the chrome writes Persian digits.
- **The zone.** A Jalali date near midnight depends on the time zone: the bar at `2025-12-30T20:30Z` is labelled `1404-10-09 20:30` in UTC and `1404-10-10 00:00` in `Asia/Tehran` (UTC+3:30): another day. Set `timeZone` to the zone your users live in.
- **A right-to-left page around a bare chart.** `dir="rtl"` on a page does not move the chart's axis. Set `priceAxis: 'left'` yourself.

## Related

- [Show the chrome in another language](../95-ui/locales.md)
- [Show the whole terminal in one call](../95-ui/terminal.md)
- [Set the visible range, the crosshair and the price range from code](visible-range.md)
- [Switch themes](themes.md)
- [Save and load a layout](layouts-save-load.md)

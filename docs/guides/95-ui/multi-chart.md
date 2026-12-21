# Show several charts in a grid

`mountLayout()` puts one to eight charts in a grid and links their crosshair, time, symbol and interval.

## Example

<!-- example: examples/guides/multi-chart.tsx -->
```tsx
import { binance } from '@nxai/tick/feeds/binance';
import { mountLayout } from '@nxai/tick-ui';

const layout = mountLayout(document.getElementById('grid')!, {
  feed: binance(),
  interval: '1h',
  layout: '2h',
  link: { crosshair: true, time: true, interval: true, symbol: false },
  charts: [{ symbol: 'BTCUSDT' }, { symbol: 'ETHUSDT' }],   // options of the chart at each index
});

layout.setLayout('4');                                 // a 2 × 2 grid: the two new charts copy the active one
layout.setLink({ time: false });                       // stop following each other's times
layout.screenshot({ scale: 1 }).then((blob) => console.log('one picture of', layout.charts.length, 'charts,', blob.size, 'bytes'));
layout.session.setActive(layout.charts[1]);            // what the top bar and the toolbar act on
```

**This example is checked for API names only.** The checker does not look at the `@nxai/tick-ui` import. I ran the file in a scratch script (not part of the checker) against a stand-in DOM and a recording chart: it made two charts for `BTCUSDT` and `ETHUSDT`, went to four, changed the links and made the second chart active. In that script `layout.screenshot` threw, because the stand-in DOM has no 2D canvas to draw on; that is a limit of the stand-in, and in a browser the call needs no more than the charts themselves. It needs network access to Binance for live data.

The page needs `<div id="grid" style="height: 600px"></div>`.

## Result

Two charts side by side, one for each symbol, one hour per candle. Moving the pointer over one chart shows a crosshair at the same time in the other; panning or zooming one does the same to the other. The chart pressed last has a thin accent border: it is the **active** chart, the one the top bar and toolbar of the same session work on. `setLayout('4')` makes it a 2 × 2 grid; the two new charts are added at the end.

## Options

`mountLayout(container, options?)`; `options` is every option of `createChart` (shared by all charts), and:

| Option | Type | Default | Meaning |
|---|---|---|---|
| `layout` | `'1'`, `'2h'`, `'2v'`, `'3'`, `'4'`, `'6'`, `'8'` | `'1'` | The grid. `'2h'` is two side by side, `'2v'` two stacked, `'3'` one tall chart and two small, `'4'` is 2 × 2, `'6'` is 3 × 2, `'8'` is 4 × 2. |
| `link` | `{ crosshair?, symbol?, interval?, time? }` | all `true` | What the charts share. |
| `charts` | `Partial<ChartOptions>[]` | none | Options of the chart at each index, over the shared ones: usually another `symbol`. |
| `data` | bars | none | Bars for every chart when there is no feed. |
| `session` | `Session` | made for you | Give your own to share it with a top bar and a toolbar ([Add the top bar to your own page](top-bar.md)). |
| `createChart` | function | `createChart` of `@nxai/tick` | Makes the charts. |

The `Layout` it returns:

| Member | Meaning |
|---|---|
| `element`, `name`, `charts`, `link`, `session` | The grid's element, the current layout name, the charts in grid order, the current links, the session. |
| `setLayout(name)` | Changes the grid. Charts are added or destroyed **at the end**; the ones that stay keep their data, drawings and indicators. |
| `setLink(partial)` | Changes the links. `setLink({ time: false })` leaves the other three as they were. |
| `screenshot({ scale? })` | One PNG with every chart in its place. Default scale 1. |
| `destroy()` | Destroys the charts and removes the grid. |

**What a link does.**

| Link | Effect |
|---|---|
| `crosshair` | The crosshair of the chart under the pointer is shown at the same time in the others. It is by time, so charts of different symbols line up by date. |
| `time` | Panning or zooming one chart sets the same visible time range on the others (`setVisibleRange`, [Set and read the visible range](../20-chart/visible-range.md)). |
| `symbol` | The symbol chosen in the top bar is set on all charts; unlinked, on the active chart only. |
| `interval` | The same for the interval. |

## Events

None of the layout's own. Listen to each chart, and to the session (`layout.session.on('active', …)` when the active chart changes).

## Pitfalls

- **A container with no height.** Cells fill the container. Give it a height.
- **Two charts linked by `time` and different intervals.** The ranges are in time, so they line up; but each chart draws as many candles as fit, and the daily chart of a symbol shows fewer bars than the hourly one in the same range. This is expected.
- **A link and the symbol option.** With `symbol: true` (the default) a symbol chosen in the top bar overrides the `charts[i].symbol` you gave, on every chart. To keep a different symbol on each chart, set `symbol: false`, as the example does.
- **The crosshair of a chart that is not under the pointer.** It follows a time. If that time is outside the other chart's view, the crosshair is not shown there (`setCrosshair` ignores it, [Set and read the visible range](../20-chart/visible-range.md)).
- **`setLayout` to fewer charts.** The charts at the end are destroyed with their drawings. Save what you need first ([Save and load a layout](../20-chart/layouts-save-load.md)); that guide covers one chart, so call it for each.
- **Worker mode with eight charts.** Each chart starts its own worker. Eight is fine on a desktop; measure on the devices that matter ([Run the chart in a worker and take a screenshot](../20-chart/worker-and-performance.md)).
- **A screenshot needs the charts to be painted.** Wait for the data first.

## Related

- [Show the whole terminal in one call](terminal.md)
- [Add the top bar to your own page](top-bar.md)
- [Set and read the visible range](../20-chart/visible-range.md)
- [Run the chart in a worker and take a screenshot](../20-chart/worker-and-performance.md)

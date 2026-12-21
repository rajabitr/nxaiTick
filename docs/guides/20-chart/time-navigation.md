# Pan, zoom and fit

Move around the series with the pointer, and return to the whole series with `fit()`.

## Example

<!-- example: examples/guides/time-navigation.html -->
```html
<button id="fit">Fit</button>
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  const chart = createChart(document.getElementById('chart'));
  chart.setData(Array.from({ length: 2000 }, (_, i) => {
    const open = 100 + 10 * Math.sin(i / 50), close = open + 2 * Math.sin(i * 1.7);
    return { time: Date.UTC(2026, 0, 1) + i * 60_000, open, high: Math.max(open, close) + 1, low: Math.min(open, close) - 1, close };
  }));
  document.getElementById('fit').addEventListener('click', () => chart.fit());
</script>
```

Drag the chart, scroll the wheel over it, then press **Fit**.

## Result

2,000 candles, of which the last 150 or so are shown at first. After you pan or zoom, the **Fit** button shows all 2,000 bars (about one column per pixel, since there are more bars than pixels) and sets the price scale to automatic.

## By code and by pointer

| Task | Pointer | Code |
|---|---|---|
| Pan in time | Drag in the plot. | None. |
| Zoom in time | Wheel over the plot (scroll up zooms in). The bar under the pointer stays where it is. | None. |
| Pan sideways with the wheel | Shift + wheel, or a horizontal wheel or trackpad swipe. | None. |
| Zoom with a trackpad pinch | Pinch on a trackpad (the browser sends it as wheel with Control). | None. |
| Zoom on a touch screen | Two fingers: spread to zoom in; moving both moves the chart. One finger pans. | None. |
| Scale the prices | Drag the price axis (the strip on the right): up stretches, down squeezes. The price scale is then manual, and a drag in the plot also moves the prices up and down. | None. |
| Squeeze or stretch the bars | Drag the time axis (the strip at the bottom): left stretches the bars, right squeezes. The right edge stays where it is. | None. |
| Show the whole series, price scale back to automatic | Double click in the plot. | `chart.fit()` |
| Price scale back to automatic only | Double click on the price axis. | `chart.scale('right').setAuto()` |
| Go to a date, or show a range of time | Not available. | `chart.setVisibleRange({ from, to })` |

Limits: the bars are at most 200 pixels apart and at least 1/50 of a pixel apart. Scrolling stops when the newest or oldest bar reaches the edge of the plot. Zooming at a limit does nothing, and the chart paints no frame.

A double click on the time axis or the corner does nothing. A drag that starts on an axis stays on that axis until you let go, even if the pointer moves into the plot. Only the primary button starts a drag.

To go to a date or show a given span of time, call `chart.setVisibleRange({ from, to })`; read the current span with `chart.visibleRange()`. [Set the visible range, the crosshair and the price range from code](visible-range.md) has both, with the price scale's `setRange` and `setAuto`. `fit()` and `setData` also change what is shown.

## Options

`chart.fit()` takes no arguments. It shows the whole series and returns the price scale to automatic. If the view has not been touched by the user, it is also refitted when the chart is resized.

New data (`setData`) is shown with the last 150 bars or so in view and a margin of about 4.5 bars on the right. It is not fitted.

## Events

`chart.on('range', handler)` calls `handler({ from, to, firstIndex, lastIndex })` when the visible range changes: `from` and `to` are the times (milliseconds) of the first and last visible bars, and the indexes are their positions in the series. It fires after the user pans or zooms, after `fit()` and when new data changes what is visible. It returns a function that removes the handler.

```js
const stop = chart.on('range', ({ from, to }) => console.log(new Date(from), new Date(to)));
```

When the visible range comes close to the oldest bar, a chart with a feed loads older history by itself ([Load older history as the user scrolls](../10-data/history-paging.md)). A chart-events guide (`20-chart/events.md`) is planned, with no milestone assigned.

## Pitfalls

- The chart takes the wheel: it calls `preventDefault()`, so the page does not scroll while the pointer is over the chart. Leave room beside the chart for people to scroll the page.
- Touch gestures belong to the chart as well (`touch-action: none`). A full-screen chart on a phone cannot be scrolled past.
- On a touch screen there is no crosshair. See [Read values under the crosshair](crosshair.md).
- Fit shows every bar. With 100,000 bars that is a column of pixels per bar or less; zoom in to read candles.

## Related

- [Read values under the crosshair](crosshair.md)
- [Show candles from an array](../00-start/static-data.md)
- [Chart, pane, series, scale, drawing: the five words to know](../00-start/concepts.md)

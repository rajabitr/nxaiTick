# Chart, pane, series, scale, drawing: the five words to know

The five words the rest of the guides use, and which of them exist today.

## Example

<!-- example: examples/guides/first-chart.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  const chart = createChart(document.getElementById('chart'));
  const bars = Array.from({ length: 300 }, (_, i) => {
    const open = 100 + 10 * Math.sin(i / 20), close = open + 3 * Math.sin(i * 1.7);
    return { time: Date.UTC(2026, 0, 1) + i * 60_000, open, high: Math.max(open, close) + 1, low: Math.min(open, close) - 1, close };
  });
  chart.setData(bars, { interval: '1m' });
</script>
```

This is the chart from [Mount a chart in a plain HTML page](first-chart-html.md). Use it to find each word below.

## Result

One chart containing one series of candles, with a price scale on the right and a time scale at the bottom.

## The five words

| Word | What it is | Today |
|---|---|---|
| **Chart** | The thing `createChart` returns at once: the canvases in your container, the data, and the view. You call `setData`, `setTheme`, `fit`, `redraw` and `destroy` on it, and, with a feed, `setSymbol`, `setInterval`, `setTimeZone` and `setFeed`. | Exists. |
| **Series** | An ordered list of bars: time, open, high, low, close, volume. `setData` replaces it. | Exists. A chart has exactly one main series, drawn as candles with volume by default or as another type ([Change the chart type](../20-chart/chart-types.md)). It comes from `setData` or from a data feed. |
| **Scale** | The map from data to pixels. The time scale (bars to x) and the price scale (prices to y). The user changes them by dragging and zooming; `fit()` returns both to automatic. | Exists. The price scale is automatic until the user drags it. |
| **Pane** | A horizontal band of the chart with its own price scales. The candles are in the main pane; an RSI or an ATR gets a pane of its own. | Exists. `addPane`, `removePane`, `setPaneWeights` ([Add, resize and remove panes](../20-chart/panes.md)). |
| **Drawing** | A shape the user or your code puts on the chart: a trend line, a Fibonacci retracement, a note. It is anchored to time and price. | Exists. `chart.drawings` makes them by code and arms tools for the user ([How drawings work](../40-drawings/overview.md)). There are 86 drawing tools, one guide each. Strategy signals, alerts and pattern detection are built on drawings: see [Draw strategy signals from a points payload](../50-signals/overlay.md). |
| **Replay** | Playing the chart's history back from a bar, as if it arrived live. The bars after the cursor are hidden. | Exists. `chart.replay` starts, plays, steps and seeks; sub-bars form candles from a lower timeframe ([Start a replay from a chosen bar](../60-replay/start.md)). |

Trading is outside the five words. The chart only draws what a broker holds, as **order lines**, **position lines** and **trades** (`chart.trading`, [Show and drag order and position lines](../70-trading/order-lines.md)), and reports what the user does with them; it never changes an order and keeps no account. The accounts live in a second module, the **simulator** (`@nxai/tick/sim`, its own WebAssembly file): a paper broker you trade by code ([Trade on a simulated account](../70-trading/paper-broker.md)) and a backtester that runs a strategy over bars and gives a report ([Run a backtest in ten lines](../80-backtest/first-backtest.md)). The same simulator code runs in the page and in the `nxt` command line ([Run backtests from the command line](../80-backtest/cli.md)).

Indicators are computed from the main series and shown over the candles or in a pane ([Add, configure and remove an indicator](../30-indicators/add-indicator.md)). The price scale can be linear, log, percent or indexed ([Use linear, log, percent and indexed scales](../20-chart/price-scales.md)).

## Options

None. These are ideas, not settings.

## Events

None yet.

## Pitfalls

- "Scale" means two things here: the time scale and the price scale. A guide says which when it matters.
- Do not look for `addSeries` or `createDrawing`. They do not exist. A second symbol is `addCompare`, not a second series.
- Do not look for an `account` or `placeOrder` on the chart. The chart has no account; orders go to the simulator or to your broker, and the chart only draws them.
- The volume is part of the candle series today. It is not a separate pane or series you can remove.

## Related

- [Show candles from an array](static-data.md)
- [Pan, zoom and fit](../20-chart/time-navigation.md)
- [Switch themes](../20-chart/themes.md)
- [Show and drag order and position lines](../70-trading/order-lines.md)
- [Run a backtest in ten lines](../80-backtest/first-backtest.md)

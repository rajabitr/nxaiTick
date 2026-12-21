# Add, configure and remove an indicator

Put a built-in indicator on the chart with one call, change its inputs and colors later, and remove it.

## Example

<!-- example: examples/guides/add-indicator.html -->
```html
<div id="chart" style="height: 500px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const chart = createChart(document.getElementById('chart'));
  chart.setData(bars(Date.UTC(2026, 0, 10), 3_600_000, 400), { interval: '1h' });
  const ema = chart.addIndicator('ema', { length: 50 });   // over the price
  const rsi = chart.addIndicator('rsi');                    // in a pane of its own, with the defaults
  ema.set({ length: 21 });                                  // change a parameter, keep the others
  rsi.style('rsi', { color: '#f59e0b', width: 2 });         // style a plot by name
  chart.addIndicator('macd', [12, 26, 9]).remove();         // parameters by position; remove it again
</script>
```

The page adds an EMA over the price and an RSI in a pane of its own, changes the EMA's length, styles the RSI line, and adds and removes a MACD.

## Result

The candles with a 21-bar EMA over them, and a pane under them with an amber RSI line and its two dashed levels. The MACD is gone: its pane was removed with it.

## Options

`chart.addIndicator(name, params?, place?)` returns a handle.

| Argument | Type | Default | Meaning |
|---|---|---|---|
| `name` | string, or the kind number | none | One of the 22 names below (`'rsi'`), or its kind number (`14`), or the name of an indicator you registered ([Write a custom indicator in JavaScript](custom-js.md)). |
| `params` | object, or array | all defaults | Inputs **by name** (`{ length: 14 }`) or **by position** (`[14]`), in the order of the indicator's table. What you leave out keeps its default. A choice is its name (`'ema'`) or its index (`2`). |
| `place.pane` | pane id, or a source handle | over the price for an overlay; a new pane for the others | Where it goes ([Add, resize and remove panes](../20-chart/panes.md)). A handle means "the pane that source is in". |
| `place.side` | `'right'` or `'left'` | `'right'` | Which price scale of the pane it uses ([Use linear, log, percent and indexed scales](../20-chart/price-scales.md)). |

With TypeScript the name picks the type of `params` and of the plot names: `chart.addIndicator('macd', { fast: 8 })` is checked, and `handle.style('histogram', …)` accepts only MACD's plots.

**The handle.**

| Member | Meaning |
|---|---|
| `id` | The source id. It is what `error.source` holds when something fails. |
| `pane` | The id of the pane it is in, after the chart has started; `undefined` before that, after `remove()` and for an indicator that was refused. |
| `set(params)` | Changes some inputs, by name or by position; the others stay. The indicator is computed again over all bars. Inputs the core refuses leave the old ones in place and fire `error`. |
| `style(plot, { color?, width?, dash?, hidden? })` | Styles one plot, by its name or index. A field you leave out keeps its value. |
| `remove()` | Removes it, and the pane the chart made for it. |
| `values({ from?, count? })` | A promise of the numbers as drawn, one array per plot, from bar `from`. See [Read values under the crosshair](../20-chart/crosshair.md). |

**Styling.** `color` is a CSS string or `0xRRGGBBAA`; `width` is in CSS pixels, above 0 and at most 16; `dash` is `'solid'`, `'dashed'` or `'dotted'`; `hidden: true` hides the plot but keeps it in the legend. Widths and dashes apply to lines, step lines, dots and levels; fills, histograms, columns and profiles use only the color. A style lasts until `remove()`, and `set()` keeps it.

**Default colors.** Each plot takes the next color of a palette of eight, in the order the plots were added, across indicators. Change the palette with `chart.setStyle({ plots: [...] })` ([Switch themes](../20-chart/themes.md)). A band fill is the color of its upper line at low alpha; a cloud uses the colors of its two spans. Levels are dashed lines in the level color, 1 pixel wide. Lines are 1.5 pixels wide.

**The legend.** At the top left of each pane, one line per indicator: its name in capitals and its numeric inputs (`RSI 14`), then the value of each plot at the bar under the crosshair, or at the last bar, in the plot's color. A missing value is `∅`.

**The built-in indicators.** Each has its own guide with inputs, outputs, formula and edge cases.

| Kind | Name | Indicator | Drawn | Inputs |
|---:|---|---|---|---|
| 1 | [`sma`](list/sma.md) | Simple moving average (SMA) | over the price | length, source |
| 2 | [`ema`](list/ema.md) | Exponential moving average (EMA) | over the price | length, source, seed |
| 3 | [`wma`](list/wma.md) | Weighted moving average (WMA) | over the price | length, source |
| 4 | [`vwap`](list/vwap.md) | Volume-weighted average price (VWAP) | over the price | anchor, source |
| 5 | [`bb`](list/bb.md) | Bollinger Bands | over the price | length, mult, source, deviation |
| 6 | [`ichimoku`](list/ichimoku.md) | Ichimoku cloud | over the price | conversion, base, span_b, displacement |
| 7 | [`supertrend`](list/supertrend.md) | SuperTrend | over the price | length, mult, smoothing |
| 8 | [`psar`](list/psar.md) | Parabolic SAR | over the price | start, increment, max |
| 9 | [`donchian`](list/donchian.md) | Donchian Channels | over the price | length |
| 10 | [`keltner`](list/keltner.md) | Keltner Channels | over the price | length, mult, atr_length, smoothing |
| 11 | [`pivots`](list/pivots.md) | Pivot points | over the price | type, period |
| 12 | [`vp`](list/vp.md) | Volume profile | over the price | rows, value_area, anchor |
| 13 | [`volume`](list/volume.md) | Volume pane | own pane | ma_length |
| 14 | [`rsi`](list/rsi.md) | Relative strength index (RSI) | own pane | length, source, smoothing |
| 15 | [`macd`](list/macd.md) | MACD | own pane | fast, slow, signal, source, seed |
| 16 | [`stoch`](list/stoch.md) | Stochastic oscillator | own pane | k_length, k_smooth, d_length |
| 17 | [`atr`](list/atr.md) | Average true range (ATR) | own pane | length, smoothing |
| 18 | [`adx`](list/adx.md) | ADX and directional indicators | own pane | di_length, adx_length |
| 19 | [`cci`](list/cci.md) | Commodity channel index (CCI) | own pane | length, constant, source |
| 20 | [`obv`](list/obv.md) | On-balance volume (OBV) | own pane | none |
| 21 | [`mfi`](list/mfi.md) | Money flow index (MFI) | own pane | length |
| 22 | [`willr`](list/willr.md) | Williams %R | own pane | length |

## What it follows

An indicator is computed over the **displayed** bars, after the chart builds the interval you show. It is computed again from the first bar when you call `setData`, `setInterval` or `setTimeZone`, when `setSymbol` changes the session start, when older history arrives, and when you change its inputs. When the last bar changes (a live update) or a new bar arrives, only that bar is computed: the cost does not depend on how many bars there are. The one exception is the volume profile (and, per bar, the CCI, whose cost grows with its length).

It does not matter whether you add an indicator before or after `setData`. Calls are applied in order.

Some indicators depend on the bar's UTC time: VWAP, pivot points and the volume profile restart at UTC midnight, on Monday and on the first of the month, whatever time zone the chart shows.

## Events

A refused indicator is reported through the chart's `error` event with `source` and `code` ([Listen to chart events](../20-chart/events.md)). Nothing else fires.

```js
chart.on('error', (error) => console.warn(error.message, error.source, error.code));
chart.addIndicator('rsi', { length: 0 }); // code 4: out of range
```

## Pitfalls

- **Expecting a throw.** `addIndicator` returns a handle whatever the inputs. A wrong name, a wrong input or an out-of-range value fires `error`, and the handle does nothing. Listen to `error`.
- **Using `handle.pane` straight away.** It is `undefined` until the chart has started. `await chart.ready` first.
- **Positional inputs in the wrong order.** `[26, 12]` for MACD means fast 26, slow 12, which is refused. By name is safer.
- **Adding the same indicator twice by accident.** Every call adds one; nothing stops two RSIs. Keep the handle and call `remove()` or `set()`.
- **Reading values by code.** `await handle.values()` returns `[plot][bar]`, the numbers the chart draws, with `NaN` where a plot has no value. It resolves a frame later and stops at the last bar shown, which in a replay is the cursor. Do not compute the indicator again yourself.
- **Many indicators.** Each oscillator takes a pane, and a chart has at most 32 panes.

## Related

- [Add, resize and remove panes](../20-chart/panes.md)
- [Use linear, log, percent and indexed scales](../20-chart/price-scales.md)
- [Write a custom indicator in JavaScript](custom-js.md)
- [Listen to chart events](../20-chart/events.md)
- [Switch themes](../20-chart/themes.md)

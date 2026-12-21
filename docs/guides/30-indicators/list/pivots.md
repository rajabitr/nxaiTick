# Add pivot points

Support and resistance levels for each day, week or month, computed from the high, low and close of the period before.

## Example

<!-- example: examples/guides/indicator-pivots.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const chart = createChart(document.getElementById('chart'));
  chart.setData(bars(Date.UTC(2026, 0, 10), 3_600_000, 400), { interval: '1h' });
  chart.addIndicator('pivots', { type: 'fibonacci', period: 'day' });
</script>
```

The bars are made up in the page, so it runs offline. How to add, change and remove an indicator is in [Add, configure and remove an indicator](../add-indicator.md).

## Result

Horizontal steps over the candles: a pivot line P, resistance lines R1 to R3 above it and support lines S1 to S3 below. Each level holds for the whole period and jumps at the next one.

## Options

Kind 11, name `'pivots'`. Every input is optional. Left out, it takes its default.

| Input | Type | Default | Range | Meaning |
|---|---|---|---|---|
| `type` | choice | `'classic'` | `'classic'`, `'fibonacci'`, `'camarilla'`, `'woodie'` | The formula family: `classic`, `fibonacci`, `camarilla` or `woodie`. |
| `period` | choice | `'day'` | `'day'`, `'week'`, `'month'` | How long a set of levels lasts: `day`, `week` or `month`. Periods follow UTC; weeks start on Monday. |

All inputs at their defaults:

```js
chart.addIndicator('pivots', { type: 'classic', period: 'day' });
```

Parameters by position, in the order of the table: `chart.addIndicator('pivots', ['classic', 'day'])`. A choice is given by its name or by its index in the Range column. A value outside its range, a fraction where a whole number is needed, or a name that is not in the list is refused: see Events.

It is drawn over the price, in the main pane, and shares the price scale of the candles. Pass `{ pane, side }` to put it somewhere else ([Add, resize and remove panes](../../20-chart/panes.md)).

## Outputs

| Plot | Drawn as | Meaning |
|---|---|---|
| `p` | step line | The pivot. |
| `r1` | step line | First resistance. |
| `r2` | step line | Second resistance. |
| `r3` | step line | Third resistance. |
| `r4` | step line | Fourth resistance. Only `camarilla` has it. |
| `s1` | step line | First support. |
| `s2` | step line | Second support. |
| `s3` | step line | Third support. |
| `s4` | step line | Fourth support. Only `camarilla` has it. |

The plot names, in order, are `p`, `r1`, `r2`, `r3`, `r4`, `s1`, `s2`, `s3`, `s4`. Style one with `handle.style('p', { color: '#f59e0b', width: 2 })`; a plot you hide with `{ hidden: true }` stays in the legend.

## How it is computed

H, L and C are the high, the low and the close of the previous period, and range = H − L.

`classic`: P = (H + L + C) / 3; R1 = 2P − L; S1 = 2P − H; R2 = P + range; S2 = P − range; R3 = H + 2 · (P − L); S3 = L − 2 · (H − P).

`fibonacci`: P = (H + L + C) / 3; R1, R2, R3 = P + 0.382, 0.618, 1.000 × range; S1, S2, S3 = P − the same.

`camarilla`: P = (H + L + C) / 3; R1, R2, R3, R4 = C + range × 1.1 / 12, 1.1 / 6, 1.1 / 4, 1.1 / 2; S1 to S4 = C − the same.

`woodie`: P = (H + L + 2C) / 4, then the `classic` formulas for R1 to R3 and S1 to S3 with that P.

## Warm-up and edge cases

Bars are counted from 0, the oldest bar of the series being bar 0.

- The first period has no levels, because there is no period before it. Levels start on the first bar of the second period.
- A period with no bars is skipped: the levels come from the last period that had bars (a weekend does not make a gap in the data).
- A level a formula does not define (R4 and S4 outside `camarilla`) is missing and not drawn.
- It is computed over the bars on screen, after the chart builds the interval you show. After `setInterval` or `setData` it is computed again from the first bar; a live update of the last bar changes only that bar's value.

## Events

None of its own. If the core refuses the inputs, the indicator is not added and the chart's `error` event fires with the `source` (the handle's `id`) and a `code`: 1 unknown name, 2 too many or unknown inputs, 3 not finite, 4 out of range, 5 not a whole number, 6 a combination that is not valid. See [Listen to chart events](../../20-chart/events.md).

## Pitfalls

- Periods come from the bars' UTC times. A chart set to another time zone still changes levels at 00:00 UTC.
- On daily bars with `period: 'day'` each bar is a period, so the levels come from the bar before it. Use `week` or `month` there.
- Nine plots take nine palette colors in turn, so some share a color. Set the ones you care about with `style`.
- A mistake in the inputs does not throw. Without an `error` handler the chart writes it to the console, and the handle does nothing.

## Related

- [Add, configure and remove an indicator](../add-indicator.md)
- [Volume-weighted average price (VWAP)](vwap.md)
- [Volume profile](vp.md)
- [Write a custom indicator in JavaScript](../custom-js.md)

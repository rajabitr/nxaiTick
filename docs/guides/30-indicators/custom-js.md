# Write a custom indicator in JavaScript

Register a function that turns the bars into columns of numbers, and the chart draws them like a built-in indicator.

## Example

<!-- example: examples/guides/custom-js.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart, registerIndicator } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  registerIndicator({
    name: 'body', title: 'Body', params: { length: 10 }, plots: [{ kind: 'histogram', name: 'body' }, { name: 'average' }],
    compute: (bars, { length }) => {
      const body = bars.map((bar) => bar.close - bar.open);
      return [body, body.map((_, i) => (i < length - 1 ? NaN : body.slice(i - length + 1, i + 1).reduce((a, v) => a + v, 0) / length))];
    },
  });
  const chart = createChart(document.getElementById('chart'));
  chart.setData(bars(Date.UTC(2026, 0, 10), 3_600_000, 400), { interval: '1h' });
  chart.addIndicator('body', { length: 5 });
</script>
```

The indicator `body` draws each bar's body (close minus open) as a histogram and its average over `length` bars as a line, in a pane of its own.

## Result

A new pane under the price with a histogram that is positive on rising bars and negative on falling ones, and a line for the 5-bar average of the bodies. The line starts on the fifth bar.

## Options

`registerIndicator(definition)` is a function of the package, not of a chart. It registers the name for every chart on the page. Then `chart.addIndicator(name, params?, place?)` adds it, with the handle of [Add, configure and remove an indicator](add-indicator.md).

| Field | Type | Default | Meaning |
|---|---|---|---|
| `name` | string | none | What `addIndicator` takes. Not the name of a built-in indicator, and not one already registered. |
| `title` | string | `name` | The title in the legend. |
| `plots` | list of `{ kind?, color?, name? }` | none | The outputs, 1 to 64. |
| `params` | object of numbers | none | The inputs and their defaults. |
| `overlay` | boolean | `false` | `true`: drawn over the price, in the main pane. `false`: in a new pane at the bottom. |
| `lookback` | number | none | How many bars before a bar its value depends on. See below. |
| `compute(bars, params)` | function | none | Returns one column of numbers per plot. |

**A plot.**

| Field | Meaning |
|---|---|
| `kind` | `'line'` (default), `'step-line'`, `'histogram'` (bars from 0, the scale fits 0), `'columns'` (columns from the bottom of the pane), `'dots'`, `'level'` (a dashed horizontal line at the last value) or `'hidden'` (not drawn, shown in the legend). |
| `color` | A CSS color or `0xRRGGBBAA`. Left out, the next color of the palette. |
| `name` | A name for `handle.style(name, …)`. Left out, the plot is named by its position: `'0'`, `'1'`. You can always use the index. |

**`compute(bars, params)`.**

- `bars` are the **displayed** bars, the oldest first: after the chart has built the interval you show. Each is `{ time, open, high, low, close, volume }`. Do not change them.
- `params` is a copy of the current inputs: the defaults of `params`, over which the caller's values were put.
- Return an array with **one column for each plot**, in the order of `plots`. A column is an array or typed array with one number for each bar, in the same order as `bars`. A value that is not a finite number (`NaN`, `undefined`, `Infinity`) is a missing value: the line breaks there. A plot you return `null` or nothing for is all missing.
- The chart calls it again when the bars change. When only the last bars changed, only the values from the first changed bar on are sent to the core; with `lookback` it also computes less.

**`lookback`.** Without it, every call of `compute` gets all the bars, and returns all the values. With it, after a change at bar `k` the chart passes only the bars from `k − ceil(lookback)` on, and the columns you return must line up with the bars you were given. Use it only when a value depends on a fixed window: a moving average of `length` bars has `lookback: length - 1`. **Do not** set it for anything that depends on the whole history (an EMA, a running total): its values would restart at each change. Also, `lookback` is one number and does not follow the `length` input; if the window comes from an input, leave `lookback` out.

**Inputs.** Only the names in `params` are accepted, and each must be a finite number. A choice has no names here: use numbers (`mode: 0`, `1`, `2`) and read them in `compute`. `handle.set({ length: 20 })` changes some inputs and computes everything again.

**Where it goes.** The same as for a built-in: `{ pane, side }` as the third argument. An indicator with `overlay: true` shares the price scale of the candles on the right side.

TypeScript: `registerIndicator<{ length: number }>({ … })` types `params`.

## Events

- A name that is taken, a missing name or a `compute` that is not a function throws from `registerIndicator`.
- Everything else comes through the chart's `error` event, with `source` set to the handle's `id`: a name that clashes with a built-in indicator (`a custom indicator cannot take the name of a built-in one`), a plot count outside 1 to 64, an input that is not declared or not finite, and a `compute` that throws (`compute failed: …`; the plots stay empty until the next change).
- Once, if the chart's copy of the bars disagrees with the core's, `error` fires with a message that starts `the chart's copy of the bars differs from the core's`. Values may then be drawn at the wrong bars. This is a bug to report, not something to handle.

## Pitfalls

- **Misaligned columns.** A column must have one value for each bar you were given. A shorter column leaves the rest missing; a longer one is cut.
- **Mutating `bars`.** They are the chart's own copy. Make your own arrays.
- **A slow `compute`.** Without `lookback` it runs over every bar for every new live bar. For a few thousand bars that is fine; for a hundred thousand, write the loop so that it is linear, or use `lookback`.
- **Stateful code.** `compute` is called with whatever bars the chart has, as often as it likes. Keep no state between calls; make it a function of `bars` and `params`.
- **Registering inside a component that renders twice.** The second `registerIndicator` of the same name throws. Register once, at module level.
- **Using a choice name.** `params` takes numbers only.
- **Reading a built-in indicator's output inside `compute`.** There is no such call. Compute the average yourself.
- **Writing it in Rust.** Not covered here: the core's Rust crate has its own indicator interface, but the web build ships the 22 built-in ones, so a custom Rust indicator needs a build of the core of your own.

## Related

- [Add, configure and remove an indicator](add-indicator.md)
- [Add, resize and remove panes](../20-chart/panes.md)
- [Listen to chart events](../20-chart/events.md)

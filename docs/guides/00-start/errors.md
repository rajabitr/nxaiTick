# Handle errors

Know which mistakes throw at the call, which reject a promise, and which arrive later through the `error` event.

## Example

<!-- example: examples/guides/errors.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const chart = createChart(document.getElementById('chart'));
  chart.on('error', (error) => console.log('later:', error.message, error.code));   // 1. refused by the core
  chart.setData(bars(Date.UTC(2026, 0, 10), 3_600_000, 300), { interval: '1h' });
  try {
    chart.setCrosshairMode('snap');                                                  // 2. checked at the call
  } catch (error) {
    console.log(error.name, error.message);
  }
  chart.screenshot({ type: 'image/bmp' }).catch((error) => console.log(error.name, error.message)); // 3. a promise
  chart.addIndicator('rsi', { length: 0 });
</script>
```

The page makes three mistakes, one of each kind.

## Result

The console shows, in this order:

1. `RangeError nxaiTick: crosshair mode "snap" is not one of normal, magnet, hidden`, at once.
2. `RangeError nxaiTick: screenshot type "image/bmp" is not one of image/png, image/jpeg, image/webp`, when the promise rejects.
3. `later:` and the core's message for an RSI of length 0, with code 4, a frame or so later.

The chart shows the candles: none of the three mistakes changed anything.

## The rule

**What the chart can check when you call it, it checks then, and nothing changes when the check fails.**

| The call | A mistake it can see | What you get |
|---|---|---|
| A method that returns nothing (`setType`, `setVisibleRange`, `setPrecision`, `scale().setRange`, `trading.setOrder`, …) | A value of the wrong kind: a string for a number, `null` for an object | It throws a `TypeError` |
| The same | A value of the right kind that is not allowed: a name that is not in the list, a number out of its range | It throws a `RangeError` |
| A method that returns a promise (`loadLayout`, `screenshot`, `setSymbol`, `setInterval`, `setFeed`) | The same mistakes | The promise rejects with the same `TypeError` or `RangeError`; nothing throws |
| `createChart` | A wrong option | It throws, and no chart is made |
| Anything | What is known only later | The chart's `error` event |

Every message starts with `nxaiTick:` and names the value and what is accepted. Test the class (`error instanceof RangeError`), not the wording.

**What goes to the `error` event.** Work the chart does in the background, after your call returned:

- The core refused something: an indicator's inputs (with `source` and `code`, see [Listen to chart events](../20-chart/events.md)), a drawing (that one is `drawing:rejected`, [React to create, move, select and delete](../40-drawings/events.md)).
- Something that did not exist by the time the call was applied: `removePane(7)` or `scale('right', 9)` for a pane that is not there.
- A custom indicator whose `compute` throws, a compare series that cannot load, a feed request that fails.
- The calls of the parts of the chart that load on first use and check there: `drawings`, `signals`, and the inputs of `addIndicator` and `handle.set` (the core checks the values; the kind of the whole argument is checked at the call).

A promise that rejects for a failed load (`setSymbol` with a feed that fails) also sends the error to the `error` event.

## Options

None. The rule holds for every method of `@nxai/tick`.

## Events

`error`, with an `Error`. With no handler, the chart writes these errors to the console. See [Listen to chart events](../20-chart/events.md).

## Pitfalls

- **Catching around `addIndicator` for a bad length.** The length is checked by the core, later. Listen to `error`; `try` catches only an argument of the wrong kind, such as `addIndicator('rsi', 14)`.
- **Listening to `error` for a bad price range.** `scale().setRange({ from: 5, to: 5 })` throws; the event never sees it.
- **Awaiting nothing.** `chart.screenshot({ type: 'image/bmp' })` does not throw: without a `.catch` or `await`, the rejection is unhandled.
- **Matching messages.** They may become clearer in a later version. The class and, for indicators, `code` stay.
- **Errors the browser raises.** A failed `fetch` of the core, a canvas that cannot be made, or a browser that cannot encode a screenshot give a plain `Error`. They are not mistakes in your call.

## Related

- [Listen to chart events](../20-chart/events.md)
- [Add, configure and remove an indicator](../30-indicators/add-indicator.md)
- [Save and load a layout](../20-chart/layouts-save-load.md)
- [Show and drag order and position lines](../70-trading/order-lines.md)

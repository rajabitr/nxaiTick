# Mount a chart in React

`<NxaiChart>` from `@nxai/tick-react`: a chart driven by props.

## Example

<!-- example: examples/guides/first-chart-react.jsx -->
```jsx
import { NxaiChart } from '@nxai/tick-react';

export function PriceChart({ bars, theme }) {
  return (
    <NxaiChart
      style={{ height: 400 }}
      data={bars}
      dataOptions={{ interval: '1m' }}
      theme={theme}
      indicators={[{ id: 'ema', name: 'ema', params: { length: 20 } }]}
      onError={(error) => console.error(error)}
    />
  );
}
```

**This example is checked for API names only. It is not run by the guide checker.** The checker confirms that `NxaiChart` is an export of `@nxai/tick-react`. The component itself is tested in `packages/tick-react/test/` (React 19, react-test-renderer and `react-dom/server`, on the real web host in a fake browser), and the example in `examples/react/` was checked in a desktop browser. The packages are not on npm yet: `@nxai/tick-react` and `@nxai/tick` mean the packages from a clone; see [Install the package](install.md).

## Result

A 400-pixel-high candlestick chart of `bars` with a 20-bar EMA. When `bars` is a new array, the chart shows it; when `theme` changes, only `setTheme` is called.

## How it works

- The chart is created once, in an effect, when the `<div>` exists, and destroyed when the component unmounts. Nothing is created on the server: server rendering gives the empty `<div>`.
- On every render the props are compared with what was applied last, and only the differences become calls. A new `onRange` function costs nothing: handlers are read when the event comes. `data`, `feed` and `trades` are compared by identity; indicators by `id`; signals, order lines and position lines by `id` and content.
- **Strict mode** is safe. The chart is made by an effect that depends on the element, so even the doubled effects of development make one chart, and an unmount always destroys it.
- `nxt.wasm` is loaded from beside `@nxai/tick`'s `index.js`. If your bundler does not copy it, put `packages/tick/dist/nxt.wasm` in your static folder and pass `options={{ wasm: '/nxt.wasm' }}`.

## Props

| Prop | Applied with | Notes |
|---|---|---|
| `data`, `dataOptions` | `setData` | Static bars; the bars' own interval and price precision. A new array is sent again. |
| `feed`, `symbol`, `interval` | `setFeed`, `setSymbol`, `setInterval` | A symbol and an interval that change together are one `setFeed`. With `data`, `interval` combines the bars. |
| `theme`, `colors`, `type`, `timeZone` | `setTheme`, `setStyle`, `setType`, `setTimeZone` | `colors` are sent again after a theme change. |
| `indicators` | `addIndicator`, `set`, `style`, `remove` | A list of `{ id, name, params, pane, side, styles }`. `pane` may name the `id` of an indicator earlier in the list. |
| `signalMap`, `signals` | `signals.setMap`, `set`, `clear` | Signals are diffed by `id`. |
| `trading` | `trading.setOrder`, `setPosition`, `setTrades`, … | `{ orders, positions, trades }`. |
| `drawings` | `drawings.import` | Read once, when the chart is created. |
| `options` | `createChart` | `wasm`, `fontFamily`, `initialBars`, …; read once. |
| `className`, `style` | the `<div>` | The chart fills the `<div>`: give it a height. |

Every chart event has a handler prop: `onRange`, `onFeedState`, `onError`, `onCrosshair`, `onAlert`, `onSelection`, `onTool`, `onReplay`, `onSignalClick`, `onDrawingCreated`, `onDrawingChanged`, `onDrawingRemoved`, `onDrawingRejected`, `onOrderDrag`, `onOrderCancel`, `onPositionClose`, `onPositionDrag`, `onTradeClick`. Two more: `onReady(chart)` after the first frame, and `onDrawingsChange(json)` with the JSON of `drawings.export()` once per burst of drawing changes.

## The ref, and a feed

The `ref` is the chart of `@nxai/tick` (null on the server and before the effect), for everything the props do not cover. This component keeps an order line where the user drops it:

<!-- example: examples/guides/react-ref.jsx -->
```jsx
import { useRef, useState } from 'react';
import { NxaiChart } from '@nxai/tick-react';

export function TradingChart({ feed }) {
  const chartRef = useRef(null);
  const [interval, setIntervalName] = useState('15m');
  const [limit, setLimit] = useState(64_000);
  return (
    <>
      <button onClick={() => setIntervalName(interval === '15m' ? '1h' : '15m')}>{interval}</button>
      <button onClick={() => chartRef.current.fit()}>fit</button>
      <NxaiChart
        ref={chartRef}
        style={{ height: 500 }}
        feed={feed}
        symbol="BTCUSDT"
        interval={interval}
        trading={{ orders: [{ id: 1, side: 'buy', kind: 'limit', price: limit, qty: 0.1 }] }}
        onOrderDrag={(drag) => drag.phase === 'done' && setLimit(drag.price)}
        onReady={(chart) => chart.drawings.setMagnet('weak')}
      />
    </>
  );
}
```

`feed` is any [data feed](../10-data/feed-interface.md), such as `binance()` from `@nxai/tick/feeds/binance`. Create it once (`useMemo`, or outside the component): a new feed object reloads the chart.

## Your own element: `useNxaiChart`

`useNxaiChart(props)` returns `{ ref, chart }`. Put `ref` on any element; `chart` is the chart once it exists. It takes the same props as `<NxaiChart>` without `className` and `style`.

## Pitfalls

- The `<div>` needs a height. A chart in a `<div>` with no height has height 0.
- Do not build `indicators`, `signals` or `trading` from new objects on every render if they are large: they are compared by content, which costs a `JSON.stringify` of each.
- `drawings` is read once. To load other drawings later, call `chartRef.current.drawings.import(json, { replace: true })`.
- Removing `timeZone` keeps the zone shown; set `'UTC'` to go back.

## Related

- [Mount a chart in Next.js](first-chart-nextjs.md)
- [Show the chart in React Native](../90-platforms/react-native.md)
- [Show candles from an array](static-data.md)
- [Switch themes](../20-chart/themes.md)

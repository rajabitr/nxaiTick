# @nxai/tick-react

React bindings of `@nxai/tick`: the `<NxaiChart>` component and the `useNxaiChart` hook. React 18 or newer.

```jsx
import { NxaiChart } from '@nxai/tick-react';

<NxaiChart style={{ height: 400 }} data={bars} theme="dark" indicators={[{ id: 'ema', name: 'ema', params: { length: 20 } }]} />;
```

The guide is [Mount a chart in React](../../docs/guides/00-start/first-chart-react.md); for Next.js, [Mount a chart in Next.js](../../docs/guides/00-start/first-chart-nextjs.md).

## API

- `NxaiChart`: a `<div>` with a chart in it. Props: `symbol`, `interval`, `feed`, `data`, `dataOptions`, `theme`, `colors`, `timeZone`, `type`, `indicators`, `signals`, `signalMap`, `drawings` (read once), `trading`, `options` (read once), `className`, `style`, and a handler prop for every chart event (`onRange`, `onCrosshair`, `onAlert`, `onError`, `onOrderDrag`, …) plus `onReady(chart)` and `onDrawingsChange(json)`. Its `ref` is the `Chart` of `@nxai/tick`.
- `useNxaiChart(props)`: returns `{ ref, chart }` for an element of your own.
- `@nxai/tick-react/sync`: the prop diffing without React (`createOptions`, `createSync`, `sync`, `disposeSync`), shared with `@nxai/tick-react-native`.

## Behavior

- The chart is created once per mount, in an effect, and destroyed on unmount. Strict mode makes one chart. Server rendering gives the empty `<div>` and creates nothing.
- Props are compared with what was applied, and only differences become calls. `data`, `feed` and `trading.trades` by identity; `indicators` by `id` (a parameter change is one `set`, a style change one `style`); `signals`, order lines and position lines by `id` and content.

## Tests

`pnpm test`: the prop sync against a recording chart, and the component on the real web host and core in the fake browser of `packages/tick/test/helpers.mjs` (react-test-renderer, `react-dom/server`). The example in `examples/react/` is checked in a browser by hand.

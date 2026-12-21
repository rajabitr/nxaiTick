# Mount a chart in Next.js

A client component for the App Router, with `<NxaiChart>` from `@nxai/tick-react`.

## Example

<!-- example: examples/guides/first-chart-nextjs.tsx -->
```tsx
'use client';
import { NxaiChart } from '@nxai/tick-react';
import { type Bar } from '@nxai/tick';

export default function PriceChart({ bars }: { bars: Bar[] }) {
  return (
    <NxaiChart
      style={{ height: 400 }}
      data={bars}
      dataOptions={{ interval: '1m' }}
      options={{ wasm: '/nxt.wasm' }}
    />
  );
}
```

**This example is checked for API names only. The guide checker does not run it.** The checker confirms that `NxaiChart` is an export of `@nxai/tick-react` and that `Bar` is imported from `@nxai/tick`; it does not check the types. When the guide was written, this file was also built once by hand in a Next.js 16 app (App Router, `next build`, TypeScript on) with the packages copied in, and the page was opened in a browser. That app is not part of the repository.

## Result

A 400-pixel-high chart on the page that imports the component. The server sends an empty `<div>`; the chart appears once the browser has loaded the script and `nxt.wasm`.

## Steps

1. Build the packages from a clone ([Install the package](install.md)): `pnpm -r --filter './packages/*' build`. They are not on npm yet. Add `@nxai/tick-react` and `@nxai/tick` to your app in the way your setup allows (for example `file:` dependencies on `packages/tick-react` and `packages/tick`).
2. Copy `packages/tick/dist/nxt.wasm` to your app's `public/` folder. The example passes `options={{ wasm: '/nxt.wasm' }}`, so the chart fetches it from there. Copy it again after you rebuild the package.
3. Save the component as `app/price-chart.tsx` and use it from any page, also a server component: `<PriceChart bars={bars} />`.

## Why it is a client component

`<NxaiChart>` uses effects and a ref, which only client components have. It is still rendered once on the server, where it gives the empty `<div>` and creates nothing: the chart needs `document`, `ResizeObserver` and `requestAnimationFrame`, and it is made only in an effect. `next/dynamic` with `ssr: false` is not needed; use it only to keep the chart's code out of the first bundle.

## Props and events

The same as in [Mount a chart in React](first-chart-react.md). A server component can pass serializable props (`bars`, `theme`, `indicators`, `signals`), but not functions: put handlers such as `onCrosshair` in the client component.

## Pitfalls

- Pass `time` in milliseconds as a number. A `Date` does not survive the trip from a server component.
- The `nxt.wasm` in `public/` must be the one built with the `index.js` you import.
- A `feed` cannot come from a server component (it is functions). Create it in the client component with `useMemo`.

## Related

- [Mount a chart in React](first-chart-react.md)
- [Show candles from an array](static-data.md)

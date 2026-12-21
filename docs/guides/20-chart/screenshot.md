# Export the chart as an image

`chart.screenshot()` gives you a PNG (or JPEG, or WebP) of the chart as it is painted, and `composeScreenshot` of `@nxai/tick-ui` puts several charts into one picture.

## Example

<!-- example: examples/guides/screenshot.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { bars } from './fake-network.js';
  const chart = createChart(document.getElementById('chart'));
  chart.setData(bars(Date.UTC(2026, 0, 10), 3_600_000, 300), { interval: '1h' });
  chart.screenshot({ scale: 2 }).then((blob) => {
    Object.assign(document.createElement('a'), { href: URL.createObjectURL(blob), download: 'chart.png' }).click();
    console.log('picture', blob.type, blob.size, 'bytes');
  }, (error) => console.log('no picture here:', error.message));
</script>
```

The promise resolves with a `Blob` of every layer of the chart (candles, indicators, drawings, crosshair, axes, readout) composed on one canvas. The page above saves it as `chart.png`.

## Result

**In a browser** the file is the chart as you see it, at twice the pixels. I ran this page in Chromium (the browser pane of the desktop app, device pixel ratio 2, a chart 800 × 400 CSS pixels). The sizes I got:

| Call | Result |
|---|---|
| `screenshot()` | `image/png`, 1600 × 800, 74,348 bytes (the ratio of the screen was 2) |
| `screenshot({ scale: 1 })` | `image/png`, 800 × 400, 35,516 bytes |
| `screenshot({ scale: 0.5 })` | `image/png`, 400 × 200, 12,269 bytes |
| `screenshot({ type: 'image/jpeg' })` | `image/jpeg`, 1600 × 800, 150,639 bytes |
| `screenshot({ type: 'image/webp', scale: 1 })` | `image/webp`, 800 × 400, 19,780 bytes |

**In the guide checker** you only see the second line of the page: `no picture here: ctx.drawImage is not a function`. The checker runs the page in Node with a fake canvas that records calls and cannot encode an image, so the promise rejects. Everything above comes from the real browser.

## Options

`chart.screenshot(options?)` returns a `Promise<Blob>`.

| Option | Type | Default | Meaning |
|---|---|---|---|
| `type` | string | `'image/png'` | A type the browser can encode: `'image/png'`, `'image/jpeg'`, `'image/webp'` where supported. |
| `scale` | number | the device pixel ratio | Pixels per CSS pixel, above 0 and up to 16. |

The picture is the size of the chart's box times `scale`, rounded. A `scale` of 1 on a screen with a ratio of 2 gives a smaller picture than the screen shows; a `scale` of 3 gives a larger one. (The layers are drawn onto the picture's canvas at that size; I did not check whether a larger `scale` than the screen's ratio is sharper or only enlarged.) There is no option for a background: the chart's own background (from the theme) is in the picture, and it is opaque, so a JPEG has no black corners.

The promise rejects, and nothing is drawn, for a `type` other than the three above (`RangeError: nxaiTick: screenshot type "image/bmp" is not one of image/png, image/jpeg, image/webp`), and for a `scale` of 0 or above 16 (`RangeError: nxaiTick: screenshot scale 17 is not above 0 and at most 16`). If the browser cannot encode one of the three (`'image/webp'` in an old Safari gives a PNG instead), it rejects with `Error: nxaiTick: the browser could not encode the screenshot as image/webp`: the blob you get always has the type you asked for.

## Several charts in one picture

`composeScreenshot(root, cells, options?)` of `@nxai/tick-ui` takes a screenshot of each chart and draws it where its element sits inside `root`. This file is checked for the names it imports from `@nxai/tick` only; it is not run:

<!-- example: examples/guides/screenshot-compose.tsx -->
```tsx
import { createChart } from '@nxai/tick';
import { composeScreenshot, download } from '@nxai/tick-ui';

const grid = document.getElementById('grid')!;          // a container that holds both chart elements
const left = document.getElementById('left')!, right = document.getElementById('right')!;
const a = createChart(left), b = createChart(right, { worker: true });
// ... a.setData(...) and b.setData(...) here ...

// One PNG of the whole grid: each chart drawn where its element is, the gaps in `background`.
const blob = await composeScreenshot(grid, [{ chart: a, element: left }, { chart: b, element: right }], { scale: 2, background: '#10131a' });
download(blob, 'layout');                                // saves layout-20261221-093000.png
```

I ran the same calls in Chromium on a page with two charts side by side in an 800 × 300 box, 10 pixels apart: one chart on the page's thread and one in worker mode with an RSI pane. With no options the picture was `image/png`, 1600 × 600 (the box times a device pixel ratio of 2), 77,111 bytes; with `{ scale: 1 }` it was 800 × 300, 36,450 bytes. With `background: '#ff00ff'` the gap and the border of the box were magenta, so the colour is what shows between the charts.

| Option | Default | Meaning |
|---|---|---|
| `scale` | the device pixel ratio | Pixels per CSS pixel, for the whole picture and for each chart. |
| `background` | `'#000'` | The colour of everything that is not a chart: gaps, padding, the border of `root`. |

How it works: the picture is as big as `root`'s box. Each chart gives its own screenshot, and it is drawn into the rectangle of its `element` (found with `getBoundingClientRect()` at the moment of the call), **stretched to fill it**. Give the element of a chart the box of the chart itself, not a wrapper with a title bar, or the chart is stretched too.

`download(blob, name?)` saves a blob as `<name>-<date>-<time>.png`. It adds a hidden link to the page and clicks it.

If you use `mountLayout` ([Show several charts in a grid](../95-ui/multi-chart.md)), you do not call `composeScreenshot` yourself: `layout.screenshot({ scale? })` does, and the screenshot button of the top bar uses it.

## Events

None. The promise is the answer. The top bar's screenshot button fires a cancelable `action` event ([Use the top bar](../95-ui/top-bar.md)); a page that calls `preventDefault()` takes the picture itself.

## Pitfalls

- **Asking too early.** `screenshot()` waits for the core, then paints once, so it never gives a blank chart; but it shows only what has been sent to the chart so far. With a feed, wait for the promise of `setSymbol` first, or you get the empty chart that is there before the history comes.
- **A worker and fonts.** In worker mode (`worker: true`) the worker paints and composes the picture, and text is measured and drawn in the worker. A web font that your page loaded is not necessarily available there, so the labels can come out in another font. Use a system font, which is the default.
- **A huge `scale`.** `scale: 16` on a full-screen chart is a picture of about 25,000 pixels each way on a 1600-pixel-wide chart. Browsers limit the size of a canvas, so it can fail; I did not try it. Ask for what you need.
- **Charts in an element that moves.** `composeScreenshot` reads the boxes at the call. If a layout changes during the call (a window resize), the pieces do not fit. Wait for a frame after a resize.
- **Cross-origin images.** None are used; the picture is made from the chart's own canvases, so there is no tainted-canvas error.
- **No browser, no picture.** `screenshot` is a method of the web host. For charts without a browser see [Render chart images on a server](../90-platforms/server-images.md).

## Related

- [Run the chart in a worker and take a screenshot](worker-and-performance.md)
- [Show several charts in a grid](../95-ui/multi-chart.md)
- [Use the top bar](../95-ui/top-bar.md)
- [Switch themes](themes.md)
- [Render chart images on a server](../90-platforms/server-images.md)

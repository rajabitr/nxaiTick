# BTCUSDT: patterns found in the data

![BTCUSDT 1h from Binance: an ascending channel, a support line, a symmetrical triangle, a Fibonacci retracement on the last downswing and two horizontal levels, with the panel that explains them](screenshot.png)

BTCUSDT from Binance's public market data in the `@nxai/tick-ui` terminal. The pattern detector reads the bars, and the page draws what it finds: a price channel, a trend line, a wedge or triangle, a Fibonacci retracement and horizontal levels. The panel on the right says why each object was drawn, so you can check the picture against the data.

## Open it

From the root of the repository, after building the packages:

```sh
python3 -m http.server 8080
```

| Address | What it does |
|---|---|
| `http://localhost:8080/examples/btcusdt/` | Live: history from `data-api.binance.vision` (more is loaded when you scroll left) and live bars from `data-stream.binance.vision`. |
| `…/btcusdt/?offline` | The recordings in `data/` (999 closed bars each of 15m, 1h, 4h and 1d, captured on 2026-12-20). No network. If Binance cannot be reached, the live page falls back to them and says so. |
| `?interval=4h` | 15m, 1h (the default), 4h or 1d. |
| `?theme=light`, `?lang=fa` | The light theme; Persian, right to left, with Jalali dates and Persian digits. |
| `?sensitivity=0.6`, `?window=200` | The detector's sensitivity (default 0.75) and the number of bars it reads (default 400). |
| `?backtest` | Runs the EMA cross backtest once the page is ready. |

## What is on the chart

- **Price and indicators.** Candles, EMA 20, 50 and 200 in grey, volume and RSI 14 in their own panes. The drawing toolbar on the left is the normal one: you can draw by hand next to the detector's objects.
- **Detector objects**, each in its own colour with a label that gives its name and score:

| Object | Colour | Drawn as | How it is found |
|---|---|---|---|
| Price channel | violet | `parallel_channel` with its middle line | The detector's best `channel` candidate: two parallel lines through at least two pivot highs and two pivot lows. The panel gives the touches on each line, the width and the share of closes between the lines. |
| Trend line | sky blue | `trend_line`, extended right | The best `trend_line` candidate: a support line through pivot lows or a resistance line through pivot highs. The panel gives the touches, the farthest touch from the line in ATR, and how many closes have been on the wrong side since the last touch. |
| Wedge or triangle | pink | two lines, dashed to the apex when it is near | The best `compression` candidate: one line through highs, one through lows, getting closer. Its label is the detector's name for it (ascending, descending or symmetrical triangle, rising or falling wedge). The panel gives the slopes, the gap at the start and the end as a percentage of the price, and where the lines meet. |
| Fibonacci | amber | `fib_retracement` | The best `swing` candidate: the last large move from a pivot low to a pivot high or back. The panel gives the move in % and ATR and how much of it the last close has retraced. |
| Horizontal levels | teal | up to four `horizontal_line`s | The best `level` candidates: prices where several pivots cluster. The panel gives the touches, the first and last touch and how many times closes crossed the level. |

All five come from one call, `chart.detect({ kinds, from, to, sensitivity })`, on the last 400 bars. The page takes the best candidate of each kind whose score is at least `0.65 − 0.3 × sensitivity` (0.43 at the default 0.75). It never draws a candidate below that. When a kind has none, its panel entry says so ("No channel found on 1h: nothing scores 0.43 or more at sensitivity 0.75") and gives the best score at sensitivity 1. A "Draw it (dotted)" button then draws that weaker candidate as dotted lines, so it is plainly not a finding.

When the highest high of the window is more than twice its lowest low, the detector fits its lines in log price. The page then sets the price scale to log, so the lines are straight where the detector fitted them. The panel says when this happens.

## The panel "Why this was drawn"

For each object: the kind, the detector's label and score, a sentence with the facts above, and the pivots it was fitted to (time, price, which line, and how far the bar is from the line in ATR). "Hide" hides it. "Focus" zooms the chart to the object and puts an arrow on each of its pivots, so you can see that the line passes through those bars. The bar that goes furthest through a line is named too.

## Buttons

- **Detect** runs the detector again (also after you change the window or the sensitivity, or the interval).
- **Replay** shows the replay bar. During a replay, Detect reads only the bars up to the replay cursor.
- **EMA cross backtest** runs an EMA 20/50 cross (long and short, 1 BTC, 0.04 % fees) on the chart's bars with `@nxai/tick/sim`, draws the trades on the chart and shows net profit, win rate, maximum drawdown and the number of trades.
- **Light / Dark**, **فارسی / English** and **Screenshot** (a PNG of the chart).

## Files

| File | Contents |
|---|---|
| `index.html`, `style.css` | The page. Imports from `../../packages/*/dist/`; there is no build step. |
| `main.js` | Start-up, the data source, indicators, buttons. |
| `data.js` | The recorded feed and a wrapper that keeps the bars the chart loaded. |
| `patterns.js` | Runs the detector, turns each candidate into drawings, pivots and facts, places the labels. |
| `panel.js`, `i18n.js` | The panel and its English and Persian text. |
| `backtest.js` | The EMA cross strategy. |
| `data/btcusdt-*.json` | The recordings: `[time, open, high, low, close, volume]` per bar from `https://data-api.binance.vision/api/v3/klines`. |

## Test

```sh
node --test examples/btcusdt/test/btcusdt.test.mjs
```

It runs the page's logic in the repository's fake browser with the real `nxt.wasm` and `nxt-detect.wasm`, on each recording. It checks that the detector ran on 400 bars; that every object is above the threshold, drawn, and present in `chart.drawings.export()` with the right tool; that each pivot price is the bar's high or low and lies within 1.2 ATR of its line; that a channel holds at least 85 % of the closes; that the panel entries in English and Persian match the drawings; that hiding, showing and removing work; and that nothing was rejected or logged as an error. A last case runs on made-up bars in a rising channel, a clean case next to the real ones. The detector's own tests (`crates/nxt-patterns/tests/recordings.rs`) check the same recordings for a channel and a trend line on 1h and 15m and that every line bounds price. `VERBOSE=1` prints what was found.

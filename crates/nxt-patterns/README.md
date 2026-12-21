# nxt-patterns

The pattern detector of nxaiTick. It reads a bar series and proposes drawings: trend lines, price channels, compressions (wedges and triangles), the Fibonacci swing and horizontal levels. It never draws: each result is a candidate with the drawing tool to use, the tool's anchors in data space (bar time, price), a score in `0..=1` and the bars it was built from. The application decides what to add, style or drop.

```rust
use nxt_patterns::{detect, ALL, CHANNEL, COMPRESSION};

let found = detect(&bars, 0..bars.len(), ALL, 0.5);
for c in &found {
    // c.tool: "trend_line", "parallel_channel", "triangle_pattern", "fib_retracement", "horizontal_line"
    // c.anchors: Vec<Point { time, price }>, in the order the tool takes them
    println!("{} {} {:.2}", c.tool, c.label, c.score);
}
let shapes = detect(&bars, 0..bars.len(), CHANNEL | COMPRESSION, 0.8); // more, weaker
```

`detect_with(bars, range, kinds, &Params)` takes every parameter explicitly; `find_pivots` returns the pivots the detector works from.

## Output

| Kind (mask bit) | Tool | Anchors | Labels |
|---|---|---|---|
| `TREND_LINE` (1) | `trend_line` | the line at its first and last touch | `support`, `resistance` |
| `CHANNEL` (2) | `parallel_channel` | upper edge at start and end, lower edge at start | `ascending channel`, `descending channel`, `horizontal channel` |
| `COMPRESSION` (4) | `triangle_pattern` | A, C on the line that starts first, B, D on the other, at each line's first and last touch | `rising wedge`, `falling wedge`, `ascending triangle`, `descending triangle`, `symmetrical triangle` |
| `SWING` (8) | `fib_retracement` | start and end of the move | `upswing`, `downswing` |
| `LEVEL` (16) | `horizontal_line` | the level at its first touch | `support` (below the last close), `resistance` |

Every candidate also carries `lines` (the fitted segments: an application that prefers two `trend_line`s for a compression uses these), `pivots` (sorted bar indexes into the input) and `log_scale` (the geometry is straight in log price). Results are sorted by score; candidates of one kind that share half their pivots, or lie within one unit of each other, are reduced to the best; at most `max_per_kind` per kind.

## Methods

**Unit.** All distances are in *units*: the median true range of the bars measured. A median ignores the few huge bars of a crash, so a crash does not widen what counts as a touch (an ATR jumps for 14 bars after one). Lines are straight in bar index, as on the chart's time axis.

**Price space.** When the range's highest high is more than `log_ratio` (2) times its lowest low, everything is fitted in log price, units included, and anchors are converted back. Below a doubling a line in price and one in log price part by at most about 6% at mid-span; above it, a constant-percentage trend bends on a linear chart.

**Windows.** Lines, channels and compressions are searched in several windows ending at the last bar: the last `L` bars for `L` = `max(min_scale, len/8)` doubled while it stays under three quarters of the range, then the whole range. Each window has its own unit (median true range over the window, at least a quarter of the range's) and its own pivot scale, so a 60-bar channel in a calm week and a 1,000-bar trend through a crash are both measured against their own bars. Scores are comparable across windows: span counts as a share of the window, with a small bonus for size on the whole range.

**Pivots.** In a window of `L` bars, bar `x` is a pivot high when its high is the highest of the `w = max(2, round(√L / 4))` bars on each side (the window edge counts as a side), and the price falls at least `prominence` units on each side before passing that high again (looking at most `5w` bars away). Lows mirror this. Pivots do not depend on the sensitivity.

**Lines.** Each pivot is paired with the next 24 of its side. The line through a pair collects the pivots within `touch` units of it, keeps the longest run of them that price respects in between, and is refitted by least squares until the run stops changing. Price respects a line when no close is more than `decisive` units through it, no wick more than `pierce` units, at most `1 + violation_share × bars` closes are more than `break_margin` through it, and no pivot of its side pokes through by twice the tolerance.

**Trend lines.** Fits with at least `min_touches` pivots. Score: touches (pivots closer than 5% of the span count as one test, extras add 0.3), span, recency of the last touch, closes through the line after it, fit residual, breaks between touches, and how evenly the touches cover the span.

**Channels.** An upper and a lower fit sharing most of their stretch with near-equal widths at both ends, or one fit and the parallel line through the farthest pivots of the other side within its stretch (as a trader draws one). Both edges are refitted with one shared slope; each edge needs 2 touches, 5 together; at least 3 units wide; 90% of closes inside, none decisively outside; one pivot may poke through (it costs a fifth of the score). Score adds how far along the channel each edge is touched, whether price crosses from edge to edge, balance of touches between edges, and closes outside after the end (a broken channel keeps three quarters of its score: it still shows where price ran).

**Compressions.** The same pairs when the end width is at most 65% of the start width, at least 4 units, and the lines meet after the last bar, within two pattern lengths. Classified by each line's rise over the pattern relative to the opening width (flat below 0.15): rising wedge (both up), falling wedge (both down), ascending triangle (flat top, rising bottom), descending triangle (falling top, flat bottom), symmetrical triangle (falling top, rising bottom). Score adds convergence, apex distance and volatility contraction (mean true range over the last quarter against the first): bars narrow inside a real compression.

**Swing.** For each pivot the price has not passed since, the move to it from the opposite extreme since the last more extreme pivot; dropped when the price has since retraced all of it or it is under 8 units. Score: size in units, size against the range's height, recency of its end.

**Levels.** Pivot prices, highs and lows together, clustered in bands `2 × 1.25 × touch` units wide, the fullest band first. Score: touches (at least `min_touches`), respect (closes crossing the band, from beyond twice its half-width, between first and last touch), span, recency, nearness to the last close, tightness and spread of the touches.

## Parameters

`Params::from_sensitivity(s)` with `s` in `0..=1` (default 0.5). The sensitivity only sets `min_score = 0.65 − 0.3 × s` (0.65, 0.50, 0.35 at 0, 0.5, 1): pivots, lines and scores do not depend on it, so a higher sensitivity keeps every candidate a lower one returns and adds weaker ones (`tests/api.rs` checks this on the fixtures, the recordings, random walks and the synthetic cases).

Fixed: `min_scale` 60 bars, `prominence` 2 units, `touch` 0.6, `break_margin` 0.4, `decisive` 1.5, `pierce` 3, `violation_share` 0.03, `min_touches` 3, `min_shape_touches` 5, `max_per_kind` 4, `scale` auto, `log_ratio` 2.

## What the tests check

- **Recovery** (`tests/recovery.rs`): seeded synthetic series with a channel, rising and falling wedge, ascending, descending and symmetrical triangle, a clean swing, a horizontal level and a rising support line, seeds 1–10. Each is the top candidate of its kind at the default sensitivity, with the right label, its line ends within 1.5 mean bar ranges of the true lines (largest seen: 1.05), covering at least half the pattern.
- **Noise** (`tests/noise.rs`): 100 random walks of 1,000 bars. Random walks draw short channels and trend lines as clean as real ones, and the detector now searches recent windows, so most walks produce something at the default threshold: 94 of 100 (trend lines 75, channels 81, compressions 28, levels 7); the test bounds each kind near these rates. What it requires is that a clean synthetic pattern of each kind outscores 90% of the noise series (channels: lowest synthetic 0.855, noise 90th percentile 0.787; compressions 0.893 against 0.638). Swings are left out: every series has a largest move, and the Fibonacci tool measures it rather than claiming a pattern.
- **Recordings** (`tests/recordings.rs`): the BTCUSDT recordings of `examples/btcusdt`, last 400 bars at sensitivity 0.75, as the page asks. 1h and 15m each have a channel and a trend line; every line, channel and compression found at sensitivity 1 on 15m, 1h, 4h and 1d has no close more than 1.5 units and no wick more than 3 units through it inside its span; on 1h no channel or compression runs above the 2026-12-05 crash low; on a synthetic series with a crash, and on the synthetic patterns with one bar closing 6 units through a line, no line is drawn across.
- **Stability** (`tests/stability.rs`): bars appended one at a time; a *change* is a step where the top candidate of a kind is replaced by a different drawing (under half its pivots shared and anchors moved by more than a bar range or 10 bars), a *toggle* a step where it appears or disappears. Synthetic cases: none in 60 steps (the test allows 3). BTCUSDT 1h, last 120 bars: at most 12 changes plus toggles per kind (measured: compression 3, trend line 3, level 2, swing 0).
- **Real data** (`tests/fixtures.rs`): BTCUSDT 1h, 4h and 1d klines (1,000 bars each) from Binance's public data API, top candidate per kind rounded, as a snapshot.
- `tests/rules.rs` trips single rules: a swing the price has since undone is dropped, closes held through a line split it, a spike through a compression's line ends the compression; a unit test in `src/lines.rs` checks the close rules on their own.
- `tests/api.rs` covers masks, ranges, ordering, limits, determinism, bad input and the sensitivity property above; `tests/std_math.rs` checks no std float function is used (`clippy.toml` forbids them too; `libm` keeps results identical on every target).

## Tools

- `cargo run --release -p nxt-patterns --example render -- <bars.csv> <out-prefix> [sensitivity] [last-n]` writes one SVG per kind with candles, pivots and candidates (`MIN_SCORE=0` shows every candidate).
- `cargo run --release -p nxt-patterns --example patterns_bench`: time per call. On an Apple-silicon laptop, 1,000 bars take about 2.5–4.5 ms and 10,000 bars about 60 ms, at any sensitivity (the search does not depend on it).
- `cargo run --release -p nxt-patterns --example calibrate`: score distributions on noise and the synthetic cases.

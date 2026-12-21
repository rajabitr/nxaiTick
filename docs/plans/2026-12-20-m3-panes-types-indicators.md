# M3. Panes, chart types and indicators: implementation plan

**Goal:** several panes with their own price scales, four scale modes, ten chart types, an indicator engine that updates in constant time per tick with the first 22 indicators, custom indicators in Rust and in the host language, and a compare-symbol overlay.

**Acceptance (from the roadmap):** every indicator matches its reference vectors. Adding ten indicators keeps the frame budget.

Wire formats here extend `docs/reference/protocol.md`; once a task lands, the specification and its tests are the authority.

## Decisions

| Topic | Decision |
|---|---|
| Pane model | An ordered list of panes. Each has a height weight, a left and a right price scale, and a list of sources (the main series, indicators, compare series). Separators can be dragged. The time axis is shared |
| Scale modes | Linear, logarithmic, percent (change from the first visible bar) and indexed to 100. A mode is a property of a scale, not of a series |
| Logarithms and determinism | Transcendental functions come from the pure-Rust `libm` crate on every target, so native and WebAssembly results are bit-identical. This is the core's first dependency: MIT OR Apache-2.0, no transitive dependencies, a few kilobytes |
| Chart types | A chart type is a painter over the same series: candles, hollow candles, bars, line, step line, area, baseline, high-low, columns. Heikin Ashi is a transformed series drawn as candles |
| Indicator contract | An indicator is a state machine: `update(bar, New | ReplaceLast)` returns its outputs for that bar. Both kinds run in O(1) amortized. Recomputing a range is replaying it |
| Indicator output | Columns of `f64` aligned to the series index, `NaN` during warm-up. A plot declares how a column is drawn: line, step line, histogram, columns, dots, band between two columns, cloud, horizontal level, or horizontal profile |
| Where an indicator draws | Declared by the indicator: overlay on the price pane, or its own pane. The caller can override |
| Custom, in Rust | Implement the trait, register it in the registry before the engine starts |
| Custom, in the host language | The host computes the columns (it already holds the bars) and sends them. The core draws them and treats them like any other indicator for scales, legend and crosshair |
| Compare | A second series resampled onto the main series' time index, shown on a percent scale |
| Styles | Every plot has a style record: color, width, dash, visibility. Defaults come from the theme |
| Legend | Each pane lists its sources top-left with their values at the crosshair |

## The 22 indicators

| Overlay on price | Own pane |
|---|---|
| SMA, EMA, WMA, VWAP, Bollinger Bands, Ichimoku, SuperTrend, Parabolic SAR, Donchian, Keltner, Pivot Points, Volume Profile | Volume, RSI, MACD, Stochastic, ATR, ADX, CCI, OBV, MFI, Williams %R |

Each has: parameters with defaults and ranges, its plots, a warm-up length, and reference vectors. A reference vector is checked against three things where they exist: a naive recomputation from the definition written in the test, published worked examples, and bergix's Go implementation run on the same bars.

## Wire format additions

### Commands

| Tag | Name | Payload (summary) |
|---|---|---|
| `0x0010` | SetChartType | `type u32, reserved u32` |
| `0x0011` | AddPane | `pane_id u32, weight f32` |
| `0x0012` | RemovePane | `pane_id u32, reserved u32` |
| `0x0013` | SetPaneWeights | `count u32, reserved u32`, then `count × [pane_id u32, weight f32]` |
| `0x0014` | SetScaleMode | `pane_id u32, side u32, mode u32, reserved u32` |
| `0x0015` | AddIndicator | `id u32, kind u32, pane_id u32, side u32, param_count u32, reserved u32`, then `param_count × f64`. `pane_id = 0xFFFFFFFF` means the indicator's default |
| `0x0016` | SetIndicatorParams | `id u32, param_count u32`, then the parameters |
| `0x0017` | RemoveSource | `id u32, reserved u32` |
| `0x0018` | SetPlotStyle | `id u32, plot u32, rgba u32, width f32, dash u32, flags u32` |
| `0x0019` | AddCustomSource | `id u32, pane_id u32, side u32, plot_count u32`, then per plot `kind u32, rgba u32`, then a padded name |
| `0x001A` | SetPlotData | `id u32, plot u32, start_index i32, count u32`, then `count × f64` |
| `0x001B` | AddCompare | `id u32, rgba u32, interval_ms i64, count u32, reserved u32`, then bars, then a padded name |
| `0x001C` | SetStyle | `key u32, rgba u32`. Theme color overrides (background, grid, up, down, text and so on) |

### Draw operations

| Tag | Name | Payload |
|---|---|---|
| `0x0107` | Polyline | `rgba u32, count u32, width f32, dash u32`, then `count × [x, y] f32` |
| `0x0108` | Polygon | `rgba u32, count u32`, then `count × [x, y] f32`. Filled, non-zero rule |

A line drawn through thousands of points is one Polyline; when points are closer than a device pixel the core reduces them to a min/max pair per pixel column, as it does for candles.

### Events

| Tag | Name | Payload |
|---|---|---|
| `0x0205` | SourceError | `id u32, code u32`, then a padded message. An indicator rejected its parameters |

## Crates

| Crate | M3 content |
|---|---|
| `nxt-indicators` (new) | The trait, the registry, shared pieces (ring buffer with undo of the last push, moving sum, monotonic queue with undo, Wilder smoothing) and the 22 indicators |
| `nxt-core` | Scale modes, Heikin Ashi transform, compare alignment |
| `nxt-scene` | Panes and layout, separators, per-scale auto-fit over all sources, chart-type painters, plot painters, legend, styles |

## Web host

```ts
chart.setType('area');
const rsi = chart.addIndicator('rsi', { length: 14 });
rsi.set({ length: 21 }); rsi.style(0, { color: '#f59e0b' }); rsi.remove();
chart.scale('right').setMode('log');
chart.addCompare('ETHUSDT');
registerIndicator({ name: 'my-ma', plots: [{ kind: 'line' }], compute(bars, params) { … } });
```

## Tasks

| # | Task | Checks |
|---|---|---|
| 1 | Protocol and specification | Byte-exact and rejection tests |
| 2 | `nxt-indicators`: trait, shared pieces, 22 indicators | Reference vectors; property test: `ReplaceLast` any number of times then `New` equals feeding final bars only |
| 3 | Core: scale modes, Heikin Ashi, compare alignment | Round-trip and model tests |
| 4 | Scene: panes, chart types, plots, legend, styles | Golden frames per chart type and per plot kind; interaction tests for separators |
| 5 | Web host: API above, host-language custom indicators | Node tests; examples checked in a browser |
| 6 | Budget review: frame time with ten indicators on 100,000 bars; binary size against 250 KB; `opt-level` and `wasm-opt` questions from M0 | Numbers in `docs/plans/m3-results.md`; budgets confirmed or revised |
| 7 | Guides: chart types, panes and scales, add an indicator, one per indicator, custom indicator, compare | Guide examples checked in CI |

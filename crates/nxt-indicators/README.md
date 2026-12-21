# nxt-indicators

Technical indicators for nxaiTick. Each indicator is a state machine: it takes one bar at a time and returns its outputs for that bar.

```rust
use nxt_indicators::{Bar, Registry, UpdateKind};

let registry = Registry::new();
let mut rsi = registry.create_named("rsi", &[14.0]).unwrap();
let bar = Bar { time: 0, open: 1.0, high: 2.0, low: 0.5, close: 1.5, volume: 10.0 };
let out = rsi.update(&bar, UpdateKind::New); // out[0] is NaN until bar 14
```

## The contract

- `update(bar, New)` adds a bar. `update(bar, ReplaceLast)` replaces the most recent bar, as when a live candle changes. Both cost `O(1)` amortized and allocate nothing after warm-up.
- Replacing a bar any number of times ends in the same state, bit for bit, as feeding only its final version. Every piece saves what it needs to undo its last push, so a replace is "undo, then apply".
- Outputs are `f64`, `NaN` during warm-up. `outputs()` says how to draw each one (an output with a `When` is optional: a parameter can switch it off), `placement()` where, `fills()` and `levels()` add bands and fixed lines, and `offset()` shifts an output when drawing (Ichimoku).
- Two indicators are not constant-time: CCI costs `O(length)` per bar (the mean deviation around a moving mean has no exact constant-time update), and the volume profile rebuilds its rows when a bar widens the period's price range.

## The indicators

| Kind | Name | Parameters (defaults) | Outputs |
|---:|---|---|---|
| 1 | `sma` | length 20, source close | sma |
| 2 | `ema` | length 20, source close, seed sma | ema |
| 3 | `wma` | length 20, source close | wma |
| 4 | `vwap` | anchor day, source hlc3 | vwap |
| 5 | `bb` | length 20, mult 2, source close, deviation population | middle, upper, lower |
| 6 | `ichimoku` | conversion 9, base 26, span_b 52, displacement 26 | conversion, base, span_a, span_b, lagging |
| 7 | `supertrend` | length 10, mult 3, smoothing wilder | up, down |
| 8 | `psar` | start 0.02, increment 0.02, max 0.2 | sar |
| 9 | `donchian` | length 20 | middle, upper, lower |
| 10 | `keltner` | length 20, mult 2, atr_length 10, smoothing wilder | middle, upper, lower |
| 11 | `pivots` | type classic, period day | p, r1–r4, s1–s4 |
| 12 | `vp` | rows 24, value_area 70, anchor day | poc, vah, val, profile |
| 13 | `volume` | ma_length 20 | volume, ma |
| 14 | `rsi` | length 14, source close, smoothing wilder, ma none, ma_length 14 | rsi, ma (optional: off while `ma` is `none`) |
| 15 | `macd` | fast 12, slow 26, signal 9, source close, seed sma | macd, signal, histogram |
| 16 | `stoch` | k_length 14, k_smooth 1, d_length 3 | k, d |
| 17 | `atr` | length 14, smoothing wilder | atr |
| 18 | `adx` | di_length 14, adx_length 14 | adx, plus_di, minus_di |
| 19 | `cci` | length 20, constant 0.015, source hlc3 | cci |
| 20 | `obv` | none | obv |
| 21 | `mfi` | length 14 | mfi |
| 22 | `willr` | length 14 | r |
| 23 | `stochrsi` | k_smooth 3, d_length 3, rsi_length 14, stoch_length 14, source close | k, d |

Each type's documentation gives its definition. Kinds below 1024 are reserved; custom indicators register with a kind of 1024 or more.

### Variants

| Parameter | Values | Default and why |
|---|---|---|
| `smoothing` (ATR, RSI, SuperTrend, Keltner) | 0 `wilder`, 1 `sma`, 2 `ema` | Wilder: his original definition of ATR and RSI |
| `seed` (EMA, MACD) | 0 `sma`, 1 `first` | The mean of the first `length` values, the common textbook start |
| `deviation` (Bollinger) | 0 `population`, 1 `sample` | Population, as John Bollinger defines the bands |
| `ma` (RSI) | 0 `none`, 1 `sma`, 2 `ema`, 3 `wilder` | None: the moving average of the RSI is an optional output, off by default |
| `source` | 0 close, 1 open, 2 high, 3 low, 4 hl2, 5 hlc3, 6 ohlc4, 7 hlcc4 | Close, except hlc3 for VWAP and CCI |
| `anchor` (VWAP, volume profile) | 0 none, 1 day, 2 week, 3 month | UTC day; weeks start on Monday |

## Numbers

- Sums are compensated (Neumaier). Over 1,000,000 values with spikes and a stretch near 1e-7, a 20-value moving sum stays within 1.1e-15 of the exact sum; a plain running sum is off by 9%.
- The moving variance keeps sums of `x − k` for a shift `k` near the data and recomputes when cancellation would lose more than 16 bits, so a flat window has a variance of exactly zero.
- Float functions come from `libm`, never from `std` (`clippy.toml` and a test enforce it), so results are identical natively and in WebAssembly.

## Tests

- `tests/reference.rs`: every indicator and variant against a naive recomputation from its definition, on 2,400 bars with gaps, a flat stretch, a spike and prices near 1e-7. Agreement within 1e-9 relative.
- `tests/replace.rs`: random replaces, then new bars, equal the final bars bit for bit.
- `tests/determinism.rs`: a hash of all outputs, the same in debug, release and WebAssembly.
- `tests/no_alloc.rs`: no allocation per update after warm-up.
- `examples/indicators_bench.rs`: time per update over 100,000 bars.

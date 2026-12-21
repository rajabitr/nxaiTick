# M5. Drawings II, signals and pattern detection: implementation plan

**Goal:** the remaining 40 tools of [drawing-tools-catalog.md](drawing-tools-catalog.md), a signal overlay that draws from a points payload through a mapping table, alerts on lines, and a pattern detector that finds trend lines, channels, wedges, triangles and Fibonacci swings in the data and returns them as ordinary drawings.

**Acceptance (from the roadmap):** all 91 catalog tools pass the same tests as M4. A bergix signal payload renders through the overlay with a mapping table and no bergix-specific code in the core.

Pattern detection is an addition to the roadmap: the owner asked for a chart that finds and draws a price channel, a trend line and a compression by itself.

## Decisions

| Topic | Decision |
|---|---|
| New tools | Built only from the M4 geometry pieces. If a tool needs a new piece (the spiral, the sine line), the piece is added once and gets its own paint and hit-test tests |
| Level tools | Every Fibonacci, Gann and pitchfork tool shares one level table type: `[(ratio, color, visible, label)]`, editable per drawing |
| Tools that read bars | `bars_pattern`, `ghost_feed`, `fixed_range_volume_profile`, `regression_trend` read the series through one narrow interface, so they work during replay and on any interval |
| Signal overlay | A signal is `{ id, type, points[(time, price)], levels { entry, stop, targets[] }, label, direction }`. A mapping table turns a `type` into a list of drawings and markers: which tool, which points feed which anchor, which style. The table is data, supplied by the application |
| bergix | The table that maps bergix strategy ids lives in the bergix repository. The core and the public packages contain a generic example table only |
| Entry, stop and target levels | Drawn as a position box plus labeled price lines; one preset of the overlay, not a new tool |
| Alerts | A line-like drawing (horizontal line, ray, trend line, channel edge) can carry an alert: crossing up, crossing down or either, once or every time. The core checks on every bar update, in live data and in replay alike, and fires an event. Delivery (sound, push, webhook) is the application's business |
| Pattern detector | A separate crate. Input: the series and a range. Output: candidate drawings with a score, as ordinary drawing records the application may add, style or discard. It never draws by itself |
| Detector methods | Pivots by a fractal window scaled to volatility (ATR); lines by least-squares fits through pivots, checked for touches and violations; channels as two near-parallel fitted lines; wedges and triangles as two converging fitted lines classified by their slopes; Fibonacci swing as the last significant pivot pair. Deterministic, no randomness |

## The detector's output

| Kind | Drawing it proposes | Classified by |
|---|---|---|
| Trend line | `trend_line` (support or resistance) | Touch count, span, violations |
| Channel | `parallel_channel` | Slope agreement of the two fits, width relative to ATR, share of bars inside |
| Compression | `triangle_pattern`, or two `trend_line`s labeled rising wedge, falling wedge, ascending, descending or symmetrical triangle | Signs and ratio of the two slopes, apex position |
| Swing | `fib_retracement` | Largest recent pivot-to-pivot move relative to ATR |
| Horizontal level | `horizontal_line` | Clusters of pivots within a tolerance |

Each result carries its score and the pivots it used, so an application can show why a line was drawn.

## Wire format additions (summary)

| Tag | Name | Purpose |
|---|---|---|
| `0x0030` | SetSignalMap | The mapping table: per type, a list of drawing templates |
| `0x0031` | SetSignals | Replace or merge the list of signals |
| `0x0032` | ClearSignals | By id, by type, or all |
| `0x0033` | SetAlert | `drawing_id, condition, repeat, label` |
| `0x0034` | RemoveAlert | `alert_id` |
| `0x0035` | Detect | `request_id, kinds mask, from_ms, to_ms, sensitivity` |
| `0x0220` | AlertFired (event) | `alert_id, drawing_id, time_ms, price, direction` |
| `0x0221` | Detected (event) | `request_id`, then drawing records with scores |
| `0x0222` | SignalClicked (event) | `signal id` |

## Crates

| Crate | M5 content |
|---|---|
| `nxt-drawings` | The 40 tools, level tables, alerts on line-like tools |
| `nxt-signals` (new) | Mapping table, signal list, expansion into drawings on a signals layer |
| `nxt-patterns` (new) | Pivots, line fits, channel, wedge and triangle classification, swing, horizontal levels |

## Web host

```ts
chart.signals.setMap({ breakout: [{ tool: 'trend_line', anchors: [0, 1], style: { color: '#f59e0b' } }, { preset: 'levels' }] });
chart.signals.draw([{ id: 's1', type: 'breakout', points: [...], levels: { entry, stop, targets: [t1, t2] } }]);
line.setAlert({ when: 'cross-up', repeat: false }); chart.on('alert', a => …);
const found = await chart.detect({ kinds: ['channel', 'trend_line', 'compression', 'swing'] });
found.forEach(f => chart.draw(f.tool, f.anchors, f.style));
```

## Tasks

| # | Task | Checks |
|---|---|---|
| 1 | Protocol and specification | Byte-exact and rejection tests |
| 2 | Tools: Fibonacci (9), pitchforks and Gann (9) | The M4 per-tool table of checks |
| 3 | Tools: patterns (11), cycles (3), trading and measuring (8) | The same |
| 4 | Signal overlay and level preset | A payload in bergix's shape (numbered points) renders through a table kept in the test; the core is searched for the word "bergix" and has none |
| 5 | Alerts | Crossing semantics on bar updates, gaps and replaced bars; identical in replay |
| 6 | `nxt-patterns` | Synthetic series with a known channel, wedge, triangle and swing are recovered within a tolerance; noise-only series produce nothing above the score threshold; results are stable when bars are appended |
| 7 | Web host API, gallery page for the 40 tools, detection example on real data | Checked in a browser |
| 8 | Guides: one per tool, signal overlay, entry/SL/TP levels, alerts, pattern detection | Guide examples checked in CI |

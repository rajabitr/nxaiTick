# Drawing tools catalog

Every drawing tool nxaiTick will ship. The target is parity with the 91 tool ids in the TradingView library version bergix uses (v22.032) and with all 11 OpenTick tools, plus the signal presets bergix draws today.

- **Anchors** is the planned number of (time, price) points the user places. `N` means any number.
- **M** is the milestone from [roadmap.md](roadmap.md).
- **Also in** marks tools that OpenTick has (`OT`) or that bergix signals use today (`BX`).

Tool ids follow common industry names so existing saved drawings and signal payloads map across easily. The implementations are original.

## Lines (14)

| Id | Anchors | M | Also in |
|---|---|---|---|
| `trend_line` | 2 | M4 | OT, BX |
| `ray` | 2 | M4 | OT |
| `extended` | 2 | M4 | OT, BX |
| `horizontal_line` | 1 | M4 | OT, BX |
| `horizontal_ray` | 1 | M4 | |
| `vertical_line` | 1 | M4 | OT, BX |
| `cross_line` | 1 | M4 | |
| `info_line` | 2 | M4 | |
| `trend_angle` | 2 | M4 | |
| `arrow` | 2 | M4 | BX |
| `parallel_channel` | 3 | M4 | BX |
| `disjoint_angle` | 3 | M4 | |
| `flat_bottom` | 3 | M4 | |
| `regression_trend` | 2 | M4 | |

## Shapes (12)

| Id | Anchors | M | Also in |
|---|---|---|---|
| `rectangle` | 2 | M4 | OT, BX |
| `rotated_rectangle` | 3 | M4 | |
| `circle` | 2 | M4 | |
| `ellipse` | 3 | M4 | |
| `triangle` | 3 | M4 | |
| `polyline` | N | M4 | |
| `path` | N | M4 | |
| `curve` | 3 | M4 | |
| `double_curve` | 4 | M4 | |
| `arc` | 3 | M4 | |
| `brush` | N | M4 | |
| `highlighter` | N | M4 | |

## Annotations (16)

| Id | Anchors | M | Also in |
|---|---|---|---|
| `text` | 1 | M4 | OT, BX |
| `anchored_text` | 1 (screen) | M4 | |
| `note` | 1 | M4 | BX |
| `anchored_note` | 1 (screen) | M4 | |
| `signpost` | 1 | M4 | |
| `callout` | 2 | M4 | BX |
| `balloon` | 1 | M4 | BX |
| `price_label` | 1 | M4 | |
| `price_note` | 2 | M4 | |
| `arrow_marker` | 2 | M4 | |
| `arrow_up` | 1 | M4 | BX |
| `arrow_down` | 1 | M4 | BX |
| `arrow_left` | 1 | M4 | |
| `arrow_right` | 1 | M4 | |
| `flag` | 1 | M4 | |
| `icon` | 1 | M4 | BX |

## Fibonacci (10)

| Id | Anchors | M | Also in |
|---|---|---|---|
| `fib_retracement` | 2 | M4 | OT, BX |
| `fib_trend_ext` | 3 | M5 | BX |
| `fib_channel` | 3 | M5 | |
| `fib_timezone` | 2 | M5 | |
| `fib_trend_time` | 3 | M5 | |
| `fib_speed_resist_fan` | 2 | M5 | |
| `fib_speed_resist_arcs` | 2 | M5 | |
| `fib_circles` | 2 | M5 | |
| `fib_spiral` | 2 | M5 | |
| `fib_wedge` | 3 | M5 | |

## Pitchforks and Gann (9)

| Id | Anchors | M | Also in |
|---|---|---|---|
| `pitchfork` | 3 | M5 | |
| `schiff_pitchfork` | 3 | M5 | |
| `schiff_pitchfork_modified` | 3 | M5 | |
| `inside_pitchfork` | 3 | M5 | |
| `pitchfan` | 3 | M5 | |
| `gannbox` | 2 | M5 | |
| `gannbox_square` | 2 | M5 | |
| `gannbox_fixed` | 2 | M5 | |
| `gannbox_fan` | 2 | M5 | |

## Patterns (11)

| Id | Anchors | M | Also in |
|---|---|---|---|
| `abcd_pattern` | 4 | M5 | BX |
| `xabcd_pattern` | 5 | M5 | BX |
| `cypher_pattern` | 5 | M5 | |
| `triangle_pattern` | 4 | M5 | BX |
| `3divers_pattern` | 7 | M5 | BX |
| `head_and_shoulders` | 7 | M5 | BX |
| `elliott_impulse_wave` | 6 | M5 | |
| `elliott_correction` | 4 | M5 | |
| `elliott_triangle_wave` | 6 | M5 | |
| `elliott_double_combo` | 4 | M5 | |
| `elliott_triple_combo` | 6 | M5 | |

## Cycles (3)

| Id | Anchors | M | Also in |
|---|---|---|---|
| `cyclic_lines` | 2 | M5 | |
| `time_cycles` | 2 | M5 | |
| `sine_line` | 2 | M5 | |

## Trading and measuring (11)

| Id | Anchors | M | Also in |
|---|---|---|---|
| `long_position` | 2 | M4 | OT |
| `short_position` | 2 | M4 | OT |
| `measure` | 2 | M4 | OT |
| `price_range` | 2 | M5 | |
| `date_range` | 2 | M5 | |
| `date_and_price_range` | 2 | M5 | |
| `forecast` | 2 | M5 | |
| `projection` | 3 | M5 | |
| `bars_pattern` | 2 | M5 | |
| `ghost_feed` | N | M5 | |
| `fixed_range_volume_profile` | 2 | M5 | |

## Cursor tools (5)

These change the pointer mode and create no drawing.

| Id | M |
|---|---|
| `cursor` | M4 |
| `dot` | M4 |
| `arrow_cursor` | M4 |
| `eraser` | M4 |
| `zoom` | M4 |

OpenTick's magnet (snap to open, high, low, close) is a mode of the drawing engine and ships in M4.

## Signal presets (bergix)

bergix's current shape script draws these from signal payloads. In nxaiTick they are presets: named combinations of catalog tools and indicators, configured from the bergix repository. They ship with the signal overlay in M5.

| Preset | Built from |
|---|---|
| `three_drives` | `3divers_pattern` with labels |
| `equal_leg_fib` | two `trend_line` legs and a `fib_trend_ext` |
| `fib_extension` | `fib_trend_ext` with extension levels |
| `ma_cross` | two moving-average indicators and an `arrow_up` / `arrow_down` |
| `rsi_divergence` | `trend_line` on price and on the RSI pane |
| `rsi_signal` | RSI indicator and a marker |
| `macd_divergence` | `trend_line` on price and on the MACD pane |
| `supply_demand_zone` | `rectangle` extended right, with a label |
| `entry_marker` | `arrow_up` / `arrow_down` at the entry point |

## Totals

| Family | Count |
|---|---|
| Lines | 14 |
| Shapes | 12 |
| Annotations | 16 |
| Fibonacci | 10 |
| Pitchforks and Gann | 9 |
| Patterns | 11 |
| Cycles | 3 |
| Trading and measuring | 11 |
| Cursor tools | 5 |
| **Total** | **91** |

M4 ships 51 of them and M5 ships 40.

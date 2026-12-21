# M7. Simulated broker and backtest: implementation plan

**Goal:** a simulated broker with realistic orders and costs, paper trading on a live or replayed chart, a strategy runtime in Rust and in the host language, metrics and reports, parameter sweeps, a command-line tool, and backtests shown on the chart.

**Acceptance (from the roadmap):** native and WebAssembly runs are byte-identical. The conservative preset reproduces bergix's Go engine trades on the same data. Throughput budget passes (10 million bars per second, simple strategy, native).

## Decisions

| Topic | Decision |
|---|---|
| Money | Fixed-point integers (`i64` with 8 decimal places for quantities and quote currency, `i128` for products). No floating point in balances, fills or fees, so results cannot drift and are identical on every target |
| One broker | The simulated broker is one implementation used by paper trading, replay and backtests. It consumes bar (and sub-bar or tick) events from the same `BarSink` path as indicators |
| Orders | Market, limit, stop, stop-limit; attached stop-loss and take-profit; trailing stop (distance or percent); reduce-only; partial close; one-cancels-other |
| Positions | Netting per symbol by default (one position, like futures); hedged mode optional. Leverage, initial and maintenance margin, liquidation at maintenance |
| Costs | Maker and taker fee rates, fixed spread or a spread series, slippage as ticks or percent, funding per interval (optional series) |
| Fill policy | Configurable, with presets. **Conservative** (matches bergix): decisions on closed bars only; market orders fill at the next bar's open; if a bar touches both stop and target, the stop fills. **Optimistic**: target first. **Path**: infer the intrabar path from open → nearer extreme → farther extreme → close. With sub-bars or ticks, the policy applies at that finer grain |
| Gaps | A stop or limit crossed by a gap fills at the open of the gapping bar, not at its own price, unless the policy says otherwise |
| Strategy contract | `on_bar(ctx)` with read access to bars, indicators (the same engine as the chart) and the account, and write access to orders. Strategies cannot see past the current bar; the series view they get is cut at the cursor |
| Strategy languages | Rust (a trait, fastest); host language (callbacks through the ABI: the core calls out once per bar with a compact snapshot; slower, same results); signal list (recorded entries with stop and targets, resolved against history) |
| Multi-timeframe | A strategy may request higher intervals of the same symbol; it sees only completed higher-interval bars |
| Metrics | Trade list, equity and drawdown curves, net profit, win rate, profit factor, expectancy, average win and loss, max drawdown (amount, percent, duration), Sharpe, Sortino, CAGR, exposure, fees paid. Ratios are computed in floating point from fixed-point inputs with a fixed operation order |
| Reports | JSON (the canonical output; byte-identical across targets) and a self-contained HTML report |
| Sweeps | A grid over parameters, run in parallel natively (threads) and in workers on the web; results as a table with the chosen metric |
| Command line | `nxt backtest`, `nxt sweep`, `nxt import` (CSV to the binary bar format), `nxt render` (a chart image; SVG first) |
| Visual backtest | Trades become markers and position boxes on a trades layer; a result can be opened in replay at any trade |
| Trading lines | Open orders and positions are lines on the chart with labels; dragging an order line modifies the order, dragging a stop or target line modifies it. The same lines serve a real broker adapter later |
| Two modules | The chart core stays a chart: at 248,033 bytes gzipped against its 256,000 budget there is no room for a broker and a backtester. The simulator and the backtester are a second WebAssembly module, `nxt-sim-wasm`, with the same C ABI shape and 8-byte framing as the chart (its protocol is `docs/reference/sim-protocol.md`, budget 120,000 bytes gzipped). The chart gets a **trading overlay** only: the host says what to draw (order lines, position lines, trades) and the chart draws them, hit-tests them and reports drags and clicks as events. The host carries state between the two modules; neither calls the other. A real broker adapter later talks to the same overlay |
| Overlay semantics | The chart never changes an order: a drag reports the price under the pointer (phase moving, then done or cancelled) and leaves the line at the dropped price until the host sends it again. Lines and trades respect the replay cursor. The overlay is in the drawings layer under the user's drawings; a dragged level moves to the overlay layer so a drag repaints only that layer |

## Amendment after the bergix survey

bergix has several backtest engines, and they fill differently (entry at the signal bar's close, at the next bar's open, or strict trade-through for limits). All of them resolve a bar that touches both stop and target as the stop. So "the conservative preset matches bergix" is replaced by: **one named preset per bergix engine** (`bergix-production`, `bergix-research`, `bergix-ict`), each reproducing that engine's trades on its fixtures, plus the general presets above. Indicator definitions differ between those engines too (several ATR variants); M3 implements the textbook definitions, and each preset names the variant it uses.

## Conformance with bergix

The bergix Go engine is read to extract its rules and to produce reference runs: the same bars and signals are fed to both engines and the trade lists compared (entry time and price, exit time and price, reason, result). The comparison data (bars, signals, expected trades) is stored as fixtures; no bergix code or configuration is copied into the repository.

## Wire format additions (summary)

Changed by the "Two modules" decision: the chart's tags are the trading overlay's; the broker's and the backtester's are the simulator module's own.

Chart core (`docs/reference/protocol.md`, "Trading overlay"):

| Tag | Name | Purpose |
|---|---|---|
| `0x0050` | SetOrderLine | An order line: side, kind (limit, stop, stop-limit, market not yet filled), price, second price, quantity and label texts, draggable and cancellable flags, the time it was placed |
| `0x0051` | RemoveOrderLine | |
| `0x0052` | SetPositionLine | A position line: side, average price, quantity and result texts with the result's sign, stop-loss and take-profit (each draggable or not), close button |
| `0x0053` | RemovePositionLine | |
| `0x0054` | SetTrades | Replace or append trades: entry, exit or open, side, result's sign, label |
| `0x0055` | ClearTrading | Orders, positions, trades, or any of them |
| `0x0240` | OrderLineDragged (event) | Id, which price, price, phase (moving, done, cancelled) |
| `0x0241` | OrderCancelClicked (event) | |
| `0x0242` | PositionCloseClicked (event) | |
| `0x0243` | PositionLevelDragged (event) | Id, stop-loss or take-profit, price, phase |
| `0x0244` | TradeClicked (event) | The trade's index |
| style 27–30 | SetStyle keys | Buy, sell, profit, loss |

Simulator module (`docs/reference/sim-protocol.md`):

| Tag | Name | Purpose |
|---|---|---|
| `0x0060` | SimConfigure | Account currency and balance, leverage, fees, spread, slippage, fill policy preset, position mode |
| `0x0061` | SimBars / `0x0062` SimTick | Bars and ticks for paper trading and for backtests |
| `0x0063` | OrderPlace / `0x0064` OrderModify / `0x0065` OrderCancel | Paper trading from the host |
| `0x0066` | PositionClose | Full or partial |
| `0x0067` | BacktestRun | Built-in strategy and its parameters as JSON, range, configuration |
| `0x0068` | StrategyReply | The orders of a host-language strategy for one bar |
| `0x0260`–`0x0263` | OrderUpdate, Fill, PositionUpdate, AccountUpdate (events) | Paper-trading state |
| `0x0264`, `0x0265` | BacktestProgress, BacktestResult (events) | The result is the canonical JSON the command line writes, byte for byte |
| `0x0266` | StrategyCall (event) | A host-language strategy's turn: the bar and the state |
| `0x0267` | SimRejected (event) | A command the simulator refused, and why |

## Crates

| Crate | M7 content |
|---|---|
| `nxt-sim` (new) | Fixed-point types, order book of resting orders, fill engine and policies, positions, margin, costs, account ledger |
| `nxt-backtest` (new) | Strategy trait and context, signal-list strategy, built-in example strategies, metrics, JSON and HTML reports, sweeps |
| `nxt-cli` (new) | The `nxt` binary |
| `nxt-scene` | The trading overlay: order lines, position lines, trade markers, their drags and clicks |
| `nxt-sim-abi` (new) | The simulator's C ABI and protocol, over `nxt-sim` and `nxt-backtest` |
| `nxt-sim-wasm` (new) | The simulator as a WebAssembly module |

## Tasks

| # | Task | Checks |
|---|---|---|
| 1 | Read bergix's backtest engine; write down its rules; produce fixtures | A rules document in `docs/reference/fill-policies.md` and fixtures under `fixtures/` |
| 2 | `nxt-sim`: fixed point, orders, fills, positions, costs | Unit tests per order type and policy; property tests: balance equals initial plus realized results minus fees after any sequence; no negative free margin without liquidation |
| 3 | `nxt-backtest`: strategies, metrics, reports | Hand-computed metric examples; conservative preset equals the bergix fixtures trade for trade |
| 4 | Determinism and throughput | The JSON result of the same run is byte-identical natively and in WebAssembly (checked in CI under Node); benchmark gate for bars per second |
| 5 | Protocol, scene: paper trading lines, trades layer | Golden frames; drag an order line changes the order |
| 6 | Host-language strategies and sweeps in workers | Same result as the Rust version of the same strategy |
| 7 | `nxt-cli` | End-to-end tests on fixture CSVs |
| 8 | Web host API and a backtest example page | Checked in a browser |
| 9 | Guides: paper trading, first backtest, strategy API, fills and costs, metrics, reports, visual backtest, command line, multi-timeframe | Guide examples checked in CI |

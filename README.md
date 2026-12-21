# nxaiTick

A fast, small, portable charting and market-simulation engine.

One Rust core draws charts, runs indicators, holds every drawing tool, replays candles and runs backtests. The same core runs in the browser (WebAssembly), in mobile and desktop apps (native library) and on servers (CLI). Any broker or exchange plugs in through a four-function data feed.

**Status: M10 done — ready for a first release.** A chart with fourteen chart types (including Renko, Kagi, Line Break and Point & Figure), panes, linear/log/percent/indexed scales, 22 built-in indicators plus Stochastic RSI, custom JavaScript indicators, 86 drawing tools, signal overlays, alerts, automatic detection of trend lines, channels, triangles, swings and levels, bar replay, paper trading and backtests runs in a browser (Canvas or WebGL2, on the page or in a Web Worker), in React and Next.js, in React Native, and natively from C, Go, Python, Swift and Kotlin, with one conformance suite proving every host gets the same bytes. `@nxai/tick-ui` adds a full terminal: toolbar, dialogs, multi-chart layouts, depth of market, watchlist, English and Persian (right to left, Jalali dates). Data comes from static arrays or live from Binance, Hyperliquid, any REST + WebSocket API, UDF or CSV; the `nxt` command line runs the same backtests natively with identical results. Results: [M1](docs/plans/m1-results.md), [M2](docs/plans/m2-results.md), [M3](docs/plans/m3-results.md), [M4](docs/plans/m4-results.md), [M5](docs/plans/m5-results.md), [M6](docs/plans/m6-results.md), [M7](docs/plans/m7-results.md), [M8](docs/plans/m8-results.md), [M9](docs/plans/m9-results.md), [M10](docs/plans/m10-results.md). Start with [choosing a package](docs/guides/00-start/choose-your-package.md) or [the first guide](docs/guides/00-start/install.md).

## Quick start

```sh
git clone https://github.com/rajabitr/nxaiTick.git
cd nxaiTick
pnpm install
pnpm run build
python3 -m http.server 8080
```

Then open <http://localhost:8080/examples/> for the example gallery, or <http://localhost:8080/examples/btcusdt/> for live BTCUSDT with detected channels, trend lines, triangles and Fibonacci levels. You need Node 22 or newer, pnpm and Rust ([Install the package](docs/guides/00-start/install.md) has the details). The guides are also published at <https://rajabitr.github.io/nxaiTick/>.

## Principles

1. **The core computes, the host paints.** All state and logic live in the Rust core. A host only feeds data in, forwards input events, and paints the display list the core returns. A new platform is a new painter, not a new chart.
2. **One clock, three drivers.** Live data, candle replay and backtesting drive the same engine. An indicator or a fill rule behaves identically in all three.
3. **Simple first, deep on demand.** One line mounts a chart. Every layer below that line is public and documented for people who need it.
4. **Budgets are tests.** Speed, memory and binary size have numeric targets, and CI fails when a change breaks one.
5. **Every task has a guide.** Each guide's example is compiled and run in CI, so a guide cannot describe an API that no longer exists.
6. **Original code only.** TradingView's library and OpenTick are references for *what* a chart should do. No code from either is copied.

## Plan documents

| Document | What it answers |
|---|---|
| [docs/plans/2026-12-20-nxaitick-design.md](docs/plans/2026-12-20-nxaitick-design.md) | Architecture, components, data flow, public API, error handling, testing, performance budgets |
| [docs/plans/roadmap.md](docs/plans/roadmap.md) | Milestones in order, with acceptance criteria and the guides each one ships |
| [docs/plans/2026-12-20-m0-foundations.md](docs/plans/2026-12-20-m0-foundations.md) | Task-by-task implementation plan for the first milestone |
| [docs/plans/drawing-tools-catalog.md](docs/plans/drawing-tools-catalog.md) | Every drawing tool to build, by family, with anchor counts and the milestone it lands in |
| [docs/plans/guides-index.md](docs/plans/guides-index.md) | Every guide file that will exist, and the template each one follows |
| [docs/plans/references-and-clean-room.md](docs/plans/references-and-clean-room.md) | What is learned from each reference project and the rules that keep the code original |

## Examples

Serve the repository root (`python3 -m http.server 8080`), then open:

- [examples/first-chart](examples/first-chart/): 5,000 bars, theme toggle, Fit.
- [examples/bars-100k](examples/bars-100k/): 100,000 bars and a frame-time benchmark.

See [examples/README.md](examples/README.md).

## Planned layout

```
nxaiTick/
├── crates/        Rust core (series, indicators, drawings, scene, replay, sim, backtest, abi, cli)
├── packages/      Hosts: @nxai/tick (web), tick-react, tick-react-native, feeds, ui
├── bindings/      Swift, Kotlin, Go, Python hosts (later milestones)
├── examples/      Runnable examples, one per guide
├── bench/         Benchmarks behind the performance budgets
├── tests/         Conformance: golden frames, cross-target determinism
└── docs/
    ├── plans/     This plan
    ├── guides/    One guide per task (written with each milestone)
    └── reference/ Protocol spec and generated API reference
```

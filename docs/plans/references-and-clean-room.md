# References and clean-room rules

nxaiTick is written from scratch. Two projects in the parent workspace are references for what a chart should do. Neither is a source of code.

## What each reference teaches

### TradingView charting library (`../tradingview-kit/`)

Version 22.032, as used in bergix.

| Take the idea | Do differently |
|---|---|
| The list of drawing tools users expect (91 ids) | Build every tool from a few shared geometry pieces in one small core |
| A data feed as a small interface the app implements | Four functions, and the core builds candles and resamples timeframes itself |
| Drawings created by code with points and style overrides | Drawings anchored in (time, price) with a typed, documented property schema per tool |
| Bar-indexed time axis without gaps | Same concept, own implementation |
| Chart types, panes, multiple scales, layouts, locales | Same feature set, phased |

Its weak points for bergix are size (8.5 MB on disk), an iframe whose look and behavior can only be changed through the options it exposes, access that depends on TradingView renewing it, and no replay or backtest API in this version.

### OpenTick (`../opentick/`)

MIT licensed.

| Take the idea | Do differently |
|---|---|
| A tiny core with no dependencies | Same goal, with size as a CI budget |
| Fixed-point money in the trading engine | Same |
| Replay, alerts and paper trading driven by one tick loop | Generalize to one clock with three drivers, and add backtesting |
| A provider trait for market data | A host-side feed interface so any platform's networking works |
| The same API served by a native binary or by the browser | One core compiled to both targets, so the engine is written once instead of twice |

Its limits for this project are a UI in a single hand-written page, 11 drawing tools, 8 indicators, and a native build restricted to x86-64 Linux.

### bergix's own shape script (`../tradingview-kit/nxc-chart-shapes/`)

This is the user's own code. Its signal payload format (numbered points chosen by a strategy id) is the compatibility target for the signal overlay.

## Rules

1. **No TradingView code enters this folder.** Not the bundles, not the type definitions, not snippets, not deobfuscated logic.
2. **Do not read the TradingView bundles to learn how something is implemented.** Work from public documentation, the public type names already listed in the catalog, and observable behavior.
3. **`tradingview-kit/` stays outside `nxaiTick/`** and is never committed to the nxaiTick repository.
4. **No OpenTick code is copied either**, although its license would allow it. If that ever changes, keep its MIT notice.
5. **Tool ids are generic industry names.** Using the same id for the same concept is for compatibility. Every implementation is original.
6. **bergix-specific material stays in the bergix repository:** API URLs, the strategy mapping, and the bergix feed adapter.
7. **Every third-party dependency is reviewed** for license and size before it is added. The core aims for none.

## Before the public release

- Re-read the license agreement signed with TradingView in January 2022. Check for any clause about building or publishing a competing charting product. This is a legal question for the user to settle, not something this plan can decide.
- Run an audit that the repository contains no file from `tradingview-kit/` and no secret.
- Credit OpenTick and TradingView as inspirations in the README without implying endorsement.

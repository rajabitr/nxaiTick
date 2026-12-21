# M10 results

Measured on 2026-12-21. Machine: Apple M4, 16 GB, macOS 15, Chromium 156, Node 22, pnpm 12, Rust stable.

## Acceptance

The roadmap says: a person who has never seen the project can install it from the guides, draw a chart, connect a feed, add drawings and run a backtest; everything is checked in CI; the release contents are in place.

| Criterion | How it was checked | Result |
|---|---|---|
| Install from a fresh clone | `git clone`, then the steps in `docs/guides/00-start/install.md` (`pnpm install`, `pnpm run build`), then `pnpm run ci` in that clone | Pass after two fixes (below) |
| Showcase sample | `examples/btcusdt/`: live BTCUSDT from Binance and four recordings; the detector draws a channel, a trend line, a wedge or triangle, a Fibonacci swing and levels, each with the reason it was drawn | Pass, checked in the browser live and offline |
| Every guide example runs | `tools/check-guides.mjs` | 206 guides, 195 examples run, 22 name-checked only, 0 problems |
| Every example page loads | `tools/examples-smoke.mjs`: imports, data files, a run in a fake browser | 0 errors, 8 notes (things a fake browser cannot do) |
| Documentation site | `pnpm run docs:build`, `pnpm run docs:check` | 221 pages, 0 broken links |
| Release audit | No code from the reference libraries, no secrets in history, licences, metadata, private product details | Pass after fixes; see "Before publishing" |

The fresh clone found two problems the working copy hid: the gallery did not list the new Stochastic RSI example, and the React example page needed a bundle that `pnpm run build` did not make. Both are fixed, and CI now runs the example smoke test, the showcase tests and the link check, so neither can come back unnoticed.

## Pattern detector, second version

The first showcase run found no channel on any recording and no trend line on 1h, and its 1h triangle accepted a low 1,428 USD below its lower line, because the tolerance was measured in ATR and the crash had inflated ATR.

| Change | Effect |
|---|---|
| Search windows ending at the last bar (about 60, 120, 250 bars and the whole range) | Recent, shorter channels and lines are found |
| Distances in units of the median true range | A crash no longer widens the tolerance |
| A line price closes decisively through is rejected | No boundary through a breakdown |
| Sensitivity only sets the score threshold | A higher sensitivity never loses a candidate (property test) |

Last 400 bars at sensitivity 0.75:

| Recording | Before | After |
|---|---|---|
| 15m | no channel | ascending triangle 0.64, ascending channel 0.46, support 0.49, swing 0.53, levels |
| 1h | descending triangle 0.79 through the crash low, no channel, no trend line | symmetrical triangle 0.80, ascending channel 0.69, rising wedge 0.63, support 0.47, swing 0.44, levels |
| 4h | swing only | descending channel 0.60, swing 0.77 |
| 1d | swing only | descending channel 0.56, swing 0.75 |

The cost: random walks now produce a candidate at the default threshold far more often (94 of 100 series of 1,000 bars, was 20). Short windows of noise look like short channels. Every clean synthetic pattern still scores above the 90th percentile of noise, and the guide says plainly that a score is a description of the geometry, not a prediction.

## API polish

From the lists of awkward places found while writing guides:

- One error model: anything the host can check at the call throws `TypeError` or `RangeError` with a message starting `nxaiTick:`; promise methods reject the same way; the `error` event carries only later failures.
- `loadLayout` fires `layout` once. `order:moving` / `position:moving` carry a drag, `order:drag` / `position:drag` only its end. `qty` replaces `quantityText`, which still works with a warning.
- `setCrosshairMode('normal' | 'magnet' | 'hidden')`, protocol command `0x0086`, with a new conformance case; all four bindings pass the 16 cases.
- React `type` accepts options; `mountTerminal({ persianChart: true })`; `plots()` entries have `role` and `column`; the drawing tool table is generated from the core.

## Sizes (gzip)

| Module | Size | Budget |
|---|---|---|
| `nxt.wasm` (chart core) | 220,123 | 228,000 |
| `nxt-detect.wasm` | 36,704 | 40,000 |
| `@nxai/tick` host | 32,300 | 32,768 |

The host budget went from 30,720 to 32,768 and the trading entry's from 6,144 to 4,096, because the order-line checks moved into the main entry so they can throw at the call. The sum is unchanged.

## Delivered

- `examples/btcusdt/`, `examples/index.html` (gallery), `tools/docs-site/` (site and link checker), `tools/examples-smoke.mjs`.
- `CHANGELOG.md`, `SECURITY.md`, `CONTRIBUTING.md`, `CODE_OF_CONDUCT.md`, `NOTICE`, `docs/versioning.md` (the protocol becomes version 1 at the first release).
- `.gitignore` rules for secrets and local tooling.

## Before publishing

Status at release: the public repository starts from one squashed commit with its dates in UTC, and the repository, homepage and Go module path (`github.com/rajabitr/nxaiTick/bindings/go`) are filled in. Packages stay unpublished (`publish = false`, `"private": true`) until a first version is tagged. The licence re-read remains with the owner.

These need the owner, not code:

- **History.** The earliest plan documents named a private product's endpoints. They are removed from the files, but they remain in old commits. The public repository should start from a single squashed commit of the current tree.
- **Reference library licence.** The owner should re-read the agreement signed for the reference charting library. nxaiTick contains none of its code, but a few public method names match on purpose (for example `getBars`) so existing feeds port easily.
- **Package metadata.** `publish = false` and `"private": true` stay until the repository address is known; then the repository, homepage and Go module path are filled in.
- **Commit time zone.** Commits carry the machine's time zone; squashing for the public repository can reset it.

## Open

- Persian digits on the chart itself (the UI has them).
- Real phones for React Native and the Android Kotlin painter; iOS slices of the Swift package.
- The dashboard in the product repository still uses the old library; the strategy screens can switch behind a flag.

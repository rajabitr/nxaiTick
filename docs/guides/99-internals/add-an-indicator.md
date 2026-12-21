# Add an indicator to the core

A checklist for a contributor who adds a built-in indicator, kind 24, to `crates/nxt-indicators`: the code, every test it must join, the generated tables, the protocol number, the guides and the size budget.

Not covered here: writing the indicator itself. [Write a custom indicator in Rust](../30-indicators/custom-rust.md) is the full walkthrough of the `Indicator` trait, `Info`, the replace rule and a test, with code that I built and ran. Read it first; this page is what is different when the indicator is built in.

I did not add an indicator while writing this page: the steps are read from the repository as it is now (23 built-ins), and the commands I name are the ones the repository's own scripts and comments name. Where I ran something, I say so.

## Built-in or custom?

| | Built-in | Custom (your own crate) |
|---|---|---|
| Kind number | the next one, 24 (1 to 23 are taken, below 1024 is reserved) | 1024 or more |
| Where the code lives | `crates/nxt-indicators/src/indicators/` | your crate |
| In the web host (`chart.addIndicator('name')`) | yes, through a generated table | no: the web host refuses unknown names |
| In the WebAssembly core, the C library, the backtester | yes | only in a build of your own |
| Costs | bytes in the core, against a budget | none for the others |

Choose built-in only when every host should have it.

## Steps

### 1. Write the type

Add it to the file of its family (`averages.rs`, `bands.rs`, `oscillators.rs`, `trend.rs`, `profile.rs`) or a new file declared in `indicators/mod.rs`, and export it there (`pub use`).

A built-in uses the crate's `streaming!` macro instead of writing the `Indicator` impl out. It needs a struct with the fields `bars: u64`, `out: [f64; N]` and `warmup: usize` and the methods `step(&mut self, &Bar)` (apply a bar, set `out`), `undo(&mut self)` (restore the state before the last `step`) and `clear(&mut self)`. `Wma` in `averages.rs` is the model: its `INFO`, `new`, `make`, `step`, `undo`, `clear` and then `streaming!(Wma, Wma::INFO);`. The macro also gives the `snapshot` method, behind the crate feature `snapshot` (which replay turns on).

Rules from the crate's README that a review will check:

- `update(New)` and `update(ReplaceLast)` cost `O(1)` amortized and allocate nothing after warm-up. (CCI and the volume profile are the two exceptions, and they are documented as such.)
- A replace, any number of times, ends in the same state **bit for bit** as feeding only the final bar.
- `NaN` while warming up.
- Float math through `libm`: `clippy.toml` of the crate disallows `f64::sqrt`, `powf`, `exp`, `ln`, `sin` and the rest, so that native and WebAssembly results are identical. `cargo clippy` fails on them.
- Sums with `Accumulator` or `MovingSum` (compensated), not a plain running `+=`, so that a long series does not drift.
- Parameters are `ParamSpec`s; the registry validates them before `make`.

### 2. Register it

In `src/registry.rs`, add `Entry { info: &Foo::INFO, make: Foo::make }` at the **end** of `BUILTINS`. The array is in kind order, and a test checks `info.kind == position + 1`. Fix the doc comments that count the built-ins ("The 23 built-in indicators", "A registry with the 23 built-in indicators").

### 3. Tests it must join

All of these are in `crates/nxt-indicators/tests/` unless said otherwise. Run them with `cargo test -p nxt-indicators`.

| File | What to add |
|---|---|
| `reference.rs` | A naive recomputation of the indicator from its definition (an arm of `reference(kind, params, bars)`). `every_indicator_matches_its_definition` loops over `cases()` and compares every output on the fixed series (2,400 bars with gaps, a flat stretch, a spike, prices near 1e-7) within 1e-9 relative. Write the naive version from the definition, using none of the crate's pieces. |
| `common/mod.rs` | Add `(24, vec![...])` rows to `cases()`: the defaults and every variant of every choice. `replace.rs`, `no_alloc.rs` and `determinism.rs` run over `cases()`, so one row gets the indicator the replace property test (random replaces equal the final bars bit for bit), the snapshot test, the no-allocation test and the output hash. |
| `determinism.rs` | `EXPECTED` is the FNV hash of every output of every case. It changes when you add a case: run the test, copy the printed `hash 0x…` into `EXPECTED`. The comment says the WebAssembly harness (outside the repository) must be run again to confirm the same number in WebAssembly. |
| `pieces.rs` | The test `registry_lists_the_23_builtins_in_kind_order` lists the names; add yours and change 23. |
| `published.rs` | Optional: a small example worked by hand. The file says why no published worked example is there: none could be verified. Do not copy a table from memory. |
| `crates/nxt-scene/tests/m3.rs` | `every_indicator()` loops `1..=22`; it was not updated for the 23rd, so extend it, so that the engine tests (follows updates as a full computation would) cover yours. |

Also look at the engine goldens in `crates/nxt-scene/tests/golden/` (`plot_*.txt`) if your indicator uses a plot kind or fill that no golden has. And `crates/nxt-conformance` holds the cases that all language bindings play; add one only if the wire behavior is new.

### 4. The generated tables and the host

The web host knows the built-ins from a table that is generated from the registry:

```
node tools/indicator-table.mjs          # checks packages/tick/src/indicators.ts against the registry
node tools/indicator-table.mjs --write  # writes it
```

It runs `tools/indicator-table`, a small Rust program that prints `BUILTINS` as JSON (it needs `cargo` on the PATH). The order of the plots there is fixed: the always-on outputs, then fill slots, then levels, then optional outputs ([the protocol reference](../../reference/protocol.md)). Names may only use `a-z`, `0-9` and `_`; an output drawn as a `Level` does not fit the table (use `Info.levels`).

Then update what names the indicators by hand:

- `packages/tick/test/sources.test.mjs` and `studies.test.mjs`: the list of all names, and the legend titles (`'STOCHRSI 3 3 14 14'`).
- `packages/tick-ui/src/indicator-dialog.ts`: the title `'ind.<name>'` and its group (`oscillators: 'rsi macd …'`); `packages/tick-ui/src/session.ts`: the short name in the legend if the name is not enough; `packages/tick-ui/src/locales/fa.ts`.
- `crates/nxt-indicators/README.md`: the table of the indicators, with kind, parameters and outputs.

### 5. The protocol number

`AddIndicator` carries `kind` as a `u32`. The protocol reference says "1 to 23 for the built-in ones": change it to 24 (`docs/reference/protocol.md`, the table of `0x0015 AddIndicator`) and, if the indicator has plots that change the order rules (a new kind of fill), the plot section above it. Kinds are forever: a released number is never reused for something else, because saved layouts and recorded command streams name indicators by it.

A protocol change updates three things together (the contributing rule): the code, the reference and the byte-exact tests. A new indicator does not change the wire format, only the table of kinds.

### 6. The guides

- `docs/guides/30-indicators/list/<name>.md`, in the template of the other 22: inputs, outputs, formula, an example. (The 23rd kind, `stochrsi`, has no page yet.)
- `examples/guides/indicator-<name>.html`, the example that page includes. The guide checker runs it.
- A row in `docs/guides/30-indicators/add-indicator.md`.
- `node tools/check-guides.mjs` must end with `0 problems`.

### 7. The size budget

The web core carries every indicator, and its budget is tight. `bench/budgets.json`:

| Budget | Limit (gzip) | In `dist` when I ran `node tools/size-check.mjs` |
|---|---|---|
| `wasm_core` | 256,000 | 250,124 |
| `web_studies` (studies, sources, the generated table) | 18,432 | 13,424 |

So the core has about 5,900 bytes left, for everything that is added to it, not for indicators alone. The history in `docs/plans/m*-results.md`: 41,271 at M1, 110,798 at M3 (the 22 indicators), 182,642 at M4 (after `wasm-opt -O3`), 240,027 at M5, 248,033 at M6 and 234,918 at M7. Measure before and after: `pnpm run build`, then `node tools/size-check.mjs --files`. The size is part of the review. Two knobs the repository already uses: `opt-level = "s"` for crates off the frame path (the root `Cargo.toml`, `[profile.release.package.nxt-indicators]`), and the `snapshot` feature (about 10 kB gzipped).

Also run the timings: `pnpm run bench`. The indicator benchmarks (`frame_100k_pan_10_indicators`, `tick_and_render_10_indicators`) must not move, and a new indicator should cost in the range of the others (2 to 10 ns per bar for most, 44 for Ichimoku, 452 for the volume profile, M3 results).

### 8. The whole run

`pnpm run ci` runs everything: lint (`cargo fmt --all --check`, clippy with warnings as errors), the Rust tests, the build, the web tests, the guide checker, the tool tests, the size check and the benchmark gates. CI's order is in [Build, test and submit a change](contributing.md). I did not run it for this page.

## Pitfalls

- Forgetting the hash. `determinism.rs` fails with the new number; that is expected, and the new number must also hold in WebAssembly.
- Placing the entry in the middle of `BUILTINS`. Kinds are positions.
- An optional output before a fixed one: the table generator refuses it.
- Counting by hand. Some tests and docs say 22 or 23: search for both when you add the 24th.
- Using `f64::sqrt` or `powf`: clippy fails; use `libm`.
- An indicator that works on new bars and breaks on a replace. The `cases()` row catches it; do not skip it.

## Related

- [Write a custom indicator in Rust](../30-indicators/custom-rust.md)
- [Read the budgets and run the benchmarks](performance.md)
- [Build, test and submit a change](contributing.md)
- [Add a drawing tool to the core](add-a-tool.md)

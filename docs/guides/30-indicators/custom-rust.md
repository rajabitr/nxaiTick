# Write a custom indicator in Rust

Write an indicator as a Rust type, register it under a kind number of 1024 or more, and the core makes it, updates it bar by bar and draws it like a built-in one.

## Example

<!-- example: examples/guides/custom-rust-use.rs -->
```rust
use body_indicator::Body;
use nxt_indicators::{Bar, Registry, UpdateKind};

fn main() {
    let mut registry = Registry::new(); // the 23 built-ins
    registry.register(Body::ENTRY).unwrap(); // plus kind 1024, "body"
    let mut body = registry.create_named("body", &[3.0]).unwrap(); // length 3
    for (i, close) in [11.0, 10.0, 13.0, 12.0].into_iter().enumerate() {
        let bar = Bar { time: i as i64 * 60_000, open: 10.0, high: 13.0, low: 9.0, close, volume: 1.0 };
        println!("bar {i}: {:?}", body.update(&bar, UpdateKind::New));
    }
}
```

**The guide checker does not compile this file.** It only compares the block with the file. I built and ran it, and the two files below, as a scratch crate outside the repository, with `nxt-indicators`, `nxt-scene`, `nxt-protocol` and `nxt-core` as path dependencies on this repository (Rust 1.88 or later; I used the toolchain from rustup). Its output:

```
bar 0: [1.0, NaN]
bar 1: [0.0, NaN]
bar 2: [3.0, 1.3333333333333333]
bar 3: [2.0, 1.6666666666666667]
```

The first number is the body of the candle (close minus open), the second the average of the last 3 bodies, `NaN` until there are 3.

## Result

The indicator is `Body` below: a histogram of candle bodies and a line with their average, in a pane of its own. This is the same indicator as the JavaScript example of [Write a custom indicator in JavaScript](custom-js.md), written for the Rust core. The test further down feeds it to a real engine and reads back the numbers the engine would draw.

## What you write

An indicator is a state machine: a type that implements `nxt_indicators::Indicator`, plus a constant `Info` that describes it. The whole file (90 lines, as I built it):

<!-- example: examples/guides/custom-rust-body.rs -->
```rust
//! A custom indicator: the body of each candle (close minus open) and its average.

use nxt_indicators::pieces::MovingSum;
use nxt_indicators::{
    Bar, Entry, Indicator, Info, OutputSpec, ParamError, ParamSpec, Placement, PlotKind, UpdateKind,
};

/// The kind number of the indicator. Kinds below 1024 belong to the built-in indicators.
pub const KIND: u32 = 1024;

#[derive(Clone, Debug)]
pub struct Body {
    sum: MovingSum,
    bars: u64,
    out: [f64; 2],
    warmup: usize,
}

impl Body {
    /// What the registry and the host know about it: name, parameters, outputs, placement.
    pub const INFO: Info = Info {
        kind: KIND,
        name: "body",
        title: "Candle Body",
        params: &[ParamSpec::int("length", 10.0, 1.0, 10_000.0)],
        outputs: &[
            OutputSpec::new("body", PlotKind::Histogram),
            OutputSpec::new("average", PlotKind::Line),
        ],
        fills: &[],
        levels: &[],
        placement: Placement::Pane,
    };

    pub fn new(length: usize) -> Body {
        Body {
            sum: MovingSum::new(length),
            bars: 0,
            out: [f64::NAN; 2],
            warmup: length - 1,
        }
    }

    /// The registry calls this with every parameter present and already checked.
    pub fn make(params: &[f64]) -> Result<Box<dyn Indicator>, ParamError> {
        Ok(Box::new(Body::new(params[0] as usize)))
    }

    /// The entry to give to `Registry::register`.
    pub const ENTRY: Entry = Entry {
        info: &Body::INFO,
        make: Body::make,
    };
}

impl Indicator for Body {
    fn update(&mut self, bar: &Bar, kind: UpdateKind) -> &[f64] {
        if kind == UpdateKind::ReplaceLast && self.bars > 0 {
            self.sum.undo(); // go back to the state before the bar that is replaced
        } else {
            self.bars += 1;
        }
        let body = bar.close - bar.open;
        self.sum.push(body);
        self.out = [body, self.sum.mean()]; // mean() is NaN until `length` bodies were pushed
        &self.out
    }

    fn reset(&mut self) {
        self.sum.clear();
        self.bars = 0;
        self.out = [f64::NAN; 2];
    }

    fn warmup(&self) -> usize {
        self.warmup
    }

    fn outputs(&self) -> &'static [OutputSpec] {
        Body::INFO.outputs
    }

    fn placement(&self) -> Placement {
        Body::INFO.placement
    }

    fn snapshot(&self) -> Option<Box<dyn Indicator>> {
        Some(Box::new(self.clone())) // replay keeps copies; without this it computes again from bar 0
    }
}
```

The parts:

- **`Info`** is everything static: `kind` (the number that names it on the wire), `name` (what a host passes, lowercase), `title`, the `params`, the `outputs`, band or cloud `fills`, fixed `levels` (such as RSI's 30 and 70) and the default `placement`: `Overlay` draws over the price, `Pane` in a pane of its own.
- **Parameters** all travel as `f64`. `ParamSpec::int(name, default, min, max)` is a whole number, `real` a real number, and `choice(name, default, &["a", "b"])` a choice whose value is an index. The registry checks them before your `make` runs: out of range, not whole, too many or a choice that does not exist are errors it reports (my test checks `0` and `2.5` for `length`). Missing trailing parameters take their defaults. So `make` can index `params[i]` and cast.
- **`update(bar, kind)`** takes one bar and returns one number per output, in the order of `outputs`. `NaN` means "no value yet".
- **The replace rule.** `UpdateKind::New` follows the bars seen so far. `UpdateKind::ReplaceLast` is a new version of the latest bar, as when a live candle ticks. After any number of replaces the state must be **bit for bit** what it would be if only the final version had ever arrived. The built-in indicators do it by saving what they need before each bar and restoring it on a replace. The pieces of `nxt_indicators::pieces` (`MovingSum`, `MovingVariance`, `Ring`, `Extremum`, `Accumulator`) each have `push` and `undo` for this: call `undo` once per replaced `push`, and keep the pairing by pushing every piece exactly once per bar (a `NaN` counts as a push). A `ReplaceLast` on an indicator that has seen no bar acts as `New`: that is the `self.bars > 0` check.
- **`reset`** forgets every bar. **`warmup`** says how many bars return `NaN` in some output before all are defined.
- **`snapshot`** is optional. Replay keeps copies of every indicator as checkpoints so that stepping back does not recompute from bar 0. Without it (the trait default returns `None`) replay still works, from the first bar each time.
- **Output kinds.** `PlotKind` is `Line`, `StepLine`, `Histogram`, `Columns`, `Dots`, `Level`, `Profile` or `Hidden`, the same list as the plot kinds in [JavaScript](custom-js.md).

A custom type cannot use the `streaming!` macro the built-ins use (it is private to the crate), so you write the `Indicator` impl out, as above. A built-in indicator that you may take as a model is `Wma` in `crates/nxt-indicators/src/indicators/averages.rs`.

## Register it and test it

`Registry::new()` holds the built-ins. `registry.register(Entry { info, make })` adds yours. The kind must be 1024 or more (`FIRST_CUSTOM_KIND`) and the kind and the name must be new: otherwise `RegisterError::ReservedKind`, `DuplicateKind` or `DuplicateName`.

The tests I ran, four of them, are the ones every indicator needs: the numbers by hand, the replace rule, the parameter checks, and the engine.

<!-- example: examples/guides/custom-rust-test.rs -->
```rust
use body_indicator::{Body, KIND};
use nxt_indicators::{Bar, Registry, UpdateKind};

fn bar(i: i64, open: f64, close: f64) -> Bar {
    Bar {
        time: i * 60_000,
        open,
        high: open.max(close),
        low: open.min(close),
        close,
        volume: 1.0,
    }
}

fn registry() -> Registry {
    let mut registry = Registry::new();
    registry.register(Body::ENTRY).unwrap();
    registry
}

#[test]
fn body_and_average() {
    let mut body = registry().create_named("body", &[3.0]).unwrap();
    let bars = [
        bar(0, 10.0, 11.0),
        bar(1, 11.0, 10.0),
        bar(2, 10.0, 13.0),
        bar(3, 13.0, 12.0),
    ];
    let rows: Vec<Vec<f64>> = bars
        .iter()
        .map(|b| body.update(b, UpdateKind::New).to_vec())
        .collect();
    assert_eq!(rows[0][0], 1.0);
    assert!(rows[0][1].is_nan() && rows[1][1].is_nan()); // warm-up: length 3 needs 3 bars
    assert_eq!(rows[2], vec![3.0, 1.0]); // (1 - 1 + 3) / 3
    assert_eq!(rows[3], vec![-1.0, 1.0 / 3.0]); // (-1 + 3 - 1) / 3
}

#[test]
fn replacing_the_last_bar_equals_feeding_only_its_final_version() {
    let registry = registry();
    let mut a = registry.create(KIND, &[2.0]).unwrap();
    let mut b = registry.create(KIND, &[2.0]).unwrap();
    a.update(&bar(0, 10.0, 11.0), UpdateKind::New);
    b.update(&bar(0, 10.0, 11.0), UpdateKind::New);
    a.update(&bar(1, 11.0, 15.0), UpdateKind::New); // a live candle passes through two versions
    a.update(&bar(1, 11.0, 9.0), UpdateKind::ReplaceLast);
    b.update(&bar(1, 11.0, 9.0), UpdateKind::New);
    let (x, y) = (
        a.update(&bar(1, 11.0, 12.0), UpdateKind::ReplaceLast)
            .to_vec(),
        b.update(&bar(1, 11.0, 12.0), UpdateKind::ReplaceLast)
            .to_vec(),
    );
    assert_eq!(
        x.iter().map(|v| v.to_bits()).collect::<Vec<_>>(),
        y.iter().map(|v| v.to_bits()).collect::<Vec<_>>()
    );
}

#[test]
fn parameters_are_checked_by_the_registry() {
    let registry = registry();
    assert!(registry.create_named("body", &[0.0]).is_err()); // below the minimum of 1
    assert!(registry.create_named("body", &[2.5]).is_err()); // not a whole number
    assert!(registry.create_named("body", &[]).is_ok()); // the default, 10
}

#[test]
fn the_engine_draws_it_from_a_registry() {
    use nxt_protocol::{encode_add_indicator, encode_resize, encode_set_bars, Side, Status};
    use nxt_scene::Engine;
    // The protocol has its own Bar type, with `time_ms`.
    let bars: Vec<nxt_protocol::Bar> = (0..30)
        .map(|i| {
            let (open, close) = (100.0 + i as f64, 101.0 + i as f64 + (i % 3) as f64);
            nxt_protocol::Bar {
                time_ms: i * 60_000,
                open,
                high: close + 1.0,
                low: open - 1.0,
                close,
                volume: 1.0,
            }
        })
        .collect();
    let mut engine = Engine::with_registry(registry());
    let mut commands = Vec::new();
    encode_resize(&mut commands, 800.0, 400.0, 1.0);
    encode_set_bars(&mut commands, 2, 60_000, &bars);
    encode_add_indicator(&mut commands, 7, KIND, 0xFFFF_FFFF, Side::Right, &[5.0]);
    assert_eq!(engine.submit(&commands), Status::Ok);
    engine.render();
    let body = engine.source_values(7, 0).unwrap();
    let average = engine.source_values(7, 1).unwrap();
    assert_eq!(body.len(), 30);
    assert_eq!(&body[..6], &[1.0, 2.0, 3.0, 1.0, 2.0, 3.0]);
    assert!(average[3].is_nan()); // length 5: the first 4 bars have no average
    assert_eq!(average[4], 9.0 / 5.0); // (1 + 2 + 3 + 1 + 2) / 5
}
```

All four passed (`cargo test`, 4 passed, 0 failed) and `cargo clippy --all-targets` was clean. The last test is the real check that the engine accepts your kind: `Engine::with_registry(registry)` is the engine of `nxt-scene` made with your registry, `AddIndicator` with kind 1024 and one parameter (length 5) adds it, and `engine.source_values(id, output)` reads the column of an output.

The built-in indicators have much stricter tests: against a naive recomputation, random replaces, a recorded hash, no allocation. See [Add an indicator to the core](../99-internals/add-an-indicator.md) for those, and copy the replace test of `crates/nxt-indicators/tests/replace.rs` for a heavier check of your own.

## Options

| Where | What | Notes |
|---|---|---|
| `Info.kind` | `u32`, 1024 or more | The number on the wire (`AddIndicator`, `kind`). |
| `Info.name` | lowercase string | What `create_named` takes. |
| `Info.placement` | `Overlay` or `Pane` | The default; the host may pass a pane. |
| `Info.fills` | list of `Fill { kind, a, b }` | A band or a cloud between outputs `a` and `b`. |
| `Info.levels` | list of `Level { name, value }` | Dashed horizontal lines. |
| `OutputSpec.when` | `Option<When>` | An output a parameter can switch off (RSI's `ma`). Optional outputs come last in `outputs`. |
| `Indicator::offset(output)` | `i32` | Draw the value of bar `i` at bar `i + offset` (Ichimoku). |
| `Indicator::profile()` | `Option<Profile>` | The data of a `PlotKind::Profile` output. |

## How it gets to a chart

Be careful here; this is as far as I could check.

- **Native, with the Rust engine.** `Engine::with_registry(registry)` is all there is: send the same commands a host sends. That is what the last test does.
- **The ready-made libraries do not have it.** The C library (`nxt-abi`, which `nxt-wasm` re-exports as the WebAssembly module) makes its engine in `nxt_engine_new` with `Engine::new()`, which has the built-ins only; the backtest runner makes `Registry::new()` too. To use yours in them you build your own copy of `nxt-abi` whose `nxt_engine_new` calls `Engine::with_registry(...)`. I did not do that.
- **The web host does not know the name.** `chart.addIndicator('body')` in `@nxai/tick` looks the name up in a table of the 23 built-ins that is generated from the registry (`packages/tick/src/indicators.ts`), and refuses any other name with `there is no such indicator`. A custom Rust kind needs a host that writes the `AddIndicator` command itself. For a browser use [JavaScript](custom-js.md), or add the indicator to the core ([Add an indicator to the core](../99-internals/add-an-indicator.md)).

## Events

An indicator that is refused (unknown kind, a parameter that is wrong) does not panic: the engine answers with a `SourceError` for that id and goes on.

## Pitfalls

- **Forgetting the replace rule.** An indicator that only works when every bar is new is wrong the moment it runs on a live candle. Write the replace test first.
- **A `make` that trusts nothing.** It does not need to: the registry has already checked the parameters. Checking again hides bugs in your `ParamSpec`s.
- **An output that is never `NaN`.** While the indicator warms up, return `NaN`, not 0: 0 is a value and would be drawn.
- **A `Level` output.** `PlotKind::Level` draws a horizontal line at the last value. For fixed levels use `Info.levels`.
- **Two `Bar` types.** `nxt_indicators::Bar` (alias of `nxt_core::Bar`, with `time`) is not `nxt_protocol::Bar` (with `time_ms`). Convert when you build commands, as the test does.
- **Math.** The built-ins use `libm` rather than the standard library's float functions so that results are identical natively and in WebAssembly (a test enforces it in the crate). If yours runs in both, do the same.

## Related

- [Write a custom indicator in JavaScript](custom-js.md)
- [Add an indicator to the core](../99-internals/add-an-indicator.md)
- [Read indicator values by code](read-values.md)
- [Add, configure and remove an indicator](add-indicator.md)

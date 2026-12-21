# Add a drawing tool to the core

How to add tool number 121 to `crates/nxt-drawings`: the tool itself, the tests it must join, and every table in the Rust core, the web host, the UI, the reference and the guides that names the tools. The example is a **price target**: a box from the first point to the second, a line through the target price to the edge of the plot, and the change in price and percent.

This page is about changing the core. If you only want a drawing made of drawings that already exist, you do not need it: [Write your own drawing tool](../40-drawings/custom-tool.md) shows how to do that from a page.

**What I ran.** I copied `crates/nxt-drawings` to a scratch folder outside the repository (with path dependencies on `nxt-protocol` and `nxt-patterns` of this repository), added the tool as below, and ran `cargo test` there. The nine generic tests of `tests/tools.rs` pass for the new tool and the two tests below pass. The rest of this page, the tables outside the crate, is read from the repository; I did not edit them, and I did not build the WebAssembly core with the new tool, so its size cost is not measured. Two things were off in the scratch copy, neither caused by the tool: `cargo clippy -- -D warnings` stops at `approx_constant` in `src/geom/spiral.rs` on the newest toolchain I had (the repository has its own toolchain file: use that one), and the test `the_detectors_candidates_become_drawings_as_they_are` reads a fixture by a path that does not exist in a copy.

## How a tool is made

A tool is a static `Tool` value in `crates/nxt-drawings/src/tools/`. It does not paint and does not hit-test: it turns its anchors into **geometry** (paths and text), and the engine paints, hit-tests, selects, drags, saves and undoes every tool the same way. So a new tool is a value with these fields:

| Field of `Tool` | Meaning |
|---|---|
| `id` | The number on the wire (`tools::id::*`). Unique and never reused. |
| `name` | The name in the host API and in saved JSON, lowercase with underscores. Unique. |
| `count` | `Exactly(n)`, `AtLeast(n)` or `Stroke`: how many anchors, and so how the pointer draws it (a drag for the first two of `Exactly`, a double click or Enter to finish `AtLeast`, a freehand drag for `Stroke`). |
| `screen` | `true` when the anchors are places on the plot, not times and prices (`anchored_text`, `anchored_note`). |
| `props` | The style keys it has (`PropKey`), in the order events and documents list them. A key not in the list is refused with `bad-property`. |
| `defaults` | A function that sets the tool's own defaults over `Style::default()`. |
| `build` | A function `fn(&mut Build)`: reads the anchors in pixels (`b.at(i)`) and adds pieces to `b.g`. |
| `handles`, `drag` | Optional. By default a tool has one handle per anchor, and dragging a handle moves that anchor. A rectangle has eight (`rectangle_handles` and `rectangle_drag` in `shapes.rs`). |

`Build` gives you the drawing's style (`b.style()`, and `b.stroke()` built from the line style), the plot rectangle (`b.plot()`), the chart (`b.shape.chart`: to turn times into bars or read bars), text measuring and helpers for boxes of text (`text_box`, `format_box`, `own_text`). `b.g` takes `segment`, `polyline`, `rect`, `rounded`, `ellipse`, `arrow_head`, `text` and a path builder (`begin`, `move_to`, `line_to`, `quad_to`, `cubic_to`, `close`, `end`). Colors are `0xRRGGBBAA`. Float functions must come from `libm`, as in every core crate.

## Step 1: the tool

A new file, `crates/nxt-drawings/src/tools/target.rs`. (`measuring.rs` would be the natural home of a measuring tool; a file of its own keeps the example small.)

```rust
//! A price target: the box from the first point to the second, a line through the target
//! price to the right edge of the plot, and the change from the first price to the second.

use nxt_protocol::{Align, Baseline, PropKey};

use super::{id, write_change, Build, Count, TextBox, Tool};
use crate::geom::Rect;
use crate::style::Style;

const PROPS: [PropKey; 6] = [
    PropKey::LineColor,
    PropKey::LineWidth,
    PropKey::LineDash,
    PropKey::FillColor,
    PropKey::TextColor,
    PropKey::FontSize,
];

fn defaults(style: &mut Style) {
    style.line_color = 0x10B9_81FF;
    style.line_width = 1.0;
    style.fill_color = 0x10B9_8122;
    style.text_color = 0x10B9_81FF;
    style.font_size = 12.0;
}

fn price_target(b: &mut Build<'_>) {
    let (p0, p1) = (b.at(0), b.at(1));
    let r = Rect::spanning(p0, p1);
    b.g.rect(r, b.style().fill_color, b.stroke());
    // The target line goes on to the edge of the plot.
    b.g.segment([p1[0], p1[1]], [b.plot().x1, p1[1]], b.stroke());
    let anchors = &b.shape.drawing.anchors;
    let (Some(from), Some(to)) = (anchors.first().copied(), anchors.get(1).copied()) else {
        return;
    };
    let style = b.style();
    let tb = TextBox {
        size: style.font_size as f32,
        color: style.text_color,
        background: 0,
        border: 0,
        pad: 2.0,
        radius: 0.0,
        align: Align::Left,
    };
    let (at, v) = if p1[1] <= p0[1] {
        ([r.x0 + 4.0, r.y0 - 2.0], Baseline::Bottom)
    } else {
        ([r.x0 + 4.0, r.y1 + 2.0], Baseline::Top)
    };
    b.format_box(at, Align::Left, v, tb, |out, chart, pane| {
        write_change(out, chart, pane, from.price, to.price);
    });
}

pub(super) static TOOLS: &[Tool] = &[Tool {
    id: id::PRICE_TARGET,
    name: "price_target",
    count: Count::Exactly(2),
    screen: false,
    props: &PROPS,
    defaults,
    build: price_target,
    handles: None,
    drag: None,
}];
```

Then three lines in `src/tools/mod.rs`:

```rust
mod target;                          // with the other `mod` lines
pub const PRICE_TARGET: u32 = 121;   // in `pub mod id`, after FIXED_RANGE_VOLUME_PROFILE = 120
        .chain(target::TOOLS)        // at the end of `all()`, which is ordered by number
```

`tools::all()` is the only list the engine reads. `find`, `by_name`, the check of a tool number by the engine, and the JSON import and export all go through it.

## Step 2: the tests

`crates/nxt-drawings/tests/tools.rs` runs a table of checks for **every** tool in `all()`: create by code with its defaults, create with the pointer, create with a finger, hit on its geometry and miss away from it, move every handle (and undo puts it back), drag by the body, and a JSON round trip. The new tool joins them by being in the list. One test counts the tools and needs the new numbers: in `there_are_91_tools_with_unique_numbers_and_names`, `86` becomes `87`, `91` becomes `92` (three times) and `ids[..86]` becomes `ids[..87]`. Set `NXT_TOOL=price_target` to run the table for one tool.

The generic table cannot know what your tool should draw, so add a test of its own. `tests/target.rs` (the helpers `Rig` and `TestMeasure` are in `tests/common`; `m5_measuring.rs` is built the same way):

```rust
//! The price target: its box and line, and the label with the change.

mod common;

use common::{Rig, TestMeasure, MINUTE, T0};
use nxt_drawings::geom::Piece;
use nxt_drawings::tools::by_name;
use nxt_protocol::{encode_add_drawing, Anchor, DrawingHeader};

const ID: u32 = 7;

fn at(bar: i64, price: f64) -> Anchor {
    Anchor {
        time_ms: T0 + bar * MINUTE,
        price,
    }
}

fn rig_with(from: Anchor, to: Anchor) -> Rig {
    let mut rig = Rig::new();
    let tool = by_name("price_target").expect("the tool is registered");
    rig.with(|b| {
        encode_add_drawing(
            b,
            &DrawingHeader {
                id: ID,
                tool: tool.id,
                pane: 0,
                flags: 0,
                z: 0,
            },
            &[from, to],
            &[],
        )
    });
    rig.engine
        .hit_test(&rig.chart, &mut TestMeasure, [-50.0, -50.0]); // builds the geometry
    rig
}

fn texts(rig: &Rig) -> Vec<String> {
    let (g, range) = rig.engine.geometry(ID).expect("built");
    g.pieces[range]
        .iter()
        .filter_map(|p| match p {
            Piece::Text { text, .. } => Some(g.text_of(text).to_string()),
            Piece::Path { .. } => None,
        })
        .collect()
}

#[test]
fn it_draws_a_box_a_line_and_the_change() {
    let rig = rig_with(at(10, 100.0), at(30, 110.0));
    let (_, range) = rig.engine.geometry(ID).expect("built");
    // The box, the line to the edge of the plot, and one piece of text.
    assert_eq!(range.len(), 3);
    assert_eq!(texts(&rig), vec!["+10.00 (+10.00%)".to_string()]);
}

#[test]
fn a_target_below_the_start_has_a_negative_change() {
    let rig = rig_with(at(10, 100.0), at(30, 90.0));
    assert_eq!(texts(&rig), vec!["-10.00 (-10.00%)".to_string()]);
}
```

Both pass: the tool makes three pieces (box, line, text) and the label of a rise from 100 to 110 reads `+10.00 (+10.00%)`.

Tests of other crates that name the tools:

- `crates/nxt-scene/tests/common/scenes.rs`: a golden scene for every tool. Add `tool_price_target = "price_target"` to the list at the end (a macro makes the scene) and a `Scene { name: "tool_price_target", play: tool_price_target }` entry. A scene places the tool's anchors in a spread over the chart; if yours must be placed with meaning (a target above its start), add an arm to `scenes/m5_measuring.rs`, such as `"price_target" => Some(vec![at(18, 97.0), at(36, 101.0)])`.
- `crates/nxt-scene/tests/golden.rs`: the list of golden tests, one line per scene (`tool_price_target,`). Write the golden file with `NXT_BLESS=1 cargo test -p nxt-scene --test golden`, **read the diff** (it is a readable transcript of the frame), and set `NXT_PICTURES=<folder>` to write each frame as text that you can turn into an image and look at. The file in `tests/golden/` is the proof that the frame is right: do not bless what you have not looked at.
- `crates/nxt-bench/src/main.rs`: `m5_tool(id)` picks the M5 tools by number range for the many-drawings benchmarks (`71..=107` and `113..=120`). Extend it if the tool should be in them.
- `packages/tick/test/drawings.test.mjs` asserts that the host knows 86 tools; make it 87.

## Step 3: the tables outside the crate

| Where | What |
|---|---|
| `packages/tick/src/drawing-protocol.ts` | `TOOLS`: the string `'… 120 fixed_range_volume_profile'`; add `,121 price_target`. The host checks names with it before it sends a command. It is **written by hand**, not generated, so only a test tells you it is out of date. `SCREEN_TOOLS` lists the tools with screen anchors. |
| `packages/tick-ui/src/tools.ts` | `TOOL_GROUPS`: the toolbar group the tool is in (a string of names for each group; here `measure`). |
| `packages/tick-ui/src/icons.ts` | The icon: an SVG path `d` in a 20 × 20 box, by tool name. |
| `packages/tick-ui/src/locales/fa.ts`, `i18n.ts` | The name shown in the tooltip, `'tool.price_target'`. |
| `docs/reference/protocol.md` | The table of tools in "Drawings": number, name, anchors, `data` or `screen`, the property keys (here `1, 2, 3, 4, 5, 6`), and the counts in the text. A protocol change updates the code, this reference and the byte-exact tests together. |
| `docs/plans/drawing-tools-catalog.md` | The catalog: id, anchors, milestone. |
| `docs/guides/40-drawings/tools/price_target.md` and `examples/guides/drawing-price-target.html` | One guide for each tool, in the template of the others, with an example the guide checker runs. Also a row in the table of `docs/guides/40-drawings/overview.md` and its counts (91 names, 86 that draw). |
| `examples/drawings/index.html` | The page that places every tool, by group. |

Search for the name of the last tool added (`ghost_feed` or `fixed_range_volume_profile`) to find them all. It is in about 20 files besides the generated `dist` of the packages.

## Step 4: size and speed

The core's budget is 256,000 bytes gzipped and 250,124 were used when I looked (see [Read the budgets and run the benchmarks](performance.md)). A tool is small, but 5,876 bytes is all the room there is, for everything. `nxt-drawings` is built with `opt-level = "s"` for this reason (root `Cargo.toml`). After `pnpm run build`, run `node tools/size-check.mjs --files`, and look at `web_drawings` (limit 12,288, 11,538 used: the names table has 750 bytes of room). Run `pnpm run bench`: `frame_100k_pan_200_drawings` is where a slow `build` shows.

## What I did not check

- That the tool's picture looks right in a browser. The geometry is tested; it was not looked at.
- The size of the WebAssembly core with the tool.
- The host, UI, reference and guide steps. I read them from the repository and did not make those edits.
- A tool with its own `handles` and `drag`. The example has none. Read `rectangle_handles` and `rectangle_drag`, and `channel_handles` in `lines.rs`, before you write one.

## Pitfalls

- **A tool number is forever.** Do not renumber, and do not reuse the number of a removed tool: recorded commands and signal payloads may hold it.
- **Painting in `build`.** There is none. Add pieces to `b.g`. The painter and the hit test see only the pieces.
- **A property that has no key.** A `PropKey` must exist in `nxt-protocol` and in the reference's table. A new kind of property is a protocol change.
- **`b.at(i)` past the end.** It gives the last anchor. A tool that reads `drawing.anchors` by index should check them, as the example does with `let … else`.
- **Forgetting a list the host reads.** The core accepts the tool, the web host refuses its name (`TOOLS`), and the toolbar does not show it (`TOOL_GROUPS`).
- **Sizing text by guess.** Text is measured by the host: use `format_box` and `text_box`, which measure.

## Related

- [Write your own drawing tool](../40-drawings/custom-tool.md)
- [How drawings work: anchors, handles, style](../40-drawings/overview.md)
- [Read the budgets and run the benchmarks](performance.md)
- [Add an indicator to the core](add-an-indicator.md)

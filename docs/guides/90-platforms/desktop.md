# Put the chart in a desktop app

Four ways to run nxaiTick in a program for Windows, macOS or Linux, from the least work to the most. Only the C and Rust routes were run for this guide.

## Example

<!-- example: examples/guides/desktop-c.c -->
```c
#include <stdio.h>
#include <string.h>
#include "nxaitick.h"

int main(void) {
    uint32_t chart = nxt_engine_new();
    /* Resize to 800 x 400 at a pixel ratio of 1: tag 1, 16 bytes of payload. */
    static const uint8_t resize[24] = {1, 0, 0, 0, 16, 0, 0, 0, 0, 0, 72, 68, 0, 0, 200, 67, 0, 0, 128, 63, 0, 0, 0, 0};
    memcpy(nxt_input_reserve(chart, sizeof resize), resize, sizeof resize);
    nxt_input_submit(chart, sizeof resize);
    nxt_render(chart);
    printf("%u bytes of display list, %u bytes of events\n", nxt_display_len(chart), nxt_events_len(chart));
    nxt_engine_free(chart);
    return 0;
}
```

This is the whole of the native C route: create a chart, send it a `Resize` command, render, and read how big the answer is. I built the libraries with `cargo build --release -p nxt-abi`, compiled the program with `cc -I include desktop-c.c target/release/libnxt_abi.a -o desk`, and ran it on macOS (arm64). It printed:

```
136 bytes of display list, 0 bytes of events
```

The same numbers as the Python example of [Write a host for a new platform](write-a-host.md): the first frame of an 800 × 400 chart with no data. The 24 bytes of `resize` are a message: tag `1`, 16 bytes of payload, then three `f32` (800, 400, 1) and four zero bytes.

## Result

A program that holds a chart and has its first display list. The display list is bytes that your program paints; this example does not paint. Linking on Linux and Windows is in [Native libraries and C headers](../../../include/README.md); only macOS was run.

## Which route

| Route | What you write | Fonts and painting | Status here |
|---|---|---|---|
| Electron or Tauri with the web chart | A window that loads the chart page | The browser's | Not run (neither is installed). The page itself is what the guide checker runs. |
| A native Rust program | A paint loop over `nxt-scene` | You paint | The loop below was run; nothing was painted. |
| A native program in C, C++, Go, Swift or Kotlin | A paint loop over the C functions | You paint, or use a binding's painter | The C program above was run. Swift and Kotlin painters ran for [Render chart images on a server](server-images.md). |
| The command line | `nxt`, for backtests only | None | Run, see [Run backtests from the command line](../80-backtest/cli.md). |

## Electron or Tauri: the web chart in a window

The shortest way to a desktop app is the web chart inside a window. Both frameworks show a web page: Electron with Chromium, Tauri with the system's web view. Whatever [Mount a chart in React](../00-start/first-chart-react.md) or [Install the package](../00-start/install.md) gives you in a browser, it gives you in the window.

The one thing to arrange is how the page gets `nxt.wasm`. The chart fetches the file ([Install the package](../00-start/install.md): "Opening the page from `file://` fails"), so the window should load the page from an origin. Here is an Electron main process that does so with a custom `app://` protocol:

<!-- example: examples/guides/desktop-electron.js -->
```js
// main.js of an Electron app. NOT RUN: Electron is not installed on the machine that wrote this guide.
const { app, BrowserWindow, protocol, net } = require('electron');
const path = require('node:path');
const { pathToFileURL } = require('node:url');

protocol.registerSchemesAsPrivileged([{ scheme: 'app', privileges: { standard: true, secure: true } }]);
app.whenReady().then(() => {
  // Serve the built folder (index.html, the bundle, nxt.wasm) from app://chart/ instead of file://.
  protocol.handle('app', (request) => net.fetch(pathToFileURL(path.join(__dirname, 'dist', new URL(request.url).pathname)).href));
  new BrowserWindow({ width: 1100, height: 700 }).loadURL('app://chart/index.html');
});
```

**This was not run.** I wrote it from Electron's documented `protocol.handle` and `net.fetch`, and could not check it against a running Electron. Treat it as the shape of the solution: serve the built `dist` folder from a scheme or from a local HTTP server, and give the chart the file by URL or bytes (the `wasm` option of `createChart`) if you serve it somewhere else.

For Tauri, the same idea is `frontendDist` in `tauri.conf.json` pointing at the build of your page; Tauri serves it from its own origin. I did not try Tauri either.

What a window gives you that a tab does not: your Node or Rust code can hold the feed and the keys, and pass data to the page. A broker adapter ([Connect a broker to the order lines](../70-trading/broker-adapter.md)) or a data feed ([Write an adapter for your own broker](../10-data/write-an-adapter.md)) is the same code in both.

## A native Rust program

For a program in Rust there is no need for the C layer: `nxt-scene` has the engine as a Rust type, and `nxt-protocol` has the command builders and the display list reader. (`nxt-abi` is the C layer over the same engine; its functions are ordinary Rust functions too, but they return raw pointers that you can read only with `unsafe`.) This crate, in a scratch folder with path dependencies on the two crates of this checkout, ran:

<!-- example: examples/guides/desktop-native.rs -->
```rust
use nxt_protocol::{
    decode_display_list, decode_events, encode_resize, encode_set_bars, encode_text_metrics, Bar,
    DrawOp, Event, Status,
};
use nxt_scene::Engine;

fn main() {
    let bars: Vec<Bar> = (0..120)
        .map(|i| {
            let c = 100.0 + i as f64;
            Bar {
                time_ms: 1_767_225_600_000 + i * 60_000,
                open: c,
                high: c + 1.0,
                low: c - 1.0,
                close: c + 0.5,
                volume: 10.0,
            }
        })
        .collect();
    let mut commands = Vec::new();
    encode_resize(&mut commands, 800.0, 400.0, 1.0);
    encode_set_bars(&mut commands, 2, 60_000, &bars);

    let mut engine = Engine::new();
    assert_eq!(engine.submit(&commands), Status::Ok);
    // The paint loop: render, answer every MeasureText with the width in your font, render again.
    for pass in 1..=2 {
        let frame = engine.render().to_vec();
        let ops = decode_display_list(&frame).unwrap();
        let events = decode_events(engine.events_bytes()).unwrap();
        println!(
            "pass {pass}: {} bytes, {} operations, {} events",
            frame.len(),
            ops.len(),
            events.len()
        );
        let mut answers = Vec::new();
        for event in events {
            if let Event::MeasureText { font, size, text } = event {
                let width = text.chars().count() as f32 * size * 7.0 / 12.0; // your font's measure goes here
                encode_text_metrics(&mut answers, font, size, width, &text);
            }
        }
        if answers.is_empty() {
            let texts = ops
                .iter()
                .filter(|op| matches!(op, DrawOp::Text { .. }))
                .count();
            println!("done: {texts} texts to draw");
            break;
        }
        assert_eq!(engine.submit(&answers), Status::Ok);
    }
}
```

```
pass 1: 7360 bytes, 38 operations, 26 events
pass 2: 7360 bytes, 38 operations, 0 events
done: 26 texts to draw
```

The first render asks, with 26 `MeasureText` events, how wide each text is; the program answers each with `encode_text_metrics` and renders again, and the second render has no questions left. That is the paint loop of [Write a host for a new platform](write-a-host.md). The width here is the stand-in of the conformance suite (7 × size / 12 per character); a real program measures with its font. It then has 38 operations to paint with whatever it has: a GPU library, a software canvas, a UI toolkit. Nothing is painted in this example, and I did not look for a Rust painter.

## The C ABI from another language

Any language with a C foreign function interface can call the ten functions. The repository has bindings that do it: [Go](go.md), [Python](python.md), [Swift](swift.md) and [Kotlin](kotlin.md). Swift and Kotlin come with a painter; Python and Go do not paint ([Render chart images on a server](server-images.md)).

## Pitfalls

- **`file://` in a window.** The chart loads `nxt.wasm` by `fetch`. Serve the page from an origin.
- **The display list is not a picture.** The C and Rust routes give you operations to paint. Without a painter you have a chart that nobody can see.
- **Text is yours to measure.** If the width you answer is not the width you paint, labels overlap or have gaps.
- **Shipping the libraries.** On macOS a shared library has the absolute path of its build as its install name; give it a relative one before you ship it ([Native libraries and C headers](../../../include/README.md)).
- **Only macOS was run.** Linux and Windows linking is as the header README says; nobody here built it.

## Related

- [Write a host for a new platform](write-a-host.md)
- [Native libraries and C headers](../../../include/README.md)
- [Render chart images on a server](server-images.md)
- [Show the chart in React Native](react-native.md)
- [Install the package](../00-start/install.md)

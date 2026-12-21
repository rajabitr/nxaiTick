# Understand core, host and display list

nxaiTick is a Rust core that decides what to draw and a small host that draws it.

## Example

```js
import { Engine } from '@nxai/tick';

const engine = await Engine.load(wasmBytes);  // the core
engine.resize(800, 400, devicePixelRatio);    // a command goes in
engine.paint(ctx);                            // a display list comes out and is painted
engine.free();
```

Run the full page: `examples/first-chart/`.

## How it fits together

| Piece | Where | Job |
|---|---|---|
| `nxt-protocol` | `crates/nxt-protocol` | The byte format of commands and draw operations |
| `nxt-scene` | `crates/nxt-scene` | Holds state, builds the display list |
| `nxt-abi` | `crates/nxt-abi` | The eight C functions a host calls |
| `nxt-wasm` | `crates/nxt-wasm` | Links `nxt-abi` as the WebAssembly module `nxt.wasm` |
| `@nxai/tick` | `packages/tick` | Web host: loads the core, sends commands, paints to a canvas |

A frame is three steps:

1. The host writes commands into a buffer the core reserved.
2. The core builds a display list.
3. The host paints the display list straight from the core's memory, without copying it.

A host names an engine by a handle, which is a 32-bit number. The core checks every handle, so a freed or invented one is reported as an error and never touches memory.

## Why it is built this way

- A new platform needs only a painter. Chart logic is never rewritten.
- The display list is plain bytes, so a test can compare a frame byte for byte.
- The same core runs in a browser, in a native app and on a server.

## Pitfalls

- **Do not keep a view of WebAssembly memory across a call.** A call can grow memory and detach the view. Create the view after the last call into the core.
- **A frame is valid only until the next render or free of that engine.** Paint it first.
- **Painters skip draw tags they do not know**, but stop with an error at a message whose framing is wrong.

## Related

- [Protocol specification](../../reference/protocol.md)
- [Contributing](contributing.md)

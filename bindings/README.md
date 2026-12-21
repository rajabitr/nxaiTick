# Language bindings

Bindings of nxaiTick's native core for languages other than C and JavaScript. Each one wraps the C ABI of [include/](../include/README.md) (`nxaitick.h` for the chart, `nxaitick_sim.h` for the simulator and backtester). Each has:

- an engine type: create and free an engine, submit commands, render, read the display list and the events, and `frame`, the paint loop of the protocol (submit, render, answer `MeasureText`, render again);
- a command builder with methods for the common commands, and a generic one for any tag;
- typed readers for draw operations and events, which check the framing and the frame rules;
- the simulator: configure, feed bars, run a built-in backtest, get the report JSON;
- a conformance runner that plays every case in [conformance/](../conformance/README.md) through the binding and compares statuses, display lists and events byte for byte;
- tests, a sample, and a README with install, linking and test commands.

`testdata/protocol-examples.json` holds the byte examples of the [protocol reference](../docs/reference/protocol.md); every binding's tests build and read them.

## Status

Checked on macOS 15 (arm64) on 2026-12-20, against the native libraries built with default features (`detect` and `replay`).

| Binding | Mechanism | Conformance | Backtest report | Sample | Not done |
|---|---|---|---|---|---|
| [Go](go/README.md) | cgo | 16 passed, 0 skipped (15 passed, `detect` skipped with `-features replay`) | byte-identical to `nxt backtest --json` (26,715 bytes) | `examples/summary`: frame and backtest summary, run | The pure-Go path through the WebAssembly core with wazero is not written. |
| [Python](python/README.md) | `ctypes` | 16 passed, 0 skipped (15 passed, `detect` skipped with `--features replay`) | byte-identical | `examples/summary.py`: same output as Go, run | Run with Python 3.14 only. |
| [Swift](swift/README.md) | SwiftPM system library | 16 passed, 0 skipped (15 passed, `detect` skipped with `--features replay`) | byte-identical | `nxt-render`: Core Graphics PNG of the BTCUSDT sample, run and looked at | macOS only. No iOS build: the iOS Rust targets are not installed here, so there is no iOS sample app. |
| [Kotlin](kotlin/README.md) | Java FFM API (Java 22+) | 16 passed, 0 skipped (15 passed, `detect` skipped with `--features replay`) | byte-identical | `RenderSample`: Java2D PNG of the BTCUSDT sample, run and looked at | Built with `kotlinc` and a shell script, no Gradle. Not on Android (no FFM there). |

Versions used: Go 1.25.6, Python 3.14.4, Swift 6.2.4 (Xcode), Kotlin 2.5.0 with OpenJDK 27.0.1.

The guides are in [docs/guides/90-platforms](../docs/guides/90-platforms/write-a-host.md), with one per binding and one on writing a host for a new platform.

## Running every check

From the repository root, after `cargo build --release -p nxt-abi -p nxt-sim-abi -p nxt-cli`:

```sh
L=$PWD/target/release
(cd bindings/python && NXAITICK_LIB_DIR=$L NXT_BIN=$L/nxt python3 -m unittest discover -s tests && NXAITICK_LIB_DIR=$L python3 -m nxaitick.conformance)
(cd bindings/go && CGO_LDFLAGS="-L$L -Wl,-rpath,$L" NXT_BIN=$L/nxt go test ./... && CGO_LDFLAGS="-L$L -Wl,-rpath,$L" go run ./cmd/nxt-conformance)
(cd bindings/swift && NXT_BIN=$L/nxt swift test -Xlinker -L$L -Xlinker -rpath -Xlinker $L && swift run -Xlinker -L$L -Xlinker -rpath -Xlinker $L nxt-conformance)
(cd bindings/kotlin && NXAITICK_LIB_DIR=$L NXT_BIN=$L/nxt ./build.sh test)
```

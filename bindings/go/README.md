# nxaitick for Go

A Go binding for the native core of nxaiTick, through cgo and the C ABI (`include/nxaitick.h`, `include/nxaitick_sim.h`). Module `nxaitick`, Go 1.22 or later, no dependencies.

- `Engine`: one chart. `Send` queues commands, `Frame(measure)` runs the paint loop of the protocol (submit, render, answer `MeasureText`, render again) and returns the display list and the events. `SubmitBytes`, `Submit(tag, payload)`, `Render`, `DisplayList`, `EventsBytes` and `Events` are the C calls one to one.
- `Commands`: a builder with a method for each common command (`Resize`, `SetBars`, `UpdateBars`, `Tick`, `SetSymbol`, `SetChartType`, `SetDerivedChartType`, `AddIndicator`, `AddDrawing`, `SetSignals`, `SetSignalMap`, the replay commands, `QueryValues`, and others) and `Raw(tag, flags, payload)` for every other command.
- `DecodeDisplayList` and `DecodeEvents`: typed draw operations (`RectBatch`, `Lines`, `Text`, `Polyline`, `Polygon`, `Path`, `Layer`, `ClipSet`, `ClipClear`) and events (`MeasureText`, `Values`, `Drawing`, `AlertFired`, `ReplayState`, and the rest). Unknown tags come back as `Unknown`; a broken frame returns an error wrapping `ErrProtocol`.
- `Simulator`: the paper broker and the backtester. `Backtest(bars, strategy, params, config, options)` returns the report JSON, byte for byte what `nxt backtest --json` writes.

The headers are copied into this folder (cgo rejects include paths with parentheses, which the checkout's path may have). A test checks that the copies equal `include/`.

The roadmap also names a pure-Go path that runs the WebAssembly core with wazero. It is not written; this binding needs cgo.

## Install

1. Build the native libraries ([include/README.md](../../include/README.md#building)):

   ```sh
   cargo build --release -p nxt-abi -p nxt-sim-abi
   ```

2. Add the module to yours (`go mod edit -replace github.com/rajabitr/nxaiTick/bindings/go=../path/to/bindings/go` and `require github.com/rajabitr/nxaiTick/bindings/go v0.0.0`).

3. Link the libraries. With the shared libraries, set the linker flags for cgo:

   ```sh
   export CGO_LDFLAGS="-L$PWD/target/release -Wl,-rpath,$PWD/target/release"
   ```

   For a program that carries the core inside it, link the static libraries instead: copy `libnxt_abi.a` and `libnxt_sim_abi.a` to a folder with no shared ones next to them and point `-L` at it. On Linux add the system libraries that [Linking](../../include/README.md#linking) lists. Only the shared libraries were tried here (macOS, arm64).

## Example

```go
package main

import (
	"fmt"
	nxaitick "github.com/rajabitr/nxaiTick/bindings/go"
)

func main() {
	chart, _ := nxaitick.NewEngine()
	defer chart.Close()
	bars := []nxaitick.Bar{{Time: 1767225600000, Open: 100, High: 110.5, Low: 99.5, Close: 105.25, Volume: 1200}, {Time: 1767225660000, Open: 105.25, High: 106, Low: 104, Close: 104.5, Volume: 800}}
	chart.Send(new(nxaitick.Commands).Resize(800, 400, 1).SetBars(bars, 60_000, 2))
	frame, _ := chart.Frame(nil) // renders, answers MeasureText, renders again
	fmt.Println(len(frame.Display), "bytes in", frame.Renders, "renders")
}
```

`Frame(nil)` answers `MeasureText` with the width of the conformance suite (7 × size / 12 per character). A host that draws text passes a function that measures with the font it draws with.

`examples/summary` prints a summary of a frame of the BTCUSDT sample and of a backtest on it:

```sh
cd bindings/go
go run ./examples/summary
```

## Conformance and tests

```sh
cd bindings/go
go run ./cmd/nxt-conformance                    # 16 cases passed, 0 skipped
go run ./cmd/nxt-conformance -features replay   # for a core built without the detector
NXT_BIN=$PWD/../../target/release/nxt go test ./...
```

The runner plays every case in `conformance/` and compares statuses, display lists and events byte for byte. The tests also check the builders and readers against the examples of the protocol reference (`bindings/testdata/protocol-examples.json`) and compare a backtest report with `nxt backtest --json` (with the committed report when `NXT_BIN` is not set). macOS prints `ld: warning: duplicate -rpath` when the run path is given twice; it is harmless.

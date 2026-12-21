# Use the core from Go

Package `nxaitick` in `bindings/go`: the native chart core and the backtester through cgo.

## Example

<!-- example: bindings/go/examples/quickstart/main.go -->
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

**The guide checker compares this block with the file; it does not run it.** The file was run with Go 1.25 on macOS (arm64) against the libraries built from this repository. The package's tests (`go test ./...` in `bindings/go`) play the [conformance suite](../../../conformance/README.md) through the binding and compare a backtest report byte for byte with `nxt backtest --json`. The example ignores errors to stay short; a program checks them.

## Result

It prints `1376 bytes in 2 renders`: the display list of a chart with two one-minute candles, after one render to learn which strings to measure and one to lay out with their widths.

## Install

1. Build the native libraries: `cargo build --release -p nxt-abi -p nxt-sim-abi` ([Native libraries and C headers](../../../include/README.md)).
2. Point cgo at them: `export CGO_LDFLAGS="-L$PWD/target/release -Wl,-rpath,$PWD/target/release"`.
3. Use the module from yours with a `replace` directive. The [binding's README](../../../bindings/go/README.md) has the details, and how to link the static libraries instead.

The plan for this milestone also named a pure-Go path that runs the WebAssembly core with wazero, with no cgo. It is not written.

## Draw a frame

`Frame(measure)` returns the display list and every event of the renders it made. With `nil` it answers `MeasureText` with the conformance suite's widths (7 × size / 12 per character). A host that draws text passes a function that measures with its own font:

```go
frame, err := chart.Frame(func(font uint32, size float32, text string) float32 {
	return myFont.Advance(size, text) // your text library
})
ops, err := frame.Ops() // []nxaitick.DrawOp: Layer, RectBatch, Lines, Text, ClipSet, ClipClear, Polyline, Polygon, Path
for _, op := range ops {
	switch op := op.(type) {
	case nxaitick.RectBatch:
		// fill op.Rects in op.RGBA (0xRRGGBBAA) on the target layer
	case nxaitick.Text:
		// draw op.Text at op.X, op.Y with op.Align and op.Baseline
	}
}
```

[Write a host](write-a-host.md) explains what to do with each operation. Events come typed too (`nxaitick.MeasureText`, `nxaitick.Values`, `nxaitick.Drawing`, `nxaitick.AlertFired`, ...), in `frame.Events`.

`Commands` has a method for the common commands. For any other, pass the tag and payload of the [protocol reference](../../reference/protocol.md): `new(nxaitick.Commands).Raw(0x0007, 0, nil)` is Fit.

## Run a backtest

```go
sim, _ := nxaitick.NewSimulator()
defer sim.Close()
bars, _ := nxaitick.ReadCSVBars("btcusdt-1h.csv")
report, err := sim.Backtest(bars, "sma-cross",
	[]nxaitick.Param{{Name: "fast", Value: "10"}, {Name: "slow", Value: "30"}, {Name: "qty", Value: "0.5"}},
	nxaitick.SimConfig{Balance: "100000", MakerFee: "0.0002", Spread: "0.01"},
	nxaitick.BacktestOptions{CloseAtEnd: true})
```

`report` is the canonical report JSON, the bytes `nxt backtest --json` writes for the same inputs. `examples/summary` prints a summary of a frame and of this backtest.

## Check the binding

```sh
cd bindings/go
go run ./cmd/nxt-conformance
```

It prints `15 cases passed, 0 skipped`. With `-features replay` it skips the case that needs the pattern detector, for a core built without it.

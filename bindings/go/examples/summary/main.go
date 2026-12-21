// Command summary prints a summary of one chart frame and of one backtest, both on the
// BTCUSDT sample of the repository. Run it from bindings/go:
//
//	CGO_LDFLAGS="-L$LIB -Wl,-rpath,$LIB" go run ./examples/summary
package main

import (
	"encoding/json"
	"fmt"
	"log"
	"path/filepath"
	"reflect"
	"sort"
	"strings"

	nxaitick "github.com/rajabitr/nxaiTick/bindings/go"
)

const csv = "../../crates/nxt-backtest/tests/fixtures/btcusdt-1h.csv"

func main() {
	simBars, err := nxaitick.ReadCSVBars(filepath.FromSlash(csv))
	if err != nil {
		log.Fatal(err)
	}
	// The chart takes floats; the simulator fixed-point units.
	bars := make([]nxaitick.Bar, len(simBars))
	for i, b := range simBars {
		f := func(v int64) float64 { return float64(v) / 1e8 }
		bars[i] = nxaitick.Bar{Time: b.Time, Open: f(b.Open), High: f(b.High), Low: f(b.Low), Close: f(b.Close), Volume: f(b.Volume)}
	}

	chart, err := nxaitick.NewEngine()
	if err != nil {
		log.Fatal(err)
	}
	defer chart.Close()
	line := new(nxaitick.Props).Color(nxaitick.PropLineColor, 0xF59E0BFF)
	chart.Send(new(nxaitick.Commands).
		Resize(1000, 520, 2).
		SetSymbol("BTCUSDT", "Bitcoin / TetherUS", 2, 0).
		SetBars(bars, 3_600_000, 2).
		AddIndicator(1, 2, nxaitick.NoID, 0, 50).  // EMA 50 on the main pane
		AddIndicator(2, 14, nxaitick.NoID, 0, 14). // RSI 14 in a pane of its own
		AddDrawing(10, 13, 0, 0, 0, []nxaitick.Anchor{{Time: bars[len(bars)-80].Time, Price: 46000}}, line).
		QueryValues(1, 0, int32(len(bars)-3), 3))
	frame, err := chart.Frame(nil)
	if err != nil {
		log.Fatal(err)
	}
	ops, err := frame.Ops()
	if err != nil {
		log.Fatal(err)
	}
	kinds := map[string]int{}
	title := ""
	var repainted []uint32
	for _, op := range ops {
		kinds[reflect.TypeOf(op).Name()]++
		switch o := op.(type) {
		case nxaitick.Layer:
			if o.Repaint {
				repainted = append(repainted, o.Layer)
			}
		case nxaitick.Text:
			if title == "" && strings.Contains(o.Text, "·") {
				title = o.Text
			}
		}
	}
	events := map[string]int{}
	var closes []float64
	for _, e := range frame.Events {
		events[reflect.TypeOf(e).Name()]++
		if v, ok := e.(nxaitick.Values); ok {
			closes = v.Plots[3]
		}
	}
	fmt.Printf("frame: %d bytes (fnv1a64 %s), %d operations, %d renders\n", len(frame.Display), nxaitick.FNV1a64(frame.Display), len(ops), frame.Renders)
	fmt.Printf("  %s\n  layers repainted: %v\n  title: %s\n  events: %s\n  last closes: %v\n",
		counts(kinds), repainted, title, counts(events), closes)

	sim, err := nxaitick.NewSimulator()
	if err != nil {
		log.Fatal(err)
	}
	defer sim.Close()
	config := nxaitick.SimConfig{Balance: "100000", TakerFee: "0.0004", MakerFee: "0.0002", Spread: "0.01",
		Slippage: "atr:0.05:14", TickSize: "0.01", QtyStep: "0.00001"}
	params := []nxaitick.Param{{Name: "fast", Value: "10"}, {Name: "slow", Value: "30"}, {Name: "qty", Value: "0.5"}}
	text, err := sim.Backtest(simBars, "sma-cross", params, config, nxaitick.BacktestOptions{CloseAtEnd: true})
	if err != nil {
		log.Fatal(err)
	}
	var report struct {
		Strategy struct {
			Name   string            `json:"name"`
			Params map[string]string `json:"params"`
		} `json:"strategy"`
		Data    struct{ Bars int } `json:"data"`
		Metrics map[string]any     `json:"metrics"`
	}
	if err := json.Unmarshal([]byte(text), &report); err != nil {
		log.Fatal(err)
	}
	m := report.Metrics
	fmt.Printf("backtest: %s %v on %d bars\n", report.Strategy.Name, report.Strategy.Params, report.Data.Bars)
	fmt.Printf("  equity %v -> %v, %v trades, profit factor %v, max drawdown %v\n",
		m["initial_balance"], m["final_equity"], m["trades"], m["profit_factor"], m["max_drawdown"])
}

func counts(m map[string]int) string {
	var keys []string
	for k := range m {
		keys = append(keys, k)
	}
	sort.Strings(keys)
	var parts []string
	for _, k := range keys {
		parts = append(parts, fmt.Sprintf("%s %d", k, m[k]))
	}
	return strings.Join(parts, ", ")
}

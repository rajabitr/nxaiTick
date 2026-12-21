package nxaitick

import (
	"bytes"
	"encoding/hex"
	"encoding/json"
	"math"
	"os"
	"os/exec"
	"path/filepath"
	"reflect"
	"testing"
)

const t0, t1 = int64(1767225600000), int64(1767229200000)

func vectors(t *testing.T) map[string][]byte {
	raw, err := os.ReadFile("../testdata/protocol-examples.json")
	if err != nil {
		t.Fatal(err)
	}
	var file struct{ Vectors map[string]string }
	if err := json.Unmarshal(raw, &file); err != nil {
		t.Fatal(err)
	}
	out := map[string][]byte{}
	for k, v := range file.Vectors {
		out[k], _ = hex.DecodeString(v)
	}
	return out
}

func TestHeadersAreTheRepositorys(t *testing.T) {
	for _, name := range []string{"nxaitick.h", "nxaitick_sim.h"} {
		ours, _ := os.ReadFile(name)
		theirs, err := os.ReadFile(filepath.Join("../../include", name))
		if err != nil {
			t.Skip("not in a checkout of the repository")
		}
		if !bytes.Equal(ours, theirs) {
			t.Errorf("%s differs from include/%s: copy it again", name, name)
		}
	}
}

func TestBuildersWriteTheExamples(t *testing.T) {
	v := vectors(t)
	entry, stop := 101.5, 99.0
	c := func() *Commands { return new(Commands) }
	cases := map[string]*Commands{
		"SetBars":        c().SetBars([]Bar{{t0, 100, 110.5, 99.5, 105.25, 1200}, {t0 + 60000, 105.25, 106, 104, 104.5, 800}}, 60000, 2),
		"UpdateBars":     c().UpdateBars([]Bar{{t0 + 60000, 105.25, 106, 104, 104.75, 950}}),
		"Tick":           c().Tick(1767225665250, 104.8, 0.25),
		"SetSymbol":      c().SetSymbol("BTCUSDT", "Bitcoin / TetherUS", 2, 0),
		"SetChartType":   c().SetChartType(9),
		"SetChartType_2": c().SetDerivedChartType(10, 0, 0.5, 0, 1),
		"AddIndicator":   c().AddIndicator(7, 14, NoID, 0, 14),
		"AddDrawing":     c().AddDrawing(7, 10, 0, 0, 0, []Anchor{{t0, 100}, {t1, 110.5}}, new(Props).Color(PropLineColor, 0x3B82F6FF)),
		"SetSignals": c().SetSignals([]Signal{{ID: 1, Type: "breakout", Direction: 1, Points: []Anchor{{t0, 100}, {t1, 102}},
			Entry: &entry, Stop: &stop, Targets: []float64{105}, Label: "B1"}}, false),
		"SetSignalMap": c().SetSignalMap("breakout", []Template{{Tool: 10, Anchors: [][3]int32{{0, 0, 0}, {1, 1, 0}},
			Props: new(Props).Color(PropLineColor, 0xF59E0BFF)}}),
		"TextMetrics": c().TextMetrics(0, 11, 52.5, "46925.65"),
		"Invalidate":  c().Invalidate(true),
		"Resize":      c().Resize(800, 400, 2),
		"QueryValues": c().QueryValues(4, 2, 100, 50),
		"ReplayStart": c().ReplayStart(t0, 60000),
		"ReplayStep":  c().ReplayStep(-1),
		"ReplayPlay":  c().ReplayPlay(10),
		"Advance":     c().Advance(16.5),
	}
	for name, built := range cases {
		if !bytes.Equal(built.Bytes(), v[name]) {
			t.Errorf("%s:\n got %x\nwant %x", name, built.Bytes(), v[name])
		}
	}
}

func one[T any](t *testing.T, b []byte, decode func(Msg) (T, error)) T {
	t.Helper()
	msgs, err := Messages(b)
	if err != nil || len(msgs) != 1 {
		t.Fatalf("framing: %v", err)
	}
	x, err := decode(msgs[0])
	if err != nil {
		t.Fatal(err)
	}
	return x
}

func TestReadersReadTheExamples(t *testing.T) {
	v := vectors(t)
	ops := map[string]DrawOp{
		"RectBatch": RectBatch{0x11223344, []Rect{{1, 2, 3, 4}}},
		"Lines":     Lines{0x334155FF, 1, 1, [][4]float32{{0, 10.5, 740, 10.5}}},
		"Text":      Text{0xE2E8F0FF, 0, 2, 1, 792, 123.5, 11, "09:30"},
		"Polyline":  Polyline{0xF59E0BFF, 1.5, 2, []Point{{0, 10}, {5, 12.5}}},
		"Polygon":   Polygon{0x3B82F633, []Point{{0, 0}, {5, 0}, {5, 5}}},
		"Path":      Path{0x3B82F633, 0x3B82F6FF, 1.5, 1, []byte{0, 2, 4}, []Point{{0, 0}, {5, 10}, {10, 0}}},
	}
	for name, want := range ops {
		if got := one(t, v[name], DecodeDrawOp); !reflect.DeepEqual(got, want) {
			t.Errorf("%s: got %+v, want %+v", name, got, want)
		}
	}
	events := map[string]Event{
		"MeasureText":    MeasureText{0, 11, "46925.65"},
		"AlertFired":     AlertFired{3, 9, t1, 105.5, 105.25, 1, false, ""},
		"ReplayState":    ReplayState{1, 1, t0, 10, 499},
		"Crosshair":      Crosshair{t0 + 60000, 1, 0},
		"RangeChanged":   RangeChanged{t0, 1767231540000, 0, 99},
		"SourceError":    SourceError{7, 4, "length out of range"},
		"NeedSubBars":    NeedSubBars{t0, t1, 60000},
		"DrawingRemoved": DrawingRemoved{7},
	}
	for name, want := range events {
		if got := one(t, v[name], DecodeEvent); !reflect.DeepEqual(got, want) {
			t.Errorf("%s: got %+v, want %+v", name, got, want)
		}
	}
	values := one(t, v["Values"], DecodeEvent).(Values)
	if values.FromIndex != 100 || !reflect.DeepEqual(values.Plots[0], []float64{101.5, 102.25}) || values.Plots[1][0] != 99 || !math.IsNaN(values.Plots[1][1]) {
		t.Errorf("Values: %+v", values)
	}
	if _, err := Messages(v["Lines"][:len(v["Lines"])-1]); err == nil {
		t.Error("a truncated buffer was read")
	}
}

func TestConformanceSuite(t *testing.T) {
	report, err := RunSuite("../../conformance", DefaultFeatures)
	if err != nil {
		t.Fatal(err)
	}
	if len(report.Passed) != 16 {
		t.Fatalf("%d cases passed", len(report.Passed))
	}
}

func TestFrameLoop(t *testing.T) {
	e, err := NewEngine()
	if err != nil {
		t.Fatal(err)
	}
	defer e.Close()
	var bars []Bar
	for i := 0; i < 200; i++ {
		f := float64(i)
		bars = append(bars, Bar{t0 + int64(i)*3600000, 100 + f, 101 + f, 99 + f, 100.5 + f, 10})
	}
	e.Send(new(Commands).Resize(800, 400, 2).SetSymbol("TEST", "", 2, 0).SetBars(bars, 3600000, NoID).
		AddIndicator(1, 14, NoID, 0, 14).QueryValues(9, 0, 195, 5))
	f, err := e.Frame(nil)
	if err != nil {
		t.Fatal(err)
	}
	if f.Renders != 2 {
		t.Errorf("%d renders", f.Renders)
	}
	ops, err := f.Ops()
	if err != nil {
		t.Fatal(err)
	}
	found := false
	for _, op := range ops {
		if x, ok := op.(Text); ok && x.Text == "TEST · 1h" {
			found = true
		}
	}
	if !found {
		t.Error("no title")
	}
	for _, ev := range f.Events {
		if v, ok := ev.(Values); ok && !reflect.DeepEqual(v.Plots[3], []float64{295.5, 296.5, 297.5, 298.5, 299.5}) {
			t.Errorf("closes %v", v.Plots[3])
		}
	}
	again, _ := e.Frame(nil)
	ops, _ = again.Ops()
	if again.Renders != 1 || !reflect.DeepEqual(ops, []DrawOp{Layer{0, false}, Layer{1, false}, Layer{2, false}}) {
		t.Errorf("a frame with nothing new: %+v", ops)
	}
	// A refused buffer is dropped whole; the next frame repaints and measures again.
	e.Send(new(Commands).Invalidate(true).Raw(0x00FE, 0, nil))
	if _, err := e.Frame(nil); err == nil {
		t.Error("a refused buffer gave no error")
	}
	if !reflect.DeepEqual(e.pending, Message(0x0009, 1, nil)) {
		t.Errorf("after a refused buffer: % x", e.pending)
	}
	if f, _ := e.Frame(nil); f == nil || f.Renders != 2 {
		t.Error("the frame after a refused buffer did not measure again")
	}
	if s := e.Submit(0x00FE, nil); s != StatusUnknownTag {
		t.Errorf("unknown tag: %v", s)
	}
}

var cliArgs = []string{"--strategy", "sma-cross", "--param", "fast=10", "--param", "slow=30", "--param", "qty=0.5",
	"--balance", "100000", "--fee", "0.0004", "--maker-fee", "0.0002", "--spread", "0.01",
	"--slippage", "atr:0.05:14", "--tick-size", "0.01", "--qty-step", "0.00001", "--close-at-end"}

const csvPath = "../../crates/nxt-backtest/tests/fixtures/btcusdt-1h.csv"

// expected is what `nxt backtest --json` writes (NXT_BIN, or nxt on the PATH), or the
// committed copy of it when the command is not found.
func expected(t *testing.T) ([]byte, string) {
	nxt := os.Getenv("NXT_BIN")
	if nxt == "" {
		nxt, _ = exec.LookPath("nxt")
	}
	if nxt != "" {
		out := filepath.Join(t.TempDir(), "out.json")
		args := append([]string{"backtest", "--bars", csvPath}, cliArgs...)
		if err := exec.Command(nxt, append(args, "--json", out)...).Run(); err != nil {
			t.Fatal(err)
		}
		b, _ := os.ReadFile(out)
		return b, "nxt backtest --json"
	}
	b, err := os.ReadFile("../../packages/tick/test/fixtures/backtest-btcusdt-1h-sma-cross.json")
	if err != nil {
		t.Fatal(err)
	}
	return b, "the committed report (set NXT_BIN to compare with the command)"
}

func TestBacktestIsByteIdentical(t *testing.T) {
	bars, err := ReadCSVBars(csvPath)
	if err != nil {
		t.Fatal(err)
	}
	s, err := NewSimulator()
	if err != nil {
		t.Fatal(err)
	}
	defer s.Close()
	config := SimConfig{Balance: "100000", TakerFee: "0.0004", MakerFee: "0.0002", Spread: "0.01",
		Slippage: "atr:0.05:14", TickSize: "0.01", QtyStep: "0.00001"}
	report, err := s.Backtest(bars, "sma-cross", []Param{{"fast", "10"}, {"slow", "30"}, {"qty", "0.5"}}, config, BacktestOptions{CloseAtEnd: true})
	if err != nil {
		t.Fatal(err)
	}
	want, source := expected(t)
	if report != string(want) {
		t.Fatalf("the report differs from %s", source)
	}
	t.Logf("byte-identical to %s (%d bytes)", source, len(want))
}

func TestFixed(t *testing.T) {
	for text, want := range map[string]int64{"75943.12000000": 7594312000000, "-0.00000001": -1, "0.5": 50000000, "42": 4200000000} {
		if got, err := Fixed(text); err != nil || got != want {
			t.Errorf("%s: %d %v", text, got, err)
		}
	}
	if _, err := Fixed("1.123456789"); err == nil {
		t.Error("9 decimals accepted")
	}
}

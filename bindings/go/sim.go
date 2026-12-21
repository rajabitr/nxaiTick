package nxaitick

/*
#cgo LDFLAGS: -lnxt_sim_abi
#include <string.h>
#include "nxaitick_sim.h"
*/
import "C"

import (
	"bufio"
	"encoding/json"
	"errors"
	"fmt"
	"math"
	"os"
	"regexp"
	"strconv"
	"strings"
	"unsafe"
)

// Simulator event tags.
const (
	EvOrderUpdate      = 0x0260
	EvFill             = 0x0261
	EvPositionUpdate   = 0x0262
	EvAccountUpdate    = 0x0263
	EvBacktestProgress = 0x0264
	EvBacktestResult   = 0x0265
	EvStrategyCall     = 0x0266
	EvSimRejected      = 0x0267
)

const scale = 100_000_000

var decimal = regexp.MustCompile(`^-?(\d*)(?:\.(\d*))?$`)

// Fixed parses a decimal as fixed-point units (value × 10⁸), exactly as the simulator's own
// parser: at most 8 decimals, no exponent.
func Fixed(text string) (int64, error) {
	m := decimal.FindStringSubmatch(text)
	if m == nil || (m[1] == "" && m[2] == "") {
		return 0, fmt.Errorf("nxaitick: %q is not a decimal with at most 8 places", text)
	}
	frac := strings.TrimRight(m[2], "0")
	if len(frac) > 8 {
		return 0, fmt.Errorf("nxaitick: %q has more than 8 decimals", text)
	}
	var units int64
	for _, d := range m[1] {
		if units > (math.MaxInt64-9)/10 {
			return 0, fmt.Errorf("nxaitick: %q does not fit in 64 bits", text)
		}
		units = units*10 + int64(d-'0')
	}
	if units > math.MaxInt64/scale {
		return 0, fmt.Errorf("nxaitick: %q does not fit in 64 bits", text)
	}
	f, _ := strconv.ParseInt((frac + "00000000")[:8], 10, 64)
	units = units*scale + f
	if strings.HasPrefix(text, "-") {
		units = -units
	}
	return units, nil
}

func mustFixed(text string) int64 {
	v, err := Fixed(text)
	if err != nil {
		panic(err)
	}
	return v
}

// SimBar is a bar in fixed-point units.
type SimBar struct{ Time, Open, High, Low, Close, Volume int64 }

// ReadCSVBars reads the CSV of `nxt` (header time_ms,open,high,low,close,volume), exactly.
func ReadCSVBars(path string) ([]SimBar, error) {
	f, err := os.Open(path)
	if err != nil {
		return nil, err
	}
	defer f.Close()
	sc := bufio.NewScanner(f)
	if !sc.Scan() || strings.TrimSpace(sc.Text()) != "time_ms,open,high,low,close,volume" {
		return nil, fmt.Errorf("%s: the header is not time_ms,open,high,low,close,volume", path)
	}
	var out []SimBar
	for line := 2; sc.Scan(); line++ {
		text := strings.TrimSpace(sc.Text())
		if text == "" {
			continue
		}
		c := strings.Split(text, ",")
		if len(c) != 6 {
			return nil, fmt.Errorf("%s:%d: need 6 columns", path, line)
		}
		var v [6]int64
		if v[0], err = strconv.ParseInt(c[0], 10, 64); err != nil {
			return nil, fmt.Errorf("%s:%d: %w", path, line, err)
		}
		for i := 1; i < 6; i++ {
			if v[i], err = Fixed(c[i]); err != nil {
				return nil, fmt.Errorf("%s:%d: %w", path, line, err)
			}
		}
		out = append(out, SimBar{v[0], v[1], v[2], v[3], v[4], v[5]})
	}
	return out, sc.Err()
}

// SimConfig is SimConfigure. Amounts are decimal strings; empty means the default of
// `nxt backtest` (balance 10000, leverage 1, taker fee 0.0004, maker fee = taker fee, the rest 0).
type SimConfig struct {
	Balance, Leverage, Maintenance, TakerFee, MakerFee, FixedFee string
	Spread, TickSize, QtyStep                                    string
	Slippage                                                     string // none, ticks:N or atr:MULT:LEN
	Policy, Currency                                             string // Policy empty: conservative
}

func or(s, d string) string {
	if s == "" {
		return d
	}
	return s
}

// Payload encodes the SimConfigure payload.
func (c SimConfig) Payload() ([]byte, error) {
	var kind, n uint32
	var mult int64
	parts := strings.Split(or(c.Slippage, "none"), ":")
	switch {
	case parts[0] == "ticks" && len(parts) == 2:
		v, err := strconv.ParseUint(parts[1], 10, 32)
		if err != nil {
			return nil, err
		}
		kind, n = 1, uint32(v)
	case parts[0] == "atr" && len(parts) == 3:
		v, err := strconv.ParseUint(parts[2], 10, 32)
		if err != nil {
			return nil, err
		}
		if mult, err = Fixed(parts[1]); err != nil {
			return nil, err
		}
		kind, n = 2, uint32(v)
	case parts[0] != "none" || len(parts) != 1:
		return nil, fmt.Errorf("nxaitick: slippage %q is not none, ticks:N or atr:MULT:LEN", c.Slippage)
	}
	fields := []string{or(c.Balance, "10000"), or(c.Leverage, "1"), or(c.Maintenance, "0"),
		or(c.MakerFee, or(c.TakerFee, "0.0004")), or(c.TakerFee, "0.0004"), or(c.FixedFee, "0"),
		or(c.Spread, "0"), or(c.TickSize, "0"), or(c.QtyStep, "0")}
	w := buf{}
	for _, f := range fields {
		v, err := Fixed(f)
		if err != nil {
			return nil, err
		}
		w.i64(v)
	}
	w.u32(kind)
	w.u32(n)
	w.i64(mult)
	w.u32(0)
	w.u32(uint32(len(c.Policy)))
	w.u32(uint32(len(c.Currency)))
	w.u32(0)
	w.str(c.Policy)
	w.str(c.Currency)
	return w.b, nil
}

// BacktestProgress, BacktestResult and SimRejected are the simulator events this binding types.
type BacktestProgress struct {
	RequestID           uint32
	BarsDone, BarsTotal uint64
}
type BacktestResult struct {
	RequestID, Status uint32 // 0 done, 1 error, 2 cancelled
	Text              string // status 0: the report JSON; otherwise a message
}
type SimRejected struct {
	Tag, Code, Ref uint32
	Message        string
}

func (BacktestProgress) event() {}
func (BacktestResult) event()   {}
func (SimRejected) event()      {}

// DecodeSimEvents reads the simulator's events. Those it does not type come back as Unknown.
func DecodeSimEvents(b []byte) ([]Event, error) {
	msgs, err := Messages(b)
	if err != nil {
		return nil, err
	}
	var out []Event
	for _, m := range msgs {
		r := rd{m.Payload}
		switch m.Tag {
		case EvBacktestProgress:
			if len(m.Payload) != 24 {
				return nil, perr("BacktestProgress")
			}
			out = append(out, BacktestProgress{r.u32(0), uint64(r.i64(8)), uint64(r.i64(16))})
		case EvBacktestResult, EvSimRejected:
			if len(m.Payload) < 16 {
				return nil, perr("event 0x%04x too short", m.Tag)
			}
			if m.Tag == EvBacktestResult {
				s, err := r.str(16, r.u32(8))
				if err != nil {
					return nil, err
				}
				out = append(out, BacktestResult{r.u32(0), r.u32(4), s})
			} else {
				s, err := r.str(16, r.u32(12))
				if err != nil {
					return nil, err
				}
				out = append(out, SimRejected{r.u32(0), r.u32(4), r.u32(8), s})
			}
		default:
			out = append(out, Unknown{m.Tag, m.Payload})
		}
	}
	return out, nil
}

// Simulator is one simulator engine. Close frees it.
type Simulator struct {
	h       C.uint32_t
	request uint32
}

// SimABIVersion is nxs_abi_version().
func SimABIVersion() uint32 { return uint32(C.nxs_abi_version()) }

// NewSimulator creates a simulator engine.
func NewSimulator() (*Simulator, error) {
	h := C.nxs_engine_new()
	if h == 0 {
		return nil, errors.New("nxaitick: no simulator engine could be created")
	}
	return &Simulator{h: h, request: 1}, nil
}

// Close frees the engine.
func (s *Simulator) Close() {
	if s.h != 0 {
		C.nxs_engine_free(s.h)
		s.h = 0
	}
}

// SubmitBytes writes a command buffer into the simulator and applies it.
func (s *Simulator) SubmitBytes(b []byte) Status {
	ptr := C.nxs_input_reserve(s.h, C.uint32_t(len(b)))
	if ptr == nil {
		return StatusBadEngine
	}
	if len(b) > 0 {
		C.memcpy(unsafe.Pointer(ptr), unsafe.Pointer(&b[0]), C.size_t(len(b)))
	}
	return Status(C.nxs_input_submit(s.h, C.uint32_t(len(b))))
}

// Submit submits one command by its tag.
func (s *Simulator) Submit(tag uint16, payload []byte) Status {
	return s.SubmitBytes(Message(tag, 0, payload))
}

// Step runs the backtest in progress for at most maxBars bars (0: to the end) and closes the
// events buffer.
func (s *Simulator) Step(maxBars uint32) Status { return Status(C.nxs_step(s.h, C.uint32_t(maxBars))) }

// EventsBytes is a copy of the events closed by the last Step.
func (s *Simulator) EventsBytes() []byte {
	return copyOut((*C.uint8_t)(unsafe.Pointer(C.nxs_events_ptr(s.h))), C.nxs_events_len(s.h))
}

// Events reads the events closed by the last Step.
func (s *Simulator) Events() ([]Event, error) { return DecodeSimEvents(s.EventsBytes()) }

func simBars(mode uint32, bars []SimBar) []byte {
	w := buf{}
	w.u32(mode)
	w.u32(uint32(len(bars)))
	for _, b := range bars {
		for _, v := range [6]int64{b.Time, b.Open, b.High, b.Low, b.Close, b.Volume} {
			w.i64(v)
		}
	}
	return w.b
}

// Configure sends SimConfigure.
func (s *Simulator) Configure(c SimConfig) error {
	p, err := c.Payload()
	if err != nil {
		return err
	}
	if st := s.Submit(0x0060, p); st != StatusOK {
		return &StatusError{"SimConfigure", st}
	}
	return nil
}

// TradeBars sends bars to the paper broker (SimBars, mode 1).
func (s *Simulator) TradeBars(bars []SimBar) error {
	if st := s.Submit(0x0061, simBars(1, bars)); st != StatusOK {
		return &StatusError{"SimBars", st}
	}
	return nil
}

// Param is one strategy parameter: a name and a JSON number token such as "10" or "0.5".
type Param struct{ Name, Value string }

// BacktestOptions are the less common settings of a backtest.
type BacktestOptions struct {
	CloseAtEnd     bool
	FromMs, ToMs   int64 // both 0: every bar
	PeriodsPerYear uint64
	StepBars       uint32 // bars per Step; 0: 4096
	OnProgress     func(BacktestProgress)
}

var number = regexp.MustCompile(`^-?\d+(\.\d+)?$`)

// Backtest runs a built-in strategy (sma-cross, rsi-reversion, donchian) over bars and returns
// the report: canonical JSON, byte for byte what `nxt backtest --json` writes.
func (s *Simulator) Backtest(bars []SimBar, strategy string, params []Param, config SimConfig, opt BacktestOptions) (string, error) {
	conf, err := config.Payload()
	if err != nil {
		return "", err
	}
	var sb strings.Builder
	sb.WriteByte('{')
	for i, p := range params {
		if !number.MatchString(p.Value) {
			return "", fmt.Errorf("nxaitick: parameter %s %q is not a number", p.Name, p.Value)
		}
		key, _ := json.Marshal(p.Name)
		if i > 0 {
			sb.WriteByte(',')
		}
		sb.Write(key)
		sb.WriteByte(':')
		sb.WriteString(p.Value)
	}
	sb.WriteByte('}')
	from, to := opt.FromMs, opt.ToMs
	if from == 0 && to == 0 {
		from, to = math.MinInt64, math.MaxInt64
	}
	request := s.request
	s.request++
	w := buf{}
	w.u32(request)
	w.u32(b2u(opt.CloseAtEnd))
	w.i64(from)
	w.i64(to)
	w.u64(opt.PeriodsPerYear)
	w.u32(uint32(len(strategy)))
	w.u32(uint32(sb.Len()))
	w.str(strategy)
	w.str(sb.String())
	input := append(Message(0x0060, 0, conf), Message(0x0061, 0, simBars(0, bars))...)
	input = append(input, Message(0x0067, 0, w.b)...)
	if st := s.SubmitBytes(input); st != StatusOK {
		return "", &StatusError{"nxs_input_submit", st}
	}
	step := opt.StepBars
	if step == 0 {
		step = 4096
	}
	for {
		if st := s.Step(step); st != StatusOK {
			return "", &StatusError{"nxs_step", st}
		}
		events, err := s.Events()
		if err != nil {
			return "", err
		}
		for _, e := range events {
			switch ev := e.(type) {
			case SimRejected:
				if ev.Tag == 0x0060 || ev.Tag == 0x0061 {
					return "", fmt.Errorf("nxaitick: %s", ev.Message)
				}
			case BacktestProgress:
				if opt.OnProgress != nil {
					opt.OnProgress(ev)
				}
			case BacktestResult:
				if ev.RequestID != request {
					continue
				}
				if ev.Status != 0 {
					return "", fmt.Errorf("nxaitick: the backtest ended with status %d: %s", ev.Status, ev.Text)
				}
				return ev.Text, nil
			}
		}
	}
}

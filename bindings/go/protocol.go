// Package nxaitick is the nxaiTick chart core and simulator for Go, through their C ABI (cgo).
//
// This file holds the byte formats of docs/reference/protocol.md: a command builder and readers
// for the display list and the events. It uses no cgo.
package nxaitick

import (
	"encoding/binary"
	"errors"
	"fmt"
	"math"
	"unicode/utf8"
)

// ProtocolVersion is the protocol this binding speaks.
const ProtocolVersion = 0

// Status is a status code of nxt_input_submit, nxt_render and the simulator's calls.
type Status uint32

const (
	StatusOK         Status = 0
	StatusTruncated  Status = 1
	StatusUnknownTag Status = 2
	StatusBadPayload Status = 3
	StatusBadEngine  Status = 4
	StatusTooLarge   Status = 5
)

func (s Status) String() string {
	names := []string{"Ok", "Truncated", "UnknownTag", "BadPayload", "BadEngine", "TooLarge"}
	if int(s) < len(names) {
		return names[s]
	}
	return fmt.Sprintf("Status(%d)", uint32(s))
}

// NoID is 0xFFFFFFFF: "the core chooses" for a pane or a precision.
const NoID = 0xFFFFFFFF

var le = binary.LittleEndian

func pad8(n int) int { return (n + 7) / 8 * 8 }

// buf is a little-endian writer.
type buf struct{ b []byte }

func (w *buf) u16(v uint16)  { w.b = le.AppendUint16(w.b, v) }
func (w *buf) u32(v uint32)  { w.b = le.AppendUint32(w.b, v) }
func (w *buf) i32(v int32)   { w.b = le.AppendUint32(w.b, uint32(v)) }
func (w *buf) i64(v int64)   { w.b = le.AppendUint64(w.b, uint64(v)) }
func (w *buf) u64(v uint64)  { w.b = le.AppendUint64(w.b, v) }
func (w *buf) f32(v float32) { w.b = le.AppendUint32(w.b, math.Float32bits(v)) }
func (w *buf) f64(v float64) { w.b = le.AppendUint64(w.b, math.Float64bits(v)) }
func (w *buf) str(s string) {
	w.b = append(w.b, s...)
	for len(w.b)%8 != 0 {
		w.b = append(w.b, 0)
	}
}

// Message is one message: the 8-byte header and the payload, padded to a multiple of 8.
func Message(tag uint16, flags uint16, payload []byte) []byte {
	n := pad8(len(payload))
	w := buf{make([]byte, 0, 8+n)}
	w.u16(tag)
	w.u16(flags)
	w.u32(uint32(n))
	w.b = append(w.b, payload...)
	for len(w.b) < 8+n {
		w.b = append(w.b, 0)
	}
	return w.b
}

// Bar is one bar of the chart: time in milliseconds since 1970 (UTC), then prices and volume.
type Bar struct {
	Time                           int64
	Open, High, Low, Close, Volume float64
}

func (w *buf) bars(bars []Bar) {
	for _, b := range bars {
		w.i64(b.Time)
		w.f64(b.Open)
		w.f64(b.High)
		w.f64(b.Low)
		w.f64(b.Close)
		w.f64(b.Volume)
	}
}

// Props is a property list (protocol.md, "Property lists").
type Props struct {
	entries buf
	blocks  buf
	count   uint32
	nblocks uint32
}

// Property keys.
const (
	PropLineColor       = 1
	PropLineWidth       = 2
	PropLineDash        = 3
	PropFillColor       = 4
	PropTextColor       = 5
	PropFontSize        = 6
	PropExtendLeft      = 7
	PropExtendRight     = 8
	PropShowLabels      = 9
	PropText            = 11
	PropTextAlign       = 12
	PropBackgroundColor = 13
	PropBorderColor     = 14
)

func (p *Props) entry(key, kind uint32) { p.entries.u32(key); p.entries.u32(kind); p.count++ }

// Color adds a color, 0xRRGGBBAA.
func (p *Props) Color(key uint32, rgba uint32) *Props {
	p.entry(key, 1)
	p.entries.u32(rgba)
	p.entries.u32(0)
	return p
}

// Number adds a number.
func (p *Props) Number(key uint32, v float64) *Props { p.entry(key, 2); p.entries.f64(v); return p }

// Integer adds an integer.
func (p *Props) Integer(key uint32, v int64) *Props { p.entry(key, 3); p.entries.i64(v); return p }

// Bool adds a boolean.
func (p *Props) Bool(key uint32, v bool) *Props {
	p.entry(key, 4)
	if v {
		p.entries.u32(1)
	} else {
		p.entries.u32(0)
	}
	p.entries.u32(0)
	return p
}

// Text adds a string, in a block of its own.
func (p *Props) Text(key uint32, s string) *Props {
	p.entry(key, 5)
	p.entries.u32(p.nblocks)
	p.entries.u32(0)
	p.blocks.u32(5)
	p.blocks.u32(uint32(len(s)))
	p.blocks.str(s)
	p.nblocks++
	return p
}

// Bytes returns the encoded list. A nil *Props is the empty list.
func (p *Props) Bytes() []byte {
	w := buf{}
	if p == nil {
		w.u32(0)
		w.u32(0)
		return w.b
	}
	w.u32(p.count)
	w.u32(p.nblocks)
	w.b = append(w.b, p.entries.b...)
	return append(w.b, p.blocks.b...)
}

// Anchor is a point of a drawing.
type Anchor struct {
	Time  int64
	Price float64
}

// Signal is one signal of SetSignals.
type Signal struct {
	ID        uint32
	Type      string
	Direction uint32 // 0 none, 1 long, 2 short
	Points    []Anchor
	Entry     *float64
	Stop      *float64
	Targets   []float64
	Label     string
}

// Template is one template of SetSignalMap.
type Template struct {
	Tool      uint32
	Anchors   [][3]int32 // time_point, price_source, offset
	Flags     uint32
	Direction uint32
	Props     *Props
}

// Commands is a command buffer. Each method appends one command and returns the builder.
type Commands struct{ w buf }

// Bytes returns the buffer.
func (c *Commands) Bytes() []byte { return c.w.b }

// Len is the length of the buffer in bytes.
func (c *Commands) Len() int { return len(c.w.b) }

// Raw appends any command by its tag: the generic form of every method below.
func (c *Commands) Raw(tag uint16, flags uint16, payload []byte) *Commands {
	c.w.b = append(c.w.b, Message(tag, flags, payload)...)
	return c
}

func (c *Commands) put(tag uint16, f func(w *buf)) *Commands {
	w := buf{}
	f(&w)
	return c.Raw(tag, 0, w.b)
}

func (c *Commands) Resize(width, height, dpr float32) *Commands {
	return c.put(0x0001, func(w *buf) { w.f32(width); w.f32(height); w.f32(dpr); w.u32(0) })
}

// SetBars replaces the series. precision is 0 to 12, or NoID to let the core choose.
func (c *Commands) SetBars(bars []Bar, intervalMs int64, precision uint32) *Commands {
	return c.put(0x0002, func(w *buf) { w.u32(uint32(len(bars))); w.u32(precision); w.i64(intervalMs); w.bars(bars) })
}

func (c *Commands) UpdateBars(bars []Bar) *Commands {
	return c.put(0x0003, func(w *buf) { w.u32(uint32(len(bars))); w.u32(0); w.bars(bars) })
}

func (c *Commands) PrependBars(bars []Bar, noMore bool) *Commands {
	return c.put(0x000A, func(w *buf) { w.u32(uint32(len(bars))); w.u32(b2u(noMore)); w.bars(bars) })
}

func (c *Commands) Pointer(kind uint32, x, y float32, buttons, modifiers uint32) *Commands {
	return c.put(0x0004, func(w *buf) {
		w.u32(kind)
		w.u32(1)
		w.f32(x)
		w.f32(y)
		w.u32(buttons)
		w.u32(modifiers)
		w.u32(0)
		w.u32(0)
	})
}

func (c *Commands) Wheel(x, y, dx, dy float32, modifiers uint32) *Commands {
	return c.put(0x0005, func(w *buf) {
		w.f32(x)
		w.f32(y)
		w.f32(dx)
		w.f32(dy)
		w.u32(modifiers)
		w.u32(0)
	})
}

func (c *Commands) SetTheme(theme uint32) *Commands {
	return c.put(0x0006, func(w *buf) { w.u32(theme); w.u32(0) })
}

func (c *Commands) Fit() *Commands { return c.Raw(0x0007, 0, nil) }

func (c *Commands) TextMetrics(font uint32, size, width float32, text string) *Commands {
	return c.put(0x0008, func(w *buf) { w.u32(font); w.f32(size); w.f32(width); w.u32(uint32(len(text))); w.str(text) })
}

func (c *Commands) Invalidate(textMetricsChanged bool) *Commands {
	return c.Raw(0x0009, uint16(b2u(textMetricsChanged)), nil)
}

func (c *Commands) Tick(timeMs int64, price, size float64) *Commands {
	return c.put(0x000B, func(w *buf) { w.i64(timeMs); w.f64(price); w.f64(size) })
}

func (c *Commands) SetInterval(unit, count uint32) *Commands {
	return c.put(0x000C, func(w *buf) { w.u32(unit); w.u32(count) })
}

func (c *Commands) SetSymbol(name, description string, precision, sessionStartSeconds uint32) *Commands {
	return c.put(0x000F, func(w *buf) {
		w.u32(precision)
		w.u32(sessionStartSeconds)
		w.u32(uint32(len(name)))
		w.u32(uint32(len(description)))
		w.str(name)
		w.str(description)
	})
}

// SetChartType selects types 0 to 9.
func (c *Commands) SetChartType(t uint32) *Commands {
	return c.put(0x0010, func(w *buf) { w.u32(t); w.u32(0) })
}

// SetDerivedChartType selects types 10 to 13 (Renko, Kagi, Line Break, Point & Figure).
func (c *Commands) SetDerivedChartType(t, mode uint32, value float64, count, flags uint32) *Commands {
	return c.put(0x0010, func(w *buf) { w.u32(t); w.u32(mode); w.f64(value); w.u32(count); w.u32(flags) })
}

// AddIndicator adds indicator `kind` with id `id`. pane is NoID to let the core choose.
func (c *Commands) AddIndicator(id, kind, pane, side uint32, params ...float64) *Commands {
	return c.put(0x0015, func(w *buf) {
		w.u32(id)
		w.u32(kind)
		w.u32(pane)
		w.u32(side)
		w.u32(uint32(len(params)))
		w.u32(0)
		for _, p := range params {
			w.f64(p)
		}
	})
}

func (c *Commands) SetIndicatorParams(id uint32, params ...float64) *Commands {
	return c.put(0x0016, func(w *buf) {
		w.u32(id)
		w.u32(uint32(len(params)))
		for _, p := range params {
			w.f64(p)
		}
	})
}

func (c *Commands) RemoveSource(id uint32) *Commands {
	return c.put(0x0017, func(w *buf) { w.u32(id); w.u32(0) })
}

func (c *Commands) SetStyle(key, rgba uint32) *Commands {
	return c.put(0x001C, func(w *buf) { w.u32(key); w.u32(rgba) })
}

func (c *Commands) QueryValues(requestID, sourceID uint32, fromIndex int32, count uint32) *Commands {
	return c.put(0x001D, func(w *buf) { w.u32(requestID); w.u32(sourceID); w.i32(fromIndex); w.u32(count) })
}

func (c *Commands) SetTool(tool uint32, stayArmed bool) *Commands {
	return c.put(0x0020, func(w *buf) { w.u32(tool); w.u32(b2u(stayArmed)) })
}

func (c *Commands) AddDrawing(id, tool, pane, flags uint32, z int32, anchors []Anchor, props *Props) *Commands {
	return c.put(0x0021, func(w *buf) {
		w.u32(id)
		w.u32(tool)
		w.u32(pane)
		w.u32(flags)
		w.i32(z)
		w.u32(uint32(len(anchors)))
		for _, a := range anchors {
			w.i64(a.Time)
			w.f64(a.Price)
		}
		w.b = append(w.b, props.Bytes()...)
	})
}

func (c *Commands) RemoveDrawing(id uint32) *Commands {
	return c.put(0x0023, func(w *buf) { w.u32(id); w.u32(0) })
}

func (c *Commands) SetSignalMap(typ string, templates []Template) *Commands {
	return c.put(0x0030, func(w *buf) {
		w.u32(uint32(len(typ)))
		w.u32(uint32(len(templates)))
		w.str(typ)
		for _, t := range templates {
			props := t.Props.Bytes()
			w.u32(t.Tool)
			w.u32(uint32(len(t.Anchors)))
			w.u32(t.Flags)
			w.u32(t.Direction)
			w.u32(uint32(len(props)))
			w.u32(0)
			for _, a := range t.Anchors {
				w.u32(uint32(a[0]))
				w.u32(uint32(a[1]))
				w.i32(a[2])
				w.u32(0)
			}
			w.b = append(w.b, props...)
		}
	})
}

func (c *Commands) SetSignals(signals []Signal, merge bool) *Commands {
	return c.put(0x0031, func(w *buf) {
		w.u32(b2u(merge))
		w.u32(uint32(len(signals)))
		for _, s := range signals {
			var flags uint32
			var entry, stop float64
			if s.Entry != nil {
				flags |= 1
				entry = *s.Entry
			}
			if s.Stop != nil {
				flags |= 2
				stop = *s.Stop
			}
			w.u32(s.ID)
			w.u32(s.Direction)
			w.u32(uint32(len(s.Points)))
			w.u32(uint32(len(s.Targets)))
			w.u32(flags)
			w.u32(uint32(len(s.Type)))
			w.u32(uint32(len(s.Label)))
			w.u32(0)
			w.f64(entry)
			w.f64(stop)
			for _, p := range s.Points {
				w.i64(p.Time)
				w.f64(p.Price)
			}
			for _, t := range s.Targets {
				w.f64(t)
			}
			w.str(s.Type)
			w.str(s.Label)
		}
	})
}

func (c *Commands) ClearSignals() *Commands {
	return c.put(0x0032, func(w *buf) { w.u32(0); w.u32(0); w.u32(0); w.u32(0) })
}

func (c *Commands) ReplayStart(atMs, subIntervalMs int64) *Commands {
	return c.put(0x0040, func(w *buf) { w.i64(atMs); w.i64(subIntervalMs) })
}
func (c *Commands) ReplayStop() *Commands  { return c.Raw(0x0041, 0, nil) }
func (c *Commands) ReplayPause() *Commands { return c.Raw(0x0043, 0, nil) }
func (c *Commands) ReplayPlay(speed float64) *Commands {
	return c.put(0x0042, func(w *buf) { w.f64(speed) })
}
func (c *Commands) ReplayStep(steps int32) *Commands {
	return c.put(0x0044, func(w *buf) { w.i32(steps); w.u32(0) })
}
func (c *Commands) ReplaySeek(atMs int64) *Commands {
	return c.put(0x0045, func(w *buf) { w.i64(atMs) })
}
func (c *Commands) Advance(elapsedMs float64) *Commands {
	return c.put(0x0046, func(w *buf) { w.f64(elapsedMs) })
}
func (c *Commands) SetSubBars(bars []Bar, intervalMs int64) *Commands {
	return c.put(0x0047, func(w *buf) { w.u32(uint32(len(bars))); w.u32(0); w.i64(intervalMs); w.bars(bars) })
}
func (c *Commands) ReplayPick(on bool) *Commands {
	return c.put(0x0048, func(w *buf) { w.u32(b2u(on)); w.u32(0) })
}

func b2u(b bool) uint32 {
	if b {
		return 1
	}
	return 0
}

// ---- Reading ----

// ErrProtocol is wrapped by every error of the readers.
var ErrProtocol = errors.New("nxaitick: protocol error")

func perr(format string, args ...any) error {
	return fmt.Errorf("%w: %s", ErrProtocol, fmt.Sprintf(format, args...))
}

// Msg is one message of a display list or an events buffer.
type Msg struct {
	Tag     uint16
	Payload []byte
}

// Messages splits a buffer into messages, checking the framing.
func Messages(b []byte) ([]Msg, error) {
	var out []Msg
	for at := 0; at < len(b); {
		if at+8 > len(b) {
			return nil, perr("offset %d: the header runs past the end", at)
		}
		tag := le.Uint16(b[at:])
		n := int(le.Uint32(b[at+4:]))
		if n%8 != 0 {
			return nil, perr("offset %d: payload_len %d is not a multiple of 8", at, n)
		}
		if at+8+n > len(b) {
			return nil, perr("offset %d: the payload runs past the end", at)
		}
		out = append(out, Msg{tag, b[at+8 : at+8+n]})
		at += 8 + n
	}
	return out, nil
}

type rd struct{ p []byte }

func (r rd) u32(at int) uint32  { return le.Uint32(r.p[at:]) }
func (r rd) i32(at int) int32   { return int32(le.Uint32(r.p[at:])) }
func (r rd) i64(at int) int64   { return int64(le.Uint64(r.p[at:])) }
func (r rd) f32(at int) float32 { return math.Float32frombits(le.Uint32(r.p[at:])) }
func (r rd) f64(at int) float64 { return math.Float64frombits(le.Uint64(r.p[at:])) }
func (r rd) str(at int, n uint32) (string, error) {
	if at+pad8(int(n)) != len(r.p) || !utf8.Valid(r.p[at:at+int(n)]) {
		return "", perr("a string with the wrong length or not UTF-8")
	}
	return string(r.p[at : at+int(n)]), nil
}
func (r rd) points(at int, n uint32) []Point {
	out := make([]Point, n)
	for i := range out {
		out[i] = Point{r.f32(at + 8*i), r.f32(at + 8*i + 4)}
	}
	return out
}

// Point is a point in CSS pixels.
type Point struct{ X, Y float32 }

// Rect is a rectangle in CSS pixels.
type Rect struct{ X, Y, W, H float32 }

// DrawOp is one draw operation: Layer, RectBatch, Lines, Text, ClipSet, ClipClear, Polyline,
// Polygon, Path or Unknown.
type DrawOp interface{ drawOp() }

type Layer struct {
	Layer   uint32
	Repaint bool
}
type RectBatch struct {
	RGBA  uint32
	Rects []Rect
}
type Lines struct {
	RGBA     uint32
	Width    float32
	Dash     uint32 // 0 solid, 1 dashed, 2 dotted
	Segments [][4]float32
}
type Text struct {
	RGBA                  uint32
	Font, Align, Baseline uint8
	X, Y, Size            float32
	Text                  string
}
type ClipSet struct{ Rect Rect }
type ClipClear struct{}
type Polyline struct {
	RGBA   uint32
	Width  float32
	Dash   uint32
	Points []Point
}
type Polygon struct {
	RGBA   uint32
	Points []Point
}

// Path verbs: 0 M, 1 L, 2 Q, 3 C, 4 Z.
type Path struct {
	Fill, Stroke uint32
	Width        float32
	Dash         uint32
	Verbs        []byte
	Points       []Point
}

// Unknown is a message with a tag this binding does not know. It is skipped, not an error.
type Unknown struct {
	Tag     uint16
	Payload []byte
}

func (Layer) drawOp()     {}
func (RectBatch) drawOp() {}
func (Lines) drawOp()     {}
func (Text) drawOp()      {}
func (ClipSet) drawOp()   {}
func (ClipClear) drawOp() {}
func (Polyline) drawOp()  {}
func (Polygon) drawOp()   {}
func (Path) drawOp()      {}
func (Unknown) drawOp()   {}
func (Unknown) event()    {}

var verbPoints = [5]int{1, 1, 2, 3, 0}

// DecodeDrawOp reads one draw operation.
func DecodeDrawOp(m Msg) (DrawOp, error) {
	r, n := rd{m.Payload}, len(m.Payload)
	need := func(ok bool, what string) error {
		if !ok {
			return perr("%s", what)
		}
		return nil
	}
	switch m.Tag {
	case 0x0103:
		if err := need(n == 8 && r.u32(0) < 3 && r.u32(4)&^1 == 0, "Layer"); err != nil {
			return nil, err
		}
		return Layer{r.u32(0), r.u32(4)&1 == 1}, nil
	case 0x0101:
		if err := need(n >= 8 && n == 8+16*int(r.u32(4)), "RectBatch: count"); err != nil {
			return nil, err
		}
		rects := make([]Rect, r.u32(4))
		for i := range rects {
			at := 8 + 16*i
			rects[i] = Rect{r.f32(at), r.f32(at + 4), r.f32(at + 8), r.f32(at + 12)}
		}
		return RectBatch{r.u32(0), rects}, nil
	case 0x0102:
		if err := need(n >= 16 && n == 16+16*int(r.u32(4)) && r.u32(12) <= 2, "Lines: count or dash"); err != nil {
			return nil, err
		}
		segs := make([][4]float32, r.u32(4))
		for i := range segs {
			at := 16 + 16*i
			segs[i] = [4]float32{r.f32(at), r.f32(at + 4), r.f32(at + 8), r.f32(at + 12)}
		}
		return Lines{r.u32(0), r.f32(8), r.u32(12), segs}, nil
	case 0x0104:
		if err := need(n >= 24 && m.Payload[5] <= 2 && m.Payload[6] <= 3 && m.Payload[7] == 0, "Text"); err != nil {
			return nil, err
		}
		s, err := r.str(24, r.u32(20))
		if err != nil {
			return nil, err
		}
		return Text{r.u32(0), m.Payload[4], m.Payload[5], m.Payload[6], r.f32(8), r.f32(12), r.f32(16), s}, nil
	case 0x0105:
		if err := need(n == 16, "ClipSet"); err != nil {
			return nil, err
		}
		return ClipSet{Rect{r.f32(0), r.f32(4), r.f32(8), r.f32(12)}}, nil
	case 0x0106:
		if err := need(n == 0, "ClipClear"); err != nil {
			return nil, err
		}
		return ClipClear{}, nil
	case 0x0107:
		if err := need(n >= 16 && n == 16+8*int(r.u32(4)) && r.u32(12) <= 2, "Polyline: count or dash"); err != nil {
			return nil, err
		}
		return Polyline{r.u32(0), r.f32(8), r.u32(12), r.points(16, r.u32(4))}, nil
	case 0x0108:
		if err := need(n >= 8 && n == 8+8*int(r.u32(4)), "Polygon: count"); err != nil {
			return nil, err
		}
		return Polygon{r.u32(0), r.points(8, r.u32(4))}, nil
	case 0x0109:
		if err := need(n >= 24, "Path"); err != nil {
			return nil, err
		}
		nv, np := int(r.u32(16)), int(r.u32(20))
		if err := need(nv <= 65536 && r.u32(12) <= 2 && n == 24+pad8(nv)+8*np, "Path: counts"); err != nil {
			return nil, err
		}
		verbs := append([]byte(nil), m.Payload[24:24+nv]...)
		total := 0
		for i, v := range verbs {
			if v > 4 || (i == 0 && v != 0) {
				return nil, perr("Path: verbs")
			}
			total += verbPoints[v]
		}
		if err := need(total == np, "Path: point count"); err != nil {
			return nil, err
		}
		return Path{r.u32(0), r.u32(4), r.f32(8), r.u32(12), verbs, r.points(24+pad8(nv), uint32(np))}, nil
	}
	return Unknown{m.Tag, m.Payload}, nil
}

// DecodeDisplayList reads a frame and checks the rules of "Frames and layers".
func DecodeDisplayList(b []byte) ([]DrawOp, error) {
	msgs, err := Messages(b)
	if err != nil {
		return nil, err
	}
	ops := make([]DrawOp, 0, len(msgs))
	var layers []uint32
	kept := false
	for _, m := range msgs {
		op, err := DecodeDrawOp(m)
		if err != nil {
			return nil, err
		}
		switch o := op.(type) {
		case Layer:
			layers = append(layers, o.Layer)
			kept = !o.Repaint
		case Unknown:
		default:
			if len(layers) == 0 || kept {
				return nil, perr("an operation before the first Layer or after a kept layer")
			}
		}
		ops = append(ops, op)
	}
	if len(b) > 0 && (len(layers) != 3 || layers[0] != 0 || layers[1] != 1 || layers[2] != 2) {
		return nil, perr("a frame names every layer once, in order")
	}
	return ops, nil
}

// Event is one event of the core: one of the types below, or Unknown.
type Event interface{ event() }

type MeasureText struct {
	Font uint32
	Size float32
	Text string
}
type Cursor struct{ Cursor uint32 }
type NeedHistory struct {
	BeforeMs int64
	Count    uint32
}
type RangeChanged struct {
	FromMs, ToMs          int64
	FirstIndex, LastIndex int32
}
type SourceError struct {
	ID, Code uint32
	Message  string
}
type Crosshair struct {
	TimeMs int64
	Index  int32
	Pane   uint32
}

// Values answers a QueryValues: Plots[p][i] is plot p at bar FromIndex + i.
type Values struct {
	RequestID, SourceID uint32
	FromIndex           int32
	Plots               [][]float64
}

// Drawing is DrawingCreated or DrawingChanged. Props is the raw property list.
type Drawing struct {
	Changed               bool
	ID, Tool, Pane, Flags uint32
	Z                     int32
	Anchors               []Anchor
	Props                 []byte
}
type DrawingRemoved struct{ ID uint32 }
type SelectionChanged struct{ ID uint32 }
type ToolChanged struct{ Tool, Flags uint32 }
type Exported struct {
	RequestID uint32
	JSON      string
}
type DrawingRejected struct{ ID, Code uint32 }
type AlertFired struct {
	AlertID, DrawingID uint32
	TimeMs             int64
	Price, LinePrice   float64
	Direction          uint8
	Replayed           bool
	Label              string
}
type SignalClicked struct{ ID uint32 }
type ReplayState struct {
	Mode, Flags uint32 // mode: 0 off, 1 paused, 2 playing, 3 ended
	CursorMs    int64
	Speed       float64
	Index       int32
}
type NeedSubBars struct{ FromMs, ToMs, IntervalMs int64 }

func (MeasureText) event()      {}
func (Cursor) event()           {}
func (NeedHistory) event()      {}
func (RangeChanged) event()     {}
func (SourceError) event()      {}
func (Crosshair) event()        {}
func (Values) event()           {}
func (Drawing) event()          {}
func (DrawingRemoved) event()   {}
func (SelectionChanged) event() {}
func (ToolChanged) event()      {}
func (Exported) event()         {}
func (DrawingRejected) event()  {}
func (AlertFired) event()       {}
func (SignalClicked) event()    {}
func (ReplayState) event()      {}
func (NeedSubBars) event()      {}

var eventSizes = map[uint16]int{
	0x0201: 16, 0x0202: 8, 0x0203: 16, 0x0204: 24, 0x0205: 16, 0x0206: 16, 0x0207: 24, 0x0210: 24, 0x0211: 24,
	0x0212: 8, 0x0213: 8, 0x0214: 8, 0x0215: 8, 0x0216: 8, 0x0220: 40, 0x0222: 8, 0x0230: 32, 0x0231: 24,
}

// DecodeEvent reads one event.
func DecodeEvent(m Msg) (Event, error) {
	r := rd{m.Payload}
	if min, ok := eventSizes[m.Tag]; ok && len(m.Payload) < min {
		return nil, perr("event 0x%04x: payload too short", m.Tag)
	}
	switch m.Tag {
	case 0x0201:
		s, err := r.str(16, r.u32(8))
		return MeasureText{r.u32(0), r.f32(4), s}, err
	case 0x0202:
		return Cursor{r.u32(0)}, nil
	case 0x0203:
		return NeedHistory{r.i64(0), r.u32(8)}, nil
	case 0x0204:
		return RangeChanged{r.i64(0), r.i64(8), r.i32(16), r.i32(20)}, nil
	case 0x0205:
		s, err := r.str(16, r.u32(8))
		return SourceError{r.u32(0), r.u32(4), s}, err
	case 0x0206:
		return Crosshair{r.i64(0), r.i32(8), r.u32(12)}, nil
	case 0x0207:
		pc, n := int(r.u32(12)), int(r.u32(16))
		if len(m.Payload) != 24+8*pc*n {
			return nil, perr("Values: counts")
		}
		plots := make([][]float64, pc)
		for p := range plots {
			plots[p] = make([]float64, n)
			for i := range plots[p] {
				plots[p][i] = r.f64(24 + 8*(p*n+i))
			}
		}
		return Values{r.u32(0), r.u32(4), r.i32(8), plots}, nil
	case 0x0210, 0x0211:
		n := int(r.u32(20))
		if len(m.Payload) < 24+16*n {
			return nil, perr("Drawing: anchors")
		}
		anchors := make([]Anchor, n)
		for i := range anchors {
			anchors[i] = Anchor{r.i64(24 + 16*i), r.f64(32 + 16*i)}
		}
		return Drawing{m.Tag == 0x0211, r.u32(0), r.u32(4), r.u32(8), r.u32(12), r.i32(16), anchors, m.Payload[24+16*n:]}, nil
	case 0x0212:
		return DrawingRemoved{r.u32(0)}, nil
	case 0x0213:
		return SelectionChanged{r.u32(0)}, nil
	case 0x0214:
		return ToolChanged{r.u32(0), r.u32(4)}, nil
	case 0x0215:
		s, err := r.str(8, r.u32(4))
		return Exported{r.u32(0), s}, err
	case 0x0216:
		return DrawingRejected{r.u32(0), r.u32(4)}, nil
	case 0x0220:
		s, err := r.str(40, r.u32(36))
		return AlertFired{r.u32(0), r.u32(4), r.i64(8), r.f64(16), r.f64(24), m.Payload[32], m.Payload[33]&1 == 1, s}, err
	case 0x0222:
		return SignalClicked{r.u32(0)}, nil
	case 0x0230:
		return ReplayState{r.u32(0), r.u32(4), r.i64(8), r.f64(16), r.i32(24)}, nil
	case 0x0231:
		return NeedSubBars{r.i64(0), r.i64(8), r.i64(16)}, nil
	}
	return Unknown{m.Tag, m.Payload}, nil
}

// DecodeEvents reads an events buffer. Unknown tags come back as Unknown.
func DecodeEvents(b []byte) ([]Event, error) {
	msgs, err := Messages(b)
	if err != nil {
		return nil, err
	}
	out := make([]Event, 0, len(msgs))
	for _, m := range msgs {
		e, err := DecodeEvent(m)
		if err != nil {
			return nil, err
		}
		out = append(out, e)
	}
	return out, nil
}

// ConformanceWidth is the width the conformance suite's answers use: each character is
// 7 × size / 12 pixels wide.
func ConformanceWidth(font uint32, size float32, text string) float32 {
	return float32(utf8.RuneCountInString(text)) * 7 * size / 12
}

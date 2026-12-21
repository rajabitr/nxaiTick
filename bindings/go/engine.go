package nxaitick

/*
#cgo LDFLAGS: -lnxt_abi
#include <stdlib.h>
#include <string.h>
#include "nxaitick.h"
*/
import "C"

import (
	"encoding/binary"
	"errors"
	"fmt"
	"unsafe"
)

// ABIVersion is nxt_abi_version(): the protocol the native core speaks.
func ABIVersion() uint32 { return uint32(C.nxt_abi_version()) }

// StatusError is a call that returned a status other than Ok.
type StatusError struct {
	Call   string
	Status Status
}

func (e *StatusError) Error() string {
	return fmt.Sprintf("nxaitick: %s returned %v (%d)", e.Call, e.Status, uint32(e.Status))
}

// Engine is one chart engine. Close frees it.
type Engine struct {
	h       C.uint32_t
	pending []byte
}

// NewEngine creates an engine.
func NewEngine() (*Engine, error) {
	if v := ABIVersion(); v != ProtocolVersion {
		return nil, fmt.Errorf("nxaitick: the core speaks protocol %d, this binding %d", v, ProtocolVersion)
	}
	h := C.nxt_engine_new()
	if h == 0 {
		return nil, errors.New("nxaitick: no engine could be created")
	}
	return &Engine{h: h}, nil
}

// Close frees the engine. Closing twice is harmless.
func (e *Engine) Close() {
	if e.h != 0 {
		C.nxt_engine_free(e.h)
		e.h = 0
	}
}

// SubmitBytes writes a command buffer into the core and applies it.
func (e *Engine) SubmitBytes(b []byte) Status {
	ptr := C.nxt_input_reserve(e.h, C.uint32_t(len(b)))
	if ptr == nil {
		return StatusBadEngine
	}
	if len(b) > 0 {
		C.memcpy(unsafe.Pointer(ptr), unsafe.Pointer(&b[0]), C.size_t(len(b)))
	}
	return Status(C.nxt_input_submit(e.h, C.uint32_t(len(b))))
}

// Submit submits one command by its tag (any command of the protocol).
func (e *Engine) Submit(tag uint16, payload []byte) Status {
	return e.SubmitBytes(Message(tag, 0, payload))
}

// Render builds a frame.
func (e *Engine) Render() Status { return Status(C.nxt_render(e.h)) }

func copyOut(p *C.uint8_t, n C.uint32_t) []byte {
	if n == 0 || p == nil {
		return []byte{}
	}
	return C.GoBytes(unsafe.Pointer(p), C.int(n))
}

// DisplayList is a copy of the frame built by the last Render.
func (e *Engine) DisplayList() []byte {
	return copyOut((*C.uint8_t)(unsafe.Pointer(C.nxt_display_ptr(e.h))), C.nxt_display_len(e.h))
}

// EventsBytes is a copy of the events closed by the last Render.
func (e *Engine) EventsBytes() []byte {
	return copyOut((*C.uint8_t)(unsafe.Pointer(C.nxt_events_ptr(e.h))), C.nxt_events_len(e.h))
}

// Events reads the events of the last Render.
func (e *Engine) Events() ([]Event, error) { return DecodeEvents(e.EventsBytes()) }

// Send queues commands for the next Frame.
func (e *Engine) Send(c *Commands) { e.pending = append(e.pending, c.Bytes()...) }

// MeasureFunc measures a string: font role, size and text to a width in CSS pixels.
type MeasureFunc func(font uint32, size float32, text string) float32

// Frame is what one call of Engine.Frame produced.
type Frame struct {
	Display []byte  // the display list to paint
	Events  []Event // the events of every render, in order
	Renders int
}

// Ops reads the display list.
func (f *Frame) Ops() ([]DrawOp, error) { return DecodeDisplayList(f.Display) }

// Frame runs "A frame, step by step" of protocol.md: it submits what was queued, renders,
// answers MeasureText with measure and renders again, at most three renders in all. A nil
// measure uses ConformanceWidth.
func (e *Engine) Frame(measure MeasureFunc) (*Frame, error) {
	if measure == nil {
		measure = ConformanceWidth
	}
	out := &Frame{}
	for {
		if len(e.pending) > 0 {
			dropped := e.pending
			e.pending = nil
			if s := e.SubmitBytes(dropped); s != StatusOK {
				// Nothing was applied: repaint everything with the next frame, and measure
				// again if the dropped commands said that text metrics changed.
				e.pending = Message(0x0009, metricsChanged(dropped), nil)
				return nil, &StatusError{"nxt_input_submit", s}
			}
		}
		if s := e.Render(); s != StatusOK {
			return nil, &StatusError{"nxt_render", s}
		}
		out.Renders++
		events, err := e.Events()
		if err != nil {
			return nil, err
		}
		out.Events = append(out.Events, events...)
		answers := &Commands{}
		for _, ev := range events {
			if m, ok := ev.(MeasureText); ok {
				answers.TextMetrics(m.Font, m.Size, measure(m.Font, m.Size, m.Text), m.Text)
			}
		}
		e.pending = append(e.pending, answers.Bytes()...)
		if answers.Len() == 0 || out.Renders == 3 {
			out.Display = e.DisplayList()
			return out, nil
		}
	}
}

// metricsChanged is 1 when a command buffer holds an Invalidate with bit 0 (text metrics
// changed) set.
func metricsChanged(b []byte) uint16 {
	for at := 0; at+8 <= len(b); at += 8 + int(binary.LittleEndian.Uint32(b[at+4:])) {
		if binary.LittleEndian.Uint16(b[at:]) == 0x0009 && binary.LittleEndian.Uint16(b[at+2:])&1 == 1 {
			return 1
		}
	}
	return 0
}

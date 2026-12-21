package nxaitick

import (
	"bytes"
	"encoding/json"
	"errors"
	"fmt"
	"os"
	"path/filepath"
)

// ErrMismatch is wrapped by the error of a case whose bytes differ from the core's.
var ErrMismatch = errors.New("mismatch")

// DefaultFeatures are the Cargo features of the default build of the core.
var DefaultFeatures = []string{"detect", "replay"}

// RunCase plays one conformance case file through a new engine and compares every byte.
func RunCase(data []byte) error {
	if len(data) < 16 || !bytes.Equal(data[:8], []byte("NXTCASE\x00")) || le.Uint32(data[8:]) != 0 {
		return errors.New("not a case file")
	}
	steps := le.Uint32(data[12:])
	e, err := NewEngine()
	if err != nil {
		return err
	}
	defer e.Close()
	at := 16
	for step := uint32(0); step < steps; step++ {
		if at+16 > len(data) {
			return errors.New("bad file: a step runs past the end")
		}
		kind, a, b, c := le.Uint32(data[at:]), le.Uint32(data[at+4:]), le.Uint32(data[at+8:]), le.Uint32(data[at+12:])
		at += 16
		switch kind {
		case 1:
			if at+pad8(int(a)) > len(data) {
				return errors.New("bad file")
			}
			if st := e.SubmitBytes(data[at : at+int(a)]); uint32(st) != b {
				return fmt.Errorf("%w: step %d: submit returned %d, the case has %d", ErrMismatch, step, st, b)
			}
			at += pad8(int(a))
		case 2:
			if at+pad8(int(b))+pad8(int(c)) > len(data) {
				return errors.New("bad file")
			}
			if st := e.Render(); uint32(st) != a {
				return fmt.Errorf("%w: step %d: render returned %d, the case has %d", ErrMismatch, step, st, a)
			}
			if d := e.DisplayList(); !bytes.Equal(d, data[at:at+int(b)]) {
				return fmt.Errorf("%w: step %d: display list differs (%d bytes, the case has %d)", ErrMismatch, step, len(d), b)
			}
			at += pad8(int(b))
			if ev := e.EventsBytes(); !bytes.Equal(ev, data[at:at+int(c)]) {
				return fmt.Errorf("%w: step %d: events differ (%d bytes, the case has %d)", ErrMismatch, step, len(ev), c)
			}
			at += pad8(int(c))
		default:
			return fmt.Errorf("bad file: step %d has kind %d", step, kind)
		}
	}
	if at != len(data) {
		return errors.New("bad file: bytes after the last step")
	}
	return nil
}

// SuiteReport lists the cases that passed and those skipped for a missing feature.
type SuiteReport struct {
	Passed  []string
	Skipped map[string][]string
}

// FNV1a64 is the hash of index.json, in hexadecimal.
func FNV1a64(b []byte) string {
	h := uint64(0xcbf29ce484222325)
	for _, x := range b {
		h ^= uint64(x)
		h *= 0x100000001b3
	}
	return fmt.Sprintf("%016x", h)
}

// RunSuite plays every case of a conformance folder. A case that needs a feature not in
// features is skipped. It stops at the first case that fails.
func RunSuite(folder string, features []string) (*SuiteReport, error) {
	raw, err := os.ReadFile(filepath.Join(folder, "index.json"))
	if err != nil {
		return nil, err
	}
	var index struct {
		ProtocolVersion uint32 `json:"protocol_version"`
		Cases           []struct {
			Name     string   `json:"name"`
			File     string   `json:"file"`
			Features []string `json:"features"`
			FNV      string   `json:"fnv1a64"`
		} `json:"cases"`
	}
	if err := json.Unmarshal(raw, &index); err != nil {
		return nil, err
	}
	if index.ProtocolVersion != ABIVersion() {
		return nil, fmt.Errorf("the suite is protocol %d, the core %d", index.ProtocolVersion, ABIVersion())
	}
	have := map[string]bool{}
	for _, f := range features {
		have[f] = true
	}
	report := &SuiteReport{Skipped: map[string][]string{}}
	for _, c := range index.Cases {
		var missing []string
		for _, f := range c.Features {
			if !have[f] {
				missing = append(missing, f)
			}
		}
		if len(missing) > 0 {
			report.Skipped[c.Name] = missing
			continue
		}
		data, err := os.ReadFile(filepath.Join(folder, c.File))
		if err != nil {
			return report, err
		}
		if FNV1a64(data) != c.FNV {
			return report, fmt.Errorf("%s: the file's hash is not the index's", c.Name)
		}
		if err := RunCase(data); err != nil {
			return report, fmt.Errorf("%s: %w", c.Name, err)
		}
		report.Passed = append(report.Passed, c.Name)
	}
	return report, nil
}

// FindSuite looks for conformance/index.json in the working folder and its parents.
func FindSuite() (string, error) {
	dir, err := os.Getwd()
	if err != nil {
		return "", err
	}
	for {
		if _, err := os.Stat(filepath.Join(dir, "conformance", "index.json")); err == nil {
			return filepath.Join(dir, "conformance"), nil
		}
		parent := filepath.Dir(dir)
		if parent == dir {
			return "", errors.New("conformance/index.json not found; pass the folder")
		}
		dir = parent
	}
}

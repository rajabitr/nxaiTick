// Loads the nxaiTick core in a pure-Go WebAssembly runtime, sends one Resize command,
// renders a frame and decodes the rectangle.
//
// Usage: go run . [-engine auto|compiler|interpreter] <path to nxt.wasm>
package main

import (
	"context"
	"encoding/binary"
	"flag"
	"fmt"
	"log"
	"math"
	"os"
	"time"

	"github.com/tetratelabs/wazero"
)

func main() {
	engineName := flag.String("engine", "auto", "wazero engine: auto, compiler or interpreter")
	flag.Parse()
	if flag.NArg() != 1 {
		log.Fatal("usage: go run . [-engine auto|compiler|interpreter] <path to nxt.wasm>")
	}
	wasm, err := os.ReadFile(flag.Arg(0))
	if err != nil {
		log.Fatal(err)
	}

	// "auto" is what a program gets when it does not choose: the compiler where wazero
	// supports the platform, otherwise the interpreter. "compiler" panics where the
	// compiler is not supported, which is how this spike checks that it is.
	var config wazero.RuntimeConfig
	switch *engineName {
	case "auto":
		config = wazero.NewRuntimeConfig()
	case "compiler":
		config = wazero.NewRuntimeConfigCompiler()
	case "interpreter":
		config = wazero.NewRuntimeConfigInterpreter()
	default:
		log.Fatalf("unknown engine %q", *engineName)
	}
	fmt.Printf("engine: %s\n", *engineName)

	ctx := context.Background()
	runtime := wazero.NewRuntimeWithConfig(ctx, config)
	defer runtime.Close(ctx)

	start := time.Now()
	mod, err := runtime.Instantiate(ctx, wasm)
	if err != nil {
		log.Fatalf("instantiate: %v", err)
	}
	fmt.Printf("compiled and instantiated in %v\n", time.Since(start))

	call := func(name string, args ...uint64) uint64 {
		res, err := mod.ExportedFunction(name).Call(ctx, args...)
		if err != nil {
			log.Fatalf("%s: %v", name, err)
		}
		if len(res) == 0 {
			return 0
		}
		return res[0]
	}

	fmt.Printf("protocol version %d\n", call("nxt_abi_version"))
	engine := call("nxt_engine_new")
	if engine == 0 {
		log.Fatal("no engine could be created")
	}

	cmd := make([]byte, 24) // 8-byte header + 16-byte payload; the last 4 bytes are reserved zeros
	binary.LittleEndian.PutUint16(cmd[0:], 0x0001)
	binary.LittleEndian.PutUint32(cmd[4:], 16)
	binary.LittleEndian.PutUint32(cmd[8:], math.Float32bits(800))
	binary.LittleEndian.PutUint32(cmd[12:], math.Float32bits(400))
	binary.LittleEndian.PutUint32(cmd[16:], math.Float32bits(2))

	input := uint32(call("nxt_input_reserve", engine, 24))
	if input == 0 {
		log.Fatal("the core could not reserve an input buffer")
	}
	if !mod.Memory().Write(input, cmd) {
		log.Fatal("could not write the command into memory")
	}
	if status := call("nxt_input_submit", engine, 24); status != 0 {
		log.Fatalf("submit returned status %d", status)
	}

	if status := call("nxt_render", engine); status != 0 {
		log.Fatalf("render returned status %d", status)
	}
	frameLen := uint32(call("nxt_display_len", engine))
	frame, ok := mod.Memory().Read(uint32(call("nxt_display_ptr", engine)), frameLen)
	if !ok {
		log.Fatal("could not read the frame")
	}

	tag := binary.LittleEndian.Uint16(frame[0:])
	rgba := binary.LittleEndian.Uint32(frame[8:])
	count := binary.LittleEndian.Uint32(frame[12:])
	rect := make([]float32, 4)
	for i := range rect {
		rect[i] = math.Float32frombits(binary.LittleEndian.Uint32(frame[16+4*i:]))
	}
	fmt.Printf("frame: %d bytes, tag 0x%04x, color #%08x, %d rectangle(s), first %v\n", frameLen, tag, rgba, count, rect)

	want := []float32{200, 100, 400, 200}
	for i := range want {
		if rect[i] != want[i] {
			log.Fatalf("rectangle is %v, want %v", rect, want)
		}
	}

	// Warm up, so that the timed loops do not include the first calls.
	const rounds = 100_000
	for i := 0; i < rounds/10; i++ {
		call("nxt_input_submit", engine, 24)
		call("nxt_render", engine)
	}

	// As a host would write it first: look the function up by name on every call.
	start = time.Now()
	for i := 0; i < rounds; i++ {
		call("nxt_input_submit", engine, 24)
		call("nxt_render", engine)
	}
	fmt.Printf("resize + render: %v per call pair\n", time.Since(start)/rounds)

	// As a binding would write it: look the functions up once, and pass a stack that is
	// reused, so that a call allocates nothing in Go.
	submit := mod.ExportedFunction("nxt_input_submit")
	render := mod.ExportedFunction("nxt_render")
	stack := make([]uint64, 2)
	start = time.Now()
	for i := 0; i < rounds; i++ {
		stack[0], stack[1] = engine, 24
		if err := submit.CallWithStack(ctx, stack); err != nil || stack[0] != 0 {
			log.Fatalf("submit: status %d, error %v", stack[0], err)
		}
		stack[0] = engine
		if err := render.CallWithStack(ctx, stack); err != nil || stack[0] != 0 {
			log.Fatalf("render: status %d, error %v", stack[0], err)
		}
	}
	fmt.Printf("resize + render, functions looked up once: %v per call pair\n", time.Since(start)/rounds)

	call("nxt_engine_free", engine)
	fmt.Println("OK")
}

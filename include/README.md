# Native libraries and C headers

| Header | Library | Functions |
|---|---|---|
| `nxaitick.h` | `nxt_abi` (crate `crates/nxt-abi`) | The chart core: `nxt_*`, see `docs/reference/protocol.md` |
| `nxaitick_sim.h` | `nxt_sim_abi` (crate `crates/nxt-sim-abi`) | The simulator: `nxs_*`, see `docs/reference/sim-protocol.md` |

The headers are written by hand. A test (`cargo test -p nxt-abi --test c_header`) checks that they declare exactly the functions the specification lists and the crates export, with the same constants, and compiles C programs against them with the system C compiler.

## Building

```sh
cargo build -p nxt-abi -p nxt-sim-abi --release
```

Each crate builds a shared and a static library into `target/release/`:

| Platform | Shared library | Static library |
|---|---|---|
| macOS | `libnxt_abi.dylib` | `libnxt_abi.a` |
| Linux | `libnxt_abi.so` | `libnxt_abi.a` |
| Windows (MSVC) | `nxt_abi.dll` with its import library `nxt_abi.dll.lib` | `nxt_abi.lib` |
| Windows (GNU) | `nxt_abi.dll` with `libnxt_abi.dll.a` | `libnxt_abi.a` |

The simulator's files are the same with `nxt_sim_abi` in place of `nxt_abi`. Only the macOS build is checked here (arm64, by the test above); the other rows are the names Rust gives these crate types.

The chart core includes the pattern detector (`Detect`) and replay by default. Without the detector it is smaller: `cargo build -p nxt-abi --release --no-default-features --features replay`.

## Linking

Static, macOS (nothing else is needed; the system library comes with every program):

```sh
cc -I include app.c target/release/libnxt_abi.a -o app
```

Static, Linux (the libraries the Rust standard library uses):

```sh
cc -I include app.c target/release/libnxt_abi.a -lgcc_s -lutil -lrt -lpthread -lm -ldl -lc -o app
```

`rustc --print native-static-libs` lists them for any other target.

Shared, macOS or Linux:

```sh
cc -I include app.c -Ltarget/release -lnxt_abi -Wl,-rpath,"$PWD/target/release" -o app
```

On macOS cargo gives the library an install name that is the absolute path it was built at, so a program finds it there and nowhere else. Before shipping it, give it a relative one and link with a run path:

```sh
install_name_tool -id @rpath/libnxt_abi.dylib libnxt_abi.dylib
cc -I include app.c -L. -lnxt_abi -Wl,-rpath,@executable_path -o app
```

On Linux the program finds `libnxt_abi.so` through its run path or `LD_LIBRARY_PATH`.

Windows, MSVC:

```bat
cl /I include app.c target\release\nxt_abi.dll.lib
rem or static, with the system libraries that `rustc --print native-static-libs` lists:
cl /I include app.c target\release\nxt_abi.lib <system libraries>
```

Both headers are valid C99 and C++ (they wrap the declarations in `extern "C"`).

## Using the chart core from C

```c
#include "nxaitick.h"

uint32_t engine = nxt_engine_new();
uint8_t *input = nxt_input_reserve(engine, len);   /* write `len` bytes of commands */
memcpy(input, commands, len);
uint32_t status = nxt_input_submit(engine, len);   /* NXT_STATUS_OK or a failure */
nxt_render(engine);
const uint8_t *frame = nxt_display_ptr(engine);    /* nxt_display_len(engine) bytes */
const uint8_t *events = nxt_events_ptr(engine);    /* nxt_events_len(engine) bytes */
/* paint the frame, answer MeasureText events, render again ... */
nxt_engine_free(engine);
```

`conformance/runners/c/run_case.c` is a complete program: it plays the conformance suite through these functions. `include/tests/` holds the two small programs the test compiles.

Calls may come from any thread; the core takes one lock per call. Pointers stay valid until the next call named in the specification's "Buffers" section.

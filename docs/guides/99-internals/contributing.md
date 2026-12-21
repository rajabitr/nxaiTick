# Build, test and submit a change

Everything CI runs is one command.

## Example

```bash
pnpm install
pnpm run ci
```

## Requirements

| Tool | Version | Used for |
|---|---|---|
| Rust | stable, installed from `rust-toolchain.toml` by `rustup` | The core |
| Node | 22 or newer | The web host, tests and tools |
| pnpm | 12 | The package workspace |

## Commands

| Command | What it does |
|---|---|
| `pnpm run build` | Builds the web host and the WebAssembly core |
| `pnpm run lint` | Checks formatting and runs Clippy with warnings as errors |
| `pnpm run test:rust` | Runs the Rust tests |
| `pnpm run test:web` | Runs the web host tests against the built core |
| `pnpm run test:tools` | Runs the tests of the build tools |
| `pnpm run size` | Fails if a build output is over its budget in `bench/budgets.json` |
| `pnpm run bench` | Prints benchmark results as JSON lines |
| `pnpm run ci` | All of the above, in the order CI runs them |

## Rules

1. **Write the test first.** A change without a test that failed before it is not accepted.
2. **No `unsafe` code.** A workspace lint denies it. `nxt-abi` allows it only on the attribute that exports a function.
3. **The core takes no dependencies** without a written reason covering license and size.
4. **A protocol change updates three things together:** the code, `docs/reference/protocol.md`, and the byte-exact tests.
5. **No code from TradingView's library or from OpenTick.** See `docs/plans/references-and-clean-room.md`.
6. **A feature ships with its guide.** The guide's example must run in CI.

## Pitfalls

- Run `cargo fmt --all` before committing. CI checks formatting.
- The web tests need a fresh core. Run `pnpm run build` after changing Rust code.

## Related

- [Architecture](architecture.md)
- [Protocol specification](../../reference/protocol.md)

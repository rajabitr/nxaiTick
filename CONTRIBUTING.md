# Contributing to nxaiTick

Thank you for helping. The full guide, with the architecture and the rules in detail, is [docs/guides/99-internals/contributing.md](docs/guides/99-internals/contributing.md). The short version:

## Run everything

```sh
pnpm install
pnpm run ci
```

`pnpm run ci` is exactly what CI runs: formatting and Clippy, the Rust tests, the build (web host, WebAssembly, React, UI), the web tests, the guide checks, the tool tests, the size budgets and the benchmarks. A change is ready when it passes.

## Toolchain

| Tool | Version |
|---|---|
| Rust | stable, installed from `rust-toolchain.toml` by `rustup` (minimum 1.88), with the `wasm32-unknown-unknown` target |
| Node | 22 or newer |
| pnpm | 12 |

## Rules

1. Write the test first. A change without a test that failed before it is not accepted.
2. No `unsafe` code. A workspace lint denies it.
3. The core takes no new dependency without a written reason covering license and size.
4. A protocol change updates the code, [the protocol specification](docs/reference/protocol.md) and the byte-exact tests together.
5. A feature ships with its guide, and the guide's example runs in CI.
6. **No code from other charting libraries is accepted.** That includes TradingView's charting library, OpenTick and any other charting project, in whole, in part or translated. You may study what a feature does; you must write the code yourself. See [the clean-room rules](docs/plans/references-and-clean-room.md). A pull request that contains such code is closed.

## License

By contributing you agree that your contribution is licensed under the MIT license or the Apache License 2.0, at the user's option, the same as the rest of the project (see `LICENSE-MIT` and `LICENSE-APACHE`). There is no contributor agreement to sign and no sign-off line to add.

## Other

- Report security problems privately, as [SECURITY.md](SECURITY.md) describes.
- Everyone taking part follows the [code of conduct](CODE_OF_CONDUCT.md).
- Changes that users will notice go in [CHANGELOG.md](CHANGELOG.md).

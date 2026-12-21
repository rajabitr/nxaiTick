# Versioning

nxaiTick has several things that are versioned: the binary protocol, the C ABI, the npm packages, the Rust crates and the language bindings. This page says what each number means, what counts as a breaking change, how long old behavior is kept, and which versions are supported.

## Summary

| Thing | Version | Breaking change means |
|---|---|---|
| Binary protocol (`nxt_abi_version()`) | An integer: 1 at the first release | A host built for version N cannot work with a core of version N |
| Simulator and detector protocols (`nxs_abi_version()`, `nxd_abi_version()`) | An integer each: 1 at the first release | Same |
| C ABI (`nxaitick.h`, `nxaitick_sim.h`) | The protocol's integer, plus the package version | A declared function changes its signature or is removed |
| npm packages (`@nxai/tick`, `-ui`, `-react`, `-react-native`) | Semantic version | A documented export, option, event or behavior changes incompatibly |
| Rust crates | Semantic version | A public item changes incompatibly |
| Bindings (Go, Python, Swift, Kotlin) | Semantic version, the same as the release | The binding's public API changes incompatibly |

All packages, crates and bindings of one release carry the same version number and are built from the same commit. Use matching versions together.

## The protocol

The protocol is the byte format of commands, display lists and events between a host and the core, and the signatures of the C functions that carry them. It is specified in [protocol](reference/protocol.md).

Before the first release it is **version 0**, and it may change between any two commits. At the first release (0.1.0) it becomes **version 1**, and from then on:

- **Compatible changes** keep the number: a new command, event, draw operation, property or status code; a new flag bit that older parties treat as unset; a new optional field added at the end of a message the reader length-checks. The existing rules make these safe: a core that does not know a command returns `UnknownTag`; a host that does not know a draw or event tag skips the message; a host that does not know a status code treats it as a failure.
- **Breaking changes** raise the number: a changed layout of an existing message, a changed meaning of a field, a removed command, event or function, a changed function signature, a stricter validation that rejects bytes that were valid.
- A host checks `nxt_abi_version()` at start and refuses a core it does not know.
- A core never supports two protocol versions at once. A new protocol version is a new major version of the packages.

The simulator protocol (`nxs_*`) and the detector protocol (`nxd_*`) have their own numbers and follow the same rules.

## Packages, crates and bindings

These follow [semantic versioning 2.0](https://semver.org/). Given `MAJOR.MINOR.PATCH`:

- **PATCH**: bug fixes and performance work. No change to documented behavior, except to correct a behavior that contradicted its guide.
- **MINOR**: new features, new options with defaults that keep the old behavior, new exports, new drawing tools and indicators, new compatible protocol messages. Deprecations start here.
- **MAJOR**: anything breaking, including a new protocol version.

What counts as public: what the guides and the reference document, the exports of each package, the public items of each crate, the declarations of the C headers, and the saved JSON formats (drawings, layouts). What does not: files under `dist/` that no export names, `src/` internals, private crate items, benchmark output, and the pixel-exact look of a frame (colors, spacing and fonts may be tuned in a minor release; the conformance suite's byte-exact display lists change only with a protocol change or a documented fix).

Saved data is part of the contract. A drawings document or layout saved by one minor version loads in later versions of the same major version. A newer file may carry properties an older version does not know; the older one keeps them and writes them back.

Versions before 1.0.0 are allowed to break between minor versions. We still keep to the deprecation policy below where we can, and every break is listed in the [changelog](../CHANGELOG.md).

## Deprecation policy

- A feature is deprecated in a minor release: the changelog says so, the guide says what to use instead, and the code emits a warning once per process or page (a `console.warn` in the web packages, a deprecation attribute in Rust).
- It keeps working for at least **one minor release** after the one that deprecated it, and is removed no earlier than the next major release (before 1.0.0: no earlier than the second minor release after the warning).
- Security problems may force a removal without notice; the changelog then says why.

## Support window

| Version | Gets |
|---|---|
| The latest minor release | Bug fixes and security fixes |
| The previous minor release | Security fixes, for 6 months after the next minor release |
| Older releases | Nothing; upgrade |

After a new major release, the last minor of the previous major gets security fixes for 6 months.

Node 22 or newer, a browser with WebAssembly, and the stable Rust toolchain are required; raising a minimum is announced in the changelog and happens in a minor release at the earliest.

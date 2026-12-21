# M0 Foundations Implementation Plan

> **For Claude:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task.

**Goal:** A browser page draws a rectangle that the Rust core asked for, through the versioned binary protocol, with CI, a size budget gate, a benchmark harness, and four spikes answered with numbers.

**Architecture:** The core computes, the host paints. Three Rust crates: `nxt-protocol` (wire format, no `unsafe`), `nxt-scene` (engine state and display-list building, no `unsafe`) and `nxt-abi` (the C ABI, the only crate with `unsafe`). `nxt-abi` compiles to WebAssembly. The web host `@nxai/tick` writes a command into the core's memory, asks for a frame, and paints the display list straight from WebAssembly memory.

**Tech Stack:** Rust stable (edition 2021), target `wasm32-unknown-unknown`, no Rust dependencies. TypeScript 5 with `tsc`, Node 22 built-in test runner, pnpm workspace. Go 1.25 with wazero for one spike.

**Design:** [2026-12-20-nxaitick-design.md](2026-12-20-nxaitick-design.md). **Milestone:** [roadmap.md](roadmap.md), section M0.

---

## Conventions

- **All paths are relative to `nxaiTick/`.** Run every command from that folder.
- **Test first.** Each task writes a failing test, watches it fail, then makes it pass.
- **Format before every commit:** `cargo fmt --all`.
- **Commit after every task.**
- **Two changes from the design**, both recorded in the design document:
  - a small `nxt-protocol` crate holds the wire format, so `nxt-scene` can build display lists without depending on `nxt-abi`;
  - there is no separate `nxt-wasm` crate yet. `nxt-abi` builds for WebAssembly directly. A wrapper crate is added only when WebAssembly-specific code exists.

## Amendments after the Task 2–4 review

The first review changed protocol version 0 before anything depended on it. **For Tasks 2–4 the repository and `docs/reference/protocol.md` are the authority**, not the code blocks printed in those tasks below. Later tasks in this file already use the amended values.

| Change | Before | After |
|---|---|---|
| Payload length | Multiple of 4 | Multiple of 8, so every message starts 8-byte aligned relative to the buffer start |
| Resize payload | 12 bytes | 16 bytes: `width`, `height`, `dpr`, and a reserved `u32` that must be 0. An encoded Resize is 24 bytes |
| Command `flags` | Unchecked | Must be 0, otherwise `BadPayload` |
| Unknown draw tag in `decode_display_list` | `UnknownTag` error | Skipped, as the specification's rule 3 says |
| Decoder errors | `Status` | `DecodeError { Truncated, UnknownTag, BadPayload }`, convertible into `Status` |
| `decode_commands` | Returns `Vec<Command>` | Validates without allocating and returns an iterator of `Command` |
| Error order | By pass | Single pass in buffer order; the first invalid message decides |
| Buffer address alignment | Implied | Not guaranteed in version 0. Hosts read with `DataView`. Spike A decides whether to add a guarantee |

Also added after Task 1: `Cargo.lock` is committed.

## Amendments after the Task 5–9 reviews

The reviews of the engine, the C ABI and the web host changed the ABI's shape while only one host existed. **For Tasks 5–10 the repository, `docs/reference/protocol.md` and the tests are the authority**, not the code blocks printed in those tasks below. Tasks 16 and 18 in this file already use the amended ABI.

| Change | Before | After |
|---|---|---|
| Engine handle | A pointer | A `u32`: slot index and generation. `0` is never valid. Freed and invented handles are detected and reported |
| `unsafe` | In `nxt-abi` | None anywhere. No exported function takes a pointer. A workspace lint denies `unsafe` code |
| `nxt_render` | Returns the frame length | Returns a status. The length comes from the new `nxt_display_len` |
| `nxt_input_reserve` | Traps on a huge length | Returns null above `MAX_INPUT_LEN` (16 MiB) or when memory runs out |
| Status codes | `NullEngine = 4` | `BadEngine = 4`, and a new `TooLarge = 5` |
| Threading | Unspecified | Calls are serialized by a lock inside the core. Buffers are not protected |
| Pointer lifetime, empty frames | Vague | Stated exactly in the specification |
| `createChart` | Takes a canvas | Takes a container element and creates its own canvas, so the layout size cannot feed back into the backing-store size |
| `paint` | Trusts the display list | Checks framing and payload as the specification requires, and throws at the first invalid message |
| `Engine` (web) | `render()` returns a frame to paint | `paint(surface)` renders and paints. Use after `free()` throws |
| Painter read strategy | To be decided by Spike A | `DataView` stays. See `m0-spike-findings.md`, section A |

---

## Task 0: Prerequisites

Rust is not installed on this machine. Node 22.22, pnpm 12.4, Go 1.25.6 and Homebrew are.

**Step 1: Install Rust.** This installs software, so get the user's go-ahead first.

```bash
brew install rustup
```

```bash
rustup default stable
```

**Step 2: Verify.**

Run: `cargo --version && rustc --version`
Expected: two version lines, no error.

**Step 3: Git identity.** No global git identity is set. The repository becomes public at M10, and commit emails are public with it. Use a GitHub no-reply address unless the user wants otherwise. This is set in Task 1, Step 2.

---

## Task 1: Repository skeleton

**Files:**
- Create: `.gitignore`, `LICENSE-MIT`, `LICENSE-APACHE`, `rust-toolchain.toml`, `Cargo.toml`, `pnpm-workspace.yaml`, `package.json`

**Step 1: Initialize git**

```bash
git init -b main
```

**Step 2: Set the commit identity for this repository only**

Ask the user for the name and email to use. Suggest `<id>+<login>@users.noreply.github.com`.

```bash
git config user.name "<name>"
git config user.email "<email>"
```

**Step 3: Write `.gitignore`**

```gitignore
target/
node_modules/
dist/
.DS_Store
*.log
```

**Step 4: Write the license files**

The design's default is a dual license, MIT or Apache-2.0. Confirm with the user before writing. `LICENSE-MIT`:

```text
MIT License

Copyright (c) 2026 nxaiTick contributors

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

`LICENSE-APACHE`: the verbatim Apache License 2.0 text from `https://www.apache.org/licenses/LICENSE-2.0.txt`. Do not retype or shorten it.

**Step 5: Write `rust-toolchain.toml`**

```toml
[toolchain]
channel = "stable"
profile = "minimal"
components = ["rustfmt", "clippy"]
targets = ["wasm32-unknown-unknown"]
```

**Step 6: Write `Cargo.toml`**

```toml
[workspace]
resolver = "2"
members = ["crates/*"]
exclude = ["spikes"]

[workspace.package]
version = "0.0.0"
edition = "2021"
license = "MIT OR Apache-2.0"
publish = false

[profile.release]
opt-level = "z"
lto = true
codegen-units = 1
panic = "abort"
strip = true
```

**Step 7: Write `pnpm-workspace.yaml`**

```yaml
packages:
  - "packages/*"
```

**Step 8: Write `package.json`**

```json
{
  "name": "nxaitick",
  "private": true,
  "type": "module",
  "packageManager": "pnpm@12.4.2",
  "scripts": {
    "build:web": "pnpm --filter @nxai/tick build",
    "build:wasm": "node tools/build-wasm.mjs",
    "build": "pnpm run build:web && pnpm run build:wasm",
    "lint": "cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings",
    "test:rust": "cargo test --workspace",
    "test:web": "pnpm --filter @nxai/tick test",
    "test:tools": "node --test \"tools/*.test.mjs\"",
    "size": "node tools/size-check.mjs",
    "bench": "cargo run --release -p nxt-bench",
    "ci": "pnpm run lint && pnpm run test:rust && pnpm run build && pnpm run test:web && pnpm run test:tools && pnpm run size && pnpm run bench"
  }
}
```

**Step 9: Verify the toolchain file works**

Run: `rustup show`
Expected: the stable toolchain is installed with `wasm32-unknown-unknown` listed under installed targets.

**Step 10: Commit**

```bash
git add .gitignore LICENSE-MIT LICENSE-APACHE rust-toolchain.toml Cargo.toml pnpm-workspace.yaml package.json README.md docs
git commit -m "chore: repository skeleton and project plan"
```

---

## Task 2: Protocol crate — commands

**Files:**
- Create: `crates/nxt-protocol/Cargo.toml`
- Create: `crates/nxt-protocol/src/lib.rs`
- Test: `crates/nxt-protocol/tests/commands.rs`

**Step 1: Write the crate manifest**

```toml
[package]
name = "nxt-protocol"
description = "nxaiTick wire format: commands in, display list out"
version.workspace = true
edition.workspace = true
license.workspace = true
publish.workspace = true
```

**Step 2: Write an empty library**

`crates/nxt-protocol/src/lib.rs`:

```rust
#![forbid(unsafe_code)]
```

**Step 3: Write the failing tests**

`crates/nxt-protocol/tests/commands.rs`:

```rust
use nxt_protocol::{decode_commands, encode_resize, Command, Status};

#[test]
fn resize_round_trips() {
    let mut buf = Vec::new();
    encode_resize(&mut buf, 800.0, 400.0, 2.0);
    assert_eq!(buf.len(), 20);
    assert_eq!(
        decode_commands(&buf),
        Ok(vec![Command::Resize {
            width: 800.0,
            height: 400.0,
            dpr: 2.0
        }])
    );
}

#[test]
fn resize_bytes_match_the_spec() {
    let mut buf = Vec::new();
    encode_resize(&mut buf, 1.0, 2.0, 3.0);
    assert_eq!(&buf[0..8], &[0x01, 0x00, 0, 0, 12, 0, 0, 0]);
    assert_eq!(&buf[8..12], &1.0f32.to_le_bytes());
    assert_eq!(&buf[12..16], &2.0f32.to_le_bytes());
    assert_eq!(&buf[16..20], &3.0f32.to_le_bytes());
}

#[test]
fn empty_buffer_is_no_commands() {
    assert_eq!(decode_commands(&[]), Ok(vec![]));
}

#[test]
fn truncated_header_is_rejected() {
    assert_eq!(decode_commands(&[1, 0, 0]), Err(Status::Truncated));
}

#[test]
fn truncated_payload_is_rejected() {
    let mut buf = Vec::new();
    encode_resize(&mut buf, 1.0, 1.0, 1.0);
    buf.pop();
    assert_eq!(decode_commands(&buf), Err(Status::Truncated));
}

#[test]
fn unknown_tag_is_rejected() {
    let buf = [0xFF, 0x7F, 0, 0, 0, 0, 0, 0];
    assert_eq!(decode_commands(&buf), Err(Status::UnknownTag));
}

#[test]
fn payload_length_must_be_a_multiple_of_four() {
    let buf = [0x01, 0x00, 0, 0, 3, 0, 0, 0, 9, 9, 9];
    assert_eq!(decode_commands(&buf), Err(Status::BadPayload));
}

#[test]
fn resize_with_the_wrong_payload_size_is_rejected() {
    let buf = [0x01, 0x00, 0, 0, 4, 0, 0, 0, 0, 0, 0, 0];
    assert_eq!(decode_commands(&buf), Err(Status::BadPayload));
}

#[test]
fn resize_rejects_values_that_are_not_a_real_size() {
    let bad = [
        (f32::NAN, 1.0, 1.0),
        (1.0, f32::INFINITY, 1.0),
        (-1.0, 1.0, 1.0),
        (1.0, 1.0, 0.0),
    ];
    for (width, height, dpr) in bad {
        let mut buf = Vec::new();
        encode_resize(&mut buf, width, height, dpr);
        assert_eq!(decode_commands(&buf), Err(Status::BadPayload));
    }
}
```

**Step 4: Run the tests to see them fail**

Run: `cargo test -p nxt-protocol`
Expected: compile error, `unresolved imports nxt_protocol::decode_commands, ...`.

**Step 5: Implement**

Replace `crates/nxt-protocol/src/lib.rs` with:

```rust
//! nxaiTick wire format, version 0.
//!
//! A buffer is a sequence of messages. Each message is an 8-byte header and a payload:
//!
//! | bytes | field       | type                          |
//! |-------|-------------|-------------------------------|
//! | 0..2  | tag         | u16                           |
//! | 2..4  | flags       | u16, always 0 in version 0    |
//! | 4..8  | payload_len | u32, always a multiple of 4   |
//!
//! Everything is little-endian. The full specification is `docs/reference/protocol.md`.
#![forbid(unsafe_code)]

/// Version of the wire format. A host must refuse a core that reports another value.
pub const PROTOCOL_VERSION: u32 = 0;

/// Size of a message header in bytes.
pub const HEADER_LEN: usize = 8;

/// Message tags. `0x0001..=0x00FF` are commands, `0x0101..=0x01FF` are draw operations.
pub mod tag {
    pub const CMD_RESIZE: u16 = 0x0001;
    pub const DRAW_RECT_BATCH: u16 = 0x0101;
}

/// Result of handing a buffer to the core. The numeric values are part of the ABI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum Status {
    Ok = 0,
    /// A header or payload runs past the end of the buffer.
    Truncated = 1,
    /// The tag is not known to this version.
    UnknownTag = 2,
    /// The payload has the wrong size or holds values that make no sense.
    BadPayload = 3,
    /// The engine handle is null.
    NullEngine = 4,
}

/// A decoded command.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Command {
    /// The drawing area changed. Sizes are in CSS pixels; `dpr` is the device pixel ratio.
    Resize { width: f32, height: f32, dpr: f32 },
}

fn put_header(out: &mut Vec<u8>, tag: u16, payload_len: usize) {
    out.extend_from_slice(&tag.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&(payload_len as u32).to_le_bytes());
}

fn u32_at(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}

fn f32_at(bytes: &[u8], at: usize) -> f32 {
    f32::from_bits(u32_at(bytes, at))
}

/// Splits a buffer into `(tag, payload)` pairs and validates every header.
fn messages(buf: &[u8]) -> Result<Vec<(u16, &[u8])>, Status> {
    let mut out = Vec::new();
    let mut at = 0usize;
    while at < buf.len() {
        if buf.len() - at < HEADER_LEN {
            return Err(Status::Truncated);
        }
        let tag = u16::from_le_bytes([buf[at], buf[at + 1]]);
        let len = u32_at(buf, at + 4) as usize;
        if len & 3 != 0 {
            return Err(Status::BadPayload);
        }
        let start = at + HEADER_LEN;
        let end = match start.checked_add(len) {
            Some(end) if end <= buf.len() => end,
            _ => return Err(Status::Truncated),
        };
        out.push((tag, &buf[start..end]));
        at = end;
    }
    Ok(out)
}

/// Decodes every command in `buf`. Returns an error, and no commands, if any message is invalid.
pub fn decode_commands(buf: &[u8]) -> Result<Vec<Command>, Status> {
    let mut out = Vec::new();
    for (tag, payload) in messages(buf)? {
        match tag {
            tag::CMD_RESIZE => {
                if payload.len() != 12 {
                    return Err(Status::BadPayload);
                }
                let width = f32_at(payload, 0);
                let height = f32_at(payload, 4);
                let dpr = f32_at(payload, 8);
                let valid = width.is_finite()
                    && height.is_finite()
                    && dpr.is_finite()
                    && width >= 0.0
                    && height >= 0.0
                    && dpr > 0.0;
                if !valid {
                    return Err(Status::BadPayload);
                }
                out.push(Command::Resize { width, height, dpr });
            }
            _ => return Err(Status::UnknownTag),
        }
    }
    Ok(out)
}

/// Appends a `Resize` command to `out`.
pub fn encode_resize(out: &mut Vec<u8>, width: f32, height: f32, dpr: f32) {
    put_header(out, tag::CMD_RESIZE, 12);
    out.extend_from_slice(&width.to_le_bytes());
    out.extend_from_slice(&height.to_le_bytes());
    out.extend_from_slice(&dpr.to_le_bytes());
}
```

**Step 6: Run the tests to see them pass**

Run: `cargo test -p nxt-protocol`
Expected: `test result: ok. 9 passed`.

**Step 7: Format, lint, commit**

```bash
cargo fmt --all
cargo clippy -p nxt-protocol --all-targets -- -D warnings
git add crates/nxt-protocol
git commit -m "feat(protocol): command encoding with validation"
```

---

## Task 3: Protocol crate — display list

**Files:**
- Modify: `crates/nxt-protocol/src/lib.rs` (append)
- Test: `crates/nxt-protocol/tests/display_list.rs`

**Step 1: Write the failing tests**

`crates/nxt-protocol/tests/display_list.rs`:

```rust
use nxt_protocol::{decode_display_list, DisplayList, DrawOp, Status};

#[test]
fn rect_batch_round_trips() {
    let mut list = DisplayList::new();
    list.rect_batch(0x3B82_F6FF, &[[1.0, 2.0, 3.0, 4.0], [5.0, 6.0, 7.0, 8.0]]);
    assert_eq!(list.as_bytes().len(), 8 + 8 + 32);
    assert_eq!(
        decode_display_list(list.as_bytes()),
        Ok(vec![DrawOp::RectBatch {
            rgba: 0x3B82_F6FF,
            rects: vec![[1.0, 2.0, 3.0, 4.0], [5.0, 6.0, 7.0, 8.0]],
        }])
    );
}

#[test]
fn rect_batch_bytes_match_the_spec() {
    let mut list = DisplayList::new();
    list.rect_batch(0x1122_3344, &[[1.0, 0.0, 0.0, 0.0]]);
    let bytes = list.as_bytes();
    assert_eq!(&bytes[0..8], &[0x01, 0x01, 0, 0, 24, 0, 0, 0]);
    assert_eq!(&bytes[8..12], &[0x44, 0x33, 0x22, 0x11]);
    assert_eq!(&bytes[12..16], &[1, 0, 0, 0]);
    assert_eq!(&bytes[16..20], &1.0f32.to_le_bytes());
}

#[test]
fn two_batches_follow_each_other() {
    let mut list = DisplayList::new();
    list.rect_batch(1, &[[0.0; 4]]);
    list.rect_batch(2, &[]);
    let ops = decode_display_list(list.as_bytes()).unwrap();
    assert_eq!(ops.len(), 2);
    assert_eq!(ops[1], DrawOp::RectBatch { rgba: 2, rects: vec![] });
}

#[test]
fn clear_empties_the_list() {
    let mut list = DisplayList::new();
    list.rect_batch(1, &[[0.0; 4]]);
    list.clear();
    assert!(list.as_bytes().is_empty());
}

#[test]
fn a_count_that_disagrees_with_the_length_is_rejected() {
    // tag 0x0101, payload_len 8, rgba 0, count 1, but no rectangle follows
    let buf = [0x01, 0x01, 0, 0, 8, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0];
    assert_eq!(decode_display_list(&buf), Err(Status::BadPayload));
}

#[test]
fn a_huge_count_does_not_overflow() {
    let buf = [0x01, 0x01, 0, 0, 8, 0, 0, 0, 0, 0, 0, 0, 0xFF, 0xFF, 0xFF, 0xFF];
    assert_eq!(decode_display_list(&buf), Err(Status::BadPayload));
}
```

**Step 2: Run the tests to see them fail**

Run: `cargo test -p nxt-protocol --test display_list`
Expected: compile error, `unresolved imports nxt_protocol::decode_display_list, ...`.

**Step 3: Implement**

Append to `crates/nxt-protocol/src/lib.rs`:

```rust
/// A decoded draw operation. Hosts normally paint straight from the bytes; this type exists
/// for tests and for hosts written in Rust.
#[derive(Debug, Clone, PartialEq)]
pub enum DrawOp {
    /// Filled rectangles in one color. `rgba` is `0xRRGGBBAA`. Each rectangle is
    /// `[x, y, width, height]` in CSS pixels.
    RectBatch { rgba: u32, rects: Vec<[f32; 4]> },
}

/// The frame the core hands to a host. Cleared and refilled on every render; the allocation
/// is kept, so a steady scene allocates nothing per frame.
#[derive(Debug, Default)]
pub struct DisplayList {
    bytes: Vec<u8>,
}

impl DisplayList {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn clear(&mut self) {
        self.bytes.clear();
    }

    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// Appends one `RectBatch`.
    pub fn rect_batch(&mut self, rgba: u32, rects: &[[f32; 4]]) {
        put_header(&mut self.bytes, tag::DRAW_RECT_BATCH, 8 + rects.len() * 16);
        self.bytes.extend_from_slice(&rgba.to_le_bytes());
        self.bytes
            .extend_from_slice(&(rects.len() as u32).to_le_bytes());
        for rect in rects {
            for value in rect {
                self.bytes.extend_from_slice(&value.to_le_bytes());
            }
        }
    }
}

/// Decodes a display list. A host in another language follows the same steps.
pub fn decode_display_list(buf: &[u8]) -> Result<Vec<DrawOp>, Status> {
    let mut out = Vec::new();
    for (tag, payload) in messages(buf)? {
        match tag {
            tag::DRAW_RECT_BATCH => {
                if payload.len() < 8 {
                    return Err(Status::BadPayload);
                }
                let rgba = u32_at(payload, 0);
                let count = u32_at(payload, 4) as usize;
                let expected = count.checked_mul(16).and_then(|n| n.checked_add(8));
                if expected != Some(payload.len()) {
                    return Err(Status::BadPayload);
                }
                let rects = (0..count)
                    .map(|i| {
                        let at = 8 + i * 16;
                        [
                            f32_at(payload, at),
                            f32_at(payload, at + 4),
                            f32_at(payload, at + 8),
                            f32_at(payload, at + 12),
                        ]
                    })
                    .collect();
                out.push(DrawOp::RectBatch { rgba, rects });
            }
            _ => return Err(Status::UnknownTag),
        }
    }
    Ok(out)
}
```

**Step 4: Run the tests to see them pass**

Run: `cargo test -p nxt-protocol`
Expected: `9 passed` for `commands` and `6 passed` for `display_list`.

**Step 5: Format, lint, commit**

```bash
cargo fmt --all
cargo clippy -p nxt-protocol --all-targets -- -D warnings
git add crates/nxt-protocol
git commit -m "feat(protocol): display list with RectBatch"
```

---

## Task 4: Protocol specification

**Files:**
- Create: `docs/reference/protocol.md`

**Step 1: Write the specification**

````markdown
# nxaiTick protocol, version 0

A host and the core exchange byte buffers. This document is enough to write a host in any language.

## Encoding

- All integers and floats are little-endian.
- A buffer is zero or more **messages**, back to back.
- A message is an 8-byte **header** followed by a **payload**.

| Bytes | Field | Type | Notes |
|---|---|---|---|
| 0–1 | `tag` | u16 | What the message is |
| 2–3 | `flags` | u16 | Always 0 in version 0 |
| 4–7 | `payload_len` | u32 | Payload size in bytes. Always a multiple of 4 |

Because the header is 8 bytes and every payload is a multiple of 4, every 32-bit field in a buffer is 4-byte aligned relative to the buffer start.

## Version

`nxt_abi_version()` returns the protocol version. A host must refuse to run against a core that reports a version it does not know.

## Commands (host to core)

Tags `0x0001`–`0x00FF`.

### `0x0001` Resize

The drawing area changed.

| Offset | Field | Type | Rule |
|---|---|---|---|
| 0 | `width` | f32 | CSS pixels, finite, ≥ 0 |
| 4 | `height` | f32 | CSS pixels, finite, ≥ 0 |
| 8 | `dpr` | f32 | Device pixel ratio, finite, > 0 |

`payload_len` is 12.

## Draw operations (core to host)

Tags `0x0101`–`0x01FF`. Coordinates are CSS pixels with the origin at the top left. The host scales by the device pixel ratio.

### `0x0101` RectBatch

Filled rectangles in one color.

| Offset | Field | Type | Notes |
|---|---|---|---|
| 0 | `rgba` | u32 | `0xRRGGBBAA` |
| 4 | `count` | u32 | Number of rectangles |
| 8 + 16·i | `x`, `y`, `width`, `height` | 4 × f32 | Rectangle `i` |

`payload_len` is `8 + 16 × count`.

## Events (core to host)

None in version 0.

## Status codes

`nxt_input_submit` returns one of these.

| Value | Name | Meaning |
|---|---|---|
| 0 | Ok | Every command was applied |
| 1 | Truncated | A header or payload runs past the end of the buffer |
| 2 | UnknownTag | A command tag is not known to this core |
| 3 | BadPayload | Wrong payload size, or values that make no sense |
| 4 | NullEngine | The engine handle is null |

## Rules

1. **Commands are all-or-nothing.** If any message in a submitted buffer is invalid, no command in that buffer is applied.
2. **The core rejects unknown command tags.** A host must not send what the core does not understand.
3. **A host skips unknown draw tags.** It reads the header, jumps `payload_len` bytes, and continues. An older painter therefore keeps working when the core gains a new primitive.
4. **Pointers are short-lived.** The address returned by `nxt_input_reserve` is valid until the next call into the core. The address returned by `nxt_display_ptr` and the length returned by `nxt_render` are valid until the next call into the core.
5. **In WebAssembly, never keep a view of memory across a call.** Any call may grow memory, which detaches every existing `ArrayBuffer` view. Create the view after the call that returned the pointer.

## C ABI

```c
uint32_t nxt_abi_version(void);

Engine  *nxt_engine_new(void);
void     nxt_engine_free(Engine *engine);

/* Returns a buffer of `len` bytes to write commands into. */
uint8_t *nxt_input_reserve(Engine *engine, uint32_t len);
/* Applies the first `len` bytes of that buffer. Returns a status code. */
uint32_t nxt_input_submit(Engine *engine, uint32_t len);

/* Builds a frame and returns its length in bytes. */
uint32_t nxt_render(Engine *engine);
/* Address of the frame built by the last nxt_render. */
const uint8_t *nxt_display_ptr(const Engine *engine);
```

Every function accepts a null engine without crashing.

## A frame, step by step

1. `ptr = nxt_input_reserve(engine, 20)`
2. Write a `Resize` message at `ptr`.
3. `status = nxt_input_submit(engine, 20)`; stop if it is not 0.
4. `len = nxt_render(engine)`
5. `ptr = nxt_display_ptr(engine)`
6. Walk the messages in `[ptr, ptr + len)` and paint each one.
````

**Step 2: Check the spec against the tests**

Compare every byte layout in the document with `resize_bytes_match_the_spec` and `rect_batch_bytes_match_the_spec`. They must agree. The tests are the authority.

**Step 3: Commit**

```bash
git add docs/reference/protocol.md
git commit -m "docs: protocol specification v0"
```

---

## Task 5: Scene crate — the engine

**Files:**
- Create: `crates/nxt-scene/Cargo.toml`
- Create: `crates/nxt-scene/src/lib.rs`
- Test: `crates/nxt-scene/tests/engine.rs`

**Step 1: Write the crate manifest**

```toml
[package]
name = "nxt-scene"
description = "nxaiTick engine state and display-list building"
version.workspace = true
edition.workspace = true
license.workspace = true
publish.workspace = true

[dependencies]
nxt-protocol = { path = "../nxt-protocol" }
```

**Step 2: Write an empty library**

`crates/nxt-scene/src/lib.rs`:

```rust
#![forbid(unsafe_code)]
```

**Step 3: Write the failing tests**

`crates/nxt-scene/tests/engine.rs`:

```rust
use nxt_protocol::{decode_display_list, encode_resize, DrawOp, Status};
use nxt_scene::{Engine, PLACEHOLDER_RGBA};

#[test]
fn a_new_engine_renders_nothing() {
    let mut engine = Engine::new();
    assert!(engine.render().is_empty());
}

#[test]
fn after_a_resize_it_asks_for_one_centred_rectangle() {
    let mut engine = Engine::new();
    let mut cmd = Vec::new();
    encode_resize(&mut cmd, 800.0, 400.0, 2.0);
    assert_eq!(engine.submit(&cmd), Status::Ok);
    assert_eq!(
        decode_display_list(engine.render()),
        Ok(vec![DrawOp::RectBatch {
            rgba: PLACEHOLDER_RGBA,
            rects: vec![[200.0, 100.0, 400.0, 200.0]],
        }])
    );
}

#[test]
fn rendering_twice_gives_the_same_frame() {
    let mut engine = Engine::new();
    let mut cmd = Vec::new();
    encode_resize(&mut cmd, 100.0, 100.0, 1.0);
    engine.submit(&cmd);
    let first = engine.render().to_vec();
    assert_eq!(engine.render(), first.as_slice());
}

#[test]
fn a_bad_buffer_changes_nothing() {
    let mut engine = Engine::new();
    let mut cmd = Vec::new();
    encode_resize(&mut cmd, 100.0, 100.0, 1.0);
    cmd.extend_from_slice(&[0xFF, 0x7F, 0, 0, 0, 0, 0, 0]); // unknown tag after a valid command
    assert_eq!(engine.submit(&cmd), Status::UnknownTag);
    assert_eq!(engine.viewport(), (0.0, 0.0, 1.0));
    assert!(engine.render().is_empty());
}
```

**Step 4: Run the tests to see them fail**

Run: `cargo test -p nxt-scene`
Expected: compile error, `unresolved imports nxt_scene::Engine, nxt_scene::PLACEHOLDER_RGBA`.

**Step 5: Implement**

Replace `crates/nxt-scene/src/lib.rs` with:

```rust
//! Engine state and display-list building.
//!
//! In M0 the engine knows only the size of its drawing area and asks for one placeholder
//! rectangle. Series, scales and panes arrive in M1.
#![forbid(unsafe_code)]

use nxt_protocol::{decode_commands, Command, DisplayList, Status};

/// Color of the M0 placeholder rectangle, `0xRRGGBBAA`.
pub const PLACEHOLDER_RGBA: u32 = 0x3B82_F6FF;

#[derive(Debug)]
pub struct Engine {
    width: f32,
    height: f32,
    dpr: f32,
    display: DisplayList,
}

impl Default for Engine {
    fn default() -> Self {
        Self {
            width: 0.0,
            height: 0.0,
            dpr: 1.0,
            display: DisplayList::new(),
        }
    }
}

impl Engine {
    pub fn new() -> Self {
        Self::default()
    }

    /// Applies every command in `buf`, or none of them if any is invalid.
    pub fn submit(&mut self, buf: &[u8]) -> Status {
        let commands = match decode_commands(buf) {
            Ok(commands) => commands,
            Err(error) => return error.into(),
        };
        for command in commands {
            let Command::Resize { width, height, dpr } = command;
            self.width = width;
            self.height = height;
            self.dpr = dpr;
        }
        Status::Ok
    }

    /// Rebuilds the display list and returns it.
    pub fn render(&mut self) -> &[u8] {
        self.display.clear();
        if self.width > 0.0 && self.height > 0.0 {
            let rect = [
                self.width / 4.0,
                self.height / 4.0,
                self.width / 2.0,
                self.height / 2.0,
            ];
            self.display.rect_batch(PLACEHOLDER_RGBA, &[rect]);
        }
        self.display.as_bytes()
    }

    /// The display list built by the last `render`.
    pub fn display_bytes(&self) -> &[u8] {
        self.display.as_bytes()
    }

    /// `(width, height, device pixel ratio)`.
    pub fn viewport(&self) -> (f32, f32, f32) {
        (self.width, self.height, self.dpr)
    }
}
```

**Step 6: Run the tests to see them pass**

Run: `cargo test -p nxt-scene`
Expected: `test result: ok. 4 passed`.

**Step 7: Format, lint, commit**

```bash
cargo fmt --all
cargo clippy -p nxt-scene --all-targets -- -D warnings
git add crates/nxt-scene
git commit -m "feat(scene): engine with viewport and placeholder frame"
```

---

## Task 6: ABI crate

**Files:**
- Create: `crates/nxt-abi/Cargo.toml`
- Create: `crates/nxt-abi/src/lib.rs`
- Test: `crates/nxt-abi/tests/abi.rs`

**Step 1: Write the crate manifest**

```toml
[package]
name = "nxt-abi"
description = "nxaiTick C ABI"
version.workspace = true
edition.workspace = true
license.workspace = true
publish.workspace = true

[lib]
crate-type = ["cdylib", "rlib"]

[dependencies]
nxt-protocol = { path = "../nxt-protocol" }
nxt-scene = { path = "../nxt-scene" }
```

**Step 2: Write an empty library**

`crates/nxt-abi/src/lib.rs`:

```rust
//! The C ABI. This is the only crate in the workspace that contains `unsafe`.
```

**Step 3: Write the failing tests**

`crates/nxt-abi/tests/abi.rs`:

```rust
use nxt_abi::{
    nxt_abi_version, nxt_display_ptr, nxt_engine_free, nxt_engine_new, nxt_input_reserve,
    nxt_input_submit, nxt_render,
};
use nxt_protocol::{decode_display_list, encode_resize, DrawOp, Status, PROTOCOL_VERSION};
use std::ptr;

#[test]
fn the_abi_reports_the_protocol_version() {
    assert_eq!(nxt_abi_version(), PROTOCOL_VERSION);
}

#[test]
fn a_full_frame_through_the_c_abi() {
    let mut cmd = Vec::new();
    encode_resize(&mut cmd, 800.0, 400.0, 2.0);
    let len = cmd.len() as u32;

    unsafe {
        let engine = nxt_engine_new();
        let input = nxt_input_reserve(engine, len);
        ptr::copy_nonoverlapping(cmd.as_ptr(), input, cmd.len());
        assert_eq!(nxt_input_submit(engine, len), Status::Ok as u32);

        let frame_len = nxt_render(engine) as usize;
        let frame = std::slice::from_raw_parts(nxt_display_ptr(engine), frame_len);
        assert_eq!(
            decode_display_list(frame),
            Ok(vec![DrawOp::RectBatch {
                rgba: 0x3B82_F6FF,
                rects: vec![[200.0, 100.0, 400.0, 200.0]],
            }])
        );
        nxt_engine_free(engine);
    }
}

#[test]
fn a_bad_command_returns_its_status() {
    unsafe {
        let engine = nxt_engine_new();
        let input = nxt_input_reserve(engine, 8);
        ptr::copy_nonoverlapping([0xFFu8, 0x7F, 0, 0, 0, 0, 0, 0].as_ptr(), input, 8);
        assert_eq!(nxt_input_submit(engine, 8), Status::UnknownTag as u32);
        nxt_engine_free(engine);
    }
}

#[test]
fn submitting_more_than_was_reserved_is_truncated() {
    unsafe {
        let engine = nxt_engine_new();
        nxt_input_reserve(engine, 8);
        assert_eq!(nxt_input_submit(engine, 9), Status::Truncated as u32);
        nxt_engine_free(engine);
    }
}

#[test]
fn a_null_engine_is_reported_and_never_dereferenced() {
    unsafe {
        assert!(nxt_input_reserve(ptr::null_mut(), 8).is_null());
        assert_eq!(
            nxt_input_submit(ptr::null_mut(), 0),
            Status::NullEngine as u32
        );
        assert_eq!(nxt_render(ptr::null_mut()), 0);
        assert!(nxt_display_ptr(ptr::null()).is_null());
        nxt_engine_free(ptr::null_mut());
    }
}
```

**Step 4: Run the tests to see them fail**

Run: `cargo test -p nxt-abi`
Expected: compile error, `unresolved imports nxt_abi::nxt_abi_version, ...`.

**Step 5: Implement**

Replace `crates/nxt-abi/src/lib.rs` with:

```rust
//! The C ABI. This is the only crate in the workspace that contains `unsafe`.
//!
//! A host calls these functions and nothing else. See `docs/reference/protocol.md`.

use nxt_protocol::{Status, PROTOCOL_VERSION};
use nxt_scene::Engine;

/// An engine together with the buffer a host writes commands into.
pub struct Handle {
    engine: Engine,
    input: Vec<u8>,
}

/// Version of the wire format this core speaks.
#[no_mangle]
pub extern "C" fn nxt_abi_version() -> u32 {
    PROTOCOL_VERSION
}

/// Creates an engine. Release it with [`nxt_engine_free`].
#[no_mangle]
pub extern "C" fn nxt_engine_new() -> *mut Handle {
    Box::into_raw(Box::new(Handle {
        engine: Engine::new(),
        input: Vec::new(),
    }))
}

/// Destroys an engine. A null pointer is ignored.
///
/// # Safety
/// `handle` must be null or a pointer returned by [`nxt_engine_new`] that has not been freed.
#[no_mangle]
pub unsafe extern "C" fn nxt_engine_free(handle: *mut Handle) {
    if !handle.is_null() {
        drop(Box::from_raw(handle));
    }
}

/// Returns a zeroed buffer of `len` bytes for the host to write commands into, or null if
/// `handle` is null. The buffer is valid until the next call with this handle.
///
/// # Safety
/// `handle` must be null or a live pointer returned by [`nxt_engine_new`].
#[no_mangle]
pub unsafe extern "C" fn nxt_input_reserve(handle: *mut Handle, len: u32) -> *mut u8 {
    let Some(handle) = handle.as_mut() else {
        return core::ptr::null_mut();
    };
    handle.input.clear();
    handle.input.resize(len as usize, 0);
    handle.input.as_mut_ptr()
}

/// Applies the first `len` bytes of the reserved buffer. Returns a [`Status`] as `u32`.
///
/// # Safety
/// `handle` must be null or a live pointer returned by [`nxt_engine_new`].
#[no_mangle]
pub unsafe extern "C" fn nxt_input_submit(handle: *mut Handle, len: u32) -> u32 {
    let Some(handle) = handle.as_mut() else {
        return Status::NullEngine as u32;
    };
    let len = len as usize;
    if len > handle.input.len() {
        return Status::Truncated as u32;
    }
    handle.engine.submit(&handle.input[..len]) as u32
}

/// Builds a frame and returns its length in bytes. Returns 0 if `handle` is null.
///
/// # Safety
/// `handle` must be null or a live pointer returned by [`nxt_engine_new`].
#[no_mangle]
pub unsafe extern "C" fn nxt_render(handle: *mut Handle) -> u32 {
    let Some(handle) = handle.as_mut() else {
        return 0;
    };
    handle.engine.render().len() as u32
}

/// Address of the frame built by the last [`nxt_render`], or null if `handle` is null.
/// Valid until the next call with this handle.
///
/// # Safety
/// `handle` must be null or a live pointer returned by [`nxt_engine_new`].
#[no_mangle]
pub unsafe extern "C" fn nxt_display_ptr(handle: *const Handle) -> *const u8 {
    let Some(handle) = handle.as_ref() else {
        return core::ptr::null();
    };
    handle.engine.display_bytes().as_ptr()
}
```

**Step 6: Run the tests to see them pass**

Run: `cargo test -p nxt-abi`
Expected: `test result: ok. 5 passed`.

**Step 7: Format, lint, run everything, commit**

```bash
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
git add crates/nxt-abi
git commit -m "feat(abi): C ABI over the engine"
```

---

## Task 7: WebAssembly build

**Files:**
- Create: `tools/build-wasm.mjs`

**Step 1: Check that the build output does not exist yet**

Run: `ls packages/tick/dist/nxt.wasm`
Expected: `No such file or directory`.

**Step 2: Write the build script**

`tools/build-wasm.mjs`:

```js
#!/usr/bin/env node
// Builds the core for WebAssembly and copies it next to the web package.
import { execFileSync } from 'node:child_process';
import { copyFileSync, mkdirSync, readFileSync } from 'node:fs';
import { gzipSync } from 'node:zlib';
import { fileURLToPath } from 'node:url';
import path from 'node:path';

const root = path.dirname(path.dirname(fileURLToPath(import.meta.url)));
const built = path.join(root, 'target', 'wasm32-unknown-unknown', 'release', 'nxt_abi.wasm');
const out = path.join(root, 'packages', 'tick', 'dist', 'nxt.wasm');

execFileSync('cargo', ['build', '-p', 'nxt-abi', '--release', '--target', 'wasm32-unknown-unknown'], {
  cwd: root,
  stdio: 'inherit',
});
mkdirSync(path.dirname(out), { recursive: true });
copyFileSync(built, out);

const bytes = readFileSync(out);
console.log(`nxt.wasm: ${bytes.length} bytes, ${gzipSync(bytes, { level: 9 }).length} bytes gzipped`);
```

**Step 3: Run it**

Run: `node tools/build-wasm.mjs`
Expected: cargo finishes, then one line `nxt.wasm: <n> bytes, <m> bytes gzipped`.

**Step 4: Check the exports**

Run:

```bash
node -e "WebAssembly.instantiate(require('fs').readFileSync('packages/tick/dist/nxt.wasm'),{}).then(r=>console.log(Object.keys(r.instance.exports).sort().join(' ')))"
```

Expected: the list contains `memory nxt_abi_version nxt_display_ptr nxt_engine_free nxt_engine_new nxt_input_reserve nxt_input_submit nxt_render`. If instantiation fails with a missing import, stop: the module must import nothing.

**Step 5: Commit**

```bash
git add tools/build-wasm.mjs
git commit -m "build: WebAssembly build script"
```

---

## Task 8: Web host — the painter

**Files:**
- Create: `packages/tick/package.json`, `packages/tick/tsconfig.json`
- Create: `packages/tick/src/protocol.ts`, `packages/tick/src/painter.ts`, `packages/tick/src/index.ts`
- Test: `packages/tick/test/painter.test.mjs`

**Step 1: Write `packages/tick/package.json`**

```json
{
  "name": "@nxai/tick",
  "version": "0.0.0",
  "private": true,
  "type": "module",
  "main": "dist/index.js",
  "types": "dist/index.d.ts",
  "files": ["dist"],
  "scripts": {
    "build": "tsc -p tsconfig.json",
    "test": "node --test \"test/*.test.mjs\""
  },
  "devDependencies": {
    "typescript": "^5.8.0"
  }
}
```

**Step 2: Write `packages/tick/tsconfig.json`**

```json
{
  "compilerOptions": {
    "target": "ES2022",
    "module": "ES2022",
    "moduleResolution": "bundler",
    "lib": ["ES2022", "DOM"],
    "strict": true,
    "declaration": true,
    "rootDir": "src",
    "outDir": "dist",
    "skipLibCheck": true
  },
  "include": ["src"]
}
```

**Step 3: Install**

Run: `pnpm install`
Expected: TypeScript is installed and `pnpm-lock.yaml` is created.

**Step 4: Write the failing test**

`packages/tick/test/painter.test.mjs`:

```js
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { paint, DRAW_RECT_BATCH } from '../dist/index.js';

export function fakeSurface() {
  const calls = [];
  return {
    calls,
    fillStyle: '',
    fillRect(x, y, w, h) {
      calls.push({ fill: this.fillStyle, x, y, w, h });
    },
  };
}

/** Writes one message and returns the offset after it. */
function message(view, at, tag, payload) {
  view.setUint16(at, tag, true);
  view.setUint16(at + 2, 0, true);
  view.setUint32(at + 4, payload.byteLength, true);
  new Uint8Array(view.buffer, view.byteOffset + at + 8, payload.byteLength).set(new Uint8Array(payload));
  return at + 8 + payload.byteLength;
}

function rectBatch(rgba, rects) {
  const payload = new DataView(new ArrayBuffer(8 + rects.length * 16));
  payload.setUint32(0, rgba, true);
  payload.setUint32(4, rects.length, true);
  rects.forEach((r, i) => r.forEach((v, j) => payload.setFloat32(8 + i * 16 + j * 4, v, true)));
  return payload.buffer;
}

test('paints every rectangle of a batch in its color', () => {
  const memory = new ArrayBuffer(256);
  const view = new DataView(memory);
  const end = message(view, 0, DRAW_RECT_BATCH, rectBatch(0x3b82f6ff, [[1, 2, 3, 4], [5, 6, 7, 8]]));
  const surface = fakeSurface();
  assert.equal(paint(surface, memory, 0, end), 1);
  assert.deepEqual(surface.calls, [
    { fill: '#3b82f6ff', x: 1, y: 2, w: 3, h: 4 },
    { fill: '#3b82f6ff', x: 5, y: 6, w: 7, h: 8 },
  ]);
});

test('reads from an offset inside memory', () => {
  const memory = new ArrayBuffer(256);
  const view = new DataView(memory);
  const end = message(view, 64, DRAW_RECT_BATCH, rectBatch(0x000000ff, [[9, 9, 9, 9]]));
  const surface = fakeSurface();
  paint(surface, memory, 64, end - 64);
  assert.deepEqual(surface.calls, [{ fill: '#000000ff', x: 9, y: 9, w: 9, h: 9 }]);
});

test('skips a draw tag it does not know and keeps going', () => {
  const memory = new ArrayBuffer(256);
  const view = new DataView(memory);
  let at = message(view, 0, 0x01ff, new ArrayBuffer(16));
  at = message(view, at, DRAW_RECT_BATCH, rectBatch(0xff0000ff, [[1, 1, 1, 1]]));
  const surface = fakeSurface();
  assert.equal(paint(surface, memory, 0, at), 2);
  assert.equal(surface.calls.length, 1);
});

test('an empty frame paints nothing', () => {
  const surface = fakeSurface();
  assert.equal(paint(surface, new ArrayBuffer(8), 0, 0), 0);
  assert.equal(surface.calls.length, 0);
});
```

**Step 5: Run the test to see it fail**

Run: `pnpm --filter @nxai/tick test`
Expected: FAIL, `Cannot find module '.../dist/index.js'`.

**Step 6: Implement**

`packages/tick/src/protocol.ts`:

```ts
// Wire format v0. The specification is docs/reference/protocol.md.

export const PROTOCOL_VERSION = 0;
export const HEADER_LEN = 8;

export const CMD_RESIZE = 0x0001;
export const DRAW_RECT_BATCH = 0x0101;

export const RESIZE_LEN = HEADER_LEN + 16;

/** Names of the status codes returned by the core, indexed by value. */
export const STATUS_NAMES = ['ok', 'truncated', 'unknown tag', 'bad payload', 'null engine'] as const;

/** Writes a Resize command at `offset` and returns the number of bytes written. */
export function writeResize(view: DataView, offset: number, width: number, height: number, dpr: number): number {
  view.setUint16(offset, CMD_RESIZE, true);
  view.setUint16(offset + 2, 0, true);
  view.setUint32(offset + 4, 16, true);
  view.setFloat32(offset + 8, width, true);
  view.setFloat32(offset + 12, height, true);
  view.setFloat32(offset + 16, dpr, true);
  view.setUint32(offset + 20, 0, true); // reserved, must be 0
  return RESIZE_LEN;
}
```

`packages/tick/src/painter.ts`:

```ts
import { DRAW_RECT_BATCH, HEADER_LEN } from './protocol.js';

/** The part of a 2D canvas context the painter needs. A real context satisfies it. */
export interface Surface {
  fillStyle: unknown;
  fillRect(x: number, y: number, width: number, height: number): void;
}

/**
 * Paints the display list stored in `memory` at `[ptr, ptr + len)`, reading it in place.
 * Returns the number of draw operations seen. Unknown operations are skipped.
 */
export function paint(surface: Surface, memory: ArrayBuffer, ptr: number, len: number): number {
  const view = new DataView(memory, ptr, len);
  let at = 0;
  let ops = 0;
  while (at + HEADER_LEN <= len) {
    const tag = view.getUint16(at, true);
    const payloadLen = view.getUint32(at + 4, true);
    const payload = at + HEADER_LEN;
    if (tag === DRAW_RECT_BATCH) {
      surface.fillStyle = '#' + view.getUint32(payload, true).toString(16).padStart(8, '0');
      const count = view.getUint32(payload + 4, true);
      for (let i = 0, o = payload + 8; i < count; i++, o += 16) {
        surface.fillRect(
          view.getFloat32(o, true),
          view.getFloat32(o + 4, true),
          view.getFloat32(o + 8, true),
          view.getFloat32(o + 12, true),
        );
      }
    }
    at = payload + payloadLen;
    ops++;
  }
  return ops;
}
```

`packages/tick/src/index.ts`:

```ts
export * from './protocol.js';
export { paint, type Surface } from './painter.js';
```

**Step 7: Build and run the test to see it pass**

Run: `pnpm --filter @nxai/tick build && pnpm --filter @nxai/tick test`
Expected: `pass 4`, `fail 0`.

**Step 8: Commit**

```bash
git add packages/tick pnpm-lock.yaml
git commit -m "feat(web): display-list painter"
```

---

## Task 9: Web host — the engine wrapper

**Files:**
- Create: `packages/tick/src/engine.ts`
- Modify: `packages/tick/src/index.ts`
- Test: `packages/tick/test/engine.test.mjs`

**Step 1: Write the failing test**

`packages/tick/test/engine.test.mjs`:

```js
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { Engine, paint } from '../dist/index.js';
import { fakeSurface } from './painter.test.mjs';

const wasm = await readFile(new URL('../dist/nxt.wasm', import.meta.url));

test('the core asks for one centred rectangle and the painter draws it', async () => {
  const engine = await Engine.load(wasm);
  engine.resize(800, 400, 2);
  const frame = engine.render();
  const surface = fakeSurface();
  assert.equal(paint(surface, frame.memory, frame.ptr, frame.len), 1);
  assert.deepEqual(surface.calls, [{ fill: '#3b82f6ff', x: 200, y: 100, w: 400, h: 200 }]);
  engine.free();
});

test('an engine with no size produces an empty frame', async () => {
  const engine = await Engine.load(wasm);
  assert.equal(engine.render().len, 0);
  engine.free();
});

test('a size the core rejects throws with the status name', async () => {
  const engine = await Engine.load(wasm);
  assert.throws(() => engine.resize(Number.NaN, 400, 1), /bad payload/);
  engine.free();
});

test('free can be called twice', async () => {
  const engine = await Engine.load(wasm);
  engine.free();
  engine.free();
});
```

Importing `painter.test.mjs` also registers its four tests in this file's run. That is expected.

**Step 2: Run the test to see it fail**

Run: `pnpm run build:wasm && pnpm --filter @nxai/tick test`
Expected: FAIL in `engine.test.mjs`, `The requested module '../dist/index.js' does not provide an export named 'Engine'`.

**Step 3: Implement**

`packages/tick/src/engine.ts`:

```ts
import { PROTOCOL_VERSION, RESIZE_LEN, STATUS_NAMES, writeResize } from './protocol.js';

interface CoreExports {
  memory: WebAssembly.Memory;
  nxt_abi_version(): number;
  nxt_engine_new(): number;
  nxt_engine_free(handle: number): void;
  nxt_input_reserve(handle: number, len: number): number;
  nxt_input_submit(handle: number, len: number): number;
  nxt_render(handle: number): number;
  nxt_display_ptr(handle: number): number;
}

/** A frame inside WebAssembly memory. Valid only until the next call into the engine. */
export interface Frame {
  memory: ArrayBuffer;
  ptr: number;
  len: number;
}

/** The nxaiTick core, loaded from WebAssembly. */
export class Engine {
  private handle: number;

  private constructor(private readonly core: CoreExports) {
    this.handle = core.nxt_engine_new();
  }

  /** Loads the core from the bytes of `nxt.wasm`. */
  static async load(wasm: BufferSource): Promise<Engine> {
    const { instance } = await WebAssembly.instantiate(wasm, {});
    const core = instance.exports as unknown as CoreExports;
    const version = core.nxt_abi_version();
    if (version !== PROTOCOL_VERSION) {
      throw new Error(`nxaiTick: core speaks protocol ${version}, this host speaks ${PROTOCOL_VERSION}`);
    }
    return new Engine(core);
  }

  /** Tells the core the size of the drawing area in CSS pixels. */
  resize(width: number, height: number, dpr: number): void {
    const ptr = this.core.nxt_input_reserve(this.handle, RESIZE_LEN) >>> 0;
    // The view is created after the call above: reserving may grow memory and detach older views.
    writeResize(new DataView(this.core.memory.buffer), ptr, width, height, dpr);
    const status = this.core.nxt_input_submit(this.handle, RESIZE_LEN);
    if (status !== 0) {
      throw new Error(`nxaiTick: resize rejected (${STATUS_NAMES[status] ?? status})`);
    }
  }

  /** Builds a frame. Paint it before calling the engine again. */
  render(): Frame {
    const len = this.core.nxt_render(this.handle);
    const ptr = this.core.nxt_display_ptr(this.handle) >>> 0;
    return { memory: this.core.memory.buffer, ptr, len };
  }

  /** Releases the engine. Safe to call more than once. */
  free(): void {
    if (this.handle !== 0) {
      this.core.nxt_engine_free(this.handle);
      this.handle = 0;
    }
  }
}
```

Replace `packages/tick/src/index.ts` with:

```ts
import { Engine } from './engine.js';
import { paint } from './painter.js';

export * from './protocol.js';
export { paint, type Surface } from './painter.js';
export { Engine, type Frame } from './engine.js';

export interface ChartOptions {
  /** The bytes of `nxt.wasm`. */
  wasm: BufferSource;
}

export interface Chart {
  /** Re-measures the canvas and repaints. */
  redraw(): void;
  /** Stops observing the canvas and releases the engine. */
  destroy(): void;
}

/** Mounts a chart on a canvas. In M0 it paints the core's placeholder rectangle. */
export async function createChart(canvas: HTMLCanvasElement, options: ChartOptions): Promise<Chart> {
  const engine = await Engine.load(options.wasm);
  const ctx = canvas.getContext('2d');
  if (!ctx) throw new Error('nxaiTick: 2D canvas is not available');

  const redraw = () => {
    const dpr = globalThis.devicePixelRatio || 1;
    const width = canvas.clientWidth;
    const height = canvas.clientHeight;
    canvas.width = Math.round(width * dpr);
    canvas.height = Math.round(height * dpr);
    engine.resize(width, height, dpr);
    const frame = engine.render();
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.clearRect(0, 0, width, height);
    paint(ctx, frame.memory, frame.ptr, frame.len);
  };

  const observer = new ResizeObserver(redraw);
  observer.observe(canvas);
  redraw();

  return {
    redraw,
    destroy() {
      observer.disconnect();
      engine.free();
    },
  };
}
```

**Step 4: Build and run the tests to see them pass**

Run: `pnpm run build && pnpm --filter @nxai/tick test`
Expected: `fail 0`. Every test in both files passes.

**Step 5: Commit**

```bash
git add packages/tick
git commit -m "feat(web): engine wrapper and createChart"
```

---

## Task 10: Example page (the M0 acceptance demo)

**Files:**
- Create: `examples/hello-rect/index.html`

**Step 1: Write the page**

```html
<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>nxaiTick: hello rectangle</title>
  <style>
    html, body { height: 100%; margin: 0; background: #0c0e13; color: #cbd5e1; font: 14px system-ui, sans-serif; }
    canvas { display: block; width: 100%; height: calc(100% - 40px); }
    p { margin: 0; padding: 10px 16px; height: 20px; }
  </style>
</head>
<body>
  <p id="status">Loading…</p>
  <canvas id="chart"></canvas>
  <script type="module">
    import { createChart } from '../../packages/tick/dist/index.js';
    const status = document.getElementById('status');
    try {
      const wasm = await (await fetch('../../packages/tick/dist/nxt.wasm')).arrayBuffer();
      await createChart(document.getElementById('chart'), { wasm });
      status.textContent = 'The blue rectangle was requested by the Rust core. Resize the window: it stays centred.';
    } catch (error) {
      status.textContent = 'Failed: ' + error.message;
    }
  </script>
</body>
</html>
```

**Step 2: Build and serve**

Run: `pnpm run build`

Then start a static server from the repository root (in the app, use the Browser pane's preview server instead of a shell):

```bash
python3 -m http.server 8080
```

**Step 3: Check in a browser**

Open `http://127.0.0.1:8080/examples/hello-rect/`.

Expected:
- a blue rectangle, centred, half the width and half the height of the canvas;
- the status line reads "The blue rectangle was requested by the Rust core…";
- no errors in the console;
- after resizing the window the rectangle is still centred and sharp.

This is the roadmap's M0 acceptance check. Record a screenshot at `docs/plans/m0-hello-rect.jpg`.

**Step 4: Commit**

```bash
git add examples/hello-rect docs/plans/m0-hello-rect.jpg
git commit -m "feat: hello-rect example drawn by the Rust core"
```

---

## Task 11: Size budget gate

**Files:**
- Create: `bench/budgets.json`
- Create: `tools/size-check.mjs`
- Test: `tools/size-check.test.mjs`

**Step 1: Write the failing test**

`tools/size-check.test.mjs`:

```js
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { check } from './size-check.mjs';

test('passes when every size is within its budget', () => {
  const result = check({ wasm_core: 1000, web_host: 500 }, { wasm_core: 1000, web_host: 600 });
  assert.equal(result.ok, true);
  assert.deepEqual(result.rows.map((r) => r.ok), [true, true]);
});

test('fails when one size is over its budget', () => {
  const result = check({ wasm_core: 1001, web_host: 500 }, { wasm_core: 1000, web_host: 600 });
  assert.equal(result.ok, false);
  assert.deepEqual(result.rows[0], { name: 'wasm_core', size: 1001, limit: 1000, ok: false });
});

test('fails when a budgeted file was not measured', () => {
  const result = check({}, { wasm_core: 1000 });
  assert.equal(result.ok, false);
});
```

**Step 2: Run the test to see it fail**

Run: `pnpm run test:tools`
Expected: FAIL, `Cannot find module '.../tools/size-check.mjs'`.

**Step 3: Write the budgets**

`bench/budgets.json`. 250 KB is 256,000 bytes and 30 KB is 30,720 bytes, as in the design.

```json
{
  "wasm_core": {
    "max_gzip_bytes": 256000,
    "files": ["packages/tick/dist/nxt.wasm"]
  },
  "web_host": {
    "max_gzip_bytes": 30720,
    "files": [
      "packages/tick/dist/index.js",
      "packages/tick/dist/engine.js",
      "packages/tick/dist/painter.js",
      "packages/tick/dist/protocol.js"
    ]
  }
}
```

**Step 4: Implement**

`tools/size-check.mjs`:

```js
#!/usr/bin/env node
// Fails when a build output is larger than its budget in bench/budgets.json.
import { readFileSync } from 'node:fs';
import { gzipSync } from 'node:zlib';
import { fileURLToPath } from 'node:url';
import path from 'node:path';

/** Compares measured sizes with limits. Both are maps from budget name to bytes. */
export function check(sizes, budgets) {
  const rows = Object.entries(budgets).map(([name, limit]) => {
    const size = sizes[name];
    return { name, size, limit, ok: typeof size === 'number' && size <= limit };
  });
  return { ok: rows.every((row) => row.ok), rows };
}

export function gzipSize(file) {
  return gzipSync(readFileSync(file), { level: 9 }).length;
}

const self = fileURLToPath(import.meta.url);
if (process.argv[1] && path.resolve(process.argv[1]) === self) {
  const root = path.dirname(path.dirname(self));
  const config = JSON.parse(readFileSync(path.join(root, 'bench', 'budgets.json'), 'utf8'));
  const sizes = {};
  const budgets = {};
  for (const [name, entry] of Object.entries(config)) {
    budgets[name] = entry.max_gzip_bytes;
    sizes[name] = entry.files.reduce((total, file) => total + gzipSize(path.join(root, file)), 0);
  }
  const { ok, rows } = check(sizes, budgets);
  for (const row of rows) {
    console.log(`${row.ok ? 'ok  ' : 'OVER'} ${row.name}: ${row.size} of ${row.limit} bytes gzipped`);
  }
  process.exit(ok ? 0 : 1);
}
```

**Step 5: Run the test to see it pass**

Run: `pnpm run test:tools`
Expected: `pass 3`, `fail 0`.

**Step 6: Run the gate for real**

Run: `pnpm run build && pnpm run size`
Expected: two `ok` lines and exit code 0.

**Step 7: Prove the gate can fail**

Temporarily set `wasm_core.max_gzip_bytes` to `1` in `bench/budgets.json`.

Run: `pnpm run size; echo "exit=$?"`
Expected: an `OVER wasm_core` line and `exit=1`.

Restore the value to `256000` and run `pnpm run size` again. Expected: exit code 0.

**Step 8: Commit**

```bash
git add bench/budgets.json tools/size-check.mjs tools/size-check.test.mjs
git commit -m "ci: binary size budget gate"
```

---

## Task 12: Benchmark harness

**Files:**
- Create: `crates/nxt-bench/Cargo.toml`
- Create: `crates/nxt-bench/src/main.rs`

**Step 1: Check that the bench does not exist yet**

Run: `cargo run --release -p nxt-bench`
Expected: `error: package ID specification 'nxt-bench' did not match any packages`.

**Step 2: Write the crate manifest**

```toml
[package]
name = "nxt-bench"
description = "nxaiTick benchmarks. Prints one JSON object per line."
version.workspace = true
edition.workspace = true
license.workspace = true
publish.workspace = true

[dependencies]
nxt-protocol = { path = "../nxt-protocol" }
nxt-scene = { path = "../nxt-scene" }
```

**Step 3: Write the harness**

`crates/nxt-bench/src/main.rs`:

```rust
//! Benchmarks with no dependencies. Each prints `{"name":…,"ns_per_iter":…}` on its own line,
//! so CI can read the results and later compare them with budgets.

use nxt_protocol::{encode_resize, DisplayList};
use nxt_scene::Engine;
use std::hint::black_box;
use std::time::Instant;

fn bench(name: &str, iterations: u32, mut body: impl FnMut()) {
    for _ in 0..iterations / 10 + 1 {
        body();
    }
    let start = Instant::now();
    for _ in 0..iterations {
        body();
    }
    let ns = start.elapsed().as_nanos() / u128::from(iterations);
    println!("{{\"name\":\"{name}\",\"ns_per_iter\":{ns}}}");
}

fn main() {
    let rects: Vec<[f32; 4]> = (0..10_000).map(|i| [i as f32, 0.0, 1.0, 10.0]).collect();
    let mut list = DisplayList::new();
    bench("rect_batch_encode_10k", 2_000, || {
        list.clear();
        list.rect_batch(0x3B82_F6FF, black_box(&rects));
        black_box(list.as_bytes());
    });

    let mut engine = Engine::new();
    let mut resize = Vec::new();
    encode_resize(&mut resize, 1280.0, 720.0, 2.0);
    bench("resize_and_render", 200_000, || {
        engine.submit(black_box(&resize));
        black_box(engine.render());
    });
}
```

**Step 4: Run it**

Run: `cargo run --release -p nxt-bench`
Expected: two lines of JSON, `rect_batch_encode_10k` and `resize_and_render`, each with a positive `ns_per_iter`.

**Step 5: Format, lint, commit**

```bash
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
git add crates/nxt-bench
git commit -m "bench: dependency-free benchmark harness"
```

---

## Task 13: Continuous integration

**Files:**
- Create: `.github/workflows/ci.yml`

**Step 1: Run the whole pipeline locally**

Run: `pnpm run ci`
Expected: lint, Rust tests, build, web tests, tool tests, size gate and bench all succeed. Exit code 0.

If any step fails, fix it before writing the workflow. The workflow only calls this script.

**Step 2: Write the workflow**

The repository has no remote until M10, so this file first runs there. When the repository goes to GitHub, check each action for a newer major version.

```yaml
name: CI

on:
  push:
    branches: [main]
  pull_request:

jobs:
  ci:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: pnpm/action-setup@v4
      - uses: actions/setup-node@v4
        with:
          node-version: 22
          cache: pnpm
      - name: Install the Rust toolchain from rust-toolchain.toml
        run: rustup show
      - run: pnpm install --frozen-lockfile
      - run: pnpm run ci
```

**Step 3: Commit**

```bash
git add .github/workflows/ci.yml
git commit -m "ci: run the full pipeline on push and pull request"
```

---

## Task 14: Spike A — reading the display list without copying

**Question:** What is the fastest way for JavaScript to read draw data out of WebAssembly memory, and what breaks when memory grows?

**Files:**
- Create: `spikes/zero-copy/Cargo.toml`, `spikes/zero-copy/src/lib.rs`, `spikes/zero-copy/run.mjs`
- Create: `docs/plans/m0-spike-findings.md`

**Step 1: Write the spike crate**

`spikes/zero-copy/Cargo.toml`. The empty `[workspace]` table keeps it out of the main workspace.

```toml
[package]
name = "spike-zero-copy"
version = "0.0.0"
edition = "2021"
publish = false

[lib]
crate-type = ["cdylib"]

[workspace]

[profile.release]
opt-level = 3
```

`spikes/zero-copy/src/lib.rs`:

```rust
use std::sync::Mutex;

static RECTS: Mutex<Vec<f32>> = Mutex::new(Vec::new());

/// Fills a buffer with `n` rectangles (4 floats each) and returns its address.
#[no_mangle]
pub extern "C" fn fill(n: u32) -> *const f32 {
    let mut rects = RECTS.lock().unwrap();
    rects.clear();
    for i in 0..n {
        rects.extend_from_slice(&[i as f32, 0.0, 1.0, 10.0]);
    }
    rects.as_ptr()
}
```

**Step 2: Write the measurement script**

`spikes/zero-copy/run.mjs`:

```js
import { readFile } from 'node:fs/promises';

const file = new URL('./target/wasm32-unknown-unknown/release/spike_zero_copy.wasm', import.meta.url);
const { instance } = await WebAssembly.instantiate(await readFile(file), {});
const { memory, fill } = instance.exports;

const readers = {
  'DataView, in place': (ptr, n) => {
    const view = new DataView(memory.buffer, ptr, n * 16);
    let sum = 0;
    for (let i = 0, o = 0; i < n; i++, o += 16) sum += view.getFloat32(o, true) + view.getFloat32(o + 12, true);
    return sum;
  },
  'Float32Array, in place': (ptr, n) => {
    const view = new Float32Array(memory.buffer, ptr, n * 4);
    let sum = 0;
    for (let i = 0; i < n * 4; i += 4) sum += view[i] + view[i + 3];
    return sum;
  },
  'Float32Array, copied out': (ptr, n) => {
    const view = new Float32Array(memory.buffer.slice(ptr, ptr + n * 16));
    let sum = 0;
    for (let i = 0; i < n * 4; i += 4) sum += view[i] + view[i + 3];
    return sum;
  },
};

for (const n of [1_000, 10_000, 100_000]) {
  const ptr = fill(n) >>> 0;
  for (const [label, read] of Object.entries(readers)) {
    for (let i = 0; i < 50; i++) read(ptr, n);
    const rounds = 300;
    const start = performance.now();
    let sum = 0;
    for (let i = 0; i < rounds; i++) sum += read(ptr, n);
    const ns = ((performance.now() - start) * 1e6) / (rounds * n);
    console.log(`n=${String(n).padStart(6)}  ${label.padEnd(26)} ${ns.toFixed(2)} ns per rectangle  (checksum ${sum})`);
  }
}

const stale = new Float32Array(memory.buffer, 0, 4);
fill(4_000_000);
console.log(`a view created before memory grew now has length ${stale.length} (0 means detached)`);
```

**Step 3: Build and run**

```bash
cargo build --release --target wasm32-unknown-unknown --manifest-path spikes/zero-copy/Cargo.toml
node spikes/zero-copy/run.mjs
```

Expected: nine timing lines and one detachment line. The three readers print the same checksum for the same `n`.

**Step 4: Record the finding**

Create `docs/plans/m0-spike-findings.md`:

```markdown
# M0 spike findings

Measured on: <machine, OS, Node version, date>.

## A. Reading the display list without copying

| Rectangles | DataView, in place | Float32Array, in place | Float32Array, copied out |
|---|---|---|---|
| 1,000 | <ns> | <ns> | <ns> |
| 10,000 | <ns> | <ns> | <ns> |
| 100,000 | <ns> | <ns> | <ns> |

Values are nanoseconds per rectangle.

A view created before memory grew had length <n> afterwards.

**Decision:** <which reader the painter uses, and why>.
**Consequence for the protocol:** <keep or change the alignment rule; confirm rule 5>.
```

Replace every `<…>` with the measured value. Decision rule: use the in-place reader that is fastest at 10,000 rectangles. If `Float32Array` wins by more than 20%, the painter switches to it in M1 and the 4-byte alignment rule stays mandatory. Otherwise keep `DataView`, which needs no alignment.

**Step 5: Commit**

```bash
git add spikes/zero-copy docs/plans/m0-spike-findings.md
git commit -m "spike: zero-copy display list reads"
```

---

## Task 15: Spike B — measuring text through the host

**Question:** The core needs text widths to lay out axis labels, and only the host knows the font. Is a host callback with a cache fast enough, and can a table of per-character widths replace the callback for numbers?

**Files:**
- Create: `spikes/text-measure/Cargo.toml`, `spikes/text-measure/src/lib.rs`, `spikes/text-measure/index.html`
- Modify: `docs/plans/m0-spike-findings.md`

**Step 1: Write the spike crate**

`spikes/text-measure/Cargo.toml`:

```toml
[package]
name = "spike-text-measure"
version = "0.0.0"
edition = "2021"
publish = false

[lib]
crate-type = ["cdylib"]

[workspace]

[profile.release]
opt-level = 3
```

`spikes/text-measure/src/lib.rs`:

```rust
use std::collections::HashMap;
use std::sync::Mutex;

extern "C" {
    /// Provided by the host: width in CSS pixels of the UTF-8 text at `ptr`.
    fn host_measure(ptr: *const u8, len: u32) -> f32;
}

static CACHE: Mutex<Option<HashMap<String, f32>>> = Mutex::new(None);

/// A price-like label. 500 distinct integer parts and 100 fractions: 50,000 distinct labels
/// overall, but one frame only shows a few dozen.
fn label(i: u32) -> String {
    format!("{}.{:02}", 60_000 + (i % 500), i % 100)
}

fn measure(text: &str) -> f32 {
    unsafe { host_measure(text.as_ptr(), text.len() as u32) }
}

/// Asks the host for every label.
#[no_mangle]
pub extern "C" fn measure_uncached(n: u32) -> f32 {
    (0..n).map(|i| measure(&label(i))).sum()
}

/// Asks the host only for labels it has not seen. `distinct` limits how many different
/// labels appear, like a frame that redraws the same axis.
#[no_mangle]
pub extern "C" fn measure_cached(n: u32, distinct: u32) -> f32 {
    let mut guard = CACHE.lock().unwrap();
    let cache = guard.get_or_insert_with(HashMap::new);
    let mut total = 0.0;
    for i in 0..n {
        let text = label(i % distinct.max(1));
        let width = match cache.get(&text) {
            Some(width) => *width,
            None => {
                let width = measure(&text);
                cache.insert(text, width);
                width
            }
        };
        total += width;
    }
    total
}
```

**Step 2: Write the page**

`spikes/text-measure/index.html`:

```html
<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <title>Spike B: text measurement</title>
  <style>body { font: 14px ui-monospace, monospace; padding: 16px; } pre { line-height: 1.6; }</style>
</head>
<body>
  <pre id="out">running…</pre>
  <script type="module">
    const out = document.getElementById('out');
    const lines = [];
    const log = (line) => { lines.push(line); out.textContent = lines.join('\n'); };

    const ctx = document.createElement('canvas').getContext('2d');
    ctx.font = '12px system-ui, sans-serif';
    const decoder = new TextDecoder();
    let calls = 0;
    let memory;
    const env = {
      host_measure(ptr, len) {
        calls++;
        return ctx.measureText(decoder.decode(new Uint8Array(memory.buffer, ptr, len))).width;
      },
    };

    const url = './target/wasm32-unknown-unknown/release/spike_text_measure.wasm';
    const { instance } = await WebAssembly.instantiate(await (await fetch(url)).arrayBuffer(), { env });
    memory = instance.exports.memory;
    const { measure_uncached, measure_cached } = instance.exports;

    function run(label, fn) {
      calls = 0;
      const start = performance.now();
      fn();
      const ms = performance.now() - start;
      log(`${label.padEnd(52)} ${ms.toFixed(3)} ms, ${calls} host calls`);
    }

    log(`font: ${ctx.font}`);
    run('60 labels, no cache (one frame, cold)', () => measure_uncached(60));
    run('60 labels, cached, first frame', () => measure_cached(60, 60));
    run('60 labels, cached, second frame', () => measure_cached(60, 60));
    run('10,000 labels, no cache', () => measure_uncached(10_000));
    run('10,000 labels, cached, 60 distinct', () => measure_cached(10_000, 60));

    // Can a per-character table replace the callback for numeric labels?
    const glyphs = '0123456789.,-+% ';
    const table = Object.fromEntries([...glyphs].map((g) => [g, ctx.measureText(g).width]));
    let worst = 0;
    for (let i = 0; i < 1000; i++) {
      const text = `${60000 + (i % 500)}.${String(i % 100).padStart(2, '0')}`;
      const summed = [...text].reduce((w, g) => w + table[g], 0);
      worst = Math.max(worst, Math.abs(summed - ctx.measureText(text).width));
    }
    log(`glyph table vs measureText, worst error over 1,000 labels: ${worst.toFixed(3)} px`);
    log('done');
  </script>
</body>
</html>
```

**Step 3: Build, serve and run**

```bash
cargo build --release --target wasm32-unknown-unknown --manifest-path spikes/text-measure/Cargo.toml
```

Serve the repository root as in Task 10 and open `http://127.0.0.1:8080/spikes/text-measure/`.

Expected: seven result lines and `done`. Run it in two browsers if two are available.

**Step 4: Record the finding**

Append to `docs/plans/m0-spike-findings.md`:

```markdown
## B. Measuring text through the host

Browser: <name and version>. Font: <font>.

| Case | Time | Host calls |
|---|---|---|
| 60 labels, no cache | <ms> | <n> |
| 60 labels, cached, first frame | <ms> | <n> |
| 60 labels, cached, second frame | <ms> | <n> |
| 10,000 labels, no cache | <ms> | <n> |
| 10,000 labels, cached, 60 distinct | <ms> | <n> |

Glyph table against `measureText`, worst error over 1,000 labels: <px>.

**Decision:** <callback with cache, glyph table for numbers, or both>.
**Consequence for the ABI:** <how the host supplies widths in M1>.
```

Decision rule: a frame budget at 60 frames per second is 16.7 ms. If a cached second frame costs under 0.1 ms, use the callback with a cache. If the glyph table's worst error is under 0.5 px, also use the table for numeric labels, which removes boundary calls for the axis entirely.

**Step 5: Commit**

```bash
git add spikes/text-measure docs/plans/m0-spike-findings.md
git commit -m "spike: text measurement through the host"
```

---

## Task 16: Spike C — the core inside a Go program

**Question:** Can bergix's Go backend run the same WebAssembly core with no C toolchain?

**Files:**
- Create: `spikes/go-wazero/main.go`, `spikes/go-wazero/go.mod`, `spikes/go-wazero/go.sum`
- Modify: `docs/plans/m0-spike-findings.md`

**Step 1: Create the Go module**

This downloads the wazero module from the Go module proxy.

```bash
cd spikes/go-wazero && go mod init nxaitick/spikes/go-wazero && go get github.com/tetratelabs/wazero@latest && cd ../..
```

**Step 2: Write the program**

`spikes/go-wazero/main.go`:

```go
// Loads the nxaiTick core in a pure-Go WebAssembly runtime, sends one Resize command,
// renders a frame and decodes the rectangle. Usage: go run . <path to nxt.wasm>
package main

import (
	"context"
	"encoding/binary"
	"fmt"
	"log"
	"math"
	"os"
	"time"

	"github.com/tetratelabs/wazero"
)

func main() {
	if len(os.Args) != 2 {
		log.Fatal("usage: go run . <path to nxt.wasm>")
	}
	wasm, err := os.ReadFile(os.Args[1])
	if err != nil {
		log.Fatal(err)
	}

	ctx := context.Background()
	runtime := wazero.NewRuntime(ctx)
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

	const rounds = 100_000
	start = time.Now()
	for i := 0; i < rounds; i++ {
		call("nxt_input_submit", engine, 24)
		call("nxt_render", engine)
	}
	fmt.Printf("resize + render: %v per call pair\n", time.Since(start)/rounds)

	call("nxt_engine_free", engine)
	fmt.Println("OK")
}
```

**Step 3: Run it**

```bash
pnpm run build:wasm
cd spikes/go-wazero && go run . ../../packages/tick/dist/nxt.wasm; cd ../..
```

Expected: the frame line shows tag `0x0101`, color `#3b82f6ff`, one rectangle `[200 100 400 200]`, then a timing line and `OK`.

**Step 4: Record the finding**

Append to `docs/plans/m0-spike-findings.md`:

```markdown
## C. The core inside a Go program

Go <version>, wazero <version>.

| Measure | Value |
|---|---|
| Compile and instantiate | <time> |
| Resize + render, per call pair | <time> |
| Same call pair, native Rust (`resize_and_render` bench) | <time> |
| C toolchain needed | <yes/no> |

**Decision:** <whether bindings/go embeds the WebAssembly core, or calls the CLI>.
```

Decision rule: embedding is the default for `bindings/go` if the program runs without cgo. Record how many times slower the call pair is than native: that ratio decides later whether heavy backtests from Go should call the native CLI instead.

**Step 5: Commit**

```bash
git add spikes/go-wazero docs/plans/m0-spike-findings.md
git commit -m "spike: run the core from Go"
```

---

## Task 17: Spike D — the fixed cost in binary size

**Question:** How many bytes does the core cost before it has any features, and does that leave the 250 KB budget realistic?

**Files:**
- Modify: `docs/plans/m0-spike-findings.md`

**Step 1: Measure the current build**

Run: `pnpm run build:wasm`
Record the raw and gzipped sizes it prints.

**Step 2: Measure with `wasm-opt`, if the user agrees to install it**

`wasm-opt` is part of Binaryen and is not installed. Ask before installing.

```bash
brew install binaryen
```

```bash
wasm-opt -Oz packages/tick/dist/nxt.wasm -o /tmp/nxt.opt.wasm && node -e "const z=require('zlib'),f=require('fs').readFileSync('/tmp/nxt.opt.wasm');console.log(f.length,'bytes,',z.gzipSync(f,{level:9}).length,'gzipped')"
```

If it is not installed, write "not measured" in the table.

**Step 3: Measure what the standard library costs**

List what is in the binary by section and by the largest functions.

```bash
node -e "
const b=require('fs').readFileSync('packages/tick/dist/nxt.wasm');
const names={0:'custom',1:'type',2:'import',3:'function',4:'table',5:'memory',6:'global',7:'export',8:'start',9:'element',10:'code',11:'data',12:'datacount'};
let i=8;const leb=()=>{let r=0,s=0,x;do{x=b[i++];r|=(x&127)<<s;s+=7}while(x&128);return r>>>0};
while(i<b.length){const id=b[i++];const n=leb();console.log((names[id]||id).padEnd(10),n,'bytes');i+=n}
"
```

Expected: a list of sections with sizes. The `code` and `data` sections hold the allocator, formatting and panic machinery.

**Step 4: Record the finding**

Append to `docs/plans/m0-spike-findings.md`:

```markdown
## D. The fixed cost in binary size

| Build | Raw | Gzipped |
|---|---|---|
| Release profile as committed | <bytes> | <bytes> |
| After `wasm-opt -Oz` | <bytes> | <bytes> |

Largest sections: <code n bytes, data n bytes>.

The gzipped fixed cost is <n>% of the 250 KB budget.

**Decision:** <stay on `std`, or move the core to `no_std` with `alloc`>.
**Budget:** <confirmed at 250 KB, or revised to n KB, with the reason>.
```

Decision rule: stay on `std` if the gzipped fixed cost is under 20 KB, which is 8% of the budget. Above that, open a follow-up task to try `no_std` with `alloc` before M1. The 250 KB figure itself can only be confirmed once real features exist, so write that the budget is re-examined at the end of M3, when scales, chart types and indicators are in.

**Step 5: Commit**

```bash
git add docs/plans/m0-spike-findings.md
git commit -m "spike: fixed binary size cost"
```

---

## Task 18: M0 guides

**Files:**
- Create: `docs/guides/99-internals/architecture.md`
- Create: `docs/guides/99-internals/contributing.md`

Both follow the template in [guides-index.md](guides-index.md). Their example is `examples/hello-rect`, which the web tests exercise.

**Step 1: Write `docs/guides/99-internals/architecture.md`**

````markdown
# Understand core, host and display list

nxaiTick is a Rust core that decides what to draw and a small host that draws it.

## Example

```js
import { Engine, paint } from '@nxai/tick';

const engine = await Engine.load(wasmBytes);   // the core
engine.resize(800, 400, devicePixelRatio);     // a command goes in
const frame = engine.render();                 // a display list comes out
paint(ctx, frame.memory, frame.ptr, frame.len); // the host paints it
```

Run the full page: `examples/hello-rect/`.

## How it fits together

| Piece | Where | Job |
|---|---|---|
| `nxt-protocol` | `crates/nxt-protocol` | The byte format of commands and draw operations |
| `nxt-scene` | `crates/nxt-scene` | Holds state, builds the display list |
| `nxt-abi` | `crates/nxt-abi` | Seven C functions a host calls. The only `unsafe` code |
| `@nxai/tick` | `packages/tick` | Web host: loads the core, sends commands, paints to a canvas |

A frame is three steps: the host writes commands into the core's memory, the core builds a display list, the host paints the display list from the core's memory without copying it.

## Why it is built this way

- A new platform needs only a painter. Chart logic is never rewritten.
- The display list is plain bytes, so a test can compare a frame byte for byte.
- The same core runs in a browser, in a native app and on a server.

## Pitfalls

- **Do not keep a view of WebAssembly memory across a call.** A call can grow memory and detach the view. Create the view after the call that returned the pointer.
- **A frame is valid only until the next call into the engine.** Paint it first.
- **Painters skip draw tags they do not know.** Never throw on an unknown tag.

## Related

- [Protocol specification](../../reference/protocol.md)
- [Contributing](contributing.md)
````

**Step 2: Write `docs/guides/99-internals/contributing.md`**

````markdown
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
| `pnpm run size` | Fails if a build output is over its budget in `bench/budgets.json` |
| `pnpm run bench` | Prints benchmark results as JSON lines |
| `pnpm run ci` | All of the above, in the order CI runs them |

## Rules

1. **Write the test first.** A change without a test that failed before it is not accepted.
2. **`unsafe` lives only in `nxt-abi`.** Every other crate starts with `#![forbid(unsafe_code)]`.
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
````

**Step 3: Check every command in the guides**

Run each command from the contributing guide's table once. Expected: each exits 0.

**Step 4: Commit**

```bash
git add docs/guides
git commit -m "docs: architecture and contributing guides"
```

---

## Task 19: Close M0

**Files:**
- Modify: `docs/plans/m0-spike-findings.md`
- Modify: `docs/plans/2026-12-20-nxaitick-design.md` (section 8, only if a budget is revised)
- Modify: `README.md` (status line)

**Step 1: Check that the findings are complete**

Run: `grep -n '<' docs/plans/m0-spike-findings.md`
Expected: no placeholder of the form `<…>` remains. Every table holds a measured number and every spike has a decision.

**Step 2: Add the summary to the findings**

Append to `docs/plans/m0-spike-findings.md`:

```markdown
## Summary for M1

| Topic | Decision |
|---|---|
| Painter read strategy | <from A> |
| Text widths | <from B> |
| Go binding | <from C> |
| `std` or `no_std` | <from D> |
| Budgets | <confirmed, or the revised values> |
```

**Step 3: Revise budgets once, if the findings require it**

If a spike showed a budget is wrong, change it in both `bench/budgets.json` and section 8 of the design, and say why in the findings. If not, change nothing.

**Step 4: Run the acceptance checklist**

| Check | Command or action | Expected |
|---|---|---|
| Pipeline | `pnpm run ci` | Exit 0 |
| Rectangle in a browser | Open `examples/hello-rect/` | Centred blue rectangle, no console errors |
| Protocol documented | Read `docs/reference/protocol.md` against the byte-exact tests | They agree |
| Size gate can fail | Task 11, Step 7 was done | Yes |
| Four spikes answered | `docs/plans/m0-spike-findings.md` | Four decisions with numbers |
| Guides | `docs/guides/99-internals/` | Two guides, commands verified |

**Step 5: Update the status in `README.md`**

Change the status paragraph to:

```markdown
**Status: M0 done.** The Rust core draws through the binary protocol in a browser. Charts arrive in M1.
```

**Step 6: Commit**

```bash
git add README.md docs bench
git commit -m "docs: close M0 with spike findings"
```

**Step 7: Hand over**

Report to the user: what was built, the four spike decisions with their numbers, any budget that changed, and anything that did not go as planned. Then write the M1 implementation plan.

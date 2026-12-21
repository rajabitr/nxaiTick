//! The nxaiTick core as a WebAssembly module.
//!
//! This crate adds no code. It links `nxt-abi` as a dynamic library so the exported
//! functions of the C ABI become the module's exports.

pub use nxt_abi::*;

//! The outputs of every indicator over the fixed series hash to one number in debug and
//! release builds natively, and in WebAssembly (checked by a harness outside the
//! repository that includes `tests/common/mod.rs` and runs under Node).

mod common;

/// The hash on aarch64-apple-darwin (debug and release). Re-recorded for the 23rd kind and
/// the RSI average output; the WebAssembly harness must be run again to confirm it.
const EXPECTED: u64 = 0x5ccf_58ab_4abd_5a91;

#[test]
fn outputs_hash_to_the_recorded_value() {
    let h = common::hash_all();
    println!("hash {h:#018x}");
    assert_eq!(h, EXPECTED, "hash {h:#018x}");
}

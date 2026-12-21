// The conformance suite (`conformance/` at the root of the repository) played through the
// C ABI, as a native host plays it: every submit and render goes through the exported
// functions, and every byte of every frame and events buffer is compared. Fails at the
// first mismatch.
//
// Every function under test is safe to call. `unsafe` is needed here only to copy bytes
// into and out of the buffers the core returns pointers to, as a C host does.
#![allow(unsafe_code)]

use nxt_abi::{
    nxt_display_len, nxt_display_ptr, nxt_engine_free, nxt_engine_new, nxt_events_len,
    nxt_events_ptr, nxt_input_reserve, nxt_input_submit, nxt_render,
};
use nxt_conformance::runner::Core;
use nxt_conformance::{cases, check_suite, suite_dir};

/// An engine reached only through the C ABI.
struct Abi {
    engine: u32,
}

impl Abi {
    fn new() -> Abi {
        let engine = nxt_engine_new();
        assert_ne!(engine, 0, "an engine");
        Abi { engine }
    }

    fn copy(ptr: *const u8, len: u32) -> Vec<u8> {
        if len == 0 {
            return Vec::new();
        }
        assert!(!ptr.is_null());
        // SAFETY: the core returned `ptr` and `len` for this engine and they stay valid
        // until its next render or free; the bytes are copied before either.
        unsafe { std::slice::from_raw_parts(ptr, len as usize) }.to_vec()
    }
}

impl Drop for Abi {
    fn drop(&mut self) {
        nxt_engine_free(self.engine);
    }
}

impl Core for Abi {
    fn submit(&mut self, commands: &[u8]) -> u32 {
        let len = u32::try_from(commands.len()).expect("a case's commands fit in u32");
        let ptr = nxt_input_reserve(self.engine, len);
        assert!(!ptr.is_null(), "a buffer of {len} bytes");
        // SAFETY: `nxt_input_reserve` returned a buffer of `len` bytes, valid until the next
        // reserve or free on this engine.
        unsafe { std::ptr::copy_nonoverlapping(commands.as_ptr(), ptr, commands.len()) };
        nxt_input_submit(self.engine, len)
    }

    fn render(&mut self) -> u32 {
        nxt_render(self.engine)
    }

    fn display(&mut self) -> Vec<u8> {
        Abi::copy(nxt_display_ptr(self.engine), nxt_display_len(self.engine))
    }

    fn events(&mut self) -> Vec<u8> {
        Abi::copy(nxt_events_ptr(self.engine), nxt_events_len(self.engine))
    }
}

#[test]
fn the_conformance_suite_passes_through_the_c_abi() {
    let mut new_core = || Box::new(Abi::new()) as Box<dyn Core>;
    let has = |feature: &str| {
        (feature == "detect" && cfg!(feature = "detect"))
            || (feature == "replay" && cfg!(feature = "replay"))
    };
    let played = check_suite(&suite_dir(), &mut new_core, &has).unwrap_or_else(|e| panic!("{e}"));
    let expected = cases::cases()
        .iter()
        .filter(|case| case.features.iter().all(|f| has(f)))
        .count();
    assert_eq!(played.len(), expected);
}

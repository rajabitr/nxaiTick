use std::collections::HashMap;
use std::sync::Mutex;

#[link(wasm_import_module = "env")]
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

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

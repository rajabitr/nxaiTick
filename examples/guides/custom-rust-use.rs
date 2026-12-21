use body_indicator::Body;
use nxt_indicators::{Bar, Registry, UpdateKind};

fn main() {
    let mut registry = Registry::new(); // the 23 built-ins
    registry.register(Body::ENTRY).unwrap(); // plus kind 1024, "body"
    let mut body = registry.create_named("body", &[3.0]).unwrap(); // length 3
    for (i, close) in [11.0, 10.0, 13.0, 12.0].into_iter().enumerate() {
        let bar = Bar { time: i as i64 * 60_000, open: 10.0, high: 13.0, low: 9.0, close, volume: 1.0 };
        println!("bar {i}: {:?}", body.update(&bar, UpdateKind::New));
    }
}

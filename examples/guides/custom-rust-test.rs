use body_indicator::{Body, KIND};
use nxt_indicators::{Bar, Registry, UpdateKind};

fn bar(i: i64, open: f64, close: f64) -> Bar {
    Bar {
        time: i * 60_000,
        open,
        high: open.max(close),
        low: open.min(close),
        close,
        volume: 1.0,
    }
}

fn registry() -> Registry {
    let mut registry = Registry::new();
    registry.register(Body::ENTRY).unwrap();
    registry
}

#[test]
fn body_and_average() {
    let mut body = registry().create_named("body", &[3.0]).unwrap();
    let bars = [
        bar(0, 10.0, 11.0),
        bar(1, 11.0, 10.0),
        bar(2, 10.0, 13.0),
        bar(3, 13.0, 12.0),
    ];
    let rows: Vec<Vec<f64>> = bars
        .iter()
        .map(|b| body.update(b, UpdateKind::New).to_vec())
        .collect();
    assert_eq!(rows[0][0], 1.0);
    assert!(rows[0][1].is_nan() && rows[1][1].is_nan()); // warm-up: length 3 needs 3 bars
    assert_eq!(rows[2], vec![3.0, 1.0]); // (1 - 1 + 3) / 3
    assert_eq!(rows[3], vec![-1.0, 1.0 / 3.0]); // (-1 + 3 - 1) / 3
}

#[test]
fn replacing_the_last_bar_equals_feeding_only_its_final_version() {
    let registry = registry();
    let mut a = registry.create(KIND, &[2.0]).unwrap();
    let mut b = registry.create(KIND, &[2.0]).unwrap();
    a.update(&bar(0, 10.0, 11.0), UpdateKind::New);
    b.update(&bar(0, 10.0, 11.0), UpdateKind::New);
    a.update(&bar(1, 11.0, 15.0), UpdateKind::New); // a live candle passes through two versions
    a.update(&bar(1, 11.0, 9.0), UpdateKind::ReplaceLast);
    b.update(&bar(1, 11.0, 9.0), UpdateKind::New);
    let (x, y) = (
        a.update(&bar(1, 11.0, 12.0), UpdateKind::ReplaceLast)
            .to_vec(),
        b.update(&bar(1, 11.0, 12.0), UpdateKind::ReplaceLast)
            .to_vec(),
    );
    assert_eq!(
        x.iter().map(|v| v.to_bits()).collect::<Vec<_>>(),
        y.iter().map(|v| v.to_bits()).collect::<Vec<_>>()
    );
}

#[test]
fn parameters_are_checked_by_the_registry() {
    let registry = registry();
    assert!(registry.create_named("body", &[0.0]).is_err()); // below the minimum of 1
    assert!(registry.create_named("body", &[2.5]).is_err()); // not a whole number
    assert!(registry.create_named("body", &[]).is_ok()); // the default, 10
}

#[test]
fn the_engine_draws_it_from_a_registry() {
    use nxt_protocol::{encode_add_indicator, encode_resize, encode_set_bars, Side, Status};
    use nxt_scene::Engine;
    // The protocol has its own Bar type, with `time_ms`.
    let bars: Vec<nxt_protocol::Bar> = (0..30)
        .map(|i| {
            let (open, close) = (100.0 + i as f64, 101.0 + i as f64 + (i % 3) as f64);
            nxt_protocol::Bar {
                time_ms: i * 60_000,
                open,
                high: close + 1.0,
                low: open - 1.0,
                close,
                volume: 1.0,
            }
        })
        .collect();
    let mut engine = Engine::with_registry(registry());
    let mut commands = Vec::new();
    encode_resize(&mut commands, 800.0, 400.0, 1.0);
    encode_set_bars(&mut commands, 2, 60_000, &bars);
    encode_add_indicator(&mut commands, 7, KIND, 0xFFFF_FFFF, Side::Right, &[5.0]);
    assert_eq!(engine.submit(&commands), Status::Ok);
    engine.render();
    let body = engine.source_values(7, 0).unwrap();
    let average = engine.source_values(7, 1).unwrap();
    assert_eq!(body.len(), 30);
    assert_eq!(&body[..6], &[1.0, 2.0, 3.0, 1.0, 2.0, 3.0]);
    assert!(average[3].is_nan()); // length 5: the first 4 bars have no average
    assert_eq!(average[4], 9.0 / 5.0); // (1 + 2 + 3 + 1 + 2) / 5
}

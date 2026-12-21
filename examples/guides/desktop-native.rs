use nxt_protocol::{
    decode_display_list, decode_events, encode_resize, encode_set_bars, encode_text_metrics, Bar,
    DrawOp, Event, Status,
};
use nxt_scene::Engine;

fn main() {
    let bars: Vec<Bar> = (0..120)
        .map(|i| {
            let c = 100.0 + i as f64;
            Bar {
                time_ms: 1_767_225_600_000 + i * 60_000,
                open: c,
                high: c + 1.0,
                low: c - 1.0,
                close: c + 0.5,
                volume: 10.0,
            }
        })
        .collect();
    let mut commands = Vec::new();
    encode_resize(&mut commands, 800.0, 400.0, 1.0);
    encode_set_bars(&mut commands, 2, 60_000, &bars);

    let mut engine = Engine::new();
    assert_eq!(engine.submit(&commands), Status::Ok);
    // The paint loop: render, answer every MeasureText with the width in your font, render again.
    for pass in 1..=2 {
        let frame = engine.render().to_vec();
        let ops = decode_display_list(&frame).unwrap();
        let events = decode_events(engine.events_bytes()).unwrap();
        println!(
            "pass {pass}: {} bytes, {} operations, {} events",
            frame.len(),
            ops.len(),
            events.len()
        );
        let mut answers = Vec::new();
        for event in events {
            if let Event::MeasureText { font, size, text } = event {
                let width = text.chars().count() as f32 * size * 7.0 / 12.0; // your font's measure goes here
                encode_text_metrics(&mut answers, font, size, width, &text);
            }
        }
        if answers.is_empty() {
            let texts = ops
                .iter()
                .filter(|op| matches!(op, DrawOp::Text { .. }))
                .count();
            println!("done: {texts} texts to draw");
            break;
        }
        assert_eq!(engine.submit(&answers), Status::Ok);
    }
}

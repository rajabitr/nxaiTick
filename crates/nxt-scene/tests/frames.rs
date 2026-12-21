//! What a frame repaints and what the engine asks the host: the Layer rule, the text
//! measurements, the theme and the data.

mod common;

use common::{
    bar, fit, invalidate, invalidate_text_metrics, metrics, mouse, mouse_drag, mouse_move, resize,
    set_bars, theme, walk, wheel, Host, DAY, HOUR, MINUTE,
};
use nxt_protocol::{
    decode_display_list, encode_resize, Bar, Cursor, DrawOp, Event, PointerKind, Status, Theme,
};
use nxt_scene::theme::{DARK, LIGHT};
use nxt_scene::{Engine, CACHE_CAPACITY};

fn bars(count: usize) -> Vec<Bar> {
    walk(count, 7, 50_000, 100, HOUR)
}

fn chart(count: usize) -> Host {
    Host::with(800.0, 400.0, 1.0, &bars(count), HOUR)
}

/// The two operations of a frame that keeps both layers.
fn kept() -> Vec<DrawOp> {
    vec![
        DrawOp::Layer {
            layer: 0,
            repaint: false,
        },
        DrawOp::Layer {
            layer: 1,
            repaint: false,
        },
        DrawOp::Layer {
            layer: 2,
            repaint: false,
        },
    ]
}

// --- which layers a frame repaints ---

#[test]
fn a_frame_lists_the_layers_and_repaints_only_what_changed() {
    let mut host = chart(300);
    assert_eq!(
        host.repainted,
        [true, true, true],
        "the first frame paints everything"
    );

    // Nothing happened: the three layers are kept, and the frame is those three messages.
    host.paint();
    assert_eq!(host.repainted, [false, false, false]);
    assert_eq!(decode_display_list(&host.frame).unwrap(), kept());
    assert_eq!(host.frame.len(), 48);
    assert_eq!(host.engine.events_bytes(), [] as [u8; 0]);

    // The pointer moves over the plot: only the overlay.
    for step in 0..50 {
        host.run(&mouse_move(
            100.0 + 9.0 * step as f32,
            50.0 + 3.0 * step as f32,
        ));
        assert_eq!(host.repainted, [false, false, true], "move {step}");
        assert_eq!(
            decode_display_list(&host.frame).unwrap()[0],
            DrawOp::Layer {
                layer: 0,
                repaint: false
            }
        );
    }
    // The same position again: nothing.
    host.run(&mouse_move(541.0, 197.0));
    assert_eq!(host.repainted, [false, false, false]);

    // Over the axes there is no crosshair to move.
    host.run(&mouse_move(770.0, 100.0));
    assert_eq!(
        host.repainted,
        [false, false, true],
        "the crosshair goes away"
    );
    host.run(&mouse_move(775.0, 150.0));
    assert_eq!(host.repainted, [false, false, false]);
    host.run(&mouse_move(300.0, 390.0));
    assert_eq!(host.repainted, [false, false, false]);
    host.run(&mouse(PointerKind::Leave, 300.0, 390.0));
    assert_eq!(host.repainted, [false, false, false]);
}

#[test]
fn resize_and_invalidate_repaint_everything() {
    let mut host = chart(300);
    let picture = host.layers.clone();
    host.run(&invalidate());
    assert_eq!(host.repainted, [true, true, true]);
    assert_eq!(host.layers, picture, "the same picture again");
    host.paint();
    assert_eq!(host.repainted, [false, false, false]);

    // A resize to the same size repaints too: the host's surfaces were cleared.
    host.run(&resize(800.0, 400.0, 1.0));
    assert_eq!(host.repainted, [true, true, true]);
    assert_eq!(host.layers, picture);
    host.run(&resize(640.0, 300.0, 2.0));
    assert_eq!(host.repainted, [true, true, true]);
    assert_ne!(host.layers, picture);
}

#[test]
fn a_change_of_the_view_repaints_both_layers_and_a_change_of_nothing_none() {
    let mut host = chart(300);
    let both = [
        wheel(300.0, 100.0, 0.0, -50.0, 0),
        wheel(300.0, 100.0, 40.0, 0.0, 0),
        mouse_drag((300.0, 100.0), (340.0, 100.0), 2),
        mouse_drag((760.0, 100.0), (760.0, 140.0), 2),
        mouse_drag((300.0, 390.0), (340.0, 390.0), 2),
        fit(),
    ];
    for commands in &both {
        host.run(&mouse(PointerKind::Leave, 0.0, 0.0));
        host.run(commands);
        assert_eq!(host.repainted, [true, true, true]);
        host.paint();
        assert_eq!(host.repainted, [false, false, false]);
    }
    host.run(&mouse(PointerKind::Leave, 0.0, 0.0));
    let none = [
        wheel(300.0, 100.0, 0.0, 0.0, 0),
        fit(),
        theme(Theme::Dark),
        mouse(PointerKind::Up, 900.0, 900.0),
        mouse(PointerKind::DoubleClick, 300.0, 390.0),
        mouse(PointerKind::Leave, 0.0, 0.0),
        metrics("nobody asked", 12.0, 77.0),
    ];
    for (index, commands) in none.iter().enumerate() {
        host.run(commands);
        assert_eq!(host.repainted, [false, false, false], "command {index}");
    }
}

#[test]
fn commands_before_the_first_frame_are_painted_by_it() {
    let mut engine = Engine::new();
    // Rendering without a size: an empty frame, and no events.
    assert_eq!(engine.render(), [] as [u8; 0]);
    assert_eq!(engine.events_bytes(), [] as [u8; 0]);
    let mut host = Host::new();
    let mut commands = set_bars(&bars(100), 2, HOUR);
    commands.extend(theme(Theme::Light));
    commands.extend(mouse_move(300.0, 100.0));
    commands.extend(resize(800.0, 400.0, 1.0));
    host.palette = LIGHT;
    host.run(&commands);
    assert_eq!(host.repainted, [true, true, true]);
    assert!(host.crosshair().is_some());
    assert_eq!(host.rects(0, LIGHT.background), [[0.0, 0.0, 800.0, 400.0]]);
    assert_eq!(host.cursor, Cursor::Crosshair);
}

#[test]
fn a_buffer_with_an_invalid_command_changes_nothing() {
    let mut host = chart(300);
    let picture = host.layers.clone();
    let mut commands = theme(Theme::Light);
    commands.extend(resize(640.0, 300.0, 1.0));
    // A resize with a NaN width is refused, and the two commands before it with it.
    encode_resize(&mut commands, f32::NAN, 300.0, 1.0);
    assert_ne!(host.engine.submit(&commands), Status::Ok);
    assert_eq!(host.engine.viewport(), (800.0, 400.0, 1.0));
    host.paint();
    assert_eq!(host.repainted, [false, false, false]);
    host.run(&invalidate());
    assert_eq!(host.layers, picture);
}

// --- theme ---

#[test]
fn the_theme_changes_every_color_and_nothing_else() {
    let mut host = chart(300);
    host.hover(300.0, 100.0);
    let dark = host.layers.clone();
    host.run(&theme(Theme::Light));
    assert_eq!(host.repainted, [true, true, true]);
    host.palette = LIGHT;
    assert!(host.crosshair().is_some());

    let pairs = [
        (DARK.background, LIGHT.background),
        (DARK.grid, LIGHT.grid),
        (DARK.axis_text, LIGHT.axis_text),
        (DARK.separator, LIGHT.separator),
        (DARK.up, LIGHT.up),
        (DARK.down, LIGHT.down),
        (DARK.volume_up, LIGHT.volume_up),
        (DARK.volume_down, LIGHT.volume_down),
        (DARK.crosshair, LIGHT.crosshair),
        (DARK.crosshair_label, LIGHT.crosshair_label),
        (DARK.crosshair_label_text, LIGHT.crosshair_label_text),
        (DARK.last_label_text, LIGHT.last_label_text),
    ];
    let mut used = std::collections::BTreeSet::new();
    let mut recolor = |rgba: u32| {
        let (_, light) = pairs
            .iter()
            .find(|(dark, _)| *dark == rgba)
            .unwrap_or_else(|| panic!("{rgba:#010x} is not a color of the dark palette"));
        used.insert(rgba);
        *light
    };
    let mut expected = dark.clone();
    for op in expected.iter_mut().flatten() {
        match op {
            DrawOp::RectBatch { rgba, .. } | DrawOp::Lines { rgba, .. } => *rgba = recolor(*rgba),
            DrawOp::Text { style, .. } => style.rgba = recolor(style.rgba),
            _ => {}
        }
    }
    assert_eq!(host.layers, expected);
    assert_eq!(
        used.len(),
        pairs.len(),
        "the frame uses every color of the palette"
    );

    // And back.
    host.run(&theme(Theme::Dark));
    assert_eq!(host.layers, dark);
    // The theme survives new data and a new size.
    host.run(&theme(Theme::Light));
    host.run(&set_bars(&bars(50), 2, HOUR));
    host.run(&resize(700.0, 300.0, 1.0));
    assert_eq!(host.rects(0, LIGHT.background), [[0.0, 0.0, 700.0, 300.0]]);
    assert_eq!(host.rects(0, DARK.background), [] as [[f32; 4]; 0]);
}

#[test]
fn the_palettes_are_readable() {
    /// Relative luminance of a color, by the usual formula for sRGB, without the gamma
    /// curve's exact exponent: a square is close enough to compare contrasts.
    fn luminance(rgba: u32) -> f64 {
        let channel = |shift: u32| {
            let value = f64::from((rgba >> shift) & 0xFF) / 255.0;
            value * value
        };
        0.2126 * channel(24) + 0.7152 * channel(16) + 0.0722 * channel(8)
    }
    fn contrast(a: u32, b: u32) -> f64 {
        let (a, b) = (luminance(a), luminance(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }
    for palette in [DARK, LIGHT] {
        for text in [palette.axis_text, palette.up, palette.down] {
            assert!(contrast(text, palette.background) >= 3.0, "{text:#010x}");
        }
        assert!(contrast(palette.crosshair_label_text, palette.crosshair_label) >= 4.5);
        for tag in [palette.up, palette.down] {
            assert!(contrast(palette.last_label_text, tag) >= 3.0, "{tag:#010x}");
        }
        assert!(
            contrast(palette.grid, palette.background) < 1.5,
            "a quiet grid"
        );
        assert_ne!(palette.up, palette.down);
        for opaque in [palette.background, palette.grid, palette.up, palette.down] {
            assert_eq!(opaque & 0xFF, 0xFF);
        }
    }
    assert_ne!(DARK, LIGHT);
}

// --- data ---

#[test]
fn set_bars_replaces_the_series_and_keeps_the_size_and_the_theme() {
    let mut host = chart(1_000);
    // Leave the default view, take over the price scale, hover a bar.
    host.run(&wheel(300.0, 100.0, 300.0, -200.0, 0));
    host.run(&mouse_drag((760.0, 100.0), (760.0, 180.0), 2));
    host.hover(300.0, 100.0);

    // Other data: daily bars around 20.
    let other = walk(400, 99, 2_000, 30, DAY);
    host.run(&set_bars(&other, 2, DAY));
    assert_eq!(host.repainted, [true, true, true]);
    assert_eq!(host.engine.viewport(), (800.0, 400.0, 1.0));
    let fresh = Host::with(800.0, 400.0, 1.0, &other, DAY);
    assert_eq!(
        host.layers[0], fresh.layers[0],
        "the default view, an automatic price scale"
    );
    // The pointer is where it was, over the new bars.
    let crosshair = host.crosshair().expect("the crosshair stays");
    assert_eq!(
        crosshair.time.len(),
        "2026-12-20".len(),
        "daily bars have no time of day"
    );

    // No bars: the chart is empty again.
    host.run(&set_bars(&[], 2, DAY));
    let mut empty = Host::new();
    empty.run(&resize(800.0, 400.0, 1.0));
    assert_eq!(host.layers, empty.layers);
    assert_eq!(host.asked_now(), [] as [&str; 0]);

    // One bar, two bars.
    for count in [1, 2] {
        host.run(&set_bars(&other[..count], 2, DAY));
        assert_eq!(host.candles().len(), count);
        assert_eq!(host.volumes().len(), count);
        assert!(host.last_tag().is_some());
        let crosshair = host.crosshair().expect("a crosshair");
        assert!(crosshair.x > 0.0 && crosshair.x < 742.0);
    }
}

#[test]
fn one_bar_is_drawn_whole() {
    let one = [bar(0, MINUTE, [10.0, 12.0, 9.0, 11.0], 5.0)];
    let host = Host::with(800.0, 400.0, 1.0, &one, MINUTE);
    let candles = host.candles();
    assert_eq!(candles.len(), 1);
    let body = candles[0].body.expect("a body");
    // The bar spacing is at its largest, 200 pixels; the body is the odd width under 80%.
    assert_eq!(body[2], 159.0);
    // High at a tenth of the plot, low at three quarters.
    assert_eq!(
        (candles[0].wick[1], candles[0].wick[1] + candles[0].wick[3]),
        (37.0, 279.0)
    );
    assert_eq!(host.readout_line(), "O 10.00 H 12.00 L 9.00 C 11.00 Vol 5");
}

// --- text measurement ---

/// The strings a number is made of.
const GLYPHS: [&str; 17] = [
    "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", ".", ",", "-", "+", "%", ":", " ",
];

fn is_numeric(text: &str) -> bool {
    text.chars().all(|c| "0123456789.,-+%: ".contains(c))
}

#[test]
fn the_first_frame_with_data_asks_for_every_character_of_a_number_once() {
    let mut host = Host::new();
    host.run(&resize(800.0, 400.0, 1.0));
    assert_eq!(
        host.asked,
        [] as [String; 0],
        "nothing to measure without bars"
    );

    host.run(&set_bars(&bars(300), 2, HOUR));
    assert_eq!(host.renders, 2, "one render asks, the next one lays out");
    assert_eq!(&host.asked[..17], GLYPHS);
    // What else the frame needed: letters of the readout, each as a whole string.
    assert_eq!(
        &host.asked[17..],
        ["O", "H", "L", "C", "(", ")", "Vol", "K"]
    );
    for text in &host.asked {
        assert!(!is_numeric(text) || text.chars().count() == 1, "{text:?}");
    }
    let first = host.asked.len();

    // A long session: nothing numeric is asked for again, ever.
    let mut rng = common::Rng::new(5);
    for step in 0..400 {
        let x = rng.between(0.0, 800.0) as f32;
        let y = rng.between(0.0, 400.0) as f32;
        match step % 5 {
            0 => host.run(&wheel(x, y, 0.0, rng.between(-300.0, 300.0) as f32, 0)),
            1 => host.run(&wheel(x, y, rng.between(-500.0, 500.0) as f32, 0.0, 0)),
            2 => host.run(&mouse_drag((x, y), (y, x / 2.0), 3)),
            _ => host.run(&mouse_move(x, y)),
        };
    }
    host.run(&set_bars(
        &walk(500, 8, 123_456_789, 50_000, MINUTE),
        2,
        MINUTE,
    ));
    host.run(&fit());
    let later: Vec<&String> = host.asked[first..].iter().collect();
    for text in &later {
        assert!(
            !is_numeric(text),
            "{text:?} was asked for after the first frame"
        );
    }
    // No string is asked for twice.
    let mut sorted = host.asked.clone();
    sorted.sort();
    sorted.dedup();
    assert_eq!(sorted.len(), host.asked.len(), "{:?}", host.asked);
}

#[test]
fn moving_the_pointer_never_asks_for_a_measurement() {
    let mut host = chart(300);
    for step in 0..300 {
        let x = (step * 37 % 742) as f32 + 0.25;
        let y = (step * 53 % 372) as f32 + 0.5;
        host.run(&mouse_move(x, y));
        assert_eq!(host.renders, 1, "move {step} needed one render");
        assert_eq!(host.asked_now(), [] as [&str; 0], "move {step}");
        assert!(host.crosshair().is_some());
    }
}

#[test]
fn words_are_measured_whole_and_once() {
    // Daily bars over two years: the time axis shows month names.
    let daily = walk(700, 4, 50_000, 300, DAY);
    let mut host = Host::with(800.0, 400.0, 1.0, &daily, DAY);
    host.run(&fit());
    for _ in 0..30 {
        host.run(&wheel(400.0, 100.0, 90.0, -40.0, 0));
        host.run(&wheel(400.0, 100.0, -200.0, 0.0, 0));
    }
    let months: Vec<&String> = host
        .asked
        .iter()
        .filter(|text| text.chars().all(char::is_alphabetic) && text.len() == 3 && *text != "Vol")
        .collect();
    assert!(months.len() >= 6, "{:?}", host.asked);
    for label in host.time_labels() {
        if label.1.chars().all(char::is_alphabetic) {
            assert!(months.contains(&&label.1));
        }
    }
    let mut sorted = host.asked.clone();
    sorted.sort();
    sorted.dedup();
    assert_eq!(sorted.len(), host.asked.len(), "{:?}", host.asked);
}

#[test]
fn a_width_that_is_not_known_is_estimated_and_asked_for_once() {
    let mut host = Host::new();
    host.answers = false;
    let mut commands = resize(800.0, 400.0, 1.0);
    commands.extend(set_bars(&bars(300), 2, HOUR));
    host.run(&commands);
    let asked = host.asked.len();
    assert_eq!(asked, 25);
    // Six characters of 0.6 x 12 pixels and the padding, rounded up: 59.2 -> 60.
    assert_eq!(host.plot().map(|plot| plot[2]), Some(740.0));
    let estimated = host.layers.clone();

    // The frame after one that asked repaints the same layers; then it is quiet, and the
    // unanswered questions are not asked again.
    host.paint();
    assert_eq!(host.repainted, [true, true, true]);
    assert_eq!(host.layers, estimated);
    host.paint();
    assert_eq!(host.repainted, [false, false, false]);
    for _ in 0..20 {
        host.run(&mouse_move(300.0, 100.0));
        host.run(&wheel(300.0, 100.0, 30.0, -20.0, 0));
        host.run(&invalidate());
    }
    assert_eq!(host.asked.len(), asked);

    // The answers arrive late: the layers that used the estimates are painted again.
    let mut answers = Vec::new();
    for text in host.asked.clone() {
        answers.extend(metrics(&text, 12.0, Host::measure(&text, 12.0)));
    }
    host.run(&answers);
    assert_eq!(host.repainted, [true, true, true]);
    assert_eq!(host.plot().map(|plot| plot[2]), Some(742.0));
    assert_eq!(host.asked.len(), asked);
}

#[test]
fn only_an_overlay_that_asked_is_painted_twice() {
    // Hovering a bar asks for nothing when its readout is made of known strings.
    let mut host = chart(300);
    host.run(&mouse_move(300.0, 100.0));
    assert_eq!((host.renders, host.repainted), (1, [false, false, true]));

    // "M" is new when the volume first reaches a million.
    let mut big = bars(300);
    big[250].volume = 2.5e6;
    let mut host = Host::with(800.0, 400.0, 1.0, &big, HOUR);
    assert!(!host.asked.contains(&"M".to_owned()));
    let candles = host.candles();
    let index = host.asked.len();
    // Find the bar with the large volume by walking the pointer over the bars.
    let mut found = false;
    for candle in &candles {
        host.run(&mouse_move(candle.center(), 100.0));
        if host.asked.len() > index {
            assert_eq!(host.asked[index..], ["M".to_owned()]);
            assert_eq!(host.renders, 2, "asked, then painted again with the answer");
            assert_eq!(
                host.repainted,
                [false, false, true],
                "the base layer is not involved"
            );
            assert!(host.readout_line().ends_with("Vol 2.50M"));
            found = true;
            break;
        }
    }
    assert!(found);
}

#[test]
fn an_answer_that_changes_a_width_repaints_the_layers_that_used_it() {
    let mut host = chart(300);
    host.hover(300.0, 100.0);
    // "Vol" is on the overlay only.
    host.run(&metrics("Vol", 12.0, 40.0));
    assert_eq!(host.repainted, [false, false, true]);
    let vol = host.readout();
    let at = vol.iter().position(|text| text.text == "Vol").unwrap();
    assert_eq!(vol[at + 1].x - vol[at].x, 44.0, "the new width and the gap");
    // The same answer again changes nothing.
    host.run(&metrics("Vol", 12.0, 40.0));
    assert_eq!(host.repainted, [false, false, false]);
    // A digit is on both layers, and makes the price axis wider: 5 x 9 + 7 + 16.
    host.run(&metrics("0", 12.0, 9.0));
    assert_eq!(host.repainted, [true, true, true]);
    assert_eq!(host.plot().map(|plot| plot[2]), Some(800.0 - 68.0));
    // A string nobody uses, a known string in another size or font.
    host.run(&metrics("Jan", 12.0, 30.0));
    host.run(&metrics("Vol", 13.0, 50.0));
    let mut other_font = Vec::new();
    nxt_protocol::encode_text_metrics(&mut other_font, 1, 12.0, 50.0, "Vol");
    host.run(&other_font);
    assert_eq!(host.repainted, [false, false, false]);
    // A string the base layer no longer shows does not repaint it: "K" was used by the
    // overlay for the volume, and "(" by nothing on the base.
    host.run(&metrics("(", 12.0, 5.0));
    assert_eq!(host.repainted, [false, false, true]);
}

#[test]
fn after_the_cache_was_emptied_the_engine_asks_again() {
    let mut host = chart(300);
    host.hover(300.0, 100.0);
    let picture = host.layers.clone();
    let asked = host.asked.len();

    // More widths than the cache holds, none of them asked for.
    let mut flood = Vec::new();
    for n in 0..CACHE_CAPACITY + 10 {
        flood.extend(metrics(&format!("word {n}"), 12.0, 10.0));
    }
    host.run(&flood);
    assert_eq!(
        host.repainted,
        [false, false, false],
        "the picture on screen is still right"
    );
    assert_eq!(host.asked.len(), asked);

    // The next repaint finds the cache empty: it asks for everything again, once, and the
    // answers give the same picture as before.
    host.run(&invalidate());
    assert_eq!(host.renders, 2);
    assert_eq!(host.layers, picture);
    let again = &host.asked[asked..];
    assert_eq!(&again[..17], GLYPHS);
    assert!(again.contains(&"Vol".to_owned()));
    let mut sorted = again.to_vec();
    sorted.sort();
    sorted.dedup();
    assert_eq!(sorted.len(), again.len());
    // And it is quiet again.
    let asked = host.asked.len();
    host.run(&invalidate());
    host.run(&mouse_move(300.0, 110.0));
    assert_eq!(host.asked.len(), asked);
}

/// A font one and a half times as wide as the host's usual one.
fn wide_font(text: &str, size: f32) -> f32 {
    Host::measure(text, size) * 1.5
}

#[test]
fn an_invalidate_that_says_the_text_metrics_changed_asks_for_every_width_again() {
    let mut host = chart(300);
    host.hover(300.0, 100.0);
    let picture = host.layers.clone();
    let plot = host.plot();
    let asked = host.asked.len();

    // The font changed, but a plain Invalidate does not say so: the same picture again.
    host.font = wide_font;
    host.run(&invalidate());
    assert_eq!(host.repainted, [true, true, true]);
    assert_eq!(host.layers, picture);
    assert_eq!(host.asked.len(), asked);

    // With the flag every width is forgotten and asked for again, once, and the answers
    // lay the chart out anew.
    host.run(&invalidate_text_metrics());
    assert_eq!(host.repainted, [true, true, true]);
    let again = host.asked[asked..].to_vec();
    assert_eq!(&again[..17], GLYPHS);
    for word in ["O", "H", "L", "C", "Vol"] {
        assert!(again.contains(&word.to_owned()), "{word} in {again:?}");
    }
    let mut sorted = again.clone();
    sorted.sort();
    sorted.dedup();
    assert_eq!(sorted.len(), again.len(), "{again:?}");
    assert_ne!(host.layers, picture);
    let wider = host.plot();
    assert!(
        wider
            .zip(plot)
            .is_some_and(|(wider, plot)| wider[2] < plot[2]),
        "the price axis is wider: {wider:?} {plot:?}"
    );

    // Then it is quiet: nothing more to ask, and the picture stays.
    let asked = host.asked.len();
    let picture = host.layers.clone();
    host.paint();
    assert_eq!(host.repainted, [false, false, false]);
    host.run(&invalidate());
    host.run(&mouse_move(300.0, 110.0));
    host.run(&mouse_move(300.0, 100.0));
    assert_eq!(host.asked.len(), asked);
    assert_eq!(host.layers, picture);
}

#[test]
fn text_metrics_changed_before_any_frame_or_data_is_harmless() {
    let mut host = Host::new();
    host.run(&invalidate_text_metrics());
    assert!(host.frame.is_empty());
    host.run(&resize(800.0, 400.0, 1.0));
    host.run(&invalidate_text_metrics());
    assert_eq!(host.repainted, [true, true, true]);
    assert_eq!(
        host.asked,
        [] as [String; 0],
        "nothing to measure without bars"
    );
}

#[test]
fn a_flood_of_answers_during_a_session_never_makes_a_frame_ask_twice() {
    // The host checks on every render that no string is asked for twice in it.
    let mut host = chart(300);
    let mut rng = common::Rng::new(77);
    let mut n = 0;
    for step in 0..60 {
        let mut flood = Vec::new();
        for _ in 0..rng.below(400) {
            n += 1;
            flood.extend(metrics(&format!("w{n}x"), 12.0, 10.0));
        }
        host.send(&flood);
        match step % 3 {
            0 => host.run(&mouse_move(rng.between(0.0, 742.0) as f32, 100.0)),
            1 => host.run(&wheel(
                300.0,
                100.0,
                0.0,
                rng.between(-200.0, 200.0) as f32,
                0,
            )),
            _ => host.run(&invalidate()),
        };
        assert!(host.renders <= 2, "step {step}: {} renders", host.renders);
    }
    assert!(
        n > CACHE_CAPACITY * 2,
        "the cache was emptied more than once: {n}"
    );
}

#[test]
fn the_events_of_a_render_are_gone_at_the_next() {
    let mut engine = Engine::new();
    let mut commands = resize(800.0, 400.0, 1.0);
    commands.extend(set_bars(&bars(100), 2, HOUR));
    commands.extend(mouse_move(300.0, 100.0));
    assert_eq!(engine.submit(&commands), Status::Ok);
    assert_eq!(
        engine.events_bytes(),
        [] as [u8; 0],
        "nothing before the first render"
    );
    engine.render();
    let events = nxt_protocol::decode_events(engine.events_bytes()).unwrap();
    // 25 measurements, a request for older bars (100 bars do not fill the view), the
    // visible range, the bar under the crosshair and the cursor.
    assert_eq!(events.len(), 29);
    assert!(matches!(events[27], Event::Crosshair { pane: 0, .. }));
    assert!(matches!(events[25], Event::NeedHistory { count: 300, .. }));
    assert!(matches!(
        events[26],
        Event::RangeChanged {
            first_index: 0,
            last_index: 99,
            ..
        }
    ));
    assert_eq!(
        events.last(),
        Some(&Event::Cursor {
            cursor: Cursor::Crosshair
        })
    );
    // Submitting does not touch the buffer the host may still be reading.
    let before = engine.events_bytes().to_vec();
    assert_eq!(engine.submit(&mouse_move(760.0, 100.0)), Status::Ok);
    assert_eq!(engine.events_bytes(), before);
    engine.render();
    let events = nxt_protocol::decode_events(engine.events_bytes()).unwrap();
    assert_eq!(
        events,
        [
            Event::Crosshair {
                time_ms: 0,
                index: nxt_protocol::NO_BAR,
                pane: nxt_protocol::NO_PANE
            },
            Event::Cursor {
                cursor: Cursor::ResizeVertical
            }
        ]
    );
    engine.render();
    assert_eq!(engine.events_bytes(), [] as [u8; 0]);
    assert_eq!(engine.display_bytes().len(), 48);
}

// --- found by mutation testing ---

#[test]
fn a_width_that_moves_the_axis_repaints_the_overlay_that_lies_on_it() {
    // The same bar again and again, so that the overlay shows few different digits.
    let same: Vec<Bar> = (0..80)
        .map(|i| bar(i, HOUR, [10.0, 11.0, 9.0, 10.5], 100.0))
        .collect();
    let mut host = Host::with(800.0, 400.0, 1.0, &same, HOUR);
    let crosshair = host.hover(300.0, 100.0).expect("a crosshair");
    let plot = host.plot().expect("a plot");
    // A digit that no text of the overlay shows: the overlay did not use its width, but
    // the price axis is as wide as the widest digit makes it.
    let shown: String = host.strings(2).concat();
    let digit = ('0'..='9')
        .find(|digit| !shown.contains(*digit))
        .expect("a digit the overlay does not show")
        .to_string();

    host.run(&metrics(&digit, 12.0, 11.0));
    assert_eq!(host.repainted, [true, true, true]);
    // The widest label, "11.00", has four digits: of 11 pixels now, where they had 7.
    let narrower = host.plot().expect("a plot");
    assert_eq!(narrower[2], plot[2] - 16.0);
    // The crosshair's price label starts where the plot now ends.
    let label = host
        .rects(2, DARK.crosshair_label)
        .into_iter()
        .find(|rect| rect[1] < narrower[3])
        .expect("the price label of the crosshair");
    assert_eq!(label[0], narrower[2]);
    assert_eq!(label[0] + label[2], 800.0);
    assert_eq!(host.crosshair().map(|now| now.y), Some(crosshair.y));
}

//! Golden frames: the transcript of each scene, compared with a file under
//! `tests/golden/`. A difference shows as changed lines of readable text.
//!
//! To write the files again after a change that is meant to change them:
//!
//! ```text
//! NXT_BLESS=1 cargo test -p nxt-scene --test golden
//! ```
//!
//! and read the difference before committing it. With `NXT_PICTURES=<folder>` each test
//! also writes what the host shows after its scene, every layer, to `<folder>/<name>.txt`,
//! in the same format, for turning into an image to look at.

mod common;

use common::scenes::SCENES;
use std::path::PathBuf;

fn golden_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("golden")
        .join(format!("{name}.txt"))
}

fn check(name: &str) {
    let scene = SCENES
        .iter()
        .find(|scene| scene.name == name)
        .unwrap_or_else(|| panic!("no scene named {name}"));
    let actual = (scene.play)();
    if let Some(folder) = std::env::var_os("NXT_PICTURES") {
        let picture = common::PICTURE.with(|picture| picture.borrow().clone());
        let file = PathBuf::from(folder).join(format!("{name}.txt"));
        std::fs::write(file, picture).expect("the picture can be written");
    }
    let path = golden_path(name);
    if std::env::var_os("NXT_BLESS").is_some_and(|value| value == "1") {
        std::fs::write(&path, &actual).expect("the golden file can be written");
        return;
    }
    let expected = std::fs::read_to_string(&path).unwrap_or_else(|error| {
        panic!(
            "{}: {error}. Run with NXT_BLESS=1 to write it.",
            path.display()
        )
    });
    if actual != expected {
        let line = actual
            .lines()
            .zip(expected.lines())
            .position(|(a, e)| a != e)
            .unwrap_or_else(|| actual.lines().count().min(expected.lines().count()));
        panic!(
            "{name} differs from {} at line {}:\n  now:    {}\n  golden: {}",
            path.display(),
            line + 1,
            actual.lines().nth(line).unwrap_or("<end>"),
            expected.lines().nth(line).unwrap_or("<end>"),
        );
    }
}

macro_rules! golden {
    ($($name:ident),+ $(,)?) => {
        $(
            #[test]
            fn $name() {
                check(stringify!($name));
            }
        )+

        #[test]
        fn every_scene_has_a_test() {
            let tested = [$(stringify!($name)),+];
            let scenes: Vec<&str> = SCENES.iter().map(|scene| scene.name).collect();
            assert_eq!(scenes, tested);
        }
    };
}

golden!(
    no_data,
    bars_60_dark,
    bars_60_ratio_2,
    bars_60_light,
    crosshair,
    replay_paused,
    replay_pick,
    bars_20000_fitted,
    tiny,
    manual_price_scale,
    flat_price,
    auto_precision,
    symbol_15m_reconnecting,
    time_zone_india,
    chart_hollow_candles,
    chart_bars,
    chart_line,
    chart_step_line,
    chart_area,
    chart_baseline,
    chart_high_low,
    chart_columns,
    chart_heikin_ashi,
    chart_renko,
    chart_kagi,
    chart_line_break,
    chart_point_figure,
    plot_lines_and_dots,
    plot_band_and_cloud,
    plot_panes_and_levels,
    plot_steps_and_profile,
    plot_host_source_left,
    plot_dense_line,
    scale_log,
    scale_percent_compare,
    scale_indexed,
    styled,
    panes_dragged,
    tool_trend_line,
    tool_ray,
    tool_extended,
    tool_horizontal_line,
    tool_horizontal_ray,
    tool_vertical_line,
    tool_cross_line,
    tool_info_line,
    tool_trend_angle,
    tool_arrow,
    tool_parallel_channel,
    tool_disjoint_angle,
    tool_flat_bottom,
    tool_regression_trend,
    tool_rectangle,
    tool_rotated_rectangle,
    tool_circle,
    tool_ellipse,
    tool_triangle,
    tool_polyline,
    tool_path,
    tool_curve,
    tool_double_curve,
    tool_arc,
    tool_brush,
    tool_highlighter,
    tool_text,
    tool_anchored_text,
    tool_note,
    tool_anchored_note,
    tool_signpost,
    tool_callout,
    tool_balloon,
    tool_price_label,
    tool_price_note,
    tool_arrow_marker,
    tool_arrow_up,
    tool_arrow_down,
    tool_arrow_left,
    tool_arrow_right,
    tool_flag,
    tool_icon,
    tool_fib_retracement,
    tool_triangle_pattern,
    tool_long_position,
    tool_short_position,
    tool_measure,
    tool_fib_trend_ext,
    tool_fib_channel,
    tool_fib_timezone,
    tool_fib_trend_time,
    tool_fib_speed_resist_fan,
    tool_fib_speed_resist_arcs,
    tool_fib_circles,
    tool_fib_spiral,
    tool_fib_wedge,
    tool_pitchfork,
    tool_schiff_pitchfork,
    tool_schiff_pitchfork_modified,
    tool_inside_pitchfork,
    tool_pitchfan,
    tool_gannbox,
    tool_gannbox_square,
    tool_gannbox_fixed,
    tool_gannbox_fan,
    tool_abcd_pattern,
    tool_xabcd_pattern,
    tool_cypher_pattern,
    tool_three_drives_pattern,
    tool_head_and_shoulders,
    tool_elliott_impulse_wave,
    tool_elliott_correction,
    tool_elliott_triangle_wave,
    tool_elliott_double_combo,
    tool_elliott_triple_combo,
    tool_cyclic_lines,
    tool_time_cycles,
    tool_sine_line,
    tool_price_range,
    tool_date_range,
    tool_date_and_price_range,
    tool_forecast,
    tool_projection,
    tool_bars_pattern,
    tool_ghost_feed,
    tool_fixed_range_volume_profile,
    drawings_log_scale,
    drawings_percent_scale,
    drawings_in_a_pane,
    drawing_dragged,
    drawing_tool_placing,
    drawings_after_new_bars,
    signals_levels,
    trading_overlay,
    trading_line_dragged,
);

#[test]
fn a_scene_played_twice_gives_the_same_transcript() {
    for scene in SCENES {
        assert_eq!((scene.play)(), (scene.play)(), "{}", scene.name);
    }
}

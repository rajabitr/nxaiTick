//! Prints every built-in indicator of the registry as one JSON document on standard output:
//! its kind, name, placement, parameters, outputs (with the condition that switches an optional
//! one off, or null), fills and levels. The web host's table of
//! indicators is generated from it (see `tools/indicator-table.mjs`).

use nxt_indicators::{FillKind, Placement, PlotKind, BUILTINS};

/// A string as a JSON string. The registry's names are plain ASCII.
fn quote(text: &str) -> String {
    format!("{text:?}")
}

/// A number as JSON: whole numbers without a fraction.
fn number(value: f64) -> String {
    if value.fract() == 0.0 && value.abs() < 1e15 {
        format!("{}", value as i64)
    } else {
        format!("{value}")
    }
}

fn plot(kind: PlotKind) -> &'static str {
    match kind {
        PlotKind::Line => "line",
        PlotKind::StepLine => "step-line",
        PlotKind::Histogram => "histogram",
        PlotKind::Columns => "columns",
        PlotKind::Dots => "dots",
        PlotKind::Level => "level",
        PlotKind::Profile => "profile",
        PlotKind::Hidden => "hidden",
    }
}

fn main() {
    let mut entries = Vec::new();
    for entry in BUILTINS {
        let info = entry.info;
        let params: Vec<String> = info
            .params
            .iter()
            .map(|p| {
                let choices: Vec<String> = p.choices.iter().map(|c| quote(c)).collect();
                format!(
                    "{{\"name\":{},\"default\":{},\"min\":{},\"max\":{},\"integer\":{},\"choices\":[{}]}}",
                    quote(p.name),
                    number(p.default),
                    number(p.min),
                    number(p.max),
                    p.integer,
                    choices.join(",")
                )
            })
            .collect();
        let outputs: Vec<String> = info
            .outputs
            .iter()
            .map(|o| {
                let when = match o.when {
                    None => "null".to_string(),
                    Some(w) => {
                        let only: Vec<String> = w.only.iter().map(|p| p.to_string()).collect();
                        format!(
                            "{{\"param\":{},\"off\":{},\"only\":[{}]}}",
                            w.param,
                            number(w.off),
                            only.join(",")
                        )
                    }
                };
                format!(
                    "{{\"name\":{},\"plot\":{},\"when\":{when}}}",
                    quote(o.name),
                    quote(plot(o.plot))
                )
            })
            .collect();
        let fills: Vec<String> = info
            .fills
            .iter()
            .map(|f| {
                let kind = match f.kind {
                    FillKind::Band => "band",
                    FillKind::Cloud => "cloud",
                };
                format!("{{\"kind\":\"{kind}\",\"a\":{},\"b\":{}}}", f.a, f.b)
            })
            .collect();
        let levels: Vec<String> = info
            .levels
            .iter()
            .map(|l| format!("{{\"name\":{},\"value\":{}}}", quote(l.name), number(l.value)))
            .collect();
        let placement = match info.placement {
            Placement::Overlay => "overlay",
            Placement::Pane => "pane",
        };
        entries.push(format!(
            "{{\"kind\":{},\"name\":{},\"title\":{},\"placement\":\"{placement}\",\"params\":[{}],\"outputs\":[{}],\"fills\":[{}],\"levels\":[{}]}}",
            info.kind,
            quote(info.name),
            quote(info.title),
            params.join(","),
            outputs.join(","),
            fills.join(","),
            levels.join(",")
        ));
    }
    println!("[{}]", entries.join(",\n"));
}

//! `nxt indicator`.

use crate::args::{opt, parse, repeated, CliError, Spec};
use crate::common::{count, float, load_bars, write_file};
use nxt_indicators::{Registry, UpdateKind};

pub fn spec() -> Spec {
    Spec {
        name: "indicator",
        summary: "compute an indicator over bars",
        opts: vec![
            opt(
                "bars",
                "CSV",
                "Bars file: time_ms,open,high,low,close,volume",
            ),
            opt(
                "name",
                "NAME",
                "Indicator name, such as sma, ema, rsi, macd, bollinger, atr",
            ),
            repeated("param", "NAME=VALUE", "Set an indicator parameter"),
            opt(
                "csv",
                "FILE",
                "Write every row as CSV (undefined values are empty)",
            ),
            opt(
                "rows",
                "N",
                "Rows to print when no --csv is given (default 10, from the end)",
            ),
        ],
        examples: &[
            "nxt indicator --bars btc.csv --name rsi --param length=14 --csv rsi.csv",
            "nxt indicator --bars btc.csv --name macd",
        ],
    }
}

pub fn indicator(args: &[String]) -> Result<u8, CliError> {
    let spec = spec();
    let p = parse(&spec, args)?;
    if p.help {
        out!("{}", spec.help());
        return Ok(0);
    }
    let name = p.need("name")?;
    let registry = Registry::new();
    let Some(entry) = registry.find_named(name) else {
        let names: Vec<&str> = registry.entries().iter().map(|e| e.info.name).collect();
        return Err(CliError::usage(format!(
            "unknown indicator {name:?}; use one of {}",
            names.join(", ")
        )));
    };
    let specs = entry.info.params;
    let mut values: Vec<f64> = specs.iter().map(|s| s.default).collect();
    for text in p.all("param") {
        let (key, value) = text
            .split_once('=')
            .ok_or_else(|| CliError::usage(format!("--param needs name=value, got {text:?}")))?;
        let at = specs.iter().position(|s| s.name == key).ok_or_else(|| {
            let names: Vec<&str> = specs.iter().map(|s| s.name).collect();
            CliError::usage(format!(
                "{name} has no parameter {key:?}; it has {}",
                if names.is_empty() {
                    "none".to_string()
                } else {
                    names.join(", ")
                }
            ))
        })?;
        values[at] = float(key, value)?;
    }
    let rows = match p.get("rows") {
        Some(t) => count("rows", t)?,
        None => 10,
    };
    let bars = load_bars(p.need("bars")?)?;
    let mut ind = registry
        .create_named(name, &values)
        .map_err(|e| CliError::usage(e.message))?;
    // An optional output that the parameters switch off, as RSI's moving average with
    // `ma` none, has no column.
    let shown: Vec<usize> = (0..ind.outputs().len())
        .filter(|&k| ind.outputs()[k].is_on(&values))
        .collect();
    let columns: Vec<&str> = shown.iter().map(|&k| ind.outputs()[k].name).collect();
    let mut table: Vec<(i64, Vec<f64>)> = Vec::with_capacity(bars.len());
    for bar in &bars {
        let out = ind.update(&bar.to_bar(), UpdateKind::New);
        table.push((bar.time, shown.iter().map(|&k| out[k]).collect()));
    }
    let cell = |v: f64| {
        if v.is_finite() {
            format!("{v}")
        } else {
            String::new()
        }
    };
    let line = |time: i64, vals: &[f64]| {
        let mut s = time.to_string();
        for v in vals {
            s.push(',');
            s.push_str(&cell(*v));
        }
        s
    };
    let header = format!("time_ms,{}", columns.join(","));
    if let Some(path) = p.get("csv") {
        let mut text = header;
        text.push('\n');
        for (t, vals) in &table {
            text.push_str(&line(*t, vals));
            text.push('\n');
        }
        write_file(path, &text)?;
        outln!(
            "{name}: {} rows, columns {}; wrote {path}",
            table.len(),
            columns.join(", ")
        );
    } else {
        outln!("{header}");
        for (t, vals) in table.iter().skip(table.len().saturating_sub(rows)) {
            outln!("{}", line(*t, vals));
        }
    }
    Ok(0)
}

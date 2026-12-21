//! `nxt sweep`.

use crate::args::{opt, parse, repeated, CliError, Spec};
use crate::common::{count, f2, float, load_bars, run_config, run_opts, write_file, StrategyDef};
use nxt_backtest::{run_parallel, sweep_json, BacktestError, Grid, SweepRow};

const MAX_POINTS: usize = 1_000_000;

pub fn spec() -> Spec {
    let mut opts = run_opts();
    opts.push(repeated(
        "grid",
        "NAME=VALUES",
        "A parameter axis: name=a,b,c or name=start:end:step (end included)",
    ));
    opts.push(opt("workers", "N", "Threads (default: one per core)"));
    opts.push(opt(
        "sort",
        "METRIC",
        "Rank by net, sharpe, pf (profit factor) or dd (lowest drawdown); default net",
    ));
    opts.push(opt("top", "N", "Rows to print (default 10)"));
    opts.push(opt("json", "FILE", "Write every row as JSON"));
    Spec {
        name: "sweep",
        summary: "run a strategy over a grid of parameters and rank the results",
        opts,
        examples: &[
            "nxt sweep --bars btc.csv --strategy sma-cross --grid fast=5:20:5 --grid slow=30,50,80 --sort sharpe --json sweep.json",
        ],
    }
}

/// The values of one axis: `a,b,c` or `start:end:step`.
fn axis_values(name: &str, text: &str) -> Result<Vec<f64>, CliError> {
    if text.contains(':') {
        let parts: Vec<&str> = text.split(':').collect();
        let [start, end, step] = parts.as_slice() else {
            return Err(CliError::usage(format!(
                "--grid {name}: a range is start:end:step, got {text:?}"
            )));
        };
        let (start, end, step) = (float(name, start)?, float(name, end)?, float(name, step)?);
        if step <= 0.0 || end < start {
            return Err(CliError::usage(format!(
                "--grid {name}: need step above 0 and end not below start"
            )));
        }
        let n = ((end - start) / step + 1e-9).floor();
        if n >= MAX_POINTS as f64 {
            return Err(CliError::usage(format!("--grid {name}: too many values")));
        }
        Ok((0..=n as usize)
            .map(|i| {
                // Rounded to 8 places so 0.1 steps do not drift.
                let v = start + step * i as f64;
                (v * 1e8).round() / 1e8
            })
            .collect())
    } else {
        text.split(',').map(|v| float(name, v)).collect()
    }
}

pub fn run_sweep(args: &[String]) -> Result<u8, CliError> {
    let spec = spec();
    let p = parse(&spec, args)?;
    if p.help {
        out!("{}", spec.help());
        return Ok(0);
    }
    let bars = load_bars(p.need("bars")?)?;
    let def = StrategyDef::from_args(&p)?;
    let config = run_config(&p)?;
    let sort = p.get("sort").unwrap_or("net");
    if !["net", "sharpe", "pf", "dd"].contains(&sort) {
        return Err(CliError::usage(format!(
            "--sort: use net, sharpe, pf or dd, got {sort:?}"
        )));
    }
    let top = match p.get("top") {
        Some(t) => count("top", t)?,
        None => 10,
    };
    let grid_args = p.all("grid");
    if grid_args.is_empty() {
        return Err(CliError::usage("sweep needs at least one --grid"));
    }
    let mut grid = Grid::new();
    let mut names: Vec<String> = Vec::new();
    for text in grid_args {
        let (name, values) = text
            .split_once('=')
            .ok_or_else(|| CliError::usage(format!("--grid needs name=values, got {text:?}")))?;
        if !def.params.iter().any(|(n, _)| n == name) {
            return Err(CliError::usage(format!(
                "--grid: this strategy has no parameter {name:?}"
            )));
        }
        if names.iter().any(|n| n == name) {
            return Err(CliError::usage(format!("--grid {name} given twice")));
        }
        grid = grid.axis(name, &axis_values(name, values)?);
        names.push(name.to_string());
    }
    if grid.is_empty() {
        return Err(CliError::usage("a --grid axis has no values"));
    }
    if grid.len() > MAX_POINTS {
        return Err(CliError::usage(format!(
            "the grid has {} points; the limit is {MAX_POINTS}",
            grid.len()
        )));
    }
    let workers = match p.get("workers") {
        Some(t) => count("workers", t)?,
        None => std::thread::available_parallelism().map_or(1, |n| n.get()),
    }
    .min(grid.len());

    // Check every point's parameters before running anything.
    let make = |values: &[f64]| -> Result<Box<dyn nxt_backtest::Strategy>, BacktestError> {
        let over: Vec<(String, f64)> = names.iter().cloned().zip(values.iter().copied()).collect();
        def.build(&over)
            .map_err(|e| BacktestError::Param(e.to_string()))
    };
    for i in 0..grid.len() {
        if let Some(point) = grid.point(i) {
            make(&point).map_err(|e| CliError::usage(format!("grid point {i}: {e}")))?;
        }
    }
    let mut rows = run_parallel(&bars, &grid, &config, workers, make)
        .map_err(|e| CliError::fail(format!("sweep failed: {e}")))?;

    if let Some(path) = p.get("json") {
        write_file(path, &sweep_json(&grid, &rows))?;
    }
    rank(&mut rows, sort);
    outln!(
        "{} points, sorted by {}; top {}:",
        grid.len(),
        sort_name(sort),
        top.min(rows.len())
    );
    let mut header = format!("{:>4} {:>6}", "rank", "point");
    for n in &names {
        header.push_str(&format!(" {n:>10}"));
    }
    header.push_str(&format!(
        " {:>7} {:>14} {:>9} {:>7} {:>6} {:>8}",
        "trades", "net", "return %", "sharpe", "pf", "dd %"
    ));
    outln!("{header}");
    for (rank, r) in rows.iter().take(top).enumerate() {
        let m = &r.metrics;
        let mut line = format!("{:>4} {:>6}", rank + 1, r.index);
        for v in &r.params {
            line.push_str(&format!(" {v:>10}"));
        }
        line.push_str(&format!(
            " {:>7} {:>14} {:>9} {:>7} {:>6} {:>8}",
            m.trades,
            m.net_profit.to_string(),
            f2(Some(m.return_pct)),
            f2(m.sharpe),
            f2(m.profit_factor),
            f2(Some(m.max_drawdown_pct)),
        ));
        outln!("{line}");
    }
    if let Some(path) = p.get("json") {
        outln!("wrote {path}");
    }
    Ok(0)
}

fn sort_name(sort: &str) -> &'static str {
    match sort {
        "sharpe" => "Sharpe ratio, highest first",
        "pf" => "profit factor, highest first",
        "dd" => "maximum drawdown, lowest first",
        _ => "net profit, highest first",
    }
}

/// Best first; a missing value sorts last; ties keep the grid order.
fn rank(rows: &mut [SweepRow], sort: &str) {
    let key = |r: &SweepRow| -> Option<f64> {
        let m = &r.metrics;
        match sort {
            "sharpe" => m.sharpe,
            "pf" => m.profit_factor,
            "dd" => Some(-m.max_drawdown_pct),
            _ => Some(m.net_profit.to_f64()),
        }
    };
    rows.sort_by(|a, b| match (key(a), key(b)) {
        (Some(x), Some(y)) => y.total_cmp(&x),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => std::cmp::Ordering::Equal,
    });
}

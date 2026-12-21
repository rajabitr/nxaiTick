//! `nxt backtest` and `nxt compare`.

use crate::args::{opt, parse, CliError, Parsed, Spec};
use crate::common::{f2, iso, load_bars, read_file, run_config, run_opts, write_file, StrategyDef};
use nxt_backtest::{
    compare_trades, parse_expected_trades, run, to_html, to_json, RunResult, SkippedSignals,
};

pub fn backtest_spec() -> Spec {
    let mut opts = run_opts();
    opts.push(opt("json", "FILE", "Write the JSON report"));
    opts.push(opt("html", "FILE", "Write the self-contained HTML report"));
    Spec {
        name: "backtest",
        summary: "run one strategy over bars and print a summary",
        opts,
        examples: &[
            "nxt backtest --bars btc.csv --strategy sma-cross --param fast=10 --param slow=30 --param qty=0.5",
            "nxt backtest --bars btc.csv --strategy donchian --policy next-open --json out.json --html out.html",
            "nxt backtest --bars btc.csv --strategy signals --signals signals.csv --close-at-end",
        ],
    }
}

pub fn compare_spec() -> Spec {
    let mut opts = run_opts();
    opts.push(opt(
        "expected",
        "CSV",
        "Expected trades: entry_time_ms,side,entry_price,exit_time_ms,exit_price,exit_reason",
    ));
    Spec {
        name: "compare",
        summary: "run recorded signals and compare the trades with expected trades (exit 0: equal, 1: different)",
        opts,
        examples: &[
            "nxt compare --bars bars.csv --strategy signals --signals signals.csv --expected trades.csv --policy next-open",
        ],
    }
}

fn simulate(p: &Parsed) -> Result<(StrategyDef, RunResult), CliError> {
    let bars = load_bars(p.need("bars")?)?;
    let def = StrategyDef::from_args(p)?;
    let config = run_config(p)?;
    let mut strategy = def.build(&[])?;
    let result = run(&bars, strategy.as_mut(), &config)
        .map_err(|e| CliError::fail(format!("backtest failed: {e}")))?;
    report_skipped(&strategy.skipped_signals());
    Ok((def, result))
}

/// Says on stderr how many recorded signals the replay did not act on, and why. Nothing
/// when none were skipped, so scripts that read stdout or stderr see no change.
fn report_skipped(s: &SkippedSignals) {
    if s.count() == 0 {
        return;
    }
    let mut why = Vec::new();
    if s.no_bar > 0 {
        why.push(format!("{} at a time with no bar", s.no_bar));
    }
    if s.busy > 0 {
        why.push(format!("{} while a trade or entry order was open", s.busy));
    }
    if s.after_last_bar > 0 {
        why.push(format!("{} after the last bar", s.after_last_bar));
    }
    eprintln!(
        "nxt: {} of {} signals skipped: {}",
        s.count(),
        s.total,
        why.join(", ")
    );
}

pub fn backtest(args: &[String]) -> Result<u8, CliError> {
    let spec = backtest_spec();
    let p = parse(&spec, args)?;
    if p.help {
        out!("{}", spec.help());
        return Ok(0);
    }
    let (_, r) = simulate(&p)?;
    if let Some(path) = p.get("json") {
        write_file(path, &to_json(&r))?;
    }
    if let Some(path) = p.get("html") {
        write_file(path, &to_html(&r))?;
    }
    print_summary(&r);
    for key in ["json", "html"] {
        if let Some(path) = p.get(key) {
            outln!("wrote {path}");
        }
    }
    Ok(0)
}

fn print_summary(r: &RunResult) {
    let m = &r.metrics;
    let params: Vec<String> = r.params.iter().map(|(k, v)| format!("{k}={v}")).collect();
    let row = |k: &str, v: String| outln!("{k:<14}{v}");
    row("strategy", format!("{} ({})", r.strategy, params.join(" ")));
    row(
        "data",
        format!(
            "{} bars, {} to {} UTC",
            r.bars,
            iso(r.first_time),
            iso(r.last_time)
        ),
    );
    row("policy", r.config.sim.policy.name.to_string());
    row(
        "balance",
        format!(
            "{} -> {} ({} %)",
            m.initial_balance,
            m.final_equity,
            f2(Some(m.return_pct))
        ),
    );
    row(
        "trades",
        format!(
            "{} ({} won, {} lost, {} even)",
            m.trades, m.wins, m.losses, m.breakeven
        ),
    );
    row("net profit", m.net_profit.to_string());
    row("fees", m.fees.to_string());
    row("profit factor", f2(m.profit_factor));
    row(
        "win rate",
        format!("{} %", f2(m.win_rate.map(|x| x * 100.0))),
    );
    row(
        "max drawdown",
        format!("{} ({} %)", m.max_drawdown, f2(Some(m.max_drawdown_pct))),
    );
    row("sharpe", f2(m.sharpe));
    row("sortino", f2(m.sortino));
    row(
        "exposure",
        format!("{} %", f2(m.exposure.map(|x| x * 100.0))),
    );
    row("liquidations", m.liquidations.to_string());
    if m.trades == 0 && r.open_trade.is_none() {
        outln!(
            "note: no trades. An order that costs more than the balance is refused; check --balance against quantity times price."
        );
    }
    row(
        "open trade",
        if r.open_trade.is_some() {
            "yes (left out of the trade metrics; use --close-at-end to close it)".to_string()
        } else {
            "none".to_string()
        },
    );
}

pub fn compare(args: &[String]) -> Result<u8, CliError> {
    let spec = compare_spec();
    let p = parse(&spec, args)?;
    if p.help {
        out!("{}", spec.help());
        return Ok(0);
    }
    let expected_path = p.need("expected")?;
    let expected = parse_expected_trades(&read_file(expected_path)?)
        .map_err(|e| CliError::fail(format!("{expected_path}: {e}")))?;
    let (_, r) = simulate(&p)?;
    let diffs = compare_trades(&r.trades, &expected);
    if diffs.is_empty() {
        outln!("equal: {} trades match", r.trades.len());
        return Ok(0);
    }
    outln!(
        "different: {} trades run, {} expected, {} differences",
        r.trades.len(),
        expected.len(),
        diffs.len()
    );
    for d in diffs.iter().take(10) {
        outln!("  trade {}: {}", d.index + 1, d.detail);
    }
    if diffs.len() > 10 {
        outln!("  ... and {} more", diffs.len() - 10);
    }
    Ok(1)
}

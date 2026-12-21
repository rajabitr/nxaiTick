//! Reports: canonical JSON and a self-contained HTML page.
//!
//! The JSON is written by hand with a fixed field order. Fixed-point values are strings with
//! their exact decimal text (`"75943.12"`); ratios are JSON numbers in Rust's shortest
//! round-trip form, or `null` when undefined. The same run gives the same bytes on every
//! target.

use core::fmt::Write as _;

use nxt_sim::{Fixed, OpenTrade, Rounding, Slippage, Trade};

use crate::engine::RunResult;
use crate::metrics::Metrics;

/// The `format` field of every JSON report.
pub const FORMAT: &str = "nxaitick-backtest/1";

/// A small JSON writer with a fixed field order.
pub(crate) struct Json {
    out: String,
    first: Vec<bool>,
}

impl Json {
    pub(crate) fn new() -> Json {
        Json {
            out: String::new(),
            first: Vec::new(),
        }
    }

    fn sep(&mut self) {
        if let Some(first) = self.first.last_mut() {
            if !*first {
                self.out.push(',');
            }
            *first = false;
        }
    }

    pub(crate) fn begin_object(&mut self) {
        self.sep();
        self.out.push('{');
        self.first.push(true);
    }

    pub(crate) fn end_object(&mut self) {
        self.first.pop();
        self.out.push('}');
    }

    pub(crate) fn begin_array(&mut self) {
        self.sep();
        self.out.push('[');
        self.first.push(true);
    }

    pub(crate) fn end_array(&mut self) {
        self.first.pop();
        self.out.push(']');
    }

    pub(crate) fn key(&mut self, k: &str) {
        self.sep();
        self.push_str_value(k);
        self.out.push(':');
        // The value that follows must not add a separator.
        if let Some(first) = self.first.last_mut() {
            *first = true;
        }
    }

    fn push_str_value(&mut self, s: &str) {
        self.out.push('"');
        for c in s.chars() {
            match c {
                '"' => self.out.push_str("\\\""),
                '\\' => self.out.push_str("\\\\"),
                '\n' => self.out.push_str("\\n"),
                '\r' => self.out.push_str("\\r"),
                '\t' => self.out.push_str("\\t"),
                c if (c as u32) < 0x20 => {
                    let _ = write!(self.out, "\\u{:04x}", c as u32);
                }
                c => self.out.push(c),
            }
        }
        self.out.push('"');
    }

    pub(crate) fn str(&mut self, s: &str) {
        self.sep();
        self.push_str_value(s);
    }

    pub(crate) fn fixed(&mut self, v: Fixed) {
        self.str(&v.to_string());
    }

    pub(crate) fn int(&mut self, v: i128) {
        self.sep();
        let _ = write!(self.out, "{v}");
    }

    pub(crate) fn float(&mut self, v: f64) {
        self.sep();
        if v.is_finite() {
            let _ = write!(self.out, "{v}");
        } else {
            self.out.push_str("null");
        }
    }

    pub(crate) fn null(&mut self) {
        self.sep();
        self.out.push_str("null");
    }

    pub(crate) fn opt_float(&mut self, v: Option<f64>) {
        match v {
            Some(v) => self.float(v),
            None => self.null(),
        }
    }

    pub(crate) fn opt_fixed(&mut self, v: Option<Fixed>) {
        match v {
            Some(v) => self.fixed(v),
            None => self.null(),
        }
    }

    pub(crate) fn finish(self) -> String {
        self.out
    }
}

fn slippage_text(s: Slippage) -> String {
    match s {
        Slippage::None => "none".into(),
        Slippage::Ticks(n) => format!("ticks:{n}"),
        Slippage::Atr { mult, length } => format!("atr:{mult}x{length}"),
    }
}

/// The R multiple of a trade: net result over the initial risk `|entry − stop| × qty`.
pub fn r_multiple(t: &Trade) -> Option<f64> {
    let stop = t.initial_stop?;
    let dist = t.entry_price.checked_sub(stop)?.checked_abs()?;
    let risk = dist.mul(t.qty, Rounding::HalfEven)?;
    risk.is_positive().then(|| t.net.to_f64() / risk.to_f64())
}

pub(crate) fn write_metrics(j: &mut Json, m: &Metrics) {
    j.begin_object();
    j.key("initial_balance");
    j.fixed(m.initial_balance);
    j.key("final_equity");
    j.fixed(m.final_equity);
    j.key("return_pct");
    j.float(m.return_pct);
    j.key("net_profit");
    j.fixed(m.net_profit);
    j.key("gross_profit");
    j.fixed(m.gross_profit);
    j.key("gross_loss");
    j.fixed(m.gross_loss);
    j.key("fees");
    j.fixed(m.fees);
    j.key("trades");
    j.int(m.trades.into());
    j.key("wins");
    j.int(m.wins.into());
    j.key("losses");
    j.int(m.losses.into());
    j.key("breakeven");
    j.int(m.breakeven.into());
    j.key("win_rate");
    j.opt_float(m.win_rate);
    j.key("profit_factor");
    j.opt_float(m.profit_factor);
    j.key("avg_win");
    j.opt_fixed(m.avg_win);
    j.key("avg_loss");
    j.opt_fixed(m.avg_loss);
    j.key("expectancy");
    j.opt_fixed(m.expectancy);
    j.key("max_drawdown");
    j.fixed(m.max_drawdown);
    j.key("max_drawdown_pct");
    j.float(m.max_drawdown_pct);
    j.key("max_drawdown_bars");
    j.int(m.max_drawdown_bars.into());
    j.key("sharpe");
    j.opt_float(m.sharpe);
    j.key("sortino");
    j.opt_float(m.sortino);
    j.key("exposure");
    j.opt_float(m.exposure);
    j.key("longest_losing_streak");
    j.int(m.longest_losing_streak.into());
    j.key("longest_winning_streak");
    j.int(m.longest_winning_streak.into());
    j.key("liquidations");
    j.int(m.liquidations.into());
    j.end_object();
}

fn write_trade(j: &mut Json, t: &Trade) {
    j.begin_object();
    j.key("id");
    j.int(t.id.into());
    j.key("side");
    j.str(t.side.as_str());
    j.key("qty");
    j.fixed(t.qty);
    j.key("entry_bar");
    j.int(t.entry_bar.into());
    j.key("entry_time");
    j.int(t.entry_time.into());
    j.key("entry_price");
    j.fixed(t.entry_price);
    j.key("exit_bar");
    j.int(t.exit_bar.into());
    j.key("exit_time");
    j.int(t.exit_time.into());
    j.key("exit_price");
    j.fixed(t.exit_price);
    j.key("bars_held");
    j.int(t.bars_held().into());
    j.key("gross");
    j.fixed(t.gross);
    j.key("fees");
    j.fixed(t.fees);
    j.key("net");
    j.fixed(t.net);
    j.key("exit_reason");
    j.str(t.exit_reason.as_str());
    j.key("initial_stop");
    j.opt_fixed(t.initial_stop);
    j.key("r_multiple");
    j.opt_float(r_multiple(t));
    j.end_object();
}

fn write_open_trade(j: &mut Json, t: Option<&OpenTrade>) {
    let Some(t) = t else {
        j.null();
        return;
    };
    j.begin_object();
    j.key("id");
    j.int(t.id.into());
    j.key("side");
    j.str(t.side.as_str());
    j.key("entry_qty");
    j.fixed(t.entry_qty);
    j.key("exit_qty");
    j.fixed(t.exit_qty);
    j.key("entry_bar");
    j.int(t.entry_bar.into());
    j.key("entry_time");
    j.int(t.entry_time.into());
    j.key("entry_price");
    j.opt_fixed(t.entry_price());
    j.key("gross");
    j.fixed(t.gross);
    j.key("fees");
    j.fixed(t.fees);
    j.end_object();
}

/// The canonical JSON report of a run.
pub fn to_json(r: &RunResult) -> String {
    let mut j = Json::new();
    let c = &r.config.sim;
    j.begin_object();
    j.key("format");
    j.str(FORMAT);
    j.key("strategy");
    j.begin_object();
    j.key("name");
    j.str(&r.strategy);
    j.key("params");
    j.begin_object();
    for (k, v) in &r.params {
        j.key(k);
        j.str(v);
    }
    j.end_object();
    j.end_object();
    j.key("config");
    j.begin_object();
    j.key("policy");
    j.str(c.policy.name);
    j.key("initial_balance");
    j.fixed(c.initial_balance);
    j.key("leverage");
    j.fixed(c.leverage);
    j.key("maintenance_rate");
    j.fixed(c.maintenance_rate);
    j.key("maker_fee_rate");
    j.fixed(c.costs.maker_fee_rate);
    j.key("taker_fee_rate");
    j.fixed(c.costs.taker_fee_rate);
    j.key("fixed_fee");
    j.fixed(c.costs.fixed_fee);
    j.key("spread");
    j.fixed(c.costs.spread);
    j.key("slippage");
    j.str(&slippage_text(c.costs.slippage));
    j.key("tick_size");
    j.fixed(c.instrument.tick_size);
    j.key("qty_step");
    j.fixed(c.instrument.qty_step);
    j.key("close_at_end");
    j.str(if r.config.close_at_end { "yes" } else { "no" });
    j.key("periods_per_year");
    j.int(r.periods_per_year.into());
    j.end_object();
    j.key("data");
    j.begin_object();
    j.key("bars");
    j.int(r.bars as i128);
    j.key("first_time");
    j.int(r.first_time.into());
    j.key("last_time");
    j.int(r.last_time.into());
    j.key("interval_ms");
    j.int(r.interval_ms.into());
    j.end_object();
    j.key("metrics");
    write_metrics(&mut j, &r.metrics);
    j.key("summary");
    j.begin_object();
    j.key("fills");
    j.int(r.fills as i128);
    j.key("exposure_bars");
    j.int(r.exposure_bars.into());
    j.key("balance");
    j.fixed(r.balance);
    j.end_object();
    j.key("trades");
    j.begin_array();
    for t in &r.trades {
        write_trade(&mut j, t);
    }
    j.end_array();
    j.key("open_trade");
    write_open_trade(&mut j, r.open_trade.as_ref());
    j.key("equity");
    j.begin_array();
    for e in &r.equity {
        j.fixed(*e);
    }
    j.end_array();
    j.end_object();
    let mut s = j.finish();
    s.push('\n');
    s
}

/// FNV-1a, 64 bits: a short fingerprint for comparing reports across targets.
pub fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

fn esc(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '&' => o.push_str("&amp;"),
            '"' => o.push_str("&quot;"),
            '\'' => o.push_str("&#39;"),
            c => o.push(c),
        }
    }
    o
}

fn opt<T: core::fmt::Display>(v: Option<T>) -> String {
    v.map_or_else(|| "–".to_string(), |v| v.to_string())
}

fn pct(v: Option<f64>) -> String {
    v.map_or_else(|| "–".to_string(), |v| format!("{:.2}%", v * 100.0))
}

fn num2(v: Option<f64>) -> String {
    v.map_or_else(|| "–".to_string(), |v| format!("{v:.3}"))
}

/// The equity curve as an inline SVG polyline, at most `max_points` points (every k-th
/// point plus the last).
fn equity_svg(equity: &[Fixed], width: u32, height: u32, max_points: usize) -> String {
    let mut svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {width} {height}\" width=\"100%\" role=\"img\" aria-label=\"Equity curve\">"
    );
    if equity.len() >= 2 {
        let step = equity.len().div_ceil(max_points.max(2)).max(1);
        let mut idx: Vec<usize> = (0..equity.len()).step_by(step).collect();
        if idx.last() != Some(&(equity.len() - 1)) {
            idx.push(equity.len() - 1);
        }
        let lo = equity.iter().min().copied().unwrap_or_default().to_f64();
        let hi = equity.iter().max().copied().unwrap_or_default().to_f64();
        let span = if hi > lo { hi - lo } else { 1.0 };
        let (w, h) = (f64::from(width), f64::from(height));
        let pad = 8.0;
        let last = (equity.len() - 1) as f64;
        let mut points = String::new();
        for &i in &idx {
            let x = pad + (w - 2.0 * pad) * (i as f64 / last);
            let y = pad + (h - 2.0 * pad) * (1.0 - (equity[i].to_f64() - lo) / span);
            let _ = write!(points, "{x:.1},{y:.1} ");
        }
        let _ = write!(
            svg,
            "<polyline fill=\"none\" stroke=\"#2563eb\" stroke-width=\"1.5\" points=\"{}\"/>",
            points.trim_end()
        );
        let _ = write!(
            svg,
            "<text x=\"{pad}\" y=\"14\" font-size=\"11\" fill=\"#555\">{}</text><text x=\"{pad}\" y=\"{}\" font-size=\"11\" fill=\"#555\">{}</text>",
            esc(&equity.iter().max().copied().unwrap_or_default().to_string()),
            height - 4,
            esc(&equity.iter().min().copied().unwrap_or_default().to_string()),
        );
    }
    svg.push_str("</svg>");
    svg
}

/// A self-contained HTML report: metrics, the equity curve as inline SVG and the trade
/// table. No scripts, no external files.
pub fn to_html(r: &RunResult) -> String {
    let m = &r.metrics;
    let mut h = String::new();
    let title = format!("Backtest: {}", r.strategy);
    let _ = write!(
        h,
        "<!DOCTYPE html>\n<html lang=\"en\"><head><meta charset=\"utf-8\"><title>{}</title>\
<style>body{{font:14px/1.4 system-ui,sans-serif;margin:24px;color:#111}}\
table{{border-collapse:collapse;margin:12px 0}}td,th{{border:1px solid #ddd;padding:3px 8px;text-align:right}}\
th{{background:#f4f4f5}}td:first-child,th:first-child{{text-align:left}}.neg{{color:#b91c1c}}.pos{{color:#15803d}}</style>\
</head><body><h1>{}</h1>",
        esc(&title),
        esc(&title)
    );
    let params: Vec<String> = r
        .params
        .iter()
        .map(|(k, v)| format!("{}={}", esc(k), esc(v)))
        .collect();
    let _ = write!(
        h,
        "<p>Parameters: {}. Policy: {}. Bars: {}.</p>",
        params.join(", "),
        esc(r.config.sim.policy.name),
        r.bars
    );
    let rows: Vec<(&str, String)> = vec![
        ("Initial balance", m.initial_balance.to_string()),
        ("Final equity", m.final_equity.to_string()),
        ("Return", format!("{:.2}%", m.return_pct)),
        ("Net profit", m.net_profit.to_string()),
        ("Gross profit", m.gross_profit.to_string()),
        ("Gross loss", m.gross_loss.to_string()),
        ("Fees", m.fees.to_string()),
        ("Trades", m.trades.to_string()),
        ("Win rate", pct(m.win_rate)),
        ("Profit factor", num2(m.profit_factor)),
        ("Average win", opt(m.avg_win)),
        ("Average loss", opt(m.avg_loss)),
        ("Expectancy", opt(m.expectancy)),
        ("Max drawdown", m.max_drawdown.to_string()),
        ("Max drawdown %", format!("{:.2}%", m.max_drawdown_pct)),
        ("Max drawdown bars", m.max_drawdown_bars.to_string()),
        ("Sharpe (per bar, annualized)", num2(m.sharpe)),
        ("Sortino (per bar, annualized)", num2(m.sortino)),
        ("Exposure", pct(m.exposure)),
        ("Longest losing streak", m.longest_losing_streak.to_string()),
        ("Liquidations", m.liquidations.to_string()),
    ];
    h.push_str("<h2>Metrics</h2><table>");
    for (k, v) in rows {
        let _ = write!(h, "<tr><td>{}</td><td>{}</td></tr>", esc(k), esc(&v));
    }
    h.push_str("</table><h2>Equity</h2>");
    h.push_str(&equity_svg(&r.equity, 960, 280, 1200));
    let _ = write!(h, "<h2>Trades ({})</h2><table><tr><th>#</th><th>Side</th><th>Qty</th><th>Entry time</th><th>Entry</th><th>Exit time</th><th>Exit</th><th>Bars</th><th>Net</th><th>Reason</th></tr>", r.trades.len());
    for t in &r.trades {
        let class = if t.net.is_negative() { "neg" } else { "pos" };
        let _ = write!(
            h,
            "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td class=\"{class}\">{}</td><td>{}</td></tr>",
            t.id,
            t.side.as_str(),
            t.qty,
            t.entry_time,
            t.entry_price,
            t.exit_time,
            t.exit_price,
            t.bars_held(),
            t.net,
            t.exit_reason.as_str()
        );
    }
    h.push_str("</table></body></html>\n");
    h
}

//! Pieces shared by the commands: reading bars, building the broker settings and the
//! strategy from flags, and number formatting.

use crate::args::{opt, repeated, CliError, Opt, Parsed};
use nxt_backtest::{parse_bars, parse_signals, RunConfig, Signal, Strategy, StrategyKind};
use nxt_sim::{FillPolicy, Fixed, SimBar, SimConfig, Slippage};

/// Reads a whole text file.
pub fn read_file(path: &str) -> Result<String, CliError> {
    std::fs::read_to_string(path).map_err(|e| CliError::fail(format!("cannot read {path}: {e}")))
}

/// Writes a whole text file.
pub fn write_file(path: &str, text: &str) -> Result<(), CliError> {
    std::fs::write(path, text).map_err(|e| CliError::fail(format!("cannot write {path}: {e}")))
}

/// Reads a bars CSV (`time_ms,open,high,low,close,volume`).
pub fn load_bars(path: &str) -> Result<Vec<SimBar>, CliError> {
    let bars = parse_bars(&read_file(path)?).map_err(|e| CliError::fail(format!("{path}: {e}")))?;
    if bars.is_empty() {
        return Err(CliError::fail(format!("{path}: no bars")));
    }
    Ok(bars)
}

pub fn fixed(name: &str, text: &str) -> Result<Fixed, CliError> {
    Fixed::parse(text).ok_or_else(|| {
        CliError::usage(format!(
            "--{name}: not a decimal with at most 8 places: {text:?}"
        ))
    })
}

pub fn float(name: &str, text: &str) -> Result<f64, CliError> {
    match text.trim().parse::<f64>() {
        Ok(v) if v.is_finite() => Ok(v),
        _ => Err(CliError::usage(format!("{name}: not a number: {text:?}"))),
    }
}

pub fn count(name: &str, text: &str) -> Result<usize, CliError> {
    text.trim()
        .parse::<usize>()
        .ok()
        .filter(|&n| n >= 1)
        .ok_or_else(|| {
            CliError::usage(format!(
                "--{name}: need a whole number of at least 1: {text:?}"
            ))
        })
}

/// The options that choose the strategy and the broker, shared by `backtest`, `sweep` and
/// `compare`.
pub fn run_opts() -> Vec<Opt> {
    vec![
        opt("bars", "CSV", "Bars file: time_ms,open,high,low,close,volume"),
        opt(
            "strategy",
            "NAME",
            "sma-cross, rsi-reversion, donchian or signals",
        ),
        repeated("param", "NAME=VALUE", "Set a strategy parameter"),
        opt(
            "signals",
            "CSV",
            "Signals file for the signals strategy",
        ),
        opt(
            "policy",
            "PRESET",
            "Fill policy: conservative (default), optimistic, path, next-open, signal-close, strict-trade-through",
        ),
        opt("balance", "AMOUNT", "Starting balance (default 10000)"),
        opt("leverage", "X", "Leverage, at least 1 (default 1)"),
        opt(
            "maintenance",
            "RATE",
            "Maintenance margin rate; leveraged positions liquidate near it (default 0)",
        ),
        opt(
            "fee",
            "RATE",
            "Taker fee as a fraction of the trade value (default 0.0004)",
        ),
        opt(
            "maker-fee",
            "RATE",
            "Maker fee rate (default: the same as --fee)",
        ),
        opt(
            "spread",
            "PRICE",
            "Full bid-ask spread in price units (default 0)",
        ),
        opt(
            "slippage",
            "SPEC",
            "none, ticks:N, or atr:MULT:LEN for a multiple of the ATR (default none)",
        ),
        opt("tick-size", "PRICE", "Price grid (default 0: no grid)"),
        opt("qty-step", "QTY", "Quantity grid (default 0: no grid)"),
        opt(
            "close-at-end",
            "",
            "Close an open position at the last close",
        ),
    ]
}

/// The strategies the command line knows: those of `nxt_backtest`.
pub type Kind = StrategyKind;

/// The strategy named `name`.
fn parse_kind(name: &str) -> Result<Kind, CliError> {
    Kind::parse(name).map_err(CliError::usage)
}

/// The chosen strategy with its parameters (defaults filled in) and signals.
pub struct StrategyDef {
    pub kind: Kind,
    pub params: Vec<(String, f64)>,
    pub signals: Vec<Signal>,
}

impl StrategyDef {
    /// Reads `--strategy`, `--param` and `--signals`.
    pub fn from_args(p: &Parsed) -> Result<StrategyDef, CliError> {
        let kind = parse_kind(p.need("strategy")?)?;
        let mut params: Vec<(String, f64)> = kind
            .defaults()
            .iter()
            .map(|(n, v)| ((*n).to_string(), *v))
            .collect();
        for text in p.all("param") {
            let (name, value) = text.split_once('=').ok_or_else(|| {
                CliError::usage(format!("--param needs name=value, got {text:?}"))
            })?;
            let slot = params
                .iter_mut()
                .find(|(n, _)| n == name)
                .ok_or_else(|| CliError::usage(kind.unknown_param(name)))?;
            slot.1 = float(name, value)?;
        }
        let signals = if kind == Kind::Signals {
            let path = p
                .get("signals")
                .ok_or_else(|| CliError::usage("the signals strategy needs --signals <csv>"))?;
            parse_signals(&read_file(path)?).map_err(|e| CliError::fail(format!("{path}: {e}")))?
        } else {
            if p.get("signals").is_some() {
                return Err(CliError::usage(
                    "--signals only goes with --strategy signals",
                ));
            }
            Vec::new()
        };
        let def = StrategyDef {
            kind,
            params,
            signals,
        };
        // Fail early on bad values.
        def.build(&[])?;
        Ok(def)
    }

    /// Builds the strategy; `over` replaces parameter values by name (for sweeps).
    pub fn build(&self, over: &[(String, f64)]) -> Result<Box<dyn Strategy>, CliError> {
        let value = |name: &str| -> f64 {
            over.iter()
                .rev()
                .find(|(n, _)| n == name)
                .or_else(|| self.params.iter().find(|(n, _)| n == name))
                .map_or(f64::NAN, |(_, v)| *v)
        };
        match self.kind.build(&value, &self.signals) {
            Ok(strategy) => Ok(strategy),
            Err(message) => Err(CliError::usage(message)),
        }
    }
}

/// Builds the run settings from the shared options.
pub fn run_config(p: &Parsed) -> Result<RunConfig, CliError> {
    let balance = fixed("balance", p.get("balance").unwrap_or("10000"))?;
    let mut sim = SimConfig::new(balance);
    sim.leverage = fixed("leverage", p.get("leverage").unwrap_or("1"))?;
    if let Some(name) = p.get("policy") {
        sim.policy = FillPolicy::preset(name).ok_or_else(|| {
            CliError::usage(format!(
                "unknown policy {name:?}; use conservative, optimistic, path, next-open, signal-close or strict-trade-through"
            ))
        })?;
    }
    let taker = fixed("fee", p.get("fee").unwrap_or("0.0004"))?;
    sim.costs.taker_fee_rate = taker;
    sim.costs.maker_fee_rate = match p.get("maker-fee") {
        Some(t) => fixed("maker-fee", t)?,
        None => taker,
    };
    if let Some(t) = p.get("spread") {
        sim.costs.spread = fixed("spread", t)?;
    }
    if let Some(t) = p.get("tick-size") {
        sim.instrument.tick_size = fixed("tick-size", t)?;
    }
    if let Some(t) = p.get("qty-step") {
        sim.instrument.qty_step = fixed("qty-step", t)?;
    }
    if let Some(t) = p.get("slippage") {
        sim.costs.slippage = slippage(t)?;
    }
    if let Some(t) = p.get("maintenance") {
        sim.maintenance_rate = fixed("maintenance", t)?;
    }
    let mut cfg = RunConfig::new(sim);
    cfg.close_at_end = p.flag("close-at-end");
    Ok(cfg)
}

fn slippage(text: &str) -> Result<Slippage, CliError> {
    let bad = || {
        CliError::usage(format!(
            "--slippage: use none, ticks:N or atr:MULT:LEN, got {text:?}"
        ))
    };
    let parts: Vec<&str> = text.split(':').collect();
    match parts.as_slice() {
        ["none"] => Ok(Slippage::None),
        ["ticks", n] => Ok(Slippage::Ticks(n.parse().map_err(|_| bad())?)),
        ["atr", mult, len] => Ok(Slippage::Atr {
            mult: Fixed::parse(mult).ok_or_else(bad)?,
            length: len.parse().map_err(|_| bad())?,
        }),
        _ => Err(bad()),
    }
}

/// `1234.5678` with two places, or `n/a`.
pub fn f2(v: Option<f64>) -> String {
    match v {
        Some(x) if x.is_finite() => format!("{x:.2}"),
        _ => "n/a".to_string(),
    }
}

/// A time in milliseconds since the epoch as `YYYY-MM-DD HH:MM` (UTC).
pub fn iso(ms: i64) -> String {
    let days = ms.div_euclid(86_400_000);
    let secs = ms.rem_euclid(86_400_000) / 1000;
    // Civil date from a day count (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!(
        "{y:04}-{m:02}-{d:02} {:02}:{:02}",
        secs / 3600,
        secs % 3600 / 60
    )
}

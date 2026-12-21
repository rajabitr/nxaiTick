//! The `nxt` command line.

/// Writes to standard output. When the reader has gone, as `nxt detect | head` does once
/// it has its lines, the command ends quietly with exit code 0 instead of panicking.
macro_rules! out {
    ($($arg:tt)*) => {{
        use std::io::Write as _;
        if let Err(error) = write!(std::io::stdout().lock(), $($arg)*) {
            $crate::stdout_failed(error);
        }
    }};
}

/// [`out!`] with a line break.
macro_rules! outln {
    ($($arg:tt)*) => {{
        use std::io::Write as _;
        if let Err(error) = writeln!(std::io::stdout().lock(), $($arg)*) {
            $crate::stdout_failed(error);
        }
    }};
}

/// Ends the command after a write to standard output failed: quietly when the reader
/// closed the pipe, with an error otherwise.
fn stdout_failed(error: std::io::Error) -> ! {
    if error.kind() == std::io::ErrorKind::BrokenPipe {
        std::process::exit(0);
    }
    eprintln!("nxt: cannot write the output: {error}");
    std::process::exit(3);
}

mod args;
mod backtest;
mod common;
mod detect;
mod indicator;
mod sweep;

use args::CliError;
use std::process::ExitCode;

const TOP_HELP: &str = "nxt: backtests, sweeps, indicators and pattern detection on CSV bars

Usage: nxt <command> [options]

Commands:
  backtest    Run one strategy over bars and print a summary; write JSON and HTML reports
  sweep       Run a strategy over a grid of parameters and rank the results
  compare     Run recorded signals and compare the trades with expected trades
  indicator   Compute an indicator over bars
  detect      Find trend lines, channels, compressions, swings and levels
  help        Show this text, or the help of one command: nxt help <command>

Options:
  --help      Show this text (also works after a command)
  --version   Show the version

Bars files are CSV with the header time_ms,open,high,low,close,volume.
Exit codes: 0 done, 1 compare found differences, 2 wrong command line, 3 the work failed
(unreadable file, bad data, a refused run).
";

fn dispatch(args: &[String]) -> Result<u8, CliError> {
    let Some(cmd) = args.first() else {
        return Err(CliError::usage(
            "no command given (try 'nxt help' for the list of commands)",
        ));
    };
    let rest = &args[1..];
    match cmd.as_str() {
        "-V" | "--version" | "version" => {
            outln!("nxt {}", env!("CARGO_PKG_VERSION"));
            Ok(0)
        }
        "-h" | "--help" => {
            out!("{TOP_HELP}");
            Ok(0)
        }
        "help" => match rest.first().map(String::as_str) {
            None => {
                out!("{TOP_HELP}");
                Ok(0)
            }
            Some(name) => {
                let help = [name.to_string(), "--help".to_string()];
                if matches!(
                    name,
                    "backtest" | "sweep" | "compare" | "indicator" | "detect"
                ) {
                    dispatch(&help)
                } else {
                    Err(CliError::usage(format!(
                        "no command named {name:?} (try 'nxt help')"
                    )))
                }
            }
        },
        "backtest" => backtest::backtest(rest),
        "compare" => backtest::compare(rest),
        "sweep" => sweep::run_sweep(rest),
        "indicator" => indicator::indicator(rest),
        "detect" => detect::detect_cmd(rest),
        other => Err(CliError::usage(format!(
            "unknown command {other:?} (try 'nxt help')"
        ))),
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match dispatch(&args) {
        Ok(code) => ExitCode::from(code),
        Err(e) => {
            eprintln!("nxt: {e}");
            ExitCode::from(e.code())
        }
    }
}

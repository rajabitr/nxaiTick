//! End-to-end tests: run the built `nxt` binary on the fixture CSVs.

use nxt_backtest::{fnv1a64, parse_bars, run, to_json, RunConfig, SmaCross};
use nxt_sim::{Costs, Fixed, SimConfig, Slippage};
use std::path::PathBuf;
use std::process::{Command, Output};

fn fixture(name: &str) -> String {
    let root = env!("CARGO_MANIFEST_DIR");
    let dir = if name.starts_with("btcusdt_") {
        "nxt-patterns"
    } else {
        "nxt-backtest"
    };
    format!("{root}/../{dir}/tests/fixtures/{name}")
}

fn tmp(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name)
}

fn nxt(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_nxt"))
        .args(args)
        .output()
        .expect("run nxt")
}

fn out(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn err(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

fn code(o: &Output) -> i32 {
    o.status.code().expect("exit code")
}

/// Checks a failure: the exit code, and one line on stderr that starts with `nxt:` and
/// contains `needle`.
fn fails(o: &Output, want: i32, needle: &str) {
    assert_eq!(code(o), want, "stderr: {}", err(o));
    let e = err(o);
    assert_eq!(e.lines().count(), 1, "one line expected: {e:?}");
    assert!(e.starts_with("nxt: "), "{e:?}");
    assert!(e.contains(needle), "{e:?} lacks {needle:?}");
    assert!(out(o).is_empty(), "stdout: {}", out(o));
}

/// The pinned reference run of `crates/nxt-backtest/tests/backtest.rs`, as flags.
fn reference_args(json: &str) -> Vec<String> {
    let bars = fixture("btcusdt-1h.csv");
    [
        "backtest",
        "--bars",
        &bars,
        "--strategy",
        "sma-cross",
        "--param",
        "fast=10",
        "--param",
        "slow=30",
        "--param",
        "qty=0.5",
        "--balance",
        "100000",
        "--fee",
        "0.0004",
        "--maker-fee",
        "0.0002",
        "--spread",
        "0.01",
        "--slippage",
        "atr:0.05:14",
        "--tick-size",
        "0.01",
        "--qty-step",
        "0.00001",
        "--close-at-end",
        "--json",
        json,
    ]
    .iter()
    .map(ToString::to_string)
    .collect()
}

fn run_ref(json: &str) -> Output {
    let args = reference_args(json);
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    nxt(&refs)
}

#[test]
fn version_and_help() {
    let v = nxt(&["--version"]);
    assert_eq!(code(&v), 0);
    assert_eq!(out(&v), format!("nxt {}\n", env!("CARGO_PKG_VERSION")));
    for args in [&["help"][..], &["--help"], &[]] {
        let o = nxt(args);
        if args.is_empty() {
            fails(&o, 2, "no command");
        } else {
            assert_eq!(code(&o), 0);
            let text = out(&o);
            for c in ["backtest", "sweep", "compare", "indicator", "detect"] {
                assert!(text.contains(c), "{c} missing from help");
            }
        }
    }
    for c in ["backtest", "sweep", "compare", "indicator", "detect"] {
        let a = nxt(&[c, "--help"]);
        let b = nxt(&["help", c]);
        assert_eq!(code(&a), 0);
        assert_eq!(out(&a), out(&b));
        assert!(out(&a).contains(&format!("Usage: nxt {c}")));
        assert!(out(&a).contains("--bars"));
        assert!(out(&a).contains("Examples:"));
    }
    fails(&nxt(&["help", "nope"]), 2, "no command named");
}

#[test]
fn reference_run_matches_the_library_bytes_and_hash() {
    let path = tmp("reference.json");
    let o = run_ref(path.to_str().unwrap());
    assert_eq!(code(&o), 0, "{}", err(&o));
    let text = out(&o);
    assert!(
        text.contains("sma_cross (fast=10 slow=30 qty=0.5)"),
        "{text}"
    );
    assert!(text.contains("999 bars"), "{text}");
    assert!(text.contains("trades        33 "), "{text}");
    let written = std::fs::read_to_string(&path).unwrap();
    // The hash pinned in crates/nxt-backtest/tests/backtest.rs.
    assert_eq!(fnv1a64(written.as_bytes()), 0x661e_76d1_b8a8_80c4);
    // And the same bytes the library writes.
    let bars = parse_bars(&std::fs::read_to_string(fixture("btcusdt-1h.csv")).unwrap()).unwrap();
    let fx = |s: &str| Fixed::parse(s).unwrap();
    let mut sim = SimConfig::new(fx("100000"));
    sim.costs = Costs {
        maker_fee_rate: fx("0.0002"),
        taker_fee_rate: fx("0.0004"),
        fixed_fee: Fixed::ZERO,
        spread: fx("0.01"),
        slippage: Slippage::Atr {
            mult: fx("0.05"),
            length: 14,
        },
    };
    sim.instrument.tick_size = fx("0.01");
    sim.instrument.qty_step = fx("0.00001");
    let mut cfg = RunConfig::new(sim);
    cfg.close_at_end = true;
    let lib = to_json(&run(&bars, &mut SmaCross::new(10, 30, fx("0.5")), &cfg).unwrap());
    assert_eq!(written, lib);
}

#[test]
fn backtest_writes_html_and_runs_every_strategy() {
    let bars = fixture("btcusdt-1h.csv");
    let html = tmp("report.html");
    let o = nxt(&[
        "backtest",
        "--bars",
        &bars,
        "--strategy",
        "donchian",
        "--param",
        "entry=20",
        "--param",
        "exit=10",
        "--policy",
        "next-open",
        "--html",
        html.to_str().unwrap(),
    ]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert!(out(&o).contains("donchian_breakout"));
    assert!(out(&o).contains("policy        next-open"));
    let page = std::fs::read_to_string(&html).unwrap();
    assert!(
        page.contains("<html") || page.contains("<!DOCTYPE"),
        "not HTML"
    );

    let o = nxt(&[
        "backtest",
        "--bars",
        &bars,
        "--strategy",
        "rsi-reversion",
        "--param",
        "length=14",
        "--close-at-end",
        "--leverage",
        "3",
    ]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert!(out(&o).contains("rsi_reversion"));
}

#[test]
fn backtest_with_signals() {
    let o = nxt(&[
        "backtest",
        "--bars",
        &fixture("hand-bars.csv"),
        "--strategy",
        "signals",
        "--signals",
        &fixture("hand-signals.csv"),
        "--policy",
        "next-open",
        "--balance",
        "1000",
        "--fee",
        "0",
    ]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert!(out(&o).contains("trades        3 "), "{}", out(&o));
}

/// Signals the replay cannot act on are counted on stderr, grouped by reason; stdout stays
/// the report alone, and a run that skips nothing prints nothing extra.
#[test]
fn skipped_signals_are_reported_on_stderr() {
    let path = tmp("skipped-signals.csv");
    std::fs::write(
        &path,
        "time_ms,side,entry,entry_price,stop,target,qty,max_bars,expiry_bars\n\
         3600000,buy,market,,98,104,1,,\n\
         3600001,buy,market,,98,104,1,,\n\
         7200000,sell,market,,103,97,1,,\n\
         360000000,buy,market,,98,104,1,,\n\
         720000000,buy,market,,98,104,1,,\n",
    )
    .unwrap();
    let run = |signals: &str, cmd: &str| {
        nxt(&[
            cmd,
            "--bars",
            &fixture("hand-bars.csv"),
            "--strategy",
            "signals",
            "--signals",
            signals,
            "--policy",
            "next-open",
            "--balance",
            "1000",
            "--fee",
            "0",
        ])
    };
    let o = run(path.to_str().unwrap(), "backtest");
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert_eq!(
        err(&o),
        "nxt: 4 of 5 signals skipped: 1 at a time with no bar, 1 while a trade or entry order was open, 2 after the last bar\n"
    );
    assert!(out(&o).starts_with("strategy      signals (signals=5)\n"));
    assert!(!out(&o).contains("skipped"), "{}", out(&o));

    let o = run(&fixture("hand-signals.csv"), "backtest");
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert!(err(&o).is_empty(), "{}", err(&o));
}

#[test]
fn compare_equal_and_different() {
    let base = |expected: &str| {
        nxt(&[
            "compare",
            "--bars",
            &fixture("hand-bars.csv"),
            "--strategy",
            "signals",
            "--signals",
            &fixture("hand-signals.csv"),
            "--expected",
            expected,
            "--policy",
            "next-open",
            "--balance",
            "1000",
            "--fee",
            "0",
        ])
    };
    let o = base(&fixture("hand-expected-trades.csv"));
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
    assert!(out(&o).starts_with("equal: 3 trades match"), "{}", out(&o));

    let text = std::fs::read_to_string(fixture("hand-expected-trades.csv")).unwrap();
    let bad = tmp("expected-bad.csv");
    std::fs::write(
        &bad,
        text.replacen(",104,take_profit", ",105,take_profit", 1),
    )
    .unwrap();
    let o = base(bad.to_str().unwrap());
    assert_eq!(code(&o), 1);
    let text = out(&o);
    assert!(text.contains("different"), "{text}");
    assert!(text.contains("trade 1: exit_price: 104 != 105"), "{text}");
    assert!(err(&o).is_empty());

    // A missing trade is a difference too.
    let short = tmp("expected-short.csv");
    let all = std::fs::read_to_string(fixture("hand-expected-trades.csv")).unwrap();
    let two: String = all.lines().take(2).map(|l| format!("{l}\n")).collect();
    std::fs::write(&short, two).unwrap();
    let o = base(short.to_str().unwrap());
    assert_eq!(code(&o), 1);
    assert!(out(&o).contains("count:"), "{}", out(&o));
}

#[test]
fn sweep_ranks_and_writes_json() {
    let bars = fixture("btcusdt-1h.csv");
    let json = tmp("sweep.json");
    let args = |workers: &str, json: &str, sort: &str| {
        nxt(&[
            "sweep",
            "--bars",
            &bars,
            "--strategy",
            "sma-cross",
            "--grid",
            "fast=5:15:5",
            "--grid",
            "slow=30,50",
            "--param",
            "qty=0.5",
            "--balance",
            "100000",
            "--workers",
            workers,
            "--sort",
            sort,
            "--top",
            "3",
            "--json",
            json,
        ])
    };
    let o = args("1", json.to_str().unwrap(), "net");
    assert_eq!(code(&o), 0, "{}", err(&o));
    let text = out(&o);
    assert!(text.starts_with("6 points, sorted by net profit"), "{text}");
    // Header line, column line, then three ranked rows.
    let rows: Vec<&str> = text
        .lines()
        .skip(2)
        .filter(|l| !l.starts_with("wrote"))
        .collect();
    assert_eq!(rows.len(), 3, "{text}");
    assert!(rows[0].trim_start().starts_with("1 "), "{text}");
    let written = std::fs::read_to_string(&json).unwrap();
    assert!(written.starts_with("{\"format\":\"nxaitick-sweep/1\""));
    assert_eq!(written.matches("\"index\":").count(), 6);

    // The result does not depend on the number of workers.
    let json3 = tmp("sweep3.json");
    let o3 = args("3", json3.to_str().unwrap(), "net");
    assert_eq!(code(&o3), 0);
    assert_eq!(std::fs::read_to_string(&json3).unwrap(), written);
    assert_eq!(
        out(&o3).lines().take(5).collect::<Vec<_>>(),
        text.lines().take(5).collect::<Vec<_>>()
    );

    for sort in ["sharpe", "pf", "dd"] {
        let o = args("2", json3.to_str().unwrap(), sort);
        assert_eq!(code(&o), 0, "{sort}: {}", err(&o));
        assert!(out(&o).contains("sorted by"), "{}", out(&o));
    }
}

#[test]
fn indicator_prints_and_writes_csv() {
    let bars = fixture("btcusdt-1h.csv");
    let csv = tmp("rsi.csv");
    let o = nxt(&[
        "indicator",
        "--bars",
        &bars,
        "--name",
        "rsi",
        "--param",
        "length=14",
        "--csv",
        csv.to_str().unwrap(),
    ]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    let text = std::fs::read_to_string(&csv).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 1000);
    assert_eq!(lines[0], "time_ms,rsi");
    // Undefined while warming up, a value in 0..=100 after.
    assert!(lines[1].ends_with(','), "{}", lines[1]);
    let last: f64 = lines[999].split(',').nth(1).unwrap().parse().unwrap();
    assert!((0.0..=100.0).contains(&last));

    let o = nxt(&[
        "indicator",
        "--bars",
        &bars,
        "--name",
        "macd",
        "--rows",
        "4",
    ]);
    assert_eq!(code(&o), 0);
    let text = out(&o);
    assert_eq!(text.lines().count(), 5, "{text}");
    assert!(text.starts_with("time_ms,macd"), "{text}");

    // Default parameters, and an indicator with several outputs.
    let o = nxt(&["indicator", "--bars", &bars, "--name", "bb"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    assert!(out(&o).lines().next().unwrap().matches(',').count() >= 2);
}

#[test]
fn detect_prints_and_writes_json() {
    let bars = fixture("btcusdt_1d.csv");
    let json = tmp("found.json");
    let o = nxt(&["detect", "--bars", &bars, "--json", json.to_str().unwrap()]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    let text = out(&o);
    assert!(text.contains("candidates in"), "{text}");
    let written = std::fs::read_to_string(&json).unwrap();
    assert!(written.starts_with("{\"format\":\"nxaitick-detect/1\",\"candidates\":["));
    assert!(written.trim_end().ends_with("]}"));

    let only = tmp("levels.json");
    let o = nxt(&[
        "detect",
        "--bars",
        &fixture("btcusdt_1h.csv"),
        "--kinds",
        "level,swing",
        "--sensitivity",
        "0.8",
        "--json",
        only.to_str().unwrap(),
    ]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    let written = std::fs::read_to_string(&only).unwrap();
    assert!(!written.contains("\"kind\":\"trend_line\""));
    assert!(!written.contains("\"kind\":\"channel\""));
    assert!(!written.contains("\"kind\":\"compression\""));
}

#[test]
fn usage_errors_exit_2_with_one_line() {
    let bars = fixture("btcusdt-1h.csv");
    fails(&nxt(&["frobnicate"]), 2, "unknown command");
    fails(&nxt(&["backtest"]), 2, "missing --bars");
    fails(
        &nxt(&["backtest", "--bars", &bars]),
        2,
        "missing --strategy",
    );
    fails(
        &nxt(&["backtest", "--bars", &bars, "--strategy", "magic"]),
        2,
        "unknown strategy",
    );
    fails(
        &nxt(&[
            "backtest",
            "--bars",
            &bars,
            "--strategy",
            "sma-cross",
            "--wat",
            "1",
        ]),
        2,
        "unknown option --wat",
    );
    fails(
        &nxt(&[
            "backtest",
            "--bars",
            &bars,
            "--strategy",
            "sma-cross",
            "--param",
            "fast",
        ]),
        2,
        "name=value",
    );
    fails(
        &nxt(&[
            "backtest",
            "--bars",
            &bars,
            "--strategy",
            "sma-cross",
            "--param",
            "speed=3",
        ]),
        2,
        "unknown parameter",
    );
    fails(
        &nxt(&[
            "backtest",
            "--bars",
            &bars,
            "--strategy",
            "sma-cross",
            "--param",
            "fast=50",
        ]),
        2,
        "must be below slow",
    );
    fails(
        &nxt(&[
            "backtest",
            "--bars",
            &bars,
            "--strategy",
            "sma-cross",
            "--fee",
        ]),
        2,
        "needs a value",
    );
    fails(
        &nxt(&[
            "backtest",
            "--bars",
            &bars,
            "--strategy",
            "sma-cross",
            "--fee",
            "x",
        ]),
        2,
        "--fee",
    );
    fails(
        &nxt(&[
            "backtest",
            "--bars",
            &bars,
            "--strategy",
            "sma-cross",
            "--policy",
            "x",
        ]),
        2,
        "unknown policy",
    );
    fails(
        &nxt(&[
            "backtest",
            "--bars",
            &bars,
            "--strategy",
            "sma-cross",
            "--slippage",
            "ticks",
        ]),
        2,
        "--slippage",
    );
    fails(
        &nxt(&[
            "backtest",
            "--bars",
            &bars,
            "--strategy",
            "sma-cross",
            "--close-at-end=1",
        ]),
        2,
        "takes no value",
    );
    fails(
        &nxt(&[
            "backtest",
            "--bars",
            &bars,
            "--bars",
            &bars,
            "--strategy",
            "sma-cross",
        ]),
        2,
        "given twice",
    );
    fails(
        &nxt(&["backtest", "--bars", &bars, "--strategy", "signals"]),
        2,
        "--signals",
    );
    fails(&nxt(&["backtest", "stray"]), 2, "unexpected argument");
    fails(
        &nxt(&["sweep", "--bars", &bars, "--strategy", "sma-cross"]),
        2,
        "--grid",
    );
    fails(
        &nxt(&[
            "sweep",
            "--bars",
            &bars,
            "--strategy",
            "sma-cross",
            "--grid",
            "speed=1,2",
        ]),
        2,
        "no parameter",
    );
    fails(
        &nxt(&[
            "sweep",
            "--bars",
            &bars,
            "--strategy",
            "sma-cross",
            "--grid",
            "fast=9:3:1",
        ]),
        2,
        "step above 0",
    );
    fails(
        &nxt(&[
            "sweep",
            "--bars",
            &bars,
            "--strategy",
            "sma-cross",
            "--grid",
            "fast=5,40",
        ]),
        2,
        "must be below slow",
    );
    fails(
        &nxt(&[
            "sweep",
            "--bars",
            &bars,
            "--strategy",
            "sma-cross",
            "--grid",
            "fast=5",
            "--sort",
            "x",
        ]),
        2,
        "--sort",
    );
    fails(
        &nxt(&[
            "compare",
            "--bars",
            &bars,
            "--strategy",
            "signals",
            "--expected",
            &fixture("hand-expected-trades.csv"),
        ]),
        2,
        "--signals",
    );
    fails(&nxt(&["indicator", "--bars", &bars]), 2, "missing --name");
    fails(
        &nxt(&["indicator", "--bars", &bars, "--name", "nope"]),
        2,
        "unknown indicator",
    );
    fails(
        &nxt(&[
            "indicator",
            "--bars",
            &bars,
            "--name",
            "rsi",
            "--param",
            "size=3",
        ]),
        2,
        "no parameter",
    );
    fails(
        &nxt(&[
            "indicator",
            "--bars",
            &bars,
            "--name",
            "rsi",
            "--param",
            "length=0",
        ]),
        2,
        "",
    );
    fails(
        &nxt(&["detect", "--bars", &bars, "--kinds", "moon"]),
        2,
        "unknown kind",
    );
    fails(
        &nxt(&["detect", "--bars", &bars, "--sensitivity", "2"]),
        2,
        "0 to 1",
    );
}

#[test]
fn bad_inputs_exit_3() {
    let bars = fixture("btcusdt-1h.csv");
    fails(
        &nxt(&[
            "backtest",
            "--bars",
            "/nonexistent/x.csv",
            "--strategy",
            "sma-cross",
        ]),
        3,
        "cannot read /nonexistent/x.csv",
    );
    let bad = tmp("bad-bars.csv");
    std::fs::write(
        &bad,
        "time_ms,open,high,low,close,volume\n1,10,11,9,10,1\n2,10,x,9,10,1\n",
    )
    .unwrap();
    fails(
        &nxt(&[
            "backtest",
            "--bars",
            bad.to_str().unwrap(),
            "--strategy",
            "sma-cross",
        ]),
        3,
        "line 3",
    );
    let empty = tmp("empty-bars.csv");
    std::fs::write(&empty, "time_ms,open,high,low,close,volume\n").unwrap();
    fails(
        &nxt(&["detect", "--bars", empty.to_str().unwrap()]),
        3,
        "no bars",
    );
    let sig = tmp("bad-signals.csv");
    std::fs::write(&sig, "time_ms,side,entry,entry_price,stop,target,qty,max_bars,expiry_bars\n1,hold,market,,,,1,,\n").unwrap();
    fails(
        &nxt(&[
            "backtest",
            "--bars",
            &bars,
            "--strategy",
            "signals",
            "--signals",
            sig.to_str().unwrap(),
        ]),
        3,
        "side must be buy or sell",
    );
    // A broker setting the library refuses.
    fails(
        &nxt(&[
            "backtest",
            "--bars",
            &bars,
            "--strategy",
            "sma-cross",
            "--balance",
            "0",
        ]),
        3,
        "backtest failed",
    );
    fails(
        &nxt(&[
            "backtest",
            "--bars",
            &bars,
            "--strategy",
            "sma-cross",
            "--json",
            "/nonexistent/dir/out.json",
        ]),
        3,
        "cannot write",
    );
}

#[test]
fn a_reader_that_goes_away_ends_the_command_quietly() {
    // As `nxt detect | head` does: the pipe is closed before the command writes.
    for args in [
        vec!["detect", "--bars", "BARS"],
        vec!["indicator", "--bars", "BARS", "--name", "sma"],
        vec!["--help"],
    ] {
        let bars = fixture("btcusdt_1d.csv");
        let args: Vec<&str> = args
            .iter()
            .map(|a| if *a == "BARS" { bars.as_str() } else { a })
            .collect();
        let mut child = Command::new(env!("CARGO_BIN_EXE_nxt"))
            .args(&args)
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        drop(child.stdout.take());
        let o = child.wait_with_output().unwrap();
        let stderr = String::from_utf8_lossy(&o.stderr);
        assert!(!stderr.contains("panicked"), "{args:?}: {stderr}");
        assert_eq!(o.status.code(), Some(0), "{args:?}: {stderr}");
    }
}

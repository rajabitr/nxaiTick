//! The C headers in `include/`: they declare what the specification and the code export,
//! and C programs compiled against them with the system's C compiler link against the
//! native libraries and work. The C conformance runner plays the whole suite.
//!
//! The second test needs `cc` (or the compiler in `CC`). Without one it says so and
//! passes without checking.

use std::path::{Path, PathBuf};
use std::process::Command;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(path: &str) -> String {
    std::fs::read_to_string(root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// A C declaration with its comments removed and its spaces made single.
fn normalized(line: &str) -> String {
    let line = line.split("//").next().unwrap_or("");
    let line = match (line.find("/*"), line.find("*/")) {
        (Some(a), Some(b)) if a < b => format!("{}{}", &line[..a], &line[b + 2..]),
        _ => line.to_string(),
    };
    line.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The function declarations of a header or of a fenced C block: the lines that end in
/// `);`.
fn declarations(text: &str) -> Vec<String> {
    text.lines()
        .map(normalized)
        .filter(|line| line.ends_with(");") && !line.starts_with('#'))
        .collect()
}

/// The first fenced C block after `heading` in a Markdown document.
fn c_block(document: &str, heading: &str) -> String {
    let from = document
        .find(heading)
        .unwrap_or_else(|| panic!("no {heading}"));
    let rest = &document[from..];
    let start = rest.find("```c\n").expect("a C block") + 5;
    let end = rest[start..].find("```").expect("the end of the C block") + start;
    rest[start..end].to_string()
}

/// The names of the functions a crate exports.
fn exported(source: &str) -> Vec<String> {
    source
        .lines()
        .filter_map(|line| line.trim().strip_prefix("pub extern \"C\" fn "))
        .map(|rest| rest.split('(').next().unwrap_or("").to_string())
        .collect()
}

/// The name of a declared function.
fn name_of(declaration: &str) -> String {
    let before = declaration.split('(').next().unwrap_or("");
    before.rsplit([' ', '*']).next().unwrap_or("").to_string()
}

#[test]
fn the_headers_declare_what_the_specification_and_the_code_export() {
    for (header, spec, heading, source) in [
        (
            "include/nxaitick.h",
            "docs/reference/protocol.md",
            "## C ABI",
            "crates/nxt-abi/src/lib.rs",
        ),
        (
            "include/nxaitick_sim.h",
            "docs/reference/sim-protocol.md",
            "```c",
            "crates/nxt-sim-abi/src/lib.rs",
        ),
    ] {
        let declared = declarations(&read(header));
        let specified = declarations(&c_block(&read(spec), heading));
        assert!(!specified.is_empty(), "{spec}");
        assert_eq!(declared, specified, "{header} against {spec}");
        let mut names: Vec<String> = declared.iter().map(|d| name_of(d)).collect();
        let mut exports = exported(&read(source));
        names.sort();
        exports.sort();
        assert_eq!(names, exports, "{header} against {source}");
    }
    // The constants of the chart header.
    let header = read("include/nxaitick.h");
    let define = |name: &str| -> String {
        header
            .lines()
            .find_map(|line| line.strip_prefix(&format!("#define {name} ")))
            .unwrap_or_else(|| panic!("#define {name}"))
            .trim()
            .to_string()
    };
    assert_eq!(
        define("NXT_PROTOCOL_VERSION"),
        format!("{}u", nxt_protocol::PROTOCOL_VERSION)
    );
    assert_eq!(nxt_protocol::MAX_INPUT_LEN, 1 << 24);
    assert_eq!(define("NXT_MAX_INPUT_LEN"), "(1u << 24)");
    use nxt_protocol::Status;
    for (name, status) in [
        ("NXT_STATUS_OK", Status::Ok),
        ("NXT_STATUS_TRUNCATED", Status::Truncated),
        ("NXT_STATUS_UNKNOWN_TAG", Status::UnknownTag),
        ("NXT_STATUS_BAD_PAYLOAD", Status::BadPayload),
        ("NXT_STATUS_BAD_ENGINE", Status::BadEngine),
        ("NXT_STATUS_TOO_LARGE", Status::TooLarge),
    ] {
        assert_eq!(define(name), format!("{}u", status as u32), "{name}");
    }
}

/// The C compiler, or `None` when there is none to run.
fn compiler() -> Option<String> {
    let cc = std::env::var("CC").unwrap_or_else(|_| "cc".to_string());
    let works = Command::new(&cc)
        .arg("--version")
        .output()
        .is_ok_and(|output| output.status.success());
    works.then_some(cc)
}

/// Runs a command and fails the test with its output if it fails.
fn run(command: &mut Command) {
    let output = command
        .output()
        .unwrap_or_else(|e| panic!("{command:?}: {e}"));
    assert!(
        output.status.success(),
        "{command:?} failed:\n{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

/// The system libraries a Rust static library needs on this platform.
fn system_libraries() -> &'static [&'static str] {
    if cfg!(target_os = "macos") {
        &[]
    } else if cfg!(target_os = "linux") {
        &[
            "-lgcc_s",
            "-lutil",
            "-lrt",
            "-lpthread",
            "-lm",
            "-ldl",
            "-lc",
        ]
    } else {
        &[]
    }
}

#[test]
fn c_programs_build_against_the_headers_and_pass_the_suite() {
    let Some(cc) = compiler() else {
        eprintln!(
            "SKIPPED: no C compiler (`cc`, or the one named in CC) could be run, so the \
             headers were not compiled and the native libraries were not linked"
        );
        return;
    };
    if cfg!(windows) {
        eprintln!("SKIPPED: the C build of this test is written for Unix linkers");
        return;
    }
    // The native libraries, built by cargo in a folder of their own (this test's own build
    // folder is locked while the tests run).
    let exe = std::env::current_exe().expect("the test's path");
    let target = exe
        .ancestors()
        .find(|dir| {
            dir.file_name()
                .is_some_and(|name| name == "debug" || name == "release")
        })
        .and_then(Path::parent)
        .expect("the test runs from target/<profile>/...")
        .join("nxt-native");
    run(Command::new(env!("CARGO"))
        .current_dir(root())
        .args([
            "build",
            "--quiet",
            "-p",
            "nxt-abi",
            "-p",
            "nxt-sim-abi",
            "--target-dir",
        ])
        .arg(&target));
    let libs = target.join("debug");
    let out = target.join("c");
    std::fs::create_dir_all(&out).expect("a folder for the programs");
    let include = root().join("include");
    let flags = ["-std=c99", "-Wall", "-Wextra", "-Werror"];

    // The C conformance runner, linked statically, plays every case.
    let runner = out.join("run_case");
    run(Command::new(&cc)
        .args(flags)
        .arg("-I")
        .arg(&include)
        .arg(root().join("conformance/runners/c/run_case.c"))
        .arg(libs.join("libnxt_abi.a"))
        .args(system_libraries())
        .arg("-o")
        .arg(&runner));
    let mut cases: Vec<PathBuf> = std::fs::read_dir(root().join("conformance/cases"))
        .expect("the case files")
        .map(|entry| entry.expect("an entry").path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "nxc"))
        .collect();
    cases.sort();
    assert_eq!(cases.len(), nxt_conformance::cases::cases().len());
    run(Command::new(&runner).args(&cases));

    // The chart header linked against the shared library.
    let chart = out.join("chart_smoke");
    run(Command::new(&cc)
        .args(flags)
        .arg("-I")
        .arg(&include)
        .arg(root().join("include/tests/chart_smoke.c"))
        .arg(format!("-L{}", libs.display()))
        .arg("-lnxt_abi")
        .arg(format!("-Wl,-rpath,{}", libs.display()))
        .arg("-o")
        .arg(&chart));
    run(&mut Command::new(&chart));

    // The simulator header linked against its static library.
    let sim = out.join("sim_smoke");
    run(Command::new(&cc)
        .args(flags)
        .arg("-I")
        .arg(&include)
        .arg(root().join("include/tests/sim_smoke.c"))
        .arg(libs.join("libnxt_sim_abi.a"))
        .args(system_libraries())
        .arg("-o")
        .arg(&sim));
    run(&mut Command::new(&sim));

    // Both headers are also valid C++.
    for header in ["nxaitick.h", "nxaitick_sim.h"] {
        let cxx = if cc == "cc" {
            "c++".to_string()
        } else {
            cc.clone()
        };
        let source = out.join(format!("{header}.cpp"));
        std::fs::write(
            &source,
            format!("#include \"{header}\"\nint main() {{ return 0; }}\n"),
        )
        .expect("a C++ source");
        run(Command::new(&cxx)
            .args([
                "-x",
                "c++",
                "-std=c++17",
                "-Wall",
                "-Werror",
                "-fsyntax-only",
                "-I",
            ])
            .arg(&include)
            .arg(&source));
    }
}

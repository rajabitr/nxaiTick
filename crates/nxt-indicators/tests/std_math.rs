//! The library uses `libm` for every float function whose result could differ between
//! targets. `clippy.toml` forbids the standard methods; this test checks the same thing
//! without clippy, by reading the sources.

use std::fs;
use std::path::Path;

const FORBIDDEN: &[&str] = &[
    "sqrt", "cbrt", "powf", "powi", "exp", "exp2", "exp_m1", "ln", "ln_1p", "log", "log2", "log10",
    "hypot", "mul_add", "sin", "cos", "tan", "atan2",
];

fn sources(dir: &Path, out: &mut Vec<(String, String)>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            sources(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push((
                path.display().to_string(),
                fs::read_to_string(&path).unwrap(),
            ));
        }
    }
}

#[test]
fn library_calls_no_std_float_function() {
    let mut files = Vec::new();
    sources(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut files,
    );
    assert!(files.len() >= 5);
    for (path, text) in files {
        for (n, line) in text.lines().enumerate() {
            let code = line.split("//").next().unwrap();
            for name in FORBIDDEN {
                let method = format!(".{name}(");
                let path_call = format!("f64::{name}(");
                assert!(
                    !code.contains(&method) && !code.contains(&path_call),
                    "{path}:{}: uses std {name}; use libm",
                    n + 1
                );
            }
        }
    }
}

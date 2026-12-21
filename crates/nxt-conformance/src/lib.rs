//! The conformance suite of nxaiTick hosts.
//!
//! A case is a script of commands and the exact bytes the core answers with: the status of
//! each submit, and the display list and events of each render. A host that plays every
//! case through the C ABI (or the WebAssembly exports) and gets the same bytes drives the
//! core as the specification says. The suite lives in `conformance/` at the root of the
//! repository: `index.json` and one binary file for each case. `conformance/README.md`
//! describes the format for a host in any language.
//!
//! - [`format`] reads and writes a case file.
//! - [`cases`] holds the scripts.
//! - [`runner`] records a script from the engine in this process and checks any core
//!   against a recorded case.
//!
//! The suite is recorded by `cargo run -p nxt-conformance -- bless`. The test of this crate
//! checks that the files are what the scripts give now; the test `conformance` of
//! `nxt-abi` plays them through the C ABI.

pub mod cases;
pub mod format;
pub mod runner;

use format::Step;
use std::path::{Path, PathBuf};

/// The folder of the suite in this repository.
pub fn suite_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../conformance")
}

/// A recorded case: its script's description and its steps.
pub struct Recorded {
    pub case: cases::Case,
    pub steps: Vec<Step>,
    /// The case file's bytes.
    pub bytes: Vec<u8>,
}

impl Recorded {
    /// Where the case file is, relative to the suite's folder.
    pub fn file(&self) -> String {
        format!("cases/{}.nxc", self.case.name)
    }
}

/// Records every case on the engine of this process.
pub fn record_all() -> Result<Vec<Recorded>, String> {
    cases::cases()
        .into_iter()
        .map(|case| {
            let mut core = runner::InProcess::new();
            let steps = runner::record(&mut core, &(case.script)())
                .map_err(|error| format!("{}: {error}", case.name))?;
            let bytes = format::encode(&steps);
            Ok(Recorded { case, steps, bytes })
        })
        .collect()
}

/// A JSON string.
fn json_string(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// The text of `index.json` for these recorded cases.
pub fn index_json(recorded: &[Recorded]) -> String {
    let mut out = String::new();
    out.push_str("{\n");
    out.push_str("  \"format\": \"nxaitick-conformance\",\n");
    out.push_str(&format!(
        "  \"format_version\": {},\n",
        format::FORMAT_VERSION
    ));
    out.push_str(&format!(
        "  \"protocol_version\": {},\n",
        nxt_protocol::PROTOCOL_VERSION
    ));
    out.push_str("  \"cases\": [\n");
    for (k, r) in recorded.iter().enumerate() {
        let renders = r
            .steps
            .iter()
            .filter(|step| matches!(step, Step::Render { .. }))
            .count();
        let features: Vec<String> = r.case.features.iter().map(|f| json_string(f)).collect();
        out.push_str("    {\n");
        out.push_str(&format!("      \"name\": {},\n", json_string(r.case.name)));
        out.push_str(&format!(
            "      \"family\": {},\n",
            json_string(r.case.family)
        ));
        out.push_str(&format!(
            "      \"description\": {},\n",
            json_string(r.case.description)
        ));
        out.push_str(&format!("      \"file\": {},\n", json_string(&r.file())));
        out.push_str(&format!("      \"features\": [{}],\n", features.join(", ")));
        out.push_str(&format!("      \"steps\": {},\n", r.steps.len()));
        out.push_str(&format!("      \"renders\": {renders},\n"));
        out.push_str(&format!("      \"bytes\": {},\n", r.bytes.len()));
        out.push_str(&format!(
            "      \"fnv1a64\": \"{:016x}\"\n",
            format::fnv1a64(&r.bytes)
        ));
        out.push_str(if k + 1 == recorded.len() {
            "    }\n"
        } else {
            "    },\n"
        });
    }
    out.push_str("  ]\n}\n");
    out
}

/// Writes the suite into `dir`: `index.json` and `cases/*.nxc`. Case files of cases that
/// no longer exist are removed.
pub fn write_suite(dir: &Path, recorded: &[Recorded]) -> std::io::Result<()> {
    let cases_dir = dir.join("cases");
    std::fs::create_dir_all(&cases_dir)?;
    for entry in std::fs::read_dir(&cases_dir)? {
        let path = entry?.path();
        if path.extension().is_some_and(|ext| ext == "nxc") {
            std::fs::remove_file(path)?;
        }
    }
    for r in recorded {
        std::fs::write(dir.join(r.file()), &r.bytes)?;
    }
    std::fs::write(dir.join("index.json"), index_json(recorded))
}

/// Plays every case file of the suite in `dir` on a core made by `new_core`, skipping cases
/// that need a feature `has_feature` says the core lacks. Returns the names of the cases
/// played, or the first mismatch.
pub fn check_suite(
    dir: &Path,
    new_core: &mut dyn FnMut() -> Box<dyn runner::Core>,
    has_feature: &dyn Fn(&str) -> bool,
) -> Result<Vec<&'static str>, String> {
    let mut played = Vec::new();
    for case in cases::cases() {
        if !case.features.iter().all(|feature| has_feature(feature)) {
            continue;
        }
        let path = dir.join(format!("cases/{}.nxc", case.name));
        let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let steps = format::decode(&bytes).map_err(|e| format!("{}: {e}", case.name))?;
        let mut core = new_core();
        runner::check(core.as_mut(), &steps).map_err(|e| format!("{}: {e}", case.name))?;
        played.push(case.name);
    }
    Ok(played)
}

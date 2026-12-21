//! `nxt-conformance bless [folder]` records the suite from the engine of this build and
//! writes it (by default to `conformance/` of the repository).
//! `nxt-conformance check [folder]` plays the suite on the engine of this build and exits
//! with status 1 at the first mismatch.

use nxt_conformance::{check_suite, record_all, runner, suite_dir, write_suite};
use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    let command = args.next().unwrap_or_default();
    let dir = args.next().map_or_else(suite_dir, PathBuf::from);
    match command.as_str() {
        "bless" => match record_all() {
            Ok(recorded) => match write_suite(&dir, &recorded) {
                Ok(()) => {
                    let bytes: usize = recorded.iter().map(|r| r.bytes.len()).sum();
                    println!(
                        "wrote {} cases, {bytes} bytes, to {}",
                        recorded.len(),
                        dir.display()
                    );
                    ExitCode::SUCCESS
                }
                Err(error) => {
                    eprintln!("{}: {error}", dir.display());
                    ExitCode::FAILURE
                }
            },
            Err(error) => {
                eprintln!("recording failed: {error}");
                ExitCode::FAILURE
            }
        },
        "check" => {
            let mut new_core = || Box::new(runner::InProcess::new()) as Box<dyn runner::Core>;
            match check_suite(&dir, &mut new_core, &|_| true) {
                Ok(played) => {
                    println!("{} cases passed", played.len());
                    ExitCode::SUCCESS
                }
                Err(error) => {
                    eprintln!("MISMATCH {error}");
                    ExitCode::FAILURE
                }
            }
        }
        _ => {
            eprintln!("usage: nxt-conformance bless|check [folder]");
            ExitCode::from(2)
        }
    }
}

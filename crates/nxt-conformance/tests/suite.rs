//! The committed suite is what the scripts give on this build, it passes on the engine of
//! this process, and it covers every command and the events a host must handle.

use nxt_conformance::format::Step;
use nxt_conformance::{check_suite, index_json, record_all, runner, suite_dir};
use std::collections::BTreeSet;

/// The tags of the messages in a buffer of commands, events or draw operations.
fn tags(bytes: &[u8]) -> Vec<u16> {
    let mut out = Vec::new();
    let mut at = 0;
    while let Some(header) = bytes.get(at..at + 8) {
        out.push(u16::from_le_bytes([header[0], header[1]]));
        let len = u32::from_le_bytes([header[4], header[5], header[6], header[7]]) as usize;
        at += 8 + len;
    }
    out
}

#[test]
fn the_committed_suite_is_what_the_scripts_record() {
    let recorded = record_all().expect("every script records");
    let dir = suite_dir();
    let index = std::fs::read_to_string(dir.join("index.json"))
        .expect("conformance/index.json; run `cargo run -p nxt-conformance -- bless`");
    assert_eq!(
        index,
        index_json(&recorded),
        "conformance/index.json is out of date: run `cargo run -p nxt-conformance -- bless` \
         and read the difference before committing it"
    );
    for r in &recorded {
        let bytes = std::fs::read(dir.join(r.file())).expect("a case file");
        assert!(
            bytes == r.bytes,
            "{} is out of date: run `cargo run -p nxt-conformance -- bless`",
            r.file()
        );
    }
}

#[test]
fn the_suite_passes_on_the_engine_of_this_process() {
    let mut new_core = || Box::new(runner::InProcess::new()) as Box<dyn runner::Core>;
    let played = check_suite(&suite_dir(), &mut new_core, &|_| true).expect("the suite passes");
    assert_eq!(played.len(), nxt_conformance::cases::cases().len());
}

#[test]
fn a_changed_byte_is_a_mismatch() {
    let recorded = record_all().expect("every script records");
    let case = &recorded[0];
    let mut steps = case.steps.clone();
    let Some(Step::Render { display, .. }) = steps
        .iter_mut()
        .find(|step| matches!(step, Step::Render { .. }))
    else {
        panic!("a render");
    };
    let last = display.len() - 1;
    display[last] ^= 1;
    let error = runner::check(&mut runner::InProcess::new(), &steps).expect_err("a mismatch");
    assert!(error.contains("display list"), "{error}");
}

#[test]
fn every_command_tag_is_submitted_and_the_events_a_host_handles_come() {
    let recorded = record_all().expect("every script records");
    let mut commands = BTreeSet::new();
    let mut events = BTreeSet::new();
    let mut draws = BTreeSet::new();
    let mut refused = BTreeSet::new();
    for r in &recorded {
        for step in &r.steps {
            match step {
                Step::Submit {
                    commands: bytes,
                    status,
                } => {
                    assert!(!bytes.is_empty(), "{}: an empty submit", r.case.name);
                    commands.extend(tags(bytes));
                    if *status != 0 {
                        refused.insert(*status);
                    }
                }
                Step::Render {
                    display, events: e, ..
                } => {
                    draws.extend(tags(display));
                    events.extend(tags(e));
                }
            }
        }
    }
    let all_commands: Vec<u16> = (0x0001..=0x001D)
        .chain(0x0020..=0x002C)
        .chain(0x0030..=0x0035)
        .chain(0x0040..=0x0048)
        .chain(0x0050..=0x0055)
        .collect();
    let missing: Vec<String> = all_commands
        .iter()
        .filter(|tag| !commands.contains(tag))
        .map(|tag| format!("{tag:#06x}"))
        .collect();
    assert!(missing.is_empty(), "commands never submitted: {missing:?}");
    let draws_wanted = 0x0101..=0x0109;
    let missing: Vec<String> = draws_wanted
        .filter(|tag| !draws.contains(tag))
        .map(|tag| format!("{tag:#06x}"))
        .collect();
    assert!(
        missing.is_empty(),
        "draw operations never drawn: {missing:?}"
    );
    let events_wanted = [
        0x0201, 0x0202, 0x0203, 0x0204, 0x0206, 0x0207, 0x0210, 0x0211, 0x0212, 0x0213, 0x0214,
        0x0215, 0x0220, 0x0221, 0x0222, 0x0230, 0x0231, 0x0240,
    ];
    let missing: Vec<String> = events_wanted
        .iter()
        .filter(|tag| !events.contains(tag))
        .map(|tag| format!("{tag:#06x}"))
        .collect();
    assert!(missing.is_empty(), "events never sent: {missing:?}");
    assert_eq!(refused, BTreeSet::from([1, 2, 3]), "refusals");
}

#[test]
fn a_damaged_case_file_is_refused() {
    use nxt_conformance::format::{decode, encode};
    let steps = vec![
        Step::Submit {
            commands: vec![1, 2, 3],
            status: 0,
        },
        Step::Render {
            status: 0,
            display: vec![9; 12],
            events: vec![],
        },
    ];
    let bytes = encode(&steps);
    assert_eq!(bytes.len() % 8, 0);
    assert_eq!(decode(&bytes).expect("it reads back"), steps);
    // Padding after the 3 command bytes that is not zero.
    let mut bad = bytes.clone();
    bad[16 + 16 + 3] = 1;
    assert!(decode(&bad).expect_err("padding").contains("padding"));
    // A byte after the last step, a short file, another magic, another version.
    let mut longer = bytes.clone();
    longer.extend_from_slice(&[0; 8]);
    assert!(decode(&longer).is_err());
    assert!(decode(&bytes[..bytes.len() - 8]).is_err());
    let mut magic = bytes.clone();
    magic[0] = b'X';
    assert!(decode(&magic).is_err());
    let mut version = bytes.clone();
    version[8] = 1;
    assert!(decode(&version).is_err());
    // An unknown step kind.
    let mut kind = bytes;
    kind[16] = 7;
    assert!(decode(&kind).is_err());
}

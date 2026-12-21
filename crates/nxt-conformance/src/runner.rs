//! Playing a case: recording it from the engine in this process, and checking a core
//! against it.

use crate::format::Step;
use nxt_protocol::{decode_events, dump_display_list, dump_events, encode_text_metrics, Event};
use nxt_scene::Engine;

/// A chart core as a host drives it: the four things a case asks of it.
pub trait Core {
    /// Writes `commands` into the input buffer, submits them and returns the status.
    fn submit(&mut self, commands: &[u8]) -> u32;
    /// Renders and returns the status.
    fn render(&mut self) -> u32;
    /// The display list of the last render.
    fn display(&mut self) -> Vec<u8>;
    /// The events buffer of the last render.
    fn events(&mut self) -> Vec<u8>;
}

/// The engine of this process, called directly rather than through the C ABI.
pub struct InProcess {
    engine: Engine,
}

impl InProcess {
    pub fn new() -> InProcess {
        InProcess {
            engine: Engine::new(),
        }
    }
}

impl Default for InProcess {
    fn default() -> Self {
        InProcess::new()
    }
}

impl Core for InProcess {
    fn submit(&mut self, commands: &[u8]) -> u32 {
        self.engine.submit(commands) as u32
    }

    fn render(&mut self) -> u32 {
        self.engine.render();
        nxt_protocol::Status::Ok as u32
    }

    fn display(&mut self) -> Vec<u8> {
        self.engine.display_bytes().to_vec()
    }

    fn events(&mut self) -> Vec<u8> {
        self.engine.events_bytes().to_vec()
    }
}

/// The width the suite's font gives a text: 7 pixels for each character at 12 pixels. The
/// answers are recorded in the cases, so a host needs no font to run them.
pub fn text_width(text: &str, size: f32) -> f32 {
    text.chars().count() as f32 * 7.0 * size / 12.0
}

/// What a case asks for, before it is recorded.
#[derive(Debug, Clone)]
pub enum Action {
    /// Submit commands that must be accepted.
    Submit(Vec<u8>),
    /// Submit commands that must be refused with this status.
    Refused(Vec<u8>, u32),
    /// A frame as a host makes it: render; while the events ask for text widths, submit
    /// the answers and render again (three renders at most).
    Frame,
}

/// Plays `actions` on `core` and records every step with what the core did.
pub fn record(core: &mut dyn Core, actions: &[Action]) -> Result<Vec<Step>, String> {
    let mut steps = Vec::new();
    for (index, action) in actions.iter().enumerate() {
        match action {
            Action::Submit(commands) | Action::Refused(commands, _) => {
                let status = core.submit(commands);
                let wanted = match action {
                    Action::Refused(_, status) => *status,
                    _ => 0,
                };
                if status != wanted {
                    return Err(format!(
                        "action {index}: the core returned status {status}, the case wants {wanted}"
                    ));
                }
                steps.push(Step::Submit {
                    commands: commands.clone(),
                    status,
                });
            }
            Action::Frame => {
                for _ in 0..3 {
                    let status = core.render();
                    let (display, events) = (core.display(), core.events());
                    let mut answers = Vec::new();
                    for event in decode_events(&events).map_err(|e| format!("{e:?}"))? {
                        if let Event::MeasureText { font, size, text } = event {
                            encode_text_metrics(
                                &mut answers,
                                font,
                                size,
                                text_width(&text, size),
                                &text,
                            );
                        }
                    }
                    steps.push(Step::Render {
                        status,
                        display,
                        events,
                    });
                    if answers.is_empty() {
                        break;
                    }
                    let status = core.submit(&answers);
                    steps.push(Step::Submit {
                        commands: answers,
                        status,
                    });
                }
            }
        }
    }
    Ok(steps)
}

/// Where two buffers first differ, for a message: the byte offset and, when the buffers
/// decode, the first line of their dumps that differs.
fn difference(what: &str, got: &[u8], want: &[u8], dump: fn(&[u8]) -> String) -> String {
    let offset = got
        .iter()
        .zip(want)
        .position(|(a, b)| a != b)
        .unwrap_or(got.len().min(want.len()));
    let (got_dump, want_dump) = (dump(got), dump(want));
    let line = got_dump
        .lines()
        .zip(want_dump.lines())
        .position(|(a, b)| a != b)
        .unwrap_or(got_dump.lines().count().min(want_dump.lines().count()));
    format!(
        "{what}: {} bytes, the case has {}; first difference at byte {offset}; \
         line {} of the dump:\n  core: {}\n  case: {}",
        got.len(),
        want.len(),
        line + 1,
        got_dump.lines().nth(line).unwrap_or("<end>"),
        want_dump.lines().nth(line).unwrap_or("<end>"),
    )
}

/// Plays a recorded case on `core`. `Err` names the first step where the core does
/// something else.
pub fn check(core: &mut dyn Core, steps: &[Step]) -> Result<(), String> {
    for (index, step) in steps.iter().enumerate() {
        match step {
            Step::Submit { commands, status } => {
                let got = core.submit(commands);
                if got != *status {
                    return Err(format!(
                        "step {index}: submit returned {got}, the case has {status}"
                    ));
                }
            }
            Step::Render {
                status,
                display,
                events,
            } => {
                let got = core.render();
                if got != *status {
                    return Err(format!(
                        "step {index}: render returned {got}, the case has {status}"
                    ));
                }
                let got = core.display();
                if got != *display {
                    return Err(format!(
                        "step {index}: {}",
                        difference("display list", &got, display, dump_display_list)
                    ));
                }
                let got = core.events();
                if got != *events {
                    return Err(format!(
                        "step {index}: {}",
                        difference("events", &got, events, dump_events)
                    ));
                }
            }
        }
    }
    Ok(())
}

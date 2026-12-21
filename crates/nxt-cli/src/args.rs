//! A small argument parser: `--name value`, `--name=value` and bare flags, per command.

use std::fmt;

/// Why a command stopped.
#[derive(Debug)]
pub enum CliError {
    /// The command line is wrong. Exit code 2.
    Usage(String),
    /// The command line is fine but the work failed (unreadable file, bad data, a refused
    /// run). Exit code 3.
    Fail(String),
}

impl CliError {
    pub fn usage(message: impl Into<String>) -> CliError {
        CliError::Usage(message.into())
    }

    pub fn fail(message: impl Into<String>) -> CliError {
        CliError::Fail(message.into())
    }

    pub fn code(&self) -> u8 {
        match self {
            CliError::Usage(_) => 2,
            CliError::Fail(_) => 3,
        }
    }
}

impl fmt::Display for CliError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CliError::Usage(m) | CliError::Fail(m) => f.write_str(m),
        }
    }
}

/// One option of a command.
#[derive(Clone, Copy)]
pub struct Opt {
    /// The name without the leading `--`.
    pub name: &'static str,
    /// The placeholder of its value in help (`"N"`), or `""` for a flag.
    pub value: &'static str,
    /// One line of help.
    pub help: &'static str,
    /// Whether it may be given more than once.
    pub repeat: bool,
}

pub const fn opt(name: &'static str, value: &'static str, help: &'static str) -> Opt {
    Opt {
        name,
        value,
        help,
        repeat: false,
    }
}

pub const fn repeated(name: &'static str, value: &'static str, help: &'static str) -> Opt {
    Opt {
        name,
        value,
        help,
        repeat: true,
    }
}

/// A command and its options.
pub struct Spec {
    pub name: &'static str,
    pub summary: &'static str,
    pub opts: Vec<Opt>,
    pub examples: &'static [&'static str],
}

impl Spec {
    /// The text of `nxt <command> --help`.
    pub fn help(&self) -> String {
        let mut out = format!(
            "nxt {}: {}\n\nUsage: nxt {} [options]\n\nOptions:\n",
            self.name, self.summary, self.name
        );
        let left = |o: &Opt| {
            if o.value.is_empty() {
                format!("--{}", o.name)
            } else {
                format!("--{} <{}>", o.name, o.value)
            }
        };
        let width = self
            .opts
            .iter()
            .map(|o| left(o).len())
            .max()
            .unwrap_or(0)
            .max(8);
        for o in &self.opts {
            let mut help = o.help.to_string();
            if o.repeat {
                help.push_str(" (may be repeated)");
            }
            out.push_str(&format!("  {:<width$}  {}\n", left(o), help));
        }
        out.push_str(&format!("  {:<width$}  Show this text\n", "--help"));
        if !self.examples.is_empty() {
            out.push_str("\nExamples:\n");
            for e in self.examples {
                out.push_str(&format!("  {e}\n"));
            }
        }
        out
    }
}

/// The options found on a command line.
pub struct Parsed {
    pub help: bool,
    vals: Vec<(&'static str, String)>,
}

impl Parsed {
    /// The last value given for `name`.
    pub fn get(&self, name: &str) -> Option<&str> {
        self.vals
            .iter()
            .rev()
            .find(|(n, _)| *n == name)
            .map(|(_, v)| v.as_str())
    }

    /// Every value given for `name`, in order.
    pub fn all(&self, name: &str) -> Vec<&str> {
        self.vals
            .iter()
            .filter(|(n, _)| *n == name)
            .map(|(_, v)| v.as_str())
            .collect()
    }

    /// Whether the flag was given.
    pub fn flag(&self, name: &str) -> bool {
        self.vals.iter().any(|(n, _)| *n == name)
    }

    /// The value of a required option.
    pub fn need(&self, name: &str) -> Result<&str, CliError> {
        self.get(name)
            .ok_or_else(|| CliError::usage(format!("missing --{name}")))
    }
}

/// Reads `args` (everything after the command name) against `spec`.
pub fn parse(spec: &Spec, args: &[String]) -> Result<Parsed, CliError> {
    let usage = |m: String| {
        CliError::Usage(format!(
            "nxt {}: {m} (see 'nxt {} --help')",
            spec.name, spec.name
        ))
    };
    let mut parsed = Parsed {
        help: false,
        vals: Vec::new(),
    };
    let mut i = 0;
    while i < args.len() {
        let arg = &args[i];
        i += 1;
        if arg == "--help" || arg == "-h" {
            parsed.help = true;
            return Ok(parsed);
        }
        let Some(body) = arg.strip_prefix("--") else {
            return Err(usage(format!("unexpected argument {arg:?}")));
        };
        let (name, inline) = match body.split_once('=') {
            Some((n, v)) => (n, Some(v.to_string())),
            None => (body, None),
        };
        let Some(o) = spec.opts.iter().find(|o| o.name == name) else {
            return Err(usage(format!("unknown option --{name}")));
        };
        if !o.repeat && parsed.vals.iter().any(|(n, _)| *n == o.name) {
            return Err(usage(format!("--{name} given twice")));
        }
        if o.value.is_empty() {
            if inline.is_some() {
                return Err(usage(format!("--{name} takes no value")));
            }
            parsed.vals.push((o.name, String::new()));
        } else {
            let value = match inline {
                Some(v) => v,
                None => {
                    let v = args
                        .get(i)
                        .ok_or_else(|| usage(format!("--{name} needs a value")))?;
                    i += 1;
                    v.clone()
                }
            };
            parsed.vals.push((o.name, value));
        }
    }
    Ok(parsed)
}

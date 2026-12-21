//! Opt-in environment functions for trusted expressions. Plain parse does not register them.
use crate::{
    Kind, Value,
    Value::*,
    diagnostic::{EvalState, LIMIT},
    value,
};
use std::io::{self, Write};

// Keep the lookup and handbook test names in one place.
macro_rules! environment_arities {
    ($($($name:literal)|+ => $range:expr,)+) => {
        /// Accepted argument counts for the optional standard environment.
        pub fn arity(name: &str) -> Option<std::ops::RangeInclusive<usize>> {
            match name {
                $($($name)|+ => Some($range),)+
                _ => None,
            }
        }

        #[cfg(test)]
        pub(super) const FUNCTION_NAMES: &[&str] = &[$($($name,)+)+];
    };
}

environment_arities! {
    "print" | "eprint" => 1..=usize::MAX,
    "env" => 1..=1,
    "now" | "version" | "cwd" | "platform" => 0..=0,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Channel {
    Stdout,
    Stderr,
}

type Sink<'a> = dyn FnMut(Channel, &str) -> io::Result<()> + 'a;

/// Optional standard functions. Each instance gives `print` and `eprint`
/// a shared 1,000,000-byte budget, including separators and trailing newlines.
/// Reuse it across rows for a cumulative limit or create one per row.
pub struct Environment<'a> {
    version: &'a str,
    write: Box<Sink<'a>>,
    remaining: usize,
}

impl<'a> Environment<'a> {
    /// The sink receives one complete message, including its final newline.
    pub fn new(
        version: &'a str,
        write: impl FnMut(Channel, &str) -> io::Result<()> + 'a,
    ) -> Self {
        Self {
            version,
            write: Box::new(write),
            remaining: LIMIT,
        }
    }

    pub fn native(version: &'a str) -> Self {
        Self::new(version, |channel, line| match channel {
            Channel::Stdout => io::stdout().lock().write_all(line.as_bytes()),
            Channel::Stderr => io::stderr().lock().write_all(line.as_bytes()),
        })
    }

    /// Use with parse_with_registry and Program::eval_with.
    pub fn call(&mut self, name: &str, args: &[Value]) -> Result<Value, Kind> {
        if !arity(name).ok_or(Kind::UnknownName)?.contains(&args.len()) {
            return Err(Kind::Arity);
        }
        match name {
            "version" => Ok(Text(self.version.into())),
            "platform" => Ok(Text(
                if cfg!(target_family = "wasm") {
                    "wasm"
                } else {
                    std::env::consts::OS
                }
                .into(),
            )),
            "now" => Ok(DateTime(std::time::SystemTime::now().into())),
            "env" => {
                let Text(key) = &args[0] else {
                    return Err(Kind::Type);
                };
                #[cfg(target_family = "wasm")]
                {
                    let _ = key;
                    Ok(Null)
                }
                #[cfg(not(target_family = "wasm"))]
                {
                    Ok(std::env::var(key.as_str())
                        .map(|s| Text(s.into()))
                        .unwrap_or(Null))
                }
            }
            "cwd" => {
                #[cfg(target_family = "wasm")]
                {
                    Ok(Null)
                }
                #[cfg(not(target_family = "wasm"))]
                {
                    Ok(std::env::current_dir()
                        .map(|p| Text(p.to_string_lossy().into_owned().into()))
                        .unwrap_or(Null))
                }
            }
            "print" | "eprint" => {
                let channel = if name == "print" {
                    Channel::Stdout
                } else {
                    Channel::Stderr
                };
                // Count one separator per argument, including the final newline.
                let mut budget = EvalState::new(self.remaining);
                budget.spend(args.len())?;
                let mut line = String::new();
                for (i, v) in args.iter().enumerate() {
                    if i > 0 {
                        line.push(' ');
                    }
                    line.push_str(&value::stringify(v, &mut budget)?);
                }
                line.push('\n');
                (self.write)(channel, &line).map_err(|_| Kind::Io)?;
                self.remaining = budget.remaining;
                Ok(args.last().unwrap().clone())
            }
            _ => Err(Kind::UnknownName),
        }
    }
}

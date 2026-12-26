//! Opt-in environment functions for trusted expressions. Plain parse does not register them.
use crate::{
    Error, Kind, Value,
    Value::*,
    builtin::RegisteredSignature,
    diagnostic::{EvalState, LIMIT},
    embed, value,
};
use std::io::{self, Write};

// Resolve positional and named arguments from the same declaration.
macro_rules! environment_signatures {
    ($($($name:literal)|+ => $range:expr, $options:expr;)+) => {
        fn signature(name: &str) -> Option<RegisteredSignature> {
            match name {
                $($($name)|+ => Some(RegisteredSignature {
                    positional: $range,
                    options: $options,
                }),)+
                _ => None,
            }
        }

        #[cfg(test)]
        pub(super) const FUNCTION_NAMES: &[&str] = &[$($($name,)+)+];
    };
}

environment_signatures! {
    "print" | "eprint" => 1..=usize::MAX, Some(&["sep", "end"]);
    "env" => 1..=1, None;
    "date:now" | "version" | "cwd" | "platform" => 0..=0, None;
}

/// Accepted positional argument counts for the optional standard environment.
pub fn arity(name: &str) -> Option<std::ops::RangeInclusive<usize>> {
    Some(signature(name)?.positional)
}

/// Named options accepted by `print` and `eprint`, for
/// [`embed::Source::with_named_arguments`]. Other standard functions take
/// positional arguments only.
pub fn named_arguments(name: &str) -> Option<&'static [&'static str]> {
    signature(name)?.options
}

/// Tokenize a script with the standard output options enabled. Pass the
/// returned source to `program_with_registry(standard::arity)` or
/// `program_with_result_ast(standard::arity)`.
pub fn source(text: &str) -> Result<embed::Source<'_>, Error> {
    crate::parser::document(text)
        .map(|source| source.with_named_arguments(named_arguments))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Channel {
    Stdout,
    Stderr,
}

type Sink<'a> = dyn FnMut(Channel, &str) -> io::Result<()> + 'a;

/// Optional standard functions. Each instance gives `print` and `eprint`
/// a shared 1,000,000-byte budget, including separators and ending text.
/// Reuse it across rows for a cumulative limit or create one per row.
pub struct Environment<'a> {
    version: &'a str,
    write: Box<Sink<'a>>,
    remaining: usize,
}

impl<'a> Environment<'a> {
    /// The sink receives one complete message, including separators and
    /// ending text. Both may be empty.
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
            Channel::Stdout => {
                let mut out = io::stdout().lock();
                out.write_all(line.as_bytes())?;
                // Line buffering may retain a partial message past the next eprint.
                if !line.ends_with('\n') {
                    out.flush()?;
                }
                Ok(())
            }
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
            "date:now" => Ok(DateTime(std::time::SystemTime::now().into())),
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
            "print" | "eprint" => self.output(name, args, " ", "\n"),
            _ => Err(Kind::UnknownName),
        }
    }

    /// Use with documents parsed from [`source`] and Program::eval_with.
    /// Only `print` and `eprint` split the parser's trailing options list;
    /// [`Self::call`] keeps every argument positional.
    pub fn call_with_options(
        &mut self,
        name: &str,
        args: &[Value],
    ) -> Result<Value, Kind> {
        if matches!(name, "print" | "eprint") {
            let (options, positional) = args.split_last().ok_or(Kind::Arity)?;
            if !arity(name)
                .expect("output function")
                .contains(&positional.len())
            {
                return Err(Kind::Arity);
            }
            let (sep, end) = output_options(options)?;
            return self.output(name, positional, sep, end);
        }
        self.call(name, args)
    }

    fn output(
        &mut self,
        name: &str,
        args: &[Value],
        sep: &str,
        end: &str,
    ) -> Result<Value, Kind> {
        debug_assert!(!args.is_empty());
        let channel = if name == "print" {
            Channel::Stdout
        } else {
            Channel::Stderr
        };
        // Charge all separators and the ending text before displaying values.
        let gaps = sep
            .len()
            .checked_mul(args.len() - 1)
            .and_then(|n| n.checked_add(end.len()))
            .ok_or(Kind::Limit)?;
        let mut budget = EvalState::new(self.remaining);
        budget.spend(gaps)?;
        let mut line = String::new();
        for (i, v) in args.iter().enumerate() {
            if i > 0 {
                line.push_str(sep);
            }
            line.push_str(&value::stringify(v, &mut budget)?);
        }
        line.push_str(end);
        (self.write)(channel, &line).map_err(|_| Kind::Io)?;
        self.remaining = budget.remaining;
        Ok(args.last().unwrap().clone())
    }
}

fn output_options(options: &Value) -> Result<(&str, &str), Kind> {
    let Value::List(pairs) = options else {
        return Err(Kind::Type);
    };
    let mut sep = " ";
    let mut end = "\n";
    for pair in pairs.as_slice() {
        let Value::List(pair) = pair else {
            return Err(Kind::Type);
        };
        let [Value::Text(key), Value::Text(value)] = pair.as_slice() else {
            return Err(Kind::Type);
        };
        match key.as_str() {
            "sep" => sep = value.as_str(),
            "end" => end = value.as_str(),
            _ => return Err(Kind::UnknownName),
        }
    }
    Ok((sep, end))
}

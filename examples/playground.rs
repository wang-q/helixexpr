//! A program on stdin, with a typed value, NoResult or an error range on stdout.
#![forbid(unsafe_code)]
use helixexpr::{Error, Kind, Value, standard, standard::Environment};
use std::{
    fmt::{self, Write},
    io::{self, Read},
};

// The display covers the entire returned value, including quotes and separators.
// It has a separate limit from evaluation and from print/eprint.
const DISPLAY_BYTES: usize = 1_000_000;

#[derive(Default)]
struct DisplayBuffer(String);

impl Write for DisplayBuffer {
    fn write_str(&mut self, part: &str) -> fmt::Result {
        if part.len() > DISPLAY_BYTES - self.0.len() {
            return Err(fmt::Error);
        }
        self.0.push_str(part);
        Ok(())
    }
}

impl DisplayBuffer {
    fn value(&mut self, value: &Value) -> fmt::Result {
        match value {
            Value::DateTime(dt) => write!(self, "{:?}", dt.to_rfc3339()),
            Value::Float(n) if n.is_finite() => write!(self, "{n:?}"),
            Value::Text(s) => write!(self, "{s:?}"),
            Value::List(items) => {
                self.write_char('[')?;
                for (i, item) in items.iter().enumerate() {
                    self.item(i, item)?;
                }
                self.write_char(']')
            }
            _ => write!(self, "{value}"),
        }
    }

    fn item(&mut self, i: usize, value: &Value) -> fmt::Result {
        if i > 0 {
            self.write_str(", ")?;
        }
        self.value(value)
    }
}

fn evaluate(
    source: &str,
    env: &mut Environment<'_>,
) -> Result<Option<(&'static str, String)>, Error> {
    let tree = standard::source(source)?.program_with_registry(standard::arity)?;
    let mut out = DisplayBuffer::default();
    let too_large = |_| Error {
        kind: Kind::Limit,
        span: 0..source.len(),
    };
    let first = source.lines().next().unwrap_or_default();
    let Some(rows) = first.strip_prefix("// rows:") else {
        let Some(v) = tree
            .bind(&[])?
            .eval_with(&[], &mut |n, a| env.call_with_options(n, a))?
        else {
            return Ok(None);
        };
        let kind = match v {
            Value::DateTime(_) => "DateTime",
            Value::Int(_) => "Int",
            Value::Float(_) => "Float",
            Value::Bool(_) => "Bool",
            Value::Text(_) => "Text",
            Value::Lambda(_) => "Lambda",
            Value::Null => "Null",
            Value::List(_) => "List",
        };
        out.value(&v).map_err(too_large)?;
        return Ok(Some((kind, out.0)));
    };
    let mut session = helixexpr::Session::new(&tree, &["value"], &[])?;
    // Render as rows arrive without retaining their values. Report a display
    // error only after all effects and possible evaluation errors.
    let mut display = out.write_char('[');
    for (i, field) in rows.split_whitespace().enumerate() {
        if i >= 1000 {
            return Err(Error {
                kind: Kind::Limit,
                span: 0..first.len(),
            });
        }
        if let Some(value) = session.eval_fields_with(
            &[field.as_bytes()],
            i as i64 + 1,
            "demo",
            &mut |n, a| env.call_with_options(n, a),
        )? {
            display = display.and_then(|()| out.item(i, &value));
        }
    }
    if !tree.returns_value() {
        return Ok(None);
    }
    display
        .and_then(|()| out.write_char(']'))
        .map_err(too_large)?;
    Ok(Some(("List", out.0)))
}

fn main() -> io::Result<()> {
    let mut source = String::new();
    io::stdin().read_to_string(&mut source)?;
    let version = env!("CARGO_PKG_VERSION");
    #[cfg(not(target_family = "wasm"))]
    let mut env = Environment::native(version);
    // Length-prefix messages in DOM string units so arbitrary text cannot
    // be mistaken for a result header or another output channel.
    #[cfg(target_family = "wasm")]
    let mut env = Environment::new(version, |channel, line| {
        use std::io::Write;
        let tag = match channel {
            standard::Channel::Stdout => "stdout",
            standard::Channel::Stderr => "stderr",
        };
        write!(
            io::stdout().lock(),
            "{tag} {}\n{line}",
            line.encode_utf16().count()
        )
    });
    match evaluate(&source, &mut env) {
        Ok(None) => println!("NoResult"),
        Ok(Some((kind, text))) => println!("{kind}\n{text}"),
        Err(e) => println!("Error {:?} {} {}", e.kind, e.span.start, e.span.end),
    }
    Ok(())
}

//! A single expression on stdin, with a typed result or byte range on stdout.
#![forbid(unsafe_code)]
use helix_expr::{Value, parse_with_registry, standard, standard::Environment};
use std::io::{self, Read};

fn display(value: &Value) -> String {
    match value {
        Value::DateTime(dt) => format!("{:?}", dt.to_rfc3339()),
        Value::Int(n) => n.to_string(),
        Value::Float(n) if !n.is_finite() => value.to_string(),
        Value::Float(n) => format!("{n:?}"),
        Value::Bool(b) => b.to_string(),
        Value::Text(s) => format!("{s:?}"),
        Value::Lambda(_) => "<lambda>".into(),
        Value::Null => "null".into(),
        Value::List(xs) => format!(
            "[{}]",
            xs.iter().map(display).collect::<Vec<_>>().join(", ")
        ),
        Value::Record(row) => {
            let pairs = row
                .iter()
                .map(|(key, x)| format!("{key:?}: {}", display(x)))
                .collect::<Vec<_>>();
            format!("{{{}}}", pairs.join(", "))
        }
    }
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
    match parse_with_registry(&source, standard::arity)
        .and_then(|tree| tree.bind(&[]))
        .and_then(|p| p.eval_with(&[], &mut |n, a| env.call(n, a)))
    {
        Ok(v) => {
            let kind = match v {
                Value::DateTime(_) => "DateTime",
                Value::Int(_) => "Int",
                Value::Float(_) => "Float",
                Value::Bool(_) => "Bool",
                Value::Text(_) => "Text",
                Value::Lambda(_) => "Lambda",
                Value::Null => "Null",
                Value::List(_) => "List",
                Value::Record(_) => "Record",
            };
            println!("{kind}\n{}", display(&v));
        }
        Err(e) => println!("Error {:?} {} {}", e.kind, e.span.start, e.span.end),
    }
    Ok(())
}

//! A program on stdin, with a typed value, NoResult or an error range on stdout.
#![forbid(unsafe_code)]
use helixexpr::{Value, parse_with_registry, standard, standard::Environment};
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
    match parse_with_registry(&source, standard::arity).and_then(|tree| {
        let Some(rows) = source
            .lines()
            .next()
            .and_then(|line| line.strip_prefix("// rows:"))
        else {
            return tree.bind(&[])?.eval_with(&[], &mut |n, a| env.call(n, a));
        };
        let mut session = helixexpr::Session::new(&tree, &["value"], &[])?;
        let mut out = Vec::new();
        for (i, field) in rows.split_whitespace().enumerate() {
            if i >= 1000 {
                return Err(helixexpr::Error {
                    kind: helixexpr::Kind::Limit,
                    span: 0..source.lines().next().unwrap().len(),
                });
            }
            out.extend(session.eval_fields_with(
                &[field.as_bytes()],
                i as i64 + 1,
                "demo",
                &mut |n, a| env.call(n, a),
            )?);
        }
        Ok(tree.returns_value().then_some(Value::List(out)))
    }) {
        Ok(None) => println!("NoResult"),
        Ok(Some(v)) => {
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
            println!("{kind}\n{}", display(&v));
        }
        Err(e) => println!("Error {:?} {} {}", e.kind, e.span.start, e.span.end),
    }
    Ok(())
}

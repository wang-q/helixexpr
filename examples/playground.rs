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
    match parse_with_registry(&source, standard::arity).and_then(|tree| {
        let Some(rows) = source
            .lines()
            .next()
            .and_then(|line| line.strip_prefix("// rows:"))
        else {
            return tree.bind(&[])?.eval_with(&[], &mut |n, a| env.call(n, a));
        };
        let mut session = helix_expr::Session::new(&tree, &["value"], &[])?;
        let mut out = Vec::new();
        for (i, field) in rows.split_whitespace().enumerate() {
            let error = |kind| helix_expr::Error {
                kind,
                span: 0..source.lines().next().unwrap().len(),
            };
            if i >= 1000 {
                return Err(error(helix_expr::Kind::Limit));
            }
            let value = Value::parse_field(field).map_err(error)?;
            out.push(session.eval_with(
                field,
                &[value],
                i as i64 + 1,
                "demo",
                &mut |n, a| env.call(n, a),
            )?);
        }
        Ok(Value::List(out))
    }) {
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

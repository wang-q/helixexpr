//! A single expression on stdin, with a typed result or byte range on stdout.
#![forbid(unsafe_code)]
use helix_expr::{Value, parse};
use std::io::{self, Read};

fn display(value: &Value) -> String {
    match value {
        Value::DateTime(dt) => format!("{:?}", dt.to_rfc3339()),
        Value::Int(n) => n.to_string(),
        Value::Float(n) if !n.is_finite() => value.to_string(),
        Value::Float(n) => format!("{n:?}"),
        Value::Bool(b) => b.to_string(),
        Value::Text(s) => format!("{s:?}"),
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
    match parse(&source)
        .and_then(|tree| tree.bind(&[]))
        .and_then(|p| p.eval(&[]))
    {
        Ok(v) => {
            let kind = match v {
                Value::DateTime(_) => "DateTime",
                Value::Int(_) => "Int",
                Value::Float(_) => "Float",
                Value::Bool(_) => "Bool",
                Value::Text(_) => "Text",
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

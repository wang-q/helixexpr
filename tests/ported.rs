// Typed argument tests ported from tva 5cd509f. Binding values instead of
// formatting literals preserves their original types and the UTF-8 bytes.
#![allow(clippy::approx_constant)]
#[path = "support/values.rs"]
mod values;
use helixexpr::{Kind, Value, parse};

fn call(name: &str, args: &[Value]) -> Result<Value, Kind> {
    let vars = (1..=args.len())
        .map(|i| format!("@{i}"))
        .collect::<Vec<_>>();
    let src = format!("{name}({})", vars.join(","));
    let mut inputs = vec![Value::Null];
    inputs.extend_from_slice(args);
    evaluate(&src, &inputs, &vec![""; args.len()])
}

fn evaluate(src: &str, inputs: &[Value], names: &[&str]) -> Result<Value, Kind> {
    let p = parse(src)
        .and_then(|e| e.bind_row(names, &[]))
        .map_err(|e| e.kind)?;
    let v = p.eval(inputs);
    values::same(&v, &p.optimized().eval(inputs), src);
    v.map_err(|e| e.kind)
}

fn eval_expr(
    src: &str,
    row: &[String],
    headers: Option<&[String]>,
) -> Result<Value, Kind> {
    let names = headers
        .map(|h| h.iter().map(String::as_str).collect())
        .unwrap_or_else(|| vec![""; row.len()]);
    let fields = row.iter().map(String::as_str).collect::<Vec<_>>();
    let program = parse(src)
        .and_then(|e| e.bind_row(&names, &[]))
        .map_err(|e| e.kind)?;
    let result = program.eval_row(&fields);
    values::same(&result, &program.optimized().eval_row(&fields), src);
    result.map_err(|e| e.kind)
}

#[path = "support/discovery.rs"]
mod discovery;
#[path = "support/tva_names.rs"]
mod tva_names;

#[path = "ported/datetime.rs"]
mod datetime;
#[path = "ported/hash.rs"]
mod hash;
#[path = "ported/host.rs"]
mod host;
#[path = "ported/list.rs"]
mod list;
#[path = "ported/logical.rs"]
mod logical;
#[path = "ported/meta.rs"]
mod meta;
#[path = "ported/numeric.rs"]
mod numeric;
#[path = "ported/program.rs"]
mod program;
#[path = "ported/regex.rs"]
mod regex;
#[path = "ported/registry.rs"]
mod registry;
#[path = "ported/runtime.rs"]
mod runtime;
#[path = "ported/string.rs"]
mod string;
#[path = "ported/value.rs"]
mod value;

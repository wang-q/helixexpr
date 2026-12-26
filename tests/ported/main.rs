// Typed argument tests ported from tva 5cd509f. Binding values instead of
// formatting literals preserves their original types and the UTF-8 bytes.
#![allow(clippy::approx_constant)]
use helixexpr::{Kind, Value, parse};

#[path = "../support/discovery.rs"]
mod discovery;
#[path = "../support/tva_names.rs"]
mod tva_names;
#[path = "../support/values.rs"]
mod values;

mod datetime;
mod hash;
mod host;
mod list;
mod logical;
mod meta;
mod numeric;
mod program;
mod regex;
mod registry;
mod runtime;
mod string;
mod value;

fn call(name: &str, args: &[Value]) -> Result<Value, Kind> {
    let mut vars = (1..=args.len())
        .map(|i| format!("@{i}"))
        .collect::<Vec<_>>();
    // Keep the TVA typed fixtures intact. Translate their calling convention
    // at this boundary, including the formerly implicit origin.
    if name == "range" && args.len() == 1 {
        vars.insert(0, "0".into());
    }
    if args.len() == 3
        && let Some(&[option]) = helixexpr::builtin_named_arguments(name)
    {
        vars[2] = format!("{option}=@3");
    }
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
    v.map(|value| value.expect(src)).map_err(|e| e.kind)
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
    result.map(|value| value.expect(src)).map_err(|e| e.kind)
}

// Deterministic host implementations. No environment, clock or terminal access.
use super::*;
use helix_expr::parse_with_registry;
use std::ops::RangeInclusive;
pub(super) fn signature(name: &str) -> Option<RangeInclusive<usize>> {
    Some(match name {
        "print" | "eprint" => 1..=usize::MAX,
        "env" => 1..=1,
        "now" | "version" | "cwd" | "platform" => 0..=0,
        _ => return None,
    })
}
fn invoke(name: &str, args: &[Value]) -> Result<Value, Kind> {
    let vars = (1..=args.len())
        .map(|i| format!("@{i}"))
        .collect::<Vec<_>>();
    let src = format!("{name}({})", vars.join(","));
    let p = parse_with_registry(&src, signature)
        .and_then(|e| e.bind_row(&vec![""; args.len()], &[]))
        .map_err(|e| e.kind)?;
    let mut row = vec![Value::Null];
    row.extend_from_slice(args);
    let run = |program: &helix_expr::Program<'_>| {
        let mut calls = vec![];
        let result = program.eval_with(&row, &mut |f, vs| {
            calls.push((f.to_owned(), vs.to_vec()));
            match f {
                "print" | "eprint" => vs.last().cloned().ok_or(Kind::Arity),
                "env" if !matches!(vs[0], Value::Text(_)) => Err(Kind::Type),
                "env" => Ok(match vs[0].to_string().as_str() {
                    "HOME" => Value::Text("/home/demo".into()),
                    _ => Value::Null,
                }),
                "cwd" => Ok(Value::Text("/work".into())),
                "version" => Ok(Value::Text("1.2.3".into())),
                "platform" => Ok(Value::Text("linux".into())),
                "now" => Ok(Value::DateTime("2024-03-15T14:30:00Z".parse().unwrap())),
                _ => Err(Kind::UnknownName),
            }
        });
        assert_eq!(calls, [(name.to_owned(), args.to_vec())]);
        result.map_err(|e| e.kind)
    };
    let result = run(&p);
    assert_eq!(result, run(&p.optimized()));
    result
}
#[test]
fn test_print() {
    let result = invoke("print", &[Value::Text("hello".to_string())]);
    assert_eq!(result.unwrap(), Value::Text("hello".to_string()));
}
#[test]
fn test_print_multiple_args() {
    let result = invoke(
        "print",
        &[
            Value::Text("a".to_string()),
            Value::Int(1),
            Value::Bool(true),
        ],
    );
    assert_eq!(result.unwrap(), Value::Bool(true));
}
#[test]
fn test_print_empty_args() {
    assert_eq!(invoke("print", &[]), Err(Kind::Arity));
}
#[test]
fn test_print_single_int() {
    let result = invoke("print", &[Value::Int(42)]);
    assert_eq!(result.unwrap(), Value::Int(42));
}
#[test]
fn test_print_single_float() {
    let result = invoke("print", &[Value::Float(3.14)]);
    assert_eq!(result.unwrap(), Value::Float(3.14));
}
#[test]
fn test_print_single_bool() {
    let result = invoke("print", &[Value::Bool(false)]);
    assert_eq!(result.unwrap(), Value::Bool(false));
}
#[test]
fn test_print_null() {
    let result = invoke("print", &[Value::Null]);
    assert_eq!(result.unwrap(), Value::Null);
}
#[test]
fn test_print_list() {
    let list = Value::List(vec![Value::Int(1), Value::Int(2), Value::Int(3)]);
    let result = invoke("print", std::slice::from_ref(&list));
    assert_eq!(result.unwrap(), list);
}
#[test]
fn test_print_mixed_types() {
    // Test various type combinations
    let result = invoke(
        "print",
        &[
            Value::Null,
            Value::Int(0),
            Value::Float(-1.5),
            Value::Bool(true),
            Value::Text("".to_string()),
        ],
    );
    assert_eq!(result.unwrap(), Value::Text("".to_string()));
}
#[test]
fn test_print_special_chars() {
    // Test strings with special characters
    let result = invoke(
        "print",
        &[
            Value::Text("hello\nworld\t!".to_string()),
            Value::Text("unicode: 你好".to_string()),
        ],
    );
    assert_eq!(result.unwrap(), Value::Text("unicode: 你好".to_string()));
}
#[test]
fn test_eprint() {
    let result = invoke("eprint", &[Value::Int(42)]);
    assert_eq!(result.unwrap(), Value::Int(42));
}
#[test]
fn test_eprint_empty_args() {
    assert_eq!(invoke("eprint", &[]), Err(Kind::Arity));
}
#[test]
fn test_eprint_multiple_args() {
    let result = invoke(
        "eprint",
        &[
            Value::Text("error".to_string()),
            Value::Int(500),
            Value::Null,
        ],
    );
    assert_eq!(result.unwrap(), Value::Null);
}
#[test]
fn test_eprint_various_types() {
    // Test eprint with various types
    let result = invoke(
        "eprint",
        &[
            Value::Float(0.125),
            Value::Float(-1.25),
            Value::List(vec![]),
        ],
    );
    assert_eq!(result.unwrap(), Value::List(vec![]));
}
#[test]
fn test_print_eprint_return_last() {
    // Both functions should return the last argument
    let result1 = invoke("print", &[Value::Int(1), Value::Int(2), Value::Int(3)]);
    assert_eq!(result1.unwrap(), Value::Int(3));

    let result2 = invoke(
        "eprint",
        &[
            Value::Text("first".to_string()),
            Value::Text("last".to_string()),
        ],
    );
    assert_eq!(result2.unwrap(), Value::Text("last".to_string()));
}
#[test]
fn test_print_nested_list() {
    // Test with nested list
    let nested = Value::List(vec![
        Value::List(vec![Value::Int(1), Value::Int(2)]),
        Value::List(vec![Value::Int(3), Value::Int(4)]),
    ]);
    let result = invoke("print", std::slice::from_ref(&nested));
    assert_eq!(result.unwrap(), nested);
}
#[test]
fn test_now() {
    assert_eq!(
        invoke("now", &[]),
        Ok(Value::DateTime("2024-03-15T14:30:00Z".parse().unwrap()))
    );
}
#[test]
fn environment_lookup() {
    use Value::*;
    for (key, expected) in [
        ("HOME", Text("/home/demo".into())),
        ("MISSING", Null),
        ("", Null),
        ("a=b", Null),
    ] {
        let v = invoke("env", &[Text(key.into())]).unwrap();
        assert_eq!(v, expected);
        assert_eq!(call("type", &[v]), Ok(Text(expected.type_name().into())));
    }
    for key in [
        Int(42),
        Float(2.5),
        Bool(true),
        Null,
        List(vec![]),
        invoke("now", &[]).unwrap(),
    ] {
        assert_eq!(invoke("env", &[key]), Err(Kind::Type));
    }
    let e = parse_with_registry("env(x=>@x)", signature)
        .unwrap()
        .bind(&[])
        .unwrap()
        .eval_with(&[], &mut |_, _| panic!("unexpected callback"))
        .unwrap_err();
    assert_eq!(e.kind, Kind::Type);
}
#[test]
fn host_info() {
    for (f, v) in [
        ("cwd", "/work"),
        ("version", "1.2.3"),
        ("platform", "linux"),
    ] {
        let value = invoke(f, &[]).unwrap();
        assert_eq!(value, Value::Text(v.into()));
        assert_eq!(value.type_name(), "string");
        assert_eq!(invoke(f, &[Value::Null]), Err(Kind::Arity));
        assert_eq!(invoke(f, &[Value::Null, Value::Null]), Err(Kind::Arity));
    }
    assert_eq!(invoke("env", &[]), Err(Kind::Arity));
    assert_eq!(invoke("env", &[Value::Null, Value::Null]), Err(Kind::Arity));
}

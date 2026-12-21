use super::*;
use helixexpr::{builtin_arity, parse_with_registry};
fn registered(name: &str) -> bool {
    builtin_arity(name)
        .or_else(|| super::host::signature(name))
        .is_some()
}
#[test]
fn test_string_functions_registered() {
    let string_funcs = [
        "trim",
        "upper",
        "lower",
        "len",
        "substr",
        "split",
        "contains",
        "starts_with",
        "ends_with",
        "replace",
        "truncate",
        "wordcount",
        "char_len",
    ];
    for func in &string_funcs {
        assert!(
            registered(func),
            "String function '{}' should be registered",
            func
        );
    }
}
#[test]
fn test_numeric_functions_registered() {
    let numeric_funcs = [
        "abs", "round", "min", "max", "int", "float", "ceil", "floor", "sqrt", "pow",
        "sin", "cos", "tan", "ln", "log10", "exp",
    ];
    for func in &numeric_funcs {
        assert!(
            registered(func),
            "Numeric function '{}' should be registered",
            func
        );
    }
}
#[test]
fn test_logical_functions_registered() {
    assert!(registered("if"));
    assert!(registered("default"));
}
#[test]
fn test_list_functions_registered() {
    let list_funcs = [
        "join",
        "first",
        "last",
        "reverse",
        "nth",
        "replace_nth",
        "sort",
        "sort_by",
        "unique",
        "slice",
        "reduce",
        "map",
        "filter",
        "range",
    ];
    for func in &list_funcs {
        assert!(
            registered(func),
            "List function '{}' should be registered",
            func
        );
    }
}
#[test]
fn test_hash_functions_registered() {
    assert!(registered("md5"));
    assert!(registered("sha256"));
    assert!(registered("base64"));
    assert!(registered("unbase64"));
}
#[test]
fn test_datetime_functions_registered() {
    assert!(registered("now"));
    assert!(registered("strptime"));
    assert!(registered("strftime"));
}
#[test]
fn test_meta_functions_registered() {
    assert!(registered("type"));
    assert!(registered("env"));
    assert!(registered("cwd"));
    assert!(registered("version"));
    assert!(registered("platform"));
}
#[test]
fn test_regex_functions_registered() {
    assert!(registered("regex_match"));
    assert!(registered("regex_extract"));
    assert!(registered("regex_replace"));
}
#[test]
fn test_io_functions_registered() {
    assert!(registered("print"));
    assert!(registered("eprint"));
}
#[test]
fn test_call_trim() {
    let result = call("trim", &[Value::Text("  hello  ".to_string())]).unwrap();
    assert_eq!(result, Value::Text("hello".to_string()));
}
#[test]
fn test_call_upper() {
    let result = call("upper", &[Value::Text("hello".to_string())]).unwrap();
    assert_eq!(result, Value::Text("HELLO".to_string()));
}
#[test]
fn test_call_len() {
    let result = call("len", &[Value::Text("hello".to_string())]).unwrap();
    assert_eq!(result, Value::Int(5));
}
#[test]
fn test_call_abs() {
    let result = call("abs", &[Value::Int(-42)]).unwrap();
    assert_eq!(result, Value::Int(42));
}
#[test]
fn test_call_min() {
    let result = call("min", &[Value::Int(5), Value::Int(3), Value::Int(8)]).unwrap();
    assert_eq!(result, Value::Int(3));
}
#[test]
fn test_call_max() {
    let result = call("max", &[Value::Int(5), Value::Int(3), Value::Int(8)]).unwrap();
    assert_eq!(result, Value::Int(8));
}
#[test]
fn test_call_join() {
    let list = Value::List(vec![
        Value::Text("a".to_string()),
        Value::Text("b".to_string()),
        Value::Text("c".to_string()),
    ]);
    let result = call("join", &[list, Value::Text(",".to_string())]).unwrap();
    assert_eq!(result, Value::Text("a,b,c".to_string()));
}
#[test]
fn test_call_type() {
    let result = call("type", &[Value::Int(42)]).unwrap();
    assert_eq!(result, Value::Text("int".to_string()));
}
#[test]
fn test_call_md5() {
    let result = call("md5", &[Value::Text("hello".to_string())]).unwrap();
    assert_eq!(
        result,
        Value::Text("5d41402abc4b2a76b9719d911017c592".to_string())
    );
}
#[test]
fn test_polymorphic_len_with_list() {
    let list = Value::List(vec![Value::Int(1), Value::Int(2), Value::Int(3)]);
    let result = call("len", &[list]).unwrap();
    assert_eq!(result, Value::Int(3));
}
#[test]
fn test_polymorphic_is_empty_with_string() {
    let result = call("is_empty", &[Value::Text("".to_string())]).unwrap();
    assert_eq!(result, Value::Bool(true));

    let result = call("is_empty", &[Value::Text("hello".to_string())]).unwrap();
    assert_eq!(result, Value::Bool(false));
}
#[test]
fn test_polymorphic_is_empty_with_list() {
    let empty_list = Value::List(vec![]);
    let result = call("is_empty", &[empty_list]).unwrap();
    assert_eq!(result, Value::Bool(true));

    let non_empty_list = Value::List(vec![Value::Int(1)]);
    let result = call("is_empty", &[non_empty_list]).unwrap();
    assert_eq!(result, Value::Bool(false));
}
#[test]
fn test_polymorphic_contains_with_string() {
    let result = call(
        "contains",
        &[
            Value::Text("hello world".to_string()),
            Value::Text("world".to_string()),
        ],
    )
    .unwrap();
    assert_eq!(result, Value::Bool(true));
}
#[test]
fn test_polymorphic_contains_with_list() {
    let list = Value::List(vec![Value::Int(1), Value::Int(2), Value::Int(3)]);
    let result = call("contains", &[list, Value::Int(2)]).unwrap();
    assert_eq!(result, Value::Bool(true));

    let list = Value::List(vec![Value::Int(1), Value::Int(2), Value::Int(3)]);
    let result = call("contains", &[list, Value::Int(5)]).unwrap();
    assert_eq!(result, Value::Bool(false));
}
#[test]
fn test_polymorphic_take_with_string() {
    let result =
        call("take", &[Value::Text("hello".to_string()), Value::Int(3)]).unwrap();
    assert_eq!(result, Value::Text("hel".to_string()));
}
#[test]
fn test_polymorphic_take_with_list() {
    let list = Value::List(vec![
        Value::Int(1),
        Value::Int(2),
        Value::Int(3),
        Value::Int(4),
    ]);
    let result = call("take", &[list, Value::Int(2)]).unwrap();
    match result {
        Value::List(vals) => {
            assert_eq!(vals.len(), 2);
            assert_eq!(vals[0], Value::Int(1));
            assert_eq!(vals[1], Value::Int(2));
        }
        _ => panic!("Expected List"),
    }
}
#[test]
fn test_polymorphic_drop_with_string() {
    let result =
        call("drop", &[Value::Text("hello".to_string()), Value::Int(2)]).unwrap();
    assert_eq!(result, Value::Text("llo".to_string()));
}
#[test]
fn test_polymorphic_drop_with_list() {
    let list = Value::List(vec![
        Value::Int(1),
        Value::Int(2),
        Value::Int(3),
        Value::Int(4),
    ]);
    let result = call("drop", &[list, Value::Int(2)]).unwrap();
    match result {
        Value::List(vals) => {
            assert_eq!(vals.len(), 2);
            assert_eq!(vals[0], Value::Int(3));
            assert_eq!(vals[1], Value::Int(4));
        }
        _ => panic!("Expected List"),
    }
}
#[test]
fn test_polymorphic_concat_with_strings() {
    let result = call(
        "concat",
        &[
            Value::Text("hello".to_string()),
            Value::Text(" ".to_string()),
            Value::Text("world".to_string()),
        ],
    )
    .unwrap();
    assert_eq!(result, Value::Text("hello world".to_string()));
}
#[test]
fn test_polymorphic_concat_with_lists() {
    let list1 = Value::List(vec![Value::Int(1), Value::Int(2)]);
    let list2 = Value::List(vec![Value::Int(3), Value::Int(4)]);
    let result = call("concat", &[list1, list2]).unwrap();
    match result {
        Value::List(vals) => {
            assert_eq!(vals.len(), 4);
            assert_eq!(vals[0], Value::Int(1));
            assert_eq!(vals[3], Value::Int(4));
        }
        _ => panic!("Expected List"),
    }
}
#[test]
fn test_registry_register() {
    let program =
        parse_with_registry("twice(3)", |name| (name == "twice").then_some(1..=1))
            .unwrap()
            .bind(&[])
            .unwrap();
    assert_eq!(
        program.eval_with(&[], &mut |_, args| args[0].clone() + args[0].clone()),
        Ok(Some(Value::Int(6)))
    );
}
#[test]
fn test_wrong_arity() {
    for (name, arity) in [
        ("trim", 1..=1),
        ("slice", 2..=3),
        ("zip", 2..=usize::MAX),
        ("range", 1..=3),
        ("min", 1..=usize::MAX),
    ] {
        assert_eq!(builtin_arity(name), Some(arity.clone()));
        for count in 0..=4 {
            let src = format!("{}({})", name, vec!["1"; count].join(","));
            if arity.contains(&count) {
                parse(&src).unwrap();
            } else {
                let e = parse(&src).unwrap_err();
                assert_eq!(e.kind, Kind::Arity);
                assert_eq!(e.span, 0..name.len());
            }
        }
    }
}
#[test]
fn test_unknown_function() {
    assert_eq!(builtin_arity("missing"), None);
    assert_eq!(parse("missing()").unwrap_err().kind, Kind::UnknownName);
}
#[test]
fn host_registry_is_scoped_to_the_parse() {
    assert_eq!(builtin_arity("trim"), Some(1..=1));
    assert_eq!(builtin_arity("now"), None);
    let signatures = [
        ("trim", 0..=0),
        ("custom", 2..=4),
        ("append", 1..=usize::MAX),
    ];
    let lookup = |name: &str| {
        signatures
            .iter()
            .find(|(n, _)| *n == name)
            .map(|(_, arity)| arity.clone())
    };
    for (src, count) in [
        ("trim()", 0),
        ("custom(1,2)", 2),
        ("custom(1,2,3,4)", 4),
        ("append(1,2,3)", 3),
    ] {
        let p = parse_with_registry(src, lookup).unwrap().bind(&[]).unwrap();
        assert_eq!(
            p.eval_with(&[], &mut |_, args| Ok(Value::Int(args.len() as i64))),
            Ok(Some(Value::Int(count)))
        );
    }
    for src in ["custom(1)", "custom(1,2,3,4,5)", "trim(1)", "append()"] {
        assert_eq!(
            parse_with_registry(src, lookup).unwrap_err().kind,
            Kind::Arity
        );
    }
    assert_eq!(parse("trim()").unwrap_err().kind, Kind::Arity);
    assert_eq!(parse("custom(1,2)").unwrap_err().kind, Kind::UnknownName);
}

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
        "str:trim",
        "str:upper",
        "str:lower",
        "len",
        "str:len",
        "str:is_empty",
        "str:take",
        "str:drop",
        "str:reverse",
        "str:concat",
        "str:contains",
        "str:substr",
        "str:split",
        "str:starts_with",
        "str:ends_with",
        "str:replace",
        "str:truncate",
        "str:wordcount",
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
        "contains",
        "concat",
        "take",
        "drop",
        "is_empty",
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
    assert!(registered("str:md5"));
    assert!(registered("str:sha256"));
    assert!(registered("str:base64"));
    assert!(registered("str:unbase64"));
}
#[test]
fn test_datetime_functions_registered() {
    assert!(registered("date:now"));
    assert!(registered("date:parse"));
    assert!(registered("date:format"));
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
    assert!(registered("str:regex_match"));
    assert!(registered("str:regex_extract"));
    assert!(registered("str:regex_replace"));
}
#[test]
fn test_io_functions_registered() {
    assert!(registered("print"));
    assert!(registered("eprint"));
}
#[test]
fn test_call_trim() {
    let result = call("str:trim", &[Value::Text("  hello  ".into())]).unwrap();
    assert_eq!(result, Value::Text("hello".into()));
}
#[test]
fn test_call_upper() {
    let result = call("str:upper", &[Value::Text("hello".into())]).unwrap();
    assert_eq!(result, Value::Text("HELLO".into()));
}
#[test]
fn test_call_len() {
    let args = [Value::Text("hello".into())];
    assert_eq!(call("len", &args).unwrap(), Value::Int(1));
    assert_eq!(call("str:len", &args).unwrap(), Value::Int(5));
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
    let list = Value::List(
        [
            Value::Text("a".into()),
            Value::Text("b".into()),
            Value::Text("c".into()),
        ]
        .into(),
    );
    let result = call("join", &[list, Value::Text(",".into())]).unwrap();
    assert_eq!(result, Value::Text("a,b,c".into()));
}
#[test]
fn test_call_type() {
    let result = call("type", &[Value::Int(42)]).unwrap();
    assert_eq!(result, Value::Text("int".into()));
}
#[test]
fn test_call_md5() {
    let result = call("str:md5", &[Value::Text("hello".into())]).unwrap();
    assert_eq!(
        result,
        Value::Text("5d41402abc4b2a76b9719d911017c592".into())
    );
}
#[test]
fn test_polymorphic_len_with_list() {
    let list = Value::List([Value::Int(1), Value::Int(2), Value::Int(3)].into());
    let result = call("len", &[list]).unwrap();
    assert_eq!(result, Value::Int(3));
}
#[test]
fn test_polymorphic_is_empty_with_string() {
    let result = call("str:is_empty", &[Value::Text("".into())]).unwrap();
    assert_eq!(result, Value::Bool(true));

    let result = call("str:is_empty", &[Value::Text("hello".into())]).unwrap();
    assert_eq!(result, Value::Bool(false));
}
#[test]
fn test_polymorphic_is_empty_with_list() {
    let empty_list = Value::List([].into());
    let result = call("is_empty", &[empty_list]).unwrap();
    assert_eq!(result, Value::Bool(true));

    let non_empty_list = Value::List([Value::Int(1)].into());
    let result = call("is_empty", &[non_empty_list]).unwrap();
    assert_eq!(result, Value::Bool(false));
}
#[test]
fn test_polymorphic_contains_with_string() {
    let result = call(
        "str:contains",
        &[
            Value::Text("hello world".into()),
            Value::Text("world".into()),
        ],
    )
    .unwrap();
    assert_eq!(result, Value::Bool(true));
}
#[test]
fn test_polymorphic_contains_with_list() {
    let list = Value::List([Value::Int(1), Value::Int(2), Value::Int(3)].into());
    let result = call("contains", &[list, Value::Int(2)]).unwrap();
    assert_eq!(result, Value::Bool(true));

    let list = Value::List([Value::Int(1), Value::Int(2), Value::Int(3)].into());
    let result = call("contains", &[list, Value::Int(5)]).unwrap();
    assert_eq!(result, Value::Bool(false));
}
#[test]
fn test_polymorphic_take_with_string() {
    let result =
        call("str:take", &[Value::Text("hello".into()), Value::Int(3)]).unwrap();
    assert_eq!(result, Value::Text("hel".into()));
}
#[test]
fn test_polymorphic_take_with_list() {
    let list =
        Value::List([Value::Int(1), Value::Int(2), Value::Int(3), Value::Int(4)].into());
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
        call("str:drop", &[Value::Text("hello".into()), Value::Int(2)]).unwrap();
    assert_eq!(result, Value::Text("llo".into()));
}
#[test]
fn test_polymorphic_drop_with_list() {
    let list =
        Value::List([Value::Int(1), Value::Int(2), Value::Int(3), Value::Int(4)].into());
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
        "str:concat",
        &[
            Value::Text("hello".into()),
            Value::Text(" ".into()),
            Value::Text("world".into()),
        ],
    )
    .unwrap();
    assert_eq!(result, Value::Text("hello world".into()));
}
#[test]
fn test_polymorphic_concat_with_lists() {
    let list1 = Value::List([Value::Int(1), Value::Int(2)].into());
    let list2 = Value::List([Value::Int(3), Value::Int(4)].into());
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
        ("str:trim", 1..=1),
        ("slice", 2..=2),
        ("zip", 2..=usize::MAX),
        ("range", 2..=2),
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
    assert_eq!(builtin_arity("trim"), None);
    assert_eq!(builtin_arity("len"), Some(1..=1));
    assert_eq!(builtin_arity("date:now"), None);
    let signatures = [
        ("trim", 0..=0),
        ("len", 0..=0),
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
        ("len()", 0),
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
    for src in [
        "custom(1)",
        "custom(1,2,3,4,5)",
        "trim(1)",
        "len(1)",
        "append()",
    ] {
        assert_eq!(
            parse_with_registry(src, lookup).unwrap_err().kind,
            Kind::Arity
        );
    }
    assert_eq!(parse("trim()").unwrap_err().kind, Kind::UnknownName);
    assert_eq!(parse("len()").unwrap_err().kind, Kind::Arity);
    assert_eq!(parse("custom(1,2)").unwrap_err().kind, Kind::UnknownName);
}

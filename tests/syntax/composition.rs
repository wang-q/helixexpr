//! CEL-Go's parser fuzz tests compare parsers, and JSONata's parser-recovery.js
//! edits partial programs. Keep the inputs deterministic and check them under
//! HelixExpr's grammar, including its separate executable and syntax APIs.
use super::*;
use helixexpr::ParseCache;
use test_case::test_case;

// A fully grouped inner expression may lose parentheses only when the next
// enclosing operator would still bind to the same operand. Include contexts
// whose meaning depends on the caller's scope, such as (_) and @x.
const CONTEXTS: &[&str] = &[
    "-(□)",
    "not (□)",
    "(□)**2",
    "2**(□)",
    "(□)+2",
    "1-(□)",
    "(□) == 2",
    "1 and (□)",
    "(□) as @x",
    "x=>(□)",
    "(□) | abs()",
    "1 | if(true,_,(□))",
    "(□):'q'",
    "(□)(2)",
    "@x(□)",
    "[(□),@x]",
    "if(false,(□),@x)",
    "{ 1 as @x; (□) }",
    "{ (□); @x; }",
];

#[test_case("-9223372036854775808"; "folded minimum")]
#[test_case("1e309"; "infinite literal")]
#[test_case("-0.0"; "signed zero")]
#[test_case("q('\"\\)\\\\)"; "both quotes and delimiters")]
#[test_case("@'__index'"; "quoted stream name")]
#[test_case("@'x'"; "lookup under shadowing")]
#[test_case("@'q'(2)"; "quoted callable")]
#[test_case("q (2)"; "host q")]
#[test_case("(@f)(1):q (2)"; "applied field")]
#[test_case("(_)=>@_"; "underscore parameter")]
#[test_case("(x,y)=>@x+@y"; "two parameters")]
#[test_case("1 as @x | abs()"; "bound pipeline")]
#[test_case("1 | max(_,_)"; "repeated placeholder")]
#[test_case("not 1 == 2"; "low precedence prefix")]
#[test_case("{ 1 as @x; @x+1 }"; "block with a tail")]
#[test_case("{ (_)=>@_; }"; "block ending in a discarded function")]
fn display_in_nested_contexts(atom: &str) {
    for inner in CONTEXTS {
        let operand = inner.replace('□', atom);
        for outer in CONTEXTS {
            let source = outer.replace('□', &operand);
            let tree = parse(&source).expect(&source);
            let checked = helixexpr::parse_with_registry(&source, |_| None);
            let pair = helixexpr::parse_with_result_ast(&source, |_| None);
            match (checked, pair) {
                (Ok(program), Ok((combined, written))) => {
                    assert_eq!(tree.result_expr(), written.as_ref(), "{source}");
                    assert_eq!(program.references(), combined.references(), "{source}");
                }
                (Err(before), Err(after)) => assert_eq!(before, after, "{source}"),
                other => panic!("inconsistent checked parsers for {source}: {other:?}"),
            }
            let shown = tree.format();
            let reread =
                parse(&shown).unwrap_or_else(|e| panic!("{source} -> {shown}: {e:?}"));
            assert_eq!(reread, tree, "{source} -> {shown}");
            assert_eq!(reread.format(), shown, "{source}");
        }
    }
}

#[test_case(-0.0, "(-0.0)**2", 0.0; "negative zero")]
#[test_case(f64::NEG_INFINITY, "(-Inf)**2", f64::INFINITY; "negative infinity")]
fn a_constructed_negative_float_is_grouped_as_the_base(
    base: f64,
    grouped: &str,
    squared: f64,
) {
    // A client can construct a signed Float directly. In source, a leading
    // sign at this position otherwise applies to the whole power.
    let tree = Expr::binary(BinaryOp::Pow, Expr::float(base), Expr::int(2));
    let shown = tree.format();
    assert_eq!(parse(&shown).unwrap(), parse(grouped).unwrap(), "{shown}");
    value(&shown, Value::Float(squared));
}

// No proper prefix can close the outer group. Every cut is a UTF-8 boundary.
// Try them again after caching the full source to catch cross-source reuse.
#[test_case("(@'中//文' + @价格)"; "quoted and named input")]
#[test_case("([1, // ] ) 😀\r\n 2.5e-3, @2])"; "comment and exponent")]
#[test_case("(map([1,2],x=>@x**2) | sum())"; "map and pipeline")]
#[test_case("((x=>y=>@x+@y)(2)(3))"; "curried application")]
#[test_case("([['q',x=>@x]]:'q'(7))"; "field application")]
#[test_case("(1 | if(true,_,2 as @x))"; "binding in a pipe branch")]
#[test_case("(q(中\\)😀\\\\))"; "escaped delimiters")]
#[test_case("(fmt('%(@价格)',1))"; "named template reference")]
#[test_case("{ @中 as @名; // ; } 😀\n { @名; }; @名 }"; "nested blocks")]
fn truncate_and_restore(source: &str) {
    let mut cache = ParseCache::default();
    for cached in [0, 1] {
        for (end, _) in source.char_indices() {
            let part = &source[..end];
            let error = parse(part).expect_err(part);
            assert_eq!(error.kind, Kind::Syntax, "{part:?}");
            assert!(
                part.get(error.span.clone()).is_some(),
                "{part:?}: {error:?}"
            );
            assert_eq!(helixexpr::parse(part).expect_err(part), error, "{part:?}");
            assert_eq!(cache.parse(part).expect_err(part), error, "{part:?}");
        }
        assert_eq!(cache.len(), cached);
        cache.parse(source).expect(source);
        display::round_trip(&parse(source).unwrap());
        assert_eq!(cache.len(), 1);
    }
}

// Some prefixes end at complete programs, others end in an unfinished token,
// and a complete syntax tree can still fail static call checks.
#[test_case("// 中\n@源 as @x; (@x | max(_, @'甲 乙')) // ®\n;", None; "comments and names")]
#[test_case("(x=>@x+@中) as @f; [@f(1), @f(1,2)]", Some(Kind::Arity); "alias with extra argument")]
#[test_case("q(😀\\)\\\\) as @名; fmt('%(@名) %(@外)',@1)", None; "escaped delimiter and hidden reads")]
#[test_case("(@列 | map(x=>@x:'名') | first()) as @__值; @__值", None; "fields and session target")]
#[test_case("1 as @x; if(false,missing(@中),@x)", Some(Kind::UnknownName); "unselected invalid call")]
#[test_case("(@中 | if(true,_,2)) | max(_, @外 | abs())", None; "nested placeholders")]
#[test_case("1; { [1,2] as [@甲,@乙]; @甲+@乙 } as @总; @总", None; "destructure in a block")]
#[test_case("if(true,1,{ @列; abs() })", Some(Kind::Arity); "invalid call in skipped block")]
#[test_case("1 | missing(宽=_, 高=(2+3)*4)", Some(Kind::UnknownName); "unknown call with options")]
#[test_case("window([],1,步长=abs())", Some(Kind::Arity); "inner error in unknown option")]
fn complete_and_truncated_programs_agree_across_entry_points(
    source: &str,
    problem: Option<Kind>,
) {
    for end in source.char_indices().map(|(i, _)| i).chain([source.len()]) {
        let part = &source[..end];
        let syntax = parse(part);
        if let Ok(tree) = &syntax {
            display::round_trip(tree);
        }
        let checked = helixexpr::parse(part);
        let recorded = helixexpr::parse_with_result_ast(part, |_| None);
        if end == source.len() {
            assert!(syntax.is_ok());
            assert_eq!(checked.as_ref().err().map(|e| e.kind), problem);
        }
        match checked {
            Ok(expr) => {
                let (other, result) = recorded.expect(part);
                assert_eq!(expr.references(), other.references(), "{part:?}");
                assert_eq!(
                    result.as_ref(),
                    syntax.expect(part).result_expr(),
                    "{part:?}"
                );
            }
            Err(error) => {
                assert_eq!(recorded.expect_err(part), error, "{part:?}");
                assert!(
                    part.get(error.span.clone()).is_some(),
                    "{part:?}: {error:?}"
                );
                // A closed inner call can fail its signature check before
                // the syntax-only reader reaches an unfinished outer call.
                if error.kind == Kind::Syntax {
                    assert_eq!(syntax.expect_err(part), error, "{part:?}");
                }
            }
        }
    }
}

#[test]
fn inner_call_is_checked_before_the_outer_closing_parenthesis() {
    let source = "1 as @x; if(false,missing(@中)";
    assert_eq!(
        parse(source).unwrap_err(),
        Error {
            kind: Kind::Syntax,
            span: 31..31
        }
    );
    let error = Error {
        kind: Kind::UnknownName,
        span: 18..25,
    };
    assert_eq!(helixexpr::parse(source).unwrap_err(), error);
    assert_eq!(
        helixexpr::parse_with_result_ast(source, |_| None).unwrap_err(),
        error
    );
}

#[test_case("(x=>@x+1) as @f; [@f(1),(@f)(2),3|@f(),4|@f(_)]",Some(Value::List([Value::Int(2),Value::Int(3),Value::Int(4),Value::Int(5)].into())); "direct aliases and applications")]
#[test_case("1 as @x; fmt('%(@x) %()',3 as @x)",Some(Value::Text("1 3".into())); "hidden capture before argument binding")]
#[test_case("2 | fmt('%() %(@1)',_)",Some(Value::Text("2 7".into())); "explicit pipe with hidden capture")]
#[test_case("((x=>y=>@x+@y)(2))(3) as @price",Some(Value::Int(5)); "mutation target of a nested application")]
#[test_case("map([1,2],x=>@x+@1) | sum();",None; "statement with no result")]
#[test_case("1 | max(_,2 | max(_,3),_)",Some(Value::Int(3)); "nested pipe slots")]
fn checked_syntax_is_captured_before_lowering(source: &str, result: Option<Value>) {
    let written = parse(source).unwrap();
    let (e, recorded) = helixexpr::parse_with_result_ast(source, |_| None).unwrap();
    assert_eq!(recorded.as_ref(), written.result_expr());
    assert_eq!(e.returns_value(), result.is_some());
    let headers = ["id".to_owned()];
    if let Some(result) = recorded {
        assert_eq!(
            result.header_names(&headers),
            written.header_names(&headers)
        );
        assert_eq!(result.get_mutate_target(), written.get_mutate_target());
    }
    let p = e.bind_row(&["id"], &[]).unwrap();
    for q in [&p, &p.optimized()] {
        assert_eq!(q.eval_row(&["7"]), Ok(result.clone()));
    }
}

fn many_external_bindings(prefix: &str) -> String {
    use std::fmt::Write;
    let mut source = prefix.to_owned();
    // Repeated lookups miss the locals, even though each statement binds one.
    for i in 0..640 {
        writeln!(source, "@源 as @field{i};").unwrap();
    }
    source
}

#[test]
fn large_scopes_restore_shadowed_names_after_nested_blocks() {
    let mut source = many_external_bindings("1 as @名; (a=>@a+10) as @f;");
    source.push_str(
        "[(名=>[if(true,2 as @名,0),@名,(名=>@名)(3),@名])(4), \
         false and (5 as @名), if(true,7 as @新,0), \
         { (a=>@a*2) as @f; 5 as @名; @f(@名) }, @名, @f(2), @新]",
    );
    let syntax = parse(&source).unwrap();
    let (expr, tree) = helixexpr::parse_with_result_ast(&source, |_| None).unwrap();
    assert_eq!(tree.as_ref(), syntax.result_expr());
    let refs = expr.references();
    assert_eq!(refs.len(), 641);
    assert!(refs[..640].iter().all(|r| r.spelling == "@源"));
    assert_eq!(refs[640].spelling, "@新");
    use Value::{Bool, Int, List};
    let expected = List(
        [
            List([Int(2), Int(4), Int(3), Int(4)].into()),
            Bool(false),
            Int(7),
            Int(10),
            Int(1),
            Int(12),
            Int(9),
        ]
        .into(),
    );
    let p = expr.bind(&["新", "源"]).unwrap();
    for program in [&p, &p.optimized()] {
        assert_eq!(program.eval(&[Int(9), Int(7)]), Ok(Some(expected.clone())));
    }
}

#[test]
fn large_scopes_resolve_hidden_format_captures_before_argument_bindings() {
    let mut source = many_external_bindings("1 as @名;");
    source.push_str("[fmt('%(@名) %() %() %(@外)',2 as @名,3 as @外),@名,@外]");
    let expr = helixexpr::parse(&source).unwrap();
    let refs = expr.references();
    let capture = refs.last().unwrap();
    assert_eq!(refs.len(), 641);
    assert_eq!(capture.spelling, "@外");
    assert_eq!(capture.span.start, source.find("%(@外)").unwrap() + 2);
    use Value::{Int, List, Text};
    let p = expr.bind(&["源", "外"]).unwrap();
    for program in [&p, &p.optimized()] {
        assert_eq!(
            program.eval(&[Int(7), Int(4)]),
            Ok(Some(List([Text("1 2 3 4".into()), Int(2), Int(3)].into()))),
        );
    }
}

#[test]
fn large_scopes_keep_the_arity_of_earlier_function_aliases() {
    let mut source = many_external_bindings("(x=>@x) as @函数;");
    source.push_str("@函数()");
    let at = source.rfind("@函数").unwrap();
    let error = Error {
        kind: Kind::Arity,
        span: at..at + "@函数".len(),
    };
    assert!(parse(&source).is_ok());
    assert_eq!(helixexpr::parse(&source).unwrap_err(), error);
    assert_eq!(
        helixexpr::parse_with_result_ast(&source, |_| None).unwrap_err(),
        error
    );
}

#[test_case("unregistered(1)",Kind::UnknownName,0..12; "host not registered")]
#[test_case("(x=>@x) as @f; @f()",Kind::Arity,15..17; "known alias")]
#[test_case("2 | abs(_,3)",Kind::Arity,4..7; "explicit pipe")]
#[test_case("map([], (x,y)=>@x)",Kind::Arity,0..3; "known callback")]
#[test_case("if(false,abs(),2)",Kind::Arity,9..12; "dead call")]
fn recording_syntax_does_not_bypass_signatures(
    source: &str,
    kind: Kind,
    span: Range<usize>,
) {
    parse(source).unwrap();
    let error = Error { kind, span };
    assert_eq!(helixexpr::parse(source).unwrap_err(), error);
    assert_eq!(
        helixexpr::parse_with_result_ast(source, |_| None).unwrap_err(),
        error
    );
}

#[test]
fn a_host_conditional_is_resolved_once_before_its_arguments_for_both_outputs() {
    let src = "[if(mark(1),2 as @x,@x), @x]";
    let lookups = std::cell::RefCell::new(Vec::new());
    let (expr, tree) = helixexpr::parse_with_result_ast(src, |name| {
        lookups.borrow_mut().push(name.to_owned());
        match name {
            "if" => Some(3..=3),
            "mark" => Some(1..=1),
            _ => None,
        }
    })
    .unwrap();
    assert_eq!(*lookups.borrow(), ["if", "mark"]);
    let Some(Expr::List(items)) = tree else {
        unreachable!()
    };
    let Expr::Call { args, .. } = &items[0] else {
        unreachable!()
    };
    assert_eq!(args[2], Expr::Variable("x".into()));
    assert_eq!(items[1], args[2]);
    let Expr::List(unchecked) = parse(src).unwrap() else {
        unreachable!()
    };
    assert_eq!(unchecked[1], Expr::col_name("x"));
    let p = expr.bind(&[]).unwrap();
    let mut calls = Vec::new();
    assert_eq!(
        p.eval_with(&[], &mut |name, args| {
            calls.push(name.to_owned());
            Ok(args[0].clone())
        }),
        Ok(Some(Value::List([Value::Int(1), Value::Int(2)].into())))
    );
    assert_eq!(calls, ["mark", "if"]);
}

#[test]
fn host_default_evaluates_both_arguments_in_the_callers_scope() {
    let src = "[default(1,mark(2) as @x),@x]";
    let lookups = std::cell::RefCell::new(Vec::new());
    let (expr, Some(Expr::List(items))) =
        helixexpr::parse_with_result_ast(src, |name| {
            lookups.borrow_mut().push(name.to_owned());
            match name {
                "default" => Some(2..=2),
                "mark" => Some(1..=1),
                _ => None,
            }
        })
        .unwrap()
    else {
        unreachable!()
    };
    assert_eq!(*lookups.borrow(), ["default", "mark"]);
    assert_eq!(items[1], Expr::Variable("x".into()));
    let Expr::List(unchecked) = parse(src).unwrap() else {
        unreachable!()
    };
    assert_eq!(unchecked[1], Expr::col_name("x"));
    let p = expr.bind(&[]).unwrap();
    let mut calls = Vec::new();
    assert_eq!(
        p.eval_with(&[], &mut |name, args| {
            calls.push(name.to_owned());
            Ok(args[0].clone())
        }),
        Ok(Some(Value::List([Value::Int(1), Value::Int(2)].into())))
    );
    assert_eq!(calls, ["mark", "default"]);
}

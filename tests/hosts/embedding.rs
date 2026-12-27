use helixexpr::{Kind, Value::*, embed::Source, parse};
use test_case::test_case;

#[test_case("str:lt('10','2')", " eq next"; "text comparison followed by a host word")]
#[test_case("max(1,2)", ",3)"; "argument delimiter")]
#[test_case("{ 3 as @数; pow(@数,2) }", "   width=4"; "local block")]
#[test_case("[1,2] | map(n => @n + 1) | sum()", "; x"; "pipeline")]
#[test_case("q(a,b; // none)", " #0ff"; "raw text")]
#[test_case("if(true,3,item([],0))", " // other\n)"; "lazy branch")]
#[test_case("([x,y] => @x - @y) ([5,3])", " ]"; "spaced call")]
#[test_case("((1 + 2 * 3)) as @n", " key='"; "unrelated incomplete text")]
#[test_case("date:parse('0','%s')", " eq next"; "date parse followed by a host word")]
fn a_prefix_keeps_its_original_offsets_and_values(value: &str, suffix: &str) {
    let head = "圆 #123456 (\u{3000}";
    let text = format!("{head}{value}{suffix}");
    let source = Source::new(&text);
    let (expr, end) = source.prefix(head.len()).unwrap();
    assert_eq!(end, head.len() + value.len());
    let expected = parse(value).unwrap().bind(&[]).unwrap().eval_bindings(&[]);
    let p = expr.bind(&[]).unwrap();
    for program in [&p, &p.optimized()] {
        assert_eq!(program.eval_bindings(&[]), expected);
    }
}

#[test]
fn one_tokenization_can_serve_several_slots_and_registered_calls() {
    let text = "点 @距 + twice(3), // @x\n q(,;) #bad";
    let source = Source::new(text);
    let tokens: Vec<_> = source.tokens().collect();
    assert_eq!(tokens[1], (4, "@距"));
    assert_eq!(tokens[8].1, "q(,;)");
    let (expr, end) = source
        .prefix_with(4, |name| (name == "twice").then_some(1..=1), |_| false)
        .unwrap();
    assert_eq!(end, text.find(',').unwrap());
    assert_eq!(expr.bind(&[]).unwrap_err().span, 4..8);
    let p = expr.bind(&["距"]).unwrap();
    let mut calls = 0;
    let result = p.eval_with(&[Int(2)], &mut |name, args| {
        calls += 1;
        assert_eq!((name, args), ("twice", &[Int(3)][..]));
        Ok(Int(6))
    });
    assert_eq!(result, Ok(Some(Int(8))));
    assert_eq!(calls, 1);
    let (expr, end) = source.prefix(end + 1).unwrap();
    assert_eq!(&text[end..], " #bad");
    assert_eq!(
        expr.bind(&[]).unwrap().eval(&[]),
        Ok(Some(Text(",;".into())))
    );
}

#[test]
fn host_boundaries_apply_only_after_an_outer_operand() {
    for (value, tail) in [
        ("@p", " (3,4)"),
        ("@p", " ++(3,4)"),
        ("@p", " |- (3,4)"),
        ("max(1+2,3)", " +(3,4)"),
        ("1 + 2 * (3 + 4)", ":30"),
        ("(x => @x + 1)(3)", " +[4,5]"),
    ] {
        let input = format!("{value}{tail}");
        let source = Source::new(&input);
        let mut seen = Vec::new();
        let (_, end) = source
            .prefix_with(
                0,
                |_| None,
                |at| {
                    seen.push(at);
                    at >= value.len()
                },
            )
            .unwrap();
        assert_eq!(end, value.len(), "{input}");
        assert_eq!(seen.iter().filter(|&&at| at >= end).count(), 1);
        if value.starts_with("max") {
            assert_eq!(seen, [value.len() + 1]);
        }
    }
}

#[test_case("1+,2", ",", Kind::Syntax; "missing right operand")]
#[test_case("1++2", "++", Kind::Syntax; "reserved sign")]
#[test_case("1.abc", ".", Kind::Syntax; "invalid dot")]
#[test_case("max(1,)", ")", Kind::Syntax; "truncated call")]
#[test_case("unknown(1)", "unknown", Kind::UnknownName; "unknown call")]
#[test_case("if(true,1,abs())", "abs", Kind::Arity; "unselected branch")]
#[test_case("@", "@", Kind::Syntax; "bare at")]
#[test_case("'bad", "'", Kind::Syntax; "unterminated literal")]
#[test_case("q(1+(2))", "(", Kind::Syntax; "unescaped raw delimiter")]
fn incomplete_input_does_not_fall_back_to_a_shorter_value(
    expr: &str,
    token: &str,
    kind: Kind,
) {
    let text = format!("中文 {expr}");
    let error = Source::new(&text).prefix(7).unwrap_err();
    assert_eq!(error.kind, kind);
    assert_eq!(&text[error.span], token);
}

#[test]
fn boundaries_cannot_split_arguments_of_a_function_value() {
    for value in ["@f(1 + 2)", "(x => @x)(1 + 2)", "{ x => @x } (1 + 2)"] {
        let input = format!("{value} + (3,4)");
        let (_, end) = Source::new(&input)
            .prefix_with(0, |_| None, |at| input[at..].starts_with('+'))
            .unwrap();
        assert_eq!(end, value.len(), "{input}");
    }
}

#[test]
fn malformed_boundaries_and_partial_tokens_are_errors() {
    let text = "中文 123";
    let source = Source::new(text);
    for start in [1, 3, 8, text.len(), usize::MAX] {
        let error = source.prefix(start).unwrap_err();
        assert_eq!(error.kind, Kind::Syntax);
        assert!(text.get(error.span).is_some());
    }
    for text in ["q(a(", "@'", "a | @(", "1:’", "1:'", "1 | @()", "1 | q("] {
        assert!(Source::new(text).prefix(0).is_err(), "{text}");
    }
    assert!(
        Source::new("1+,2")
            .prefix_with(0, |_| None, |i| i == 2)
            .is_err()
    );
}

#[test]
fn scoped_layout_keeps_locals_columns_and_extra_inputs_distinct() {
    let text = r#"字 [@x, @"x", @1, @2, @__数, @"__数", @0, @extra, @y]"#;
    let (expr, _) = Source::new(text).prefix("字 ".len()).unwrap();
    let headers = ["x", "x", "__数", "y"];
    let p = expr
        .bind_scoped(Some(&headers), &["extra", "x", "y"], &["x", "__数"])
        .unwrap();
    let inputs = (0..10).map(Int).collect::<Vec<_>>();
    let expected = List([8, 8, 1, 2, 9, 3, 0, 5, 4].map(Int).into());
    for program in [&p, &p.optimized()] {
        assert_eq!(program.eval(&inputs), Ok(Some(expected.clone())));
        assert_eq!(program.input_indices(), [0, 1, 2, 3, 4, 5, 8, 9]);
    }
}

#[test]
fn scoped_layout_without_a_row_retains_the_original_named_input() {
    let expr = parse(r#"@__x + @"__x" + @y"#).unwrap();
    let p = expr.bind_scoped(None, &["__x", "y"], &["__x"]).unwrap();
    assert_eq!(p.eval(&[Int(1), Int(10), Int(100)]), Ok(Some(Int(111))));
    let p = expr.bind_scoped(None, &["__x", "y"], &[]).unwrap();
    assert_eq!(p.eval(&[Int(1), Int(10)]), Ok(Some(Int(12))));
}

#[test]
fn a_quoted_stream_column_cannot_fall_back_to_a_local() {
    let text = r#"段 if(true,@__数,@"__数")"#;
    let (expr, _) = Source::new(text).prefix("段 ".len()).unwrap();
    for err in [
        expr.bind_scoped(None, &[], &["__数"]).unwrap_err(),
        expr.bind_scoped(Some(&["other"]), &["__数"], &["__数"])
            .unwrap_err(),
    ] {
        assert_eq!(err.kind, Kind::UnknownName);
        assert_eq!(err.span, text.find("@\"").unwrap()..text.len() - 1);
    }
}

#[test]
fn a_whole_program_can_use_the_same_tokens_as_the_host() {
    let text = "2 as @n; twice(@n)";
    let doc = Source::new(text);
    let p = doc
        .program_with_registry(|name| (name == "twice").then_some(1..=1))
        .unwrap()
        .bind(&[])
        .unwrap();
    assert_eq!(p.eval_with(&[], &mut |_, _| Ok(Int(4))), Ok(Some(Int(4))));
    assert_eq!(doc.prefix(0).unwrap().1, text.find(';').unwrap());
    for sample in ["1 #", "1 + @", "q(bad(", "@'x", "1..2", "2;", "1++2"] {
        let doc = Source::new(sample);
        assert_eq!(
            doc.program_with_registry(|_| None).is_ok(),
            parse(sample).is_ok()
        );
    }
}

#[test]
fn embedded_binding_targets_use_the_program_grammar_and_byte_offsets() {
    use helixexpr::ast::Pattern;
    for (target, pattern) in [
        ("@项", Pattern::Name("项".into())),
        (
            "[ @项, // a\n @__数 ]",
            Pattern::List(vec!["项".into(), "__数".into()]),
        ),
    ] {
        let text = format!("项 as {target} {{ }}");
        let doc = Source::new(&text);
        let (got, end) = doc.binding_target("项 as".len()).unwrap();
        assert_eq!(got, pattern);
        assert_eq!(&text[end..], " { }");
    }
    for target in [
        "[]",
        "[a,b]",
        "[@a,]",
        "[@数,@数]",
        "@2",
        "@'x'",
        "[@x,[@y]]",
    ] {
        let text = format!("1 as {target}");
        let doc = Source::new(&text);
        let error = doc.binding_target(4).unwrap_err();
        assert_eq!(error, parse(&text).unwrap_err(), "{text}");
    }
}

#[test]
fn an_embedded_field_key_uses_the_same_token_rules_as_a_selector() {
    for (word, expected) in [
        ("计数", Some("计数")),
        ("q", Some("q")),
        ("q(键)", None),
        ("'unit price'", Some("unit price")),
        (r#""null""#, Some("null")),
        (r#""a\t""#, Some(r"a\t")),
        ("''", Some("")),
        ("null", None),
        ("as", None),
        ("@angle", None),
        ("-", None),
        ("45", None),
        ("'", None),
        ("", None),
    ] {
        let source = format!("@r:{word}");
        assert_eq!(helixexpr::embed::field_key(word), expected);
        assert_eq!(parse(&source).is_ok(), expected.is_some(), "{source}");
    }
}

#[test]
fn infix_operators_include_pipes_and_bindings_but_exclude_postfix_calls() {
    for word in ["<=", "and", "|", "as"] {
        assert!(helixexpr::embed::is_infix(word));
    }
    for word in [
        "(", ":", "=>", "++", "**", "not", "let", "#", "eq", "ne", "lt", "le", "gt",
        "ge",
    ] {
        assert!(!helixexpr::embed::is_infix(word));
    }
}

fn parts(text: &str) -> Vec<std::ops::Range<usize>> {
    let mut start = 0;
    text.split(" # ")
        .map(|part| {
            let range = start..start + part.len();
            start = range.end + 3;
            range
        })
        .collect()
}

#[test_case("str:lt as @cmp;", "str:eq('中','中') and @cmp('10','2')",
    "str", ["lt", "eq"], Bool(true); "text comparison")]
#[test_case("date:parse as @read;", "date:format(@read('0','%s'),'%F')",
    "date", ["parse", "format"], Text("1970-01-01".into()); "date reader")]
fn qualified_calls_and_function_values_can_start_separate_host_segments(
    binding: &str,
    call: &str,
    namespace: &str,
    members: [&str; 2],
    expected: helixexpr::Value,
) {
    let text = format!("{binding} draw circle([0,0],1); {call}");
    let source = Source::new(&text);
    let ranges = [0..binding.len(), text.len() - call.len()..text.len()];
    for (range, member) in ranges.iter().zip(members) {
        let head: Vec<_> = source
            .tokens()
            .skip_while(|(at, _)| *at < range.start)
            .take(3)
            .map(|(_, word)| word)
            .collect();
        assert_eq!(head, [namespace, ":", member]);
    }
    let expr = source.sequence_with(&ranges, |_| None).unwrap();
    let p = expr.bind(&[]).unwrap();
    for program in [&p, &p.optimized()] {
        let mut results = Vec::new();
        program
            .eval_segments_with(&[], &mut |_, _| unreachable!(), |e| {
                results.push(e.result)
            })
            .unwrap();
        assert_eq!(results, [None, Some(expected.clone())]);
    }
}

#[test]
fn segments_share_lexical_slots_and_report_changes_in_order() {
    let text =
        "tap(@输入) as @数; (x => @数 + @x) as @f; # 4 as @数; # [@f(2), @数] as @pair";
    let expr = Source::new(text)
        .sequence_with(&parts(text), |n| (n == "tap").then_some(1..=1))
        .unwrap();
    let refs = expr.references();
    assert_eq!(refs.len(), 2);
    assert_eq!(refs[0].spelling, "tap");
    assert_eq!(refs[1].spelling, "@输入");
    let p = expr.bind(&["输入"]).unwrap();
    for program in [&p, &p.optimized()] {
        let mut calls = 0;
        let mut steps = Vec::new();
        program
            .eval_segments_with(
                &[Int(7)],
                &mut |_, args| {
                    calls += 1;
                    Ok(args[0].clone())
                },
                |e| steps.push(e),
            )
            .unwrap();
        assert_eq!(calls, 1);
        assert_eq!(steps.len(), 3);
        assert_eq!(steps[0].result, None);
        assert_eq!(steps[0].bindings["数"], Int(7));
        let Lambda(f) = &steps[0].bindings["f"] else {
            panic!()
        };
        assert_eq!(f.call(vec![Int(3)]), Ok(Int(10)));
        assert_eq!(steps[1].bindings.len(), 1);
        assert_eq!(steps[1].bindings["数"], Int(4));
        assert_eq!(steps[2].bindings.len(), 1);
        assert_eq!(steps[2].result, Some(List([Int(9), Int(4)].into())));
        assert_eq!(
            steps[2].bindings["pair"],
            *steps[2].result.as_ref().unwrap()
        );
    }
}

#[test_case("(n=>@n) as @f; # if(true,1,@f())", "@f", Kind::Arity; "direct arity")]
#[test_case("((x,y)=>@y) as @f; # if(true,0,map([], @f))", "map", Kind::Arity; "callback arity")]
#[test_case("item([],0); # @missing", "@missing", Kind::UnknownName; "binding before execution")]
#[test_case("count(range(0,520000)); # count(range(0,520000))", "range", Kind::Limit; "one budget")]
fn segment_errors_use_the_original_span_and_stage(text: &str, word: &str, kind: Kind) {
    let err = Source::new(text)
        .sequence_with(&parts(text), |_| None)
        .and_then(|expr| expr.bind(&[]))
        .and_then(|p| {
            p.eval_segments_with(&[], &mut |_, _| unreachable!(), |_| {})
                .map_err(|e| e.error)
        })
        .unwrap_err();
    assert_eq!(err.kind, kind);
    let start = text.rfind(word).unwrap();
    assert_eq!(err.span, start..start + word.len());
}

#[test]
fn completed_segments_are_observable_before_the_first_execution_error() {
    let text = "1 as @x; # item([],0); # 3";
    let p = Source::new(text)
        .sequence_with(&parts(text), |_| None)
        .unwrap()
        .bind(&[])
        .unwrap();
    let mut outputs = Vec::new();
    let err = p
        .eval_segments_with(&[], &mut |_, _| unreachable!(), |e| outputs.push(e))
        .unwrap_err();
    assert_eq!(outputs.len(), 1);
    assert_eq!(outputs[0].bindings["x"], Int(1));
    assert_eq!(err.error.kind, Kind::Bounds);
}

#[test]
fn segment_boundaries_never_join_operands_or_cut_tokens() {
    let text = "12; () 3; 4";
    let source = Source::new(text);
    let check = |ranges: &[std::ops::Range<usize>]| {
        let err = source.sequence_with(ranges, |_| None).unwrap_err();
        assert_eq!(err.kind, Kind::Syntax, "{ranges:?}");
        assert!(text.get(err.span).is_some());
    };
    check(&[]);
    for range in [0..0, 0..1, 1..3, 4..5, 0..usize::MAX] {
        check(std::slice::from_ref(&range));
    }
    check(&[0..2, 7..9]);
    check(&[0..3, 2..9]);
    check(&[7..9, 0..3]);
    check(&[0..3, 7..8, 10..11]);
    for (text, at) in [
        ("1 + # 2", 3),
        ("(1 # )", 2),
        ("f( # )", 2),
        ("@x | # abs()", 4),
    ] {
        let err = Source::new(text)
            .sequence_with(&parts(text), |_| None)
            .unwrap_err();
        assert_eq!(err.span, at..at, "{text}");
    }
}

#[test]
fn segment_boundaries_keep_the_same_work_for_shared_inputs_and_references() {
    let text = "str:len(@x) as @n; # @n + str:len(@x)";
    let p = Source::new(text)
        .sequence_with(&parts(text), |_| None)
        .unwrap()
        .bind(&["x"])
        .unwrap();
    let inputs = [Text("a".repeat(600000).into())];
    let mut final_result = None;
    p.eval_segments_with(&inputs, &mut |_, _| unreachable!(), |e| {
        final_result = e.result
    })
    .unwrap();
    assert_eq!(final_result, Some(Int(1200000)));
    assert_eq!(p.eval(&inputs), Ok(final_result));
}

#[test]
fn slicing_through_shared_tokens_keeps_valid_utf8_diagnostics() {
    for text in [
        "表 (((3 as @x))) + (@x+1)",
        "0; [@a] | map(([项] => @项))",
        "1 as @x; q(1+(2))",
        "{ [1] as [@a]; [(x=>@x)] }",
    ] {
        let doc = Source::new(text);
        for start in 0..text.len() {
            for end in start..=text.len() {
                let range = start..end;
                if let Err(err) =
                    doc.sequence_with(std::slice::from_ref(&range), |_| None)
                {
                    assert!(text.get(err.span).is_some());
                }
            }
        }
    }
}

#[test]
fn declarations_preserve_only_statically_known_lambda_arities() {
    let text = "(x=>@x) as @f; @f as @alias; # @f as @__f; [@f] as [@g]; 3 as @f;";
    let expr = Source::new(text)
        .sequence_with(&parts(text), |_| None)
        .unwrap();
    assert_eq!(
        expr.declarations(0).collect::<Vec<_>>(),
        [("alias", Some(1)), ("f", Some(1))]
    );
    assert_eq!(
        expr.declarations(1).collect::<Vec<_>>(),
        [("__f", None), ("f", None), ("g", None)]
    );
    assert_eq!(expr.declarations(2).count(), 0);
    let expr = parse("if(true, x => @x, null) as @f").unwrap();
    assert_eq!(expr.declarations(0).collect::<Vec<_>>(), [("f", None)]);
}

#[test]
fn an_enclosing_function_is_checked_before_short_circuiting() {
    let known = |n: &str| (n == "f").then_some(1);
    for (text, word) in [
        ("if(true,1,@f())", "@f"),
        ("if(true,1,@f(错=2))", "@f"),
        ("true or (2 | @f(错=_))", "@f"),
        ("if(true,1,reduce([],0,@f))", "reduce"),
        ("if(true,1,(@f | std:reduce(null,0,_)))", "std:reduce"),
        ("(std:reduce)(null,0,@f)", "("),
        ("true or (2 | @f(1))", "@f"),
    ] {
        let err = Source::new(text)
            .prefix_in(0, known, |_| None, |_| false)
            .unwrap_err();
        assert_eq!(err.kind, Kind::Arity);
        assert_eq!(&text[err.span], word);
    }
    let text = "@f as @alias; # if(true,1,@alias())";
    let err = Source::new(text)
        .sequence_in(&parts(text), known, |_| None)
        .unwrap_err();
    assert_eq!(err.kind, Kind::Arity);
    assert_eq!(&text[err.span], "@alias");

    let text = "std:reduce as @合并; # @f | @合并(null,0,_)";
    let err = Source::new(text)
        .sequence_in(&parts(text), known, |_| None)
        .unwrap_err();
    assert_eq!(err.kind, Kind::Arity);
    let start = text.rfind("@合并").unwrap();
    assert_eq!(err.span, start..start + "@合并".len());

    let text = "@f as @g; # 1 as @f; if(true, @g(2), @f())";
    let expr = Source::new(text)
        .sequence_in(&parts(text), known, |_| None)
        .unwrap();
    assert_eq!(expr.declarations(0).collect::<Vec<_>>(), [("g", Some(1))]);
    let f = parse("x => @x + 1")
        .unwrap()
        .bind(&[])
        .unwrap()
        .eval(&[])
        .unwrap()
        .unwrap();
    let p = expr.bind_scoped(None, &[], &["f"]).unwrap();
    assert_eq!(p.eval(&[f]), Ok(Some(Int(3))));
}

#[test]
fn an_enclosing_arity_leaves_option_names_to_the_function_value() {
    let code = "if(@skip,42,2 | @f(步长=4))";
    let text = format!("图 {code} width=30");
    let start = "图 ".len();
    let doc = Source::new(&text);
    let known = |n: &str| (n == "f").then_some(1);
    let (prefix, end) = doc.prefix_in(start, known, |_| None, |_| false).unwrap();
    assert_eq!(end, start + code.len());
    let range = start..end;
    let sequence = doc.sequence_in(&[range], known, |_| None).unwrap();
    let function = |src: &str| {
        parse(src)
            .unwrap()
            .bind(&[])
            .unwrap()
            .eval(&[])
            .unwrap()
            .unwrap()
    };
    let with_step = function("(x,步长=1)=>@x+@步长");
    let without_step = function("x=>@x");
    let at = text.find("步长").unwrap();
    for expr in [prefix, sequence] {
        let p = expr.bind(&["skip", "f"]).unwrap();
        for p in [&p, &p.optimized()] {
            assert_eq!(
                p.eval(&[Bool(true), without_step.clone()]),
                Ok(Some(Int(42)))
            );
            assert_eq!(p.eval(&[Bool(false), with_step.clone()]), Ok(Some(Int(6))));
            let error = p.eval(&[Bool(false), without_step.clone()]).unwrap_err();
            assert_eq!(
                (error.kind, error.span),
                (Kind::UnknownName, at..at + "步长".len())
            );
        }
    }
}

#[test]
fn observations_aliases_and_the_final_result_share_one_capture() {
    let text = "(x => @x + 1) as @f; # @f as @g; # @f";
    let p = Source::new(text)
        .sequence_with(&parts(text), |_| None)
        .unwrap()
        .bind(&[])
        .unwrap();
    for program in [&p, &p.optimized()] {
        let mut steps = Vec::new();
        program
            .eval_segments_with(&[], &mut |_, _| unreachable!(), |e| steps.push(e))
            .unwrap();
        assert_eq!(steps.len(), 3);
        let f = &steps[0].bindings["f"];
        assert!(matches!(f, Lambda(_)));
        assert_eq!(&steps[1].bindings["g"], f);
        assert_eq!(steps[2].result.as_ref(), Some(f));
        assert!(steps[2].bindings.is_empty());
    }
}

#[test]
fn observing_an_intermediate_function_preserves_the_programs_last_unit_of_work() {
    for tail in [
        r#"str:len(fmt("%(:999974)中中",0)) as @f;"#,
        r#"str:len(fmt("%(:999974)中中",0));"#,
    ] {
        let text = format!("(n => @n) as @f; # {tail}");
        let p = Source::new(&text)
            .sequence_with(&parts(&text), |_| None)
            .unwrap()
            .bind(&[])
            .unwrap();
        for program in [&p, &p.optimized()] {
            let mut outputs = vec![];
            let result =
                program.eval_segments_with(&[], &mut |_, _| unreachable!(), |e| {
                    outputs.push(e)
                });
            let Lambda(f) = &outputs[0].bindings["f"] else {
                panic!()
            };
            assert_eq!(f.call(vec![Int(3)]), Ok(Int(3)));
            match program.eval_bindings(&[]) {
                Ok(expected) => {
                    result.unwrap();
                    assert_eq!(outputs[1], expected);
                }
                Err(expected) => assert_eq!(result.unwrap_err(), expected),
            }
        }
    }
}

#[test_case("2 | @库:转换:加(3)", 5; "implicit")]
#[test_case("2 | @库:转换:加(_,3)", 5; "placeholder")]
#[test_case("2 | @库:转换:加(_,_)", 4; "shared receiver")]
fn field_pipe_in_a_host_slot(body: &str, expected: i64) {
    let library = parse("[['转换',[['加',(x,y)=>@x+@y]]]]")
        .unwrap()
        .bind(&[])
        .unwrap()
        .eval(&[])
        .unwrap()
        .unwrap();
    let input = format!("图形 ({body}:30)");
    let start = "图形 (".len();
    let mut seen = vec![];
    let (expr, end) = Source::new(&input)
        .prefix_in(
            start,
            |_| None,
            |_| panic!("field is not a host call"),
            |at| {
                seen.push(at);
                input[at..].starts_with(':')
            },
        )
        .unwrap();
    assert_eq!(end, start + body.len());
    assert_eq!(seen, [input.find('|').unwrap(), end]);
    let refs = expr.references();
    assert_eq!(refs.len(), 1);
    assert_eq!(&input[refs[0].span.clone()], "@库");
    for expr in [expr, parse(body).unwrap()] {
        let p = expr.bind(&["库"]).unwrap();
        for p in [&p, &p.optimized()] {
            assert_eq!(
                p.eval(std::slice::from_ref(&library)),
                Ok(Some(Int(expected)))
            );
        }
    }
}

#[test]
fn embedded_date_call_stops_before_a_host_colon_and_reads_its_arguments() {
    let text = "date:parse(@s,\"%+\"):30";
    let source = Source::new(text);
    let (expr, end) = source
        .prefix_in(0, |_| None, |_| None, |at| text[at..].starts_with(':'))
        .unwrap();
    assert_eq!(&text[end..], ":30");
    let program = expr.bind(&["s"]).unwrap();
    let expected = DateTime("2024-02-29T17:00:00Z".parse().unwrap());
    for program in [&program, &program.optimized()] {
        assert_eq!(
            program.eval(&[Text("2024-03-01T01:00:00+08:00".into())]),
            Ok(Some(expected.clone()))
        );
    }
}

#[test]
fn embedded_utc_field_call_stops_before_a_host_colon() {
    let text = "date:year(@t):30";
    let source = Source::new(text);
    let (expr, end) = source
        .prefix_in(0, |_| None, |_| None, |at| text[at..].starts_with(':'))
        .unwrap();
    assert_eq!(&text[end..], ":30");
    let program = expr.bind(&["t"]).unwrap();
    let input = DateTime("2024-02-29T00:00:00Z".parse().unwrap());
    for program in [&program, &program.optimized()] {
        assert_eq!(
            program.eval(std::slice::from_ref(&input)),
            Ok(Some(Int(2024)))
        );
    }
}

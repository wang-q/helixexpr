use helixexpr::{
    DateFormatError::{self, InvalidSpecifier, TimezoneName},
    Error, Expression, FormatError, FormatWarning, Kind,
    ReferenceKind::*,
    Session, Value, parse, parse_with_registry, standard,
};
use test_case::test_case;

#[test]
fn external_references_preserve_spelling_and_lookup_mode() {
    let source = r#"[@0,@2,@__file,@__index,@"__index",@__sum]"#;
    let expr = parse(source).unwrap();
    let refs = expr.references();
    let expected = [
        (Row, "@0", 1..3),
        (Column(2), "@2", 4..6),
        (Name("__file"), "@__file", 7..14),
        (Name("__index"), "@__index", 15..23),
        (QuotedColumn("__index"), r#"@"__index""#, 24..34),
        (Name("__sum"), "@__sum", 35..41),
    ];
    assert_eq!(refs.len(), expected.len());
    for (r, (kind, spelling, span)) in refs.iter().zip(expected) {
        assert_eq!((r.kind, r.spelling, &r.span), (kind, spelling, &span));
        assert_eq!(&source[r.span.clone()], spelling);
    }
    let names = ["__index", "__file", "__sum"];
    assert_eq!(
        expr.bind_row(&names, &[]).unwrap().input_indices(),
        &[0, 1, 2, 3]
    );
    let err = Session::new(&expr, &names, &[]).err().unwrap();
    assert_eq!(
        err,
        Error {
            kind: Kind::UnknownName,
            span: 35..41
        }
    );
}

#[test]
fn repeated_references_share_one_bound_input() {
    let expr = parse("@x+@x").unwrap();
    let refs = expr.references();
    assert_eq!(refs.len(), 2);
    for (r, span) in refs.iter().zip([0..2, 3..5]) {
        assert_eq!((r.kind, r.spelling, &r.span), (Name("x"), "@x", &span));
    }
    assert_eq!(expr.bind(&["x"]).unwrap().input_indices(), &[0]);
}

#[test]
fn scope_is_resolved_before_reporting_dependencies() {
    let source = r#"@'unit cost' as @price; (x => @x+@price+@tax) as @f;
        map(@items, @f); 1 as @__s; if(true,1 as @__inner,0);
        fmt("%(@__s) %(@id)",print(@convert(@id)))"#;
    let expr = parse_with_registry(source, standard::arity).unwrap();
    let refs = expr.references();
    assert_eq!(refs[0].spelling, "@'unit cost'");
    assert_eq!(
        refs.iter().map(|r| r.kind).collect::<Vec<_>>(),
        [
            Name("unit cost"),
            Name("tax"),
            Name("items"),
            SessionTarget("__s"),
            Name("id"),
            HostCall("print"),
            Name("convert"),
            Name("id")
        ]
    );
}

#[test]
fn source_order_and_binding_order_can_differ() {
    let expr = parse(r#"fmt("中\n%(@甲)",@乙)"#).unwrap();
    let refs = expr.references();
    assert_eq!(refs.len(), 2);
    assert_eq!((refs[0].spelling, &refs[0].span), ("@甲", &(12..16)));
    assert_eq!((refs[1].spelling, &refs[1].span), ("@乙", &(19..23)));
    assert_eq!(
        expr.bind(&[]).unwrap_err(),
        Error {
            kind: Kind::UnknownName,
            span: 19..23
        }
    );
}

#[test]
fn literal_pattern_warnings_preserve_source_order_and_spans() {
    let source = r#"[str:regex_match("","["), "x" | str:regex_extract("("), str:regex_replace("x","[",""), str:regex_match("","ok")]"#;
    let expr = parse(source).unwrap();
    let warnings = [20..23, 50..53, 78..81].map(|span| Error {
        kind: Kind::Domain,
        span,
    });
    assert_eq!(expr.regex_warnings(), warnings);
    for p in [expr.bind(&[]).unwrap(), expr.bind(&[]).unwrap().optimized()] {
        assert_eq!(
            p.eval(&[]),
            Err(Error {
                kind: Kind::Domain,
                span: 1..16
            })
        );
    }
}

#[test]
fn inspection_leaves_invalid_patterns_lazy() {
    let expr = parse(r#"if(true,1,str:regex_match("x","["))"#).unwrap();
    assert_eq!(
        expr.regex_warnings(),
        [Error {
            kind: Kind::Domain,
            span: 30..33
        }]
    );
    let p = expr.bind(&[]).unwrap();
    assert_eq!(p.eval(&[]), Ok(Some(Value::Int(1))));
    assert_eq!(p.optimized().eval(&[]), Ok(Some(Value::Int(1))));
}

#[test]
fn oversized_literal_pattern_warns_about_the_limit() {
    let expr = parse(r#"str:regex_match("x","a{1000000}")"#).unwrap();
    assert_eq!(
        expr.regex_warnings(),
        [Error {
            kind: Kind::Limit,
            span: 20..32
        }]
    );
}

#[test]
fn inspect_only_builtin_calls_with_literal_patterns() {
    let source = r#"regex_match("x","["); str:regex_extract("x",str:concat("[","")); str:regex_replace("x",@pattern,"")"#;
    let expr =
        parse_with_registry(source, |name| (name == "regex_match").then_some(2..=2))
            .unwrap();
    assert!(expr.regex_warnings().is_empty());
    let refs = expr.references();
    assert_eq!(refs[0].kind, HostCall("regex_match"));
    assert_eq!(refs[1].kind, Name("pattern"));
}

#[test_case("(str:regex_match)('中','[')", "'['", Kind::Domain; "postfix")]
#[test_case("str:regex_extract as @f; '中' | @f('(',group=0)", "'('", Kind::Domain; "alias with group")]
#[test_case("str:regex_replace as @f; 'x' | @f(_,'[','')", "'['", Kind::Domain; "explicit pipe")]
#[test_case("str:regex_match as @f; @f as @g; @g('','a{1000000}')", "'a{1000000}'", Kind::Limit; "alias of alias and limit")]
fn regex_warnings_use_the_literal_at_the_call_site(
    source: &str,
    literal: &str,
    kind: Kind,
) {
    let expr = parse(source).unwrap();
    let start = source.find(literal).unwrap();
    assert_eq!(
        expr.regex_warnings(),
        [Error {
            kind,
            span: start..start + literal.len()
        }]
    );
}

#[test_case("str:regex_match as @f; '[' | @f('x',_)"; "placeholder pattern")]
#[test_case("date:parse as @f; '%Z' | @f('x',_)"; "placeholder format")]
#[test_case("'[' as @p; (str:regex_match)('x',@p)"; "bound text")]
#[test_case("first([str:regex_match])('x','[')"; "selected target")]
#[test_case("date:format as @__f; @__f(0,'%Q')"; "session target")]
#[test_case("str:regex_match as @f; ((x,y)=>false) as @f; @f('x','[')"; "shadowed target")]
#[test_case("((x,y)=>str:regex_match(@x,@y))('x','[')"; "user forwarding function")]
#[test_case("((x,y)=>date:parse(@x,@y))('x','%Z')"; "user forwarding date function")]
#[test_case("other:regex_match as @f; @f('x','['); (other:parse)('x','%Z')"; "qualified host functions")]
fn inspecting_function_values_does_not_evaluate_or_infer_arguments(source: &str) {
    let expr =
        parse_with_registry(source, |name| name.starts_with("other:").then_some(2..=2))
            .unwrap();
    assert!(expr.regex_warnings().is_empty());
    assert!(expr.date_warnings().is_empty());
}

#[test]
fn known_builtins_keep_distinct_literal_warnings_even_with_host_overrides() {
    let source = "str:regex_match as @f; regex_match('','['); @f('','('); str:regex_match('','['); @f('','(')";
    let expr =
        parse_with_registry(source, |name| (name == "regex_match").then_some(2..=2))
            .unwrap();
    assert_eq!(
        expr.regex_warnings(),
        [50..53, 75..78, 87..90].map(|span| Error {
            kind: Kind::Domain,
            span
        })
    );
}

#[test_case("if(false,date:parse('x','%Z'),1)", "'%Z'", TimezoneName; "unselected branch")]
#[test_case("date:parse('中',('时%Q%Z'))", "'时%Q%Z'", InvalidSpecifier; "first invalid directive in grouped format")]
#[test_case("date:format(@t,q(中%))", "q(中%)", InvalidSpecifier; "dangling percent with raw delimiters")]
#[test_case("'x' | date:parse('%Z%Q')", "'%Z%Q'", TimezoneName; "implicit pipe")]
#[test_case("'x' | date:parse(_,'%Z')", "'%Z'", TimezoneName; "placeholder for data")]
#[test_case("date:format(@t,'%Q')", "'%Q'", InvalidSpecifier; "invalid output directive")]
#[test_case("(date:parse)('中','%Z')", "'%Z'", TimezoneName; "postfix parsing")]
#[test_case("date:format as @f; 0 | @f('%Q')", "'%Q'", InvalidSpecifier; "bound formatting pipe")]
#[test_case("date:parse as @f; 'x' | @f(_,'%Z')", "'%Z'", TimezoneName; "bound parsing with placeholder")]
fn date_warnings_follow_the_resolved_literal(
    source: &str,
    literal: &str,
    problem: DateFormatError,
) {
    let expr = parse(source).unwrap();
    let warnings = expr.date_warnings();
    let [warning] = warnings.as_slice() else {
        panic!("{warnings:?}")
    };
    let start = source.find(literal).unwrap();
    assert_eq!(
        warning.error,
        Error {
            kind: Kind::Domain,
            span: start..start + literal.len()
        }
    );
    assert_eq!(warning.problem, problem);
}

#[test_case("date:format(@t,'%Z')"; "zone names allowed in output")]
#[test_case("date:parse('x','%%Z')"; "escaped percent")]
#[test_case("date:parse('x','%F %T %:z')"; "data is not checked")]
#[test_case("date:parse('x',@pattern)"; "column")]
#[test_case("date:parse('x',str:concat('%','Z'))"; "computed format")]
#[test_case("'%Z' | date:parse('x',_)"; "format read through a placeholder")]
#[test_case("date:parse('%Z',123)"; "type check remains dynamic")]
#[test_case("(date:format)(@t,'%Z')"; "output format through reference")]
#[test_case("date:floor(@t,'%Q')"; "floor unit is not a date format")]
fn date_inspection_skips_valid_or_nonliteral_formats(source: &str) {
    assert!(parse(source).unwrap().date_warnings().is_empty());
}

#[test]
fn date_warnings_ignore_host_registrations_and_keep_distinct_occurrences() {
    let source = "[date:parse('','%Z'),date:format(@t,'%Q'),date:parse('','%Z')]";
    let first = source.find("'%Z'").unwrap();
    let second = source.rfind("'%Z'").unwrap();
    let output = source.find("'%Q'").unwrap();
    let expected = [
        (first..first + 4, DateFormatError::TimezoneName),
        (output..output + 4, DateFormatError::InvalidSpecifier),
        (second..second + 4, DateFormatError::TimezoneName),
    ];
    for expr in [
        parse(source).unwrap(),
        parse_with_registry(source, |_| Some(2..=2)).unwrap(),
    ] {
        let warnings = expr.date_warnings();
        let got: Vec<_> = warnings
            .into_iter()
            .map(|warning| (warning.error.span, warning.problem))
            .collect();
        assert_eq!(got, expected);
    }
}

#[test_case(r#"fmt(("%("),1)"#, 5..9; "grouped template")]
#[test_case(r#""%(" | fmt(1)"#, 0..4; "implicit pipe")]
#[test_case(r#"1 | fmt("%(",_)"#, 8..12; "explicit pipe with literal template")]
fn format_warnings_follow_the_resolved_template_argument(
    source: &str,
    span: std::ops::Range<usize>,
) {
    let expr = parse(source).unwrap();
    let warnings = expr.format_warnings();
    let [warning] = warnings.as_slice() else {
        panic!("Expected one warning, got {warnings:?}");
    };
    assert_eq!(
        warning.error,
        Error {
            kind: Kind::Syntax,
            span
        }
    );
    assert_eq!(warning.problem, FormatError::MissingClose(')'));
    assert_eq!(warning.template_offset, 0);
    assert_eq!(&source[warning.error.span.clone()], r#""%(""#);
}

#[test]
fn format_warnings_exclude_captures_from_the_positional_argument_count() {
    let source = r#"fmt("中\n%%:%(@x) %()",1); fmt("%(@x) %()")"#;
    let expr = parse(source).unwrap();
    let warnings = expr.format_warnings();
    let [warning] = warnings.as_slice() else {
        panic!("Expected one warning, got {warnings:?}");
    };
    assert_eq!(warning.error.kind, Kind::Arity);
    assert_eq!(&source[warning.error.span.clone()], r#""%(@x) %()""#);
    assert_eq!(warning.problem, FormatError::MissingArgument(1));
    assert_eq!(warning.template_offset, 6);
}

#[test]
fn named_format_fields_skip_other_at_signs_in_the_source() {
    let source = r#"fmt("中%%(@忽略)\n%[@甲:@>3] %{@乙} %(2) %()",7,8)"#;
    let expr = parse(source).unwrap();
    let refs = expr.references();
    assert_eq!(refs.len(), 2);
    for (reference, name) in refs.iter().zip(["甲", "乙"]) {
        let spelling = format!("@{name}");
        let start = source.find(&spelling).unwrap();
        assert_eq!(reference.kind, Name(name));
        assert_eq!(reference.span, start..start + spelling.len());
    }
    assert!(expr.format_warnings().is_empty());
    let program = expr.bind(&["甲", "乙"]).unwrap();
    for program in [&program, &program.optimized()] {
        assert_eq!(
            program.eval(&[Value::Int(1), Value::Int(2)]),
            Ok(Some(Value::Text("中%(@忽略)\n@@1 2 8 7".into())))
        );
    }
}

#[test]
fn invalid_position_does_not_hide_the_next_capture_in_a_skipped_branch() {
    let expr = parse(r#"if(true,1,fmt("%(0)%(@missing)"))"#).unwrap();
    let warnings = expr.format_warnings();
    assert_eq!(warnings.len(), 1);
    assert_eq!(warnings[0].problem, FormatError::InvalidPosition);
    assert_eq!(warnings[0].error.kind, Kind::Bounds);
    assert_eq!(warnings[0].error.span, 14..31);
    let refs = expr.references();
    assert_eq!(refs.len(), 1);
    assert_eq!(refs[0].kind, Name("missing"));
    assert_eq!(refs[0].span, 21..29);
    let err = expr.bind(&[]).unwrap_err();
    assert_eq!((err.kind, err.span), (Kind::UnknownName, 21..29));
    let program = expr.bind(&["missing"]).unwrap();
    for p in [&program, &program.optimized()] {
        assert_eq!(p.eval(&[Value::Null]), Ok(Some(Value::Int(1))));
    }
}

#[test]
fn malformed_placeholder_stops_capture_discovery() {
    let expr = parse(r#"fmt("中%z%(@未定义)")"#).unwrap();
    assert!(expr.references().is_empty());
    let warnings = expr.format_warnings();
    let [warning] = warnings.as_slice() else {
        panic!("Expected one warning, got {warnings:?}");
    };
    assert_eq!(warning.problem, FormatError::ExpectedDelimiter);
    assert_eq!(warning.template_offset, 3);
    let program = expr.bind(&[]).unwrap();
    for program in [&program, &program.optimized()] {
        assert_eq!(
            program.eval(&[]),
            Err(Error {
                kind: Kind::Syntax,
                span: 0..3,
            })
        );
    }
}

#[test_case(r#""%(" | fmt(_,1)"#; "pipe placeholder supplies a dynamic template")]
#[test_case(r#"fmt(str:concat("%(",""),1)"#; "computed template")]
#[test_case(r#"fmt(@template,1)"#; "template from input")]
#[test_case(r#"fmt("%%z %{2} %() %[@x] %[:中^4.2]",1,2)"#; "escaped percent and all delimiters")]
#[test_case(r#"fmt("%(:x)","text")"#; "argument type is a runtime concern")]
#[test_case(r#"fmt("%(:999999999999999999999999999999)",1)"#; "width is a runtime concern")]
fn format_inspection_does_not_infer_values_or_check_runtime_limits(source: &str) {
    assert!(parse(source).unwrap().format_warnings().is_empty());
}

#[test]
fn inspecting_a_bad_template_leaves_the_branch_lazy() {
    let expr = parse("if(true,1,fmt('%('))").unwrap();
    let warnings = expr.format_warnings();
    let [warning] = warnings.as_slice() else {
        panic!("Expected one warning, got {warnings:?}");
    };
    assert_eq!(
        warning.error,
        Error {
            kind: Kind::Syntax,
            span: 14..18
        }
    );
    assert_eq!(warning.problem, FormatError::MissingClose(')'));
    assert_eq!(warning.template_offset, 0);
    let program = expr.bind(&[]).unwrap();
    for p in [&program, &program.optimized()] {
        assert_eq!(p.eval(&[]), Ok(Some(Value::Int(1))));
    }
}

#[test]
fn format_inspection_skips_overridden_calls() {
    let expr =
        parse_with_registry(r#"fmt("%(",1)"#, |name| (name == "fmt").then_some(2..=2))
            .unwrap();
    assert!(expr.format_warnings().is_empty());
    assert_eq!(expr.references()[0].kind, HostCall("fmt"));
}

#[test]
fn format_warning_does_not_change_first_runtime_error_or_call_order() {
    let expr = parse_with_registry(r#"fmt("%(",print(7),int("bad"))"#, standard::arity)
        .unwrap();
    let warnings = expr.format_warnings();
    let [FormatWarning { error, .. }] = warnings.as_slice() else {
        panic!("Expected one warning, got {warnings:?}");
    };
    assert_eq!(
        error,
        &Error {
            kind: Kind::Syntax,
            span: 4..8
        }
    );
    assert_print_before_type_error(expr, 18..21);
}

#[test_case("str:regex_match as @m; @m([print(7),int('bad')],'[')", 1, 0; "regex")]
#[test_case("date:parse as @m; @m([print(7),int('bad')],'%Z')", 0, 1; "date")]
fn inspecting_an_alias_preserves_argument_effects_and_the_first_runtime_error(
    source: &str,
    regex_count: usize,
    date_count: usize,
) {
    let expr = parse_with_registry(source, standard::arity).unwrap();
    assert_eq!(expr.regex_warnings().len(), regex_count);
    assert_eq!(expr.date_warnings().len(), date_count);
    let start = source.find("int('bad')").unwrap();
    assert_print_before_type_error(expr, start..start + 3);
}

fn assert_print_before_type_error(expr: Expression<'_>, span: std::ops::Range<usize>) {
    let program = expr.bind(&[]).unwrap();
    for program in [&program, &program.optimized()] {
        let mut events = Vec::new();
        let error = program.eval_with(&[], &mut |name, args| {
            assert_eq!(name, "print");
            let [Value::Int(n)] = args else {
                panic!("Unexpected arguments {args:?}")
            };
            events.push(*n);
            Ok(Value::Int(*n))
        });
        assert_eq!(events, [7]);
        assert_eq!(
            error,
            Err(Error {
                kind: Kind::Type,
                span: span.clone()
            })
        );
    }
}

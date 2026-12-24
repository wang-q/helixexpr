use helixexpr::{Kind, Value::*, embed::Source, parse};
use test_case::test_case;

#[test_case("max(1,2)", ",3)"; "argument delimiter")]
#[test_case("{ 3 as @数; @数 ** 2 }", "   width=4"; "local block")]
#[test_case("[1,2] | map(n => @n + 1) | sum()", "; x"; "pipeline")]
#[test_case("q(a,b; // none)", " #0ff"; "raw text")]
#[test_case("if(true,3,item([],0))", " // other\n)"; "lazy branch")]
#[test_case("([x,y] => @x - @y) ([5,3])", " ]"; "spaced call")]
#[test_case("((1 + 2 * 3)) as @n", " key='"; "unrelated incomplete text")]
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

use super::*;
use test_case::test_case;

fn field(base: Expr, key: &str) -> Expr {
    Expr::Field(Box::new(base), key.to_owned())
}

#[test_case("2 | @lib:units:'to mm'(3)", false, vec![Expr::Int(3)]; "implicit receiver")]
#[test_case("2 | @lib:units:'to mm'(3,_)", true, vec![Expr::Int(3),Expr::Underscore]; "explicit second operand")]
fn field_pipe_tree(source: &str, has_placeholder: bool, args: Vec<Expr>) {
    let target = field(field(Expr::col_name("lib"), "units"), "to mm");
    let expected = Expr::Pipe {
        left: Box::new(Expr::Int(2)),
        right: Box::new(PipeRight::Apply {
            callee: Box::new(target),
            args,
            has_placeholder,
        }),
    };
    assert_eq!(parse(source).unwrap(), expected);
    let (_, result) =
        helixexpr::parse_with_result_ast(source, |_| panic!("no named calls")).unwrap();
    assert_eq!(result, Some(expected.clone()));
    display::round_trip(&expected);
}

#[test_case("1 | @m:f()", "1 | @m:f()"; "single field")]
#[test_case("1 | @m:_(_,_) | @n:总和()", "1 | @m:_(_, _) | @n:总和()"; "underscore key and repeated placeholder")]
#[test_case("(@x | @a:b())(3)", "(@x | @a:b())(3)"; "call pipe result")]
#[test_case("(@x | @a:b()):c", "(@x | @a:b()):c"; "access pipe result")]
#[test_case("(@x | @a:b())+1", "(@x | @a:b()) + 1"; "binary after pipe")]
#[test_case("(1+2) | @m:f((_)=>@_)", "1 + 2 | @m:f((_) => @_)"; "lambda underscore")]
#[test_case("1 | @'x y' : 'null':q (3)", r#"1 | @"x y":"null":"q"(3)"#; "quoted and raw opener")]
#[test_case("1|@1:foo // comment\n :bar(2|@m:f(_))", "1 | @1:foo:bar(2 | @m:f(_))"; "nested pipe")]
#[test_case("(1 as @x | @m:f()) as @y", "(1 as @x | @m:f()) as @y"; "second binding")]
#[test_case("@__r | @'__r':x()", r#"@__r | @"__r":x()"#; "physical column and stream reference")]
fn field_pipe_grouping(source: &str, formatted: &str) {
    let tree = parse(source).unwrap();
    assert_eq!(display::round_trip(&tree), formatted);
    assert_eq!(tree.header_names(&[]).len(), 1);
}

#[test_case("1 | @m:", "", ""; "missing key")]
#[test_case("1 | @m:中", "", ""; "missing arguments")]
#[test_case("1 | @m:中(", "", ""; "unclosed arguments")]
#[test_case("1 | @m:中:", "", ""; "incomplete path")]
#[test_case("1 | @m:中:", ":", "x()"; "empty segment")]
#[test_case("1 | @m:中:", "@x", "()"; "dynamic key")]
#[test_case("1 | @m:中:", "null", "()"; "reserved word")]
#[test_case("1 | @m:", "q()", ""; "raw text")]
#[test_case("1 | m", ":", "f()"; "bare namespace")]
#[test_case("1 | ", "(", "@m:f)()"; "arbitrary expression")]
#[test_case("1 | @m:f()", "(", ")"; "trailing application")]
#[test_case("1 | @m:f()", ":", "x"; "trailing selector")]
#[test_case("1 | @m:f() ", "+", " 2"; "ungrouped addition")]
#[test_case("1 | @m:f(1,", ")", ""; "trailing comma")]
#[test_case("1 | @m:window(2,", "step", "=1)"; "no named arguments for field values")]
fn malformed_field_pipes(prefix: &str, token: &str, suffix: &str) {
    let at = prefix.len();
    reject(
        &format!("{prefix}{token}{suffix}"),
        Kind::Syntax,
        at..at + token.len(),
    );
}

#[test]
fn field_pipe_depth_counts_the_whole_target_and_the_call() {
    let path = format!("1 | @m{}", ":f".repeat(95));
    let tree = parse(&format!("{path}()")).unwrap();
    display::round_trip(&tree);
    helixexpr::parse(&format!("{path}()")).unwrap();
    let deeper = format!("{path}:f");
    let start = deeper.len();
    reject(&format!("{deeper}()"), Kind::Limit, start..start + 1);
}

use super::*;
use test_case::{test_case, test_matrix};

// Perl t/base/num.t and JSONata literals. A leading zero stays decimal.
#[test_case("0100", Expr::Int(100), Value::Int(100); "leading zero")]
#[test_case("01.50", Expr::Float(1.5), Value::Float(1.5); "decimal")]
#[test_case("1e003", Expr::Float(1000.0), Value::Float(1000.0); "padded exponent")]
#[test_case("1.25E+02", Expr::Float(125.0), Value::Float(125.0); "plus inside exponent")]
#[test_case("25e-02", Expr::Float(0.25), Value::Float(0.25); "minus inside exponent")]
fn decimal(source: &str, tree: Expr, expected: Value) {
    assert_eq!(parse(source).unwrap(), tree);
    value(source, expected);
}

#[test_case("1and true", "1 and true", Value::Bool(true); "logical operator")]
#[test_case(r#"1eq "1""#, r#"1 eq "1""#, Value::Bool(true); "text comparison")]
#[test_case("1as @a; @a", "1 as @a; @a", Value::Int(1); "binding")]
fn a_number_can_end_before_a_word(source: &str, spaced: &str, expected: Value) {
    assert_eq!(parse(source).unwrap(), parse(spaced).unwrap());
    value(source, expected);
}

#[test_case("trueand 1", 0..7; "longest name")]
#[test_case("1or0", 1..4; "digit continues a name")]
#[test_case("@1and 0", 2..5; "column number needs a separator")]
fn word_boundaries(source: &str, span: Range<usize>) {
    reject(source, Kind::Syntax, span);
}

#[test_case("1.abs()", 1; "integer")]
#[test_case("1.5.abs()", 3; "fraction")]
#[test_case("1e-2.abs()", 4; "exponent")]
fn stray_dot_after_number(source: &str, dot: usize) {
    reject(source, Kind::Syntax, dot..dot + 1);
}

// Perl t/base/lex.t, t/comp/multiline.t and JSONata literals 009-015.
#[test_case(r#""C:\\Test\\test.txt""#, r"C:\Test\test.txt"; "path")]
#[test_case(r"'\t\r\n\\'", "\t\r\n\\"; "single quoted controls")]
#[test_case(r#""\t\r\n\\""#, "\t\r\n\\"; "double quoted controls")]
#[test_case(r"q(\t\r\n\\)", r"\t\r\n\"; "q retains controls")]
#[test_case(r"q(\\\))", r"\)"; "backslash followed by escaped closer")]
#[test_case("q(中\n\n𝄞)", "中\n\n𝄞"; "multiline q")]
#[test_case("'中\n\n𝄞'", "中\n\n𝄞"; "multiline string")]
#[test_case(r#""// @x; [1] => {2}""#, "// @x; [1] => {2}"; "quoted syntax")]
#[test_case("q(s3://bucket/文件)", "s3://bucket/文件"; "slash in q")]
#[test_case("'-1.abs()'", "-1.abs()"; "dot inside text")]
#[test_case(r"q(1.abs\(\))", "1.abs()"; "dot inside q")]
fn quoted_text(source: &str, text: &str) {
    assert_eq!(parse(source).unwrap(), Expr::string(text));
    value(source, Value::Text(text.into()));
}

#[test_case("q(1+2)", "1+2"; "operator")]
#[test_case(r"q(1+\(2\))", "1+(2)"; "escaped group")]
fn quoted_expression_does_not_call_a_host_function(source: &str, text: &str) {
    assert_eq!(parse(source).unwrap(), Expr::string(text));
    let p = helixexpr::parse_with_functions(source, &[("q", 1)])
        .unwrap()
        .bind(&[])
        .unwrap();
    for program in [&p, &p.optimized()] {
        let result = program.eval_with(&[], &mut |_, _| panic!("called q for {source}"));
        assert_eq!(result, Ok(Some(Value::Text(text.into()))));
    }
}

#[test]
fn q_text_after_a_colon_is_not_a_field_call() {
    reject(r#"[["q",x=>@x]]:q(2)"#, Kind::Syntax, 14..18);
    let quoted = r#"[["q",x=>@x]]:"q"(2)"#;
    let spaced = r#"[["q",x=>@x]]:q (2)"#;
    assert_eq!(parse(quoted).unwrap(), parse(spaced).unwrap());
    for source in [quoted, spaced] {
        value(source, Value::Int(2));
    }
}

// JSONata comments 000-004 use block comments. Use our line comments in
// the same positions, including between arguments and beside delimiters.
#[test_case("// @ ) => ' \n1　+　1", "1+1", Value::Int(2); "leading comment and wide blanks")]
#[test_case("substr('Hello',0// start\n,2// length\n)", "substr('Hello',0,2)", Value::Text("He".into()); "between arguments")]
#[test_case("8 / // ignored /\r\n2", "8/2", Value::Float(4.0); "division before comment")]
#[test_case("1// no closing quote '", "1", Value::Int(1); "comment through eof")]
#[test_case("2//3", "2", Value::Int(2); "no whitespace before comment")]
#[test_case("((x // ) => ;\n) => @x)(4)", "(x=>@x)(4)", Value::Int(4); "parentheses in comment")]
#[test_case("8 / // ** 3\r\n 2 ** 2", "8/(2**2)", Value::Float(2.0); "power after commented division")]
#[test_case("4- // --\n-4.5", "4-(-4.5)", Value::Float(8.5); "separated signs before float")]
#[test_case("-5e-1**2", "-(5e-1**2)", Value::Float(-0.25); "exponent sign inside base")]
#[test_case("not// 比较\n1 == 2 and true", "(not (1==2)) and true", Value::Bool(true); "comparison across comment")]
#[test_case("1-3 // | abs()\n | abs() as @值; @值", "((1-3) | abs()) as @值; @值", Value::Int(2); "pipe on next line")]
fn comments(source: &str, clean: &str, expected: Value) {
    assert_eq!(parse(source).unwrap(), parse(clean).unwrap());
    value(source, expected);
}

// JSONata boolean-expresssions 012-015 and token-conversion 000-003.
#[test_matrix(["true", "false", "null", "Inf", "NaN", "not", "and", "or", "as"])]
fn reserved_word_by_context(word: &str) {
    reject(&format!("({word})=>1"), Kind::Syntax, 1..1 + word.len());
    let prefix = format!("{word}列2");
    let lambda = format!("{prefix}=>@{prefix}");
    assert_eq!(
        parse(&lambda).unwrap(),
        Expr::Lambda {
            params: vec![prefix.clone()],
            body: Box::new(Expr::LambdaParam(prefix)),
        }
    );
    value(&format!("({lambda})(7)"), Value::Int(7));
    value(&format!("7 as @{word}; @{word}"), Value::Int(7));
}

#[test_case("7a"; "digit prefix")]
#[test_case("7"; "digit only")]
#[test_case("007"; "padded digits")]
#[test_case("and"; "logical operator")]
#[test_case("中//文"; "comment marker")]
#[test_case("unit.price"; "dot in column and key")]
fn quoted_names(name: &str) {
    let source = format!("@'{name}'");
    assert_eq!(parse(&source).unwrap(), Expr::col_name(name));
    let program = helixexpr::parse(&source).unwrap().bind(&[name]).unwrap();
    for p in [&program, &program.optimized()] {
        assert_eq!(p.eval(&[Value::Int(33)]), Ok(Some(Value::Int(33))));
    }
    value(&format!("[['{name}',88]]:\"{name}\""), Value::Int(88));
}

use super::*;
use test_case::test_case;

// JSONata test/parser-recovery.js and Perl t/comp/parser.t. Check the
// unfinished source and a valid completion, without error recovery.
#[test_case("@订单:", "价格"; "field")]
#[test_case("@订单 | len", "()"; "pipe argument list")]
#[test_case("first([@订单", "])"; "nested list")]
#[test_case("[1,", "2]"; "list element")]
#[test_case("[['列',", "1]]"; "pair value")]
#[test_case("[['列',1]", "]"; "association list closer")]
#[test_case("(1 + 2", ")"; "group closer")]
#[test_case("abs(", "1)"; "ordinary call")]
#[test_case("@倍(", "2)"; "variable call")]
#[test_case("@倍(2)(3", ")"; "returned function")]
#[test_case("(x,y)=>", "@x"; "lambda body")]
#[test_case("1 ==", " 2"; "comparison")]
#[test_case("str:lt('中',", "'文')"; "second text comparison argument")]
#[test_case("1+ +", "2"; "unary plus")]
#[test_case("1 |", " abs()"; "pipe target")]
#[test_case("1 | abs(", ")"; "pipe arguments")]
#[test_case("2 as ", "@值"; "binding name")]
#[test_case("1; 2 +", "3"; "unfinished next expression")]
#[test_case("1; 2 + // 🧭\r\n  ", "3"; "after comment and blanks")]
#[test_case("@1 and // 说明", "\ntrue"; "comment without newline")]
#[test_case("'未闭合", "'"; "single quote")]
#[test_case("\"𝄞", "\""; "double quote")]
#[test_case("@\"名", "\""; "quoted column")]
#[test_case("q(", ")"; "q text")]
#[test_case("pow(2, - // 指数\r\n", "3)"; "signed argument after a comment")]
#[test_case("not 1 < not ", "3 < 2"; "nested comparison after not")]
#[test_case("true or false and ", "not 1 == 2"; "conjunction within disjunction")]
#[test_case("pow(5, (x=>@x)(", "2))"; "call supplying argument")]
#[test_case("pow(5, [['值',2]]:", "值)"; "field supplying argument")]
#[test_case("5 | max(_ * ", "2,1)"; "product with placeholder")]
#[test_case("pow(5 as @值, ", "2)"; "argument from a bound result")]
fn incomplete(prefix: &str, suffix: &str) {
    reject(prefix, Kind::Syntax, prefix.len()..prefix.len());
    let complete = format!("{prefix}{suffix}");
    parse(&complete).unwrap();
    helixexpr::parse(&complete).unwrap();
}

// JSONata errors 007-024, blocks, token-conversion and Perl t/base/num.t.
// Ranges refer to the original bytes, including skipped comments.
#[test_case("{值:1,\"值\":2}", 1..4; "removed duplicate record")]
#[test_case("{}", 1..2; "removed empty record")]
#[test_case("if(true,1,{x:2})", 11..12; "removed record in skipped branch")]
#[test_case("1; // {列:1}\n }", 15..16; "closing brace outside comment")]
#[test_case("[]:null", 3..7; "reserved key needs quotes")]
#[test_case("[]:@x", 3..5; "dynamic key needs lookup")]
#[test_case("[@甲,2)", 7..8; "wrong list closer")]
#[test_case("[1:2]", 3..4; "numeric field")]
#[test_case("[1!2]", 2..3; "unexpected bang")]
#[test_case("1 + 👾", 4..8; "whole invalid character")]
#[test_case("55=>5", 2..4; "number before arrow")]
#[test_case("(@a,b)=>2", 1..3; "reference in parameter list")]
#[test_case("map([1],(x,)=>@x)", 11..12; "trailing parameter comma")]
#[test_case("map([2], x=>@x; 3)", 14..15; "semicolon in function body")]
#[test_case("1 | max(1,)", 10..11; "trailing argument comma")]
#[test_case("1|abs():x", 7..8; "ungrouped pipeline field")]
#[test_case("1 as @1", 5..7; "numeric binding")]
#[test_case("1 as @'a'", 5..9; "quoted binding")]
#[test_case("()", 1..2; "empty group")]
#[test_case("(1,2)", 2..3; "comma outside argument list")]
#[test_case("(1;2)", 2..3; "semicolon in group")]
#[test_case("(1;)", 2..3; "trailing semicolon in group")]
#[test_case("is_null((1;))", 10..11; "a statement cannot supply an argument")]
#[test_case("abs(1;)", 5..6; "trailing semicolon in call")]
#[test_case("[1;]", 2..3; "trailing semicolon in array")]
#[test_case("// 🧭;\r\n ", 11..11; "comment alone is an empty program")]
#[test_case(";", 0..1; "semicolon without expression")]
#[test_case(";1", 0..1; "leading semicolon")]
#[test_case("1;;", 2..3; "second trailing semicolon")]
#[test_case("1;;2", 2..3; "empty statement")]
#[test_case("1; // 🧭\r\n  ;", 14..15; "empty statement after comment")]
#[test_case("1 + ;", 4..5; "semicolon in place of operand")]
#[test_case("1; 2 3;", 5..6; "missing semicolon between statements")]
#[test_case("1 // +\n2", 7..8; "newline is not a separator")]
#[test_case("1; // 中\n @甲 + ** 2", 18..19; "operator after comment")]
#[test_case("@甲 == '中' <= '文'", 14..16; "mixed comparison")]
#[test_case("@编号:7a", 8..9; "unquoted numeric field prefix")]
#[test_case("1e-", 1..2; "incomplete exponent")]
#[test_case("1e+2e3", 4..6; "repeated exponent")]
#[test_case("1++2", 1..3; "adjacent infix and prefix plus")]
#[test_case("1 ++ 2", 2..4; "spaces outside double plus")]
#[test_case("1+++2", 1..3; "three adjacent pluses")]
#[test_case("1++", 1..3; "double plus at end of input")]
#[test_case("++2", 0..2; "adjacent prefix pluses")]
#[test_case("++(60,0)", 0..2; "host relative coordinate")]
#[test_case("'中'++2", 5..7; "double plus after unicode text")]
#[test_case("if(true,1,2++3)", 11..13; "double plus in skipped branch")]
#[test_case("1--2", 1..3; "adjacent infix and prefix minus")]
#[test_case("1 -- 2", 2..4; "spaces outside double minus")]
#[test_case("1---2", 1..3; "three adjacent minuses")]
#[test_case("1--", 1..3; "double minus at end of input")]
#[test_case("--5", 0..2; "adjacent prefix minuses")]
#[test_case("--(2,3)", 0..2; "host path connector")]
#[test_case("'中'--2", 5..7; "double minus after unicode text")]
#[test_case("if(true,1,2--3)", 11..13; "double minus in skipped branch")]
#[test_case("-.1", 1..2; "fraction without whole part")]
#[test_case("0b10", 1..4; "binary prefix")]
#[test_case("0x10", 1..4; "hex prefix")]
#[test_case("4--4.1", 1..3; "adjacent signs before a float")]
#[test_case("2**--3", 2..3; "adjacent signs after multiplication")]
#[test_case("not 2**++3", 6..7; "adjacent plus signs after multiplication")]
#[test_case("1 < 2**-3 >= 4", 6..7; "comparison after multiplication")]
#[test_case("1 + not 2 < 3 < 4", 14..15; "second comparison inside not")]
#[test_case("1 < not 2 < 3 < 4", 14..15; "third comparison inside not")]
fn unexpected_token(source: &str, span: Range<usize>) {
    reject(source, Kind::Syntax, span);
}

#[test_case("-1.abs()", 2; "negative operand")]
#[test_case("(-1).abs()", 4; "parenthesized operand")]
#[test_case("-9223372036854775808.str()", 20; "minimum integer")]
#[test_case("@订单.", 7; "incomplete after a column")]
#[test_case("@订单.len", 7; "missing arguments")]
#[test_case("@订单.len()", 7; "unicode column")]
#[test_case("1 . abs()", 2; "spaces around dot")]
#[test_case("1 // .abs()\r\n .abs()", 14; "dot after comment")]
#[test_case("if(true,1,2.abs())", 11; "skipped branch")]
#[test_case("1 | max(_.abs(),2)", 9; "placeholder")]
#[test_case("[['x',1]]:x.abs()", 11; "field value")]
#[test_case("1.2.3", 3; "second decimal point")]
#[test_case("1.", 1; "trailing decimal point")]
fn reject_standalone_dot(source: &str, dot: usize) {
    reject(source, Kind::Syntax, dot..dot + 1);
}

#[test]
fn underscore_parameter_in_a_pipe_needs_parentheses() {
    reject("[1] | map(_=>@_)", Kind::Syntax, 11..13);
    value("[1] | map((_)=>@_)", Value::List([Value::Int(1)].into()));
}

#[test_case("(x,甲,甲)=>@x", 7..10; "repeated parameter")]
fn duplicate_points_to_the_second_declaration(source: &str, span: Range<usize>) {
    reject(source, Kind::Duplicate, span);
}

// A complete call can be inspected before the host registers its functions.
#[test_case("未注册(1)", Kind::UnknownName, 0..9; "host function")]
#[test_case("@甲 | abs(2)", Kind::Arity, 7..10; "unicode pipe input")]
#[test_case("1 | pow(2,3)", Kind::Arity, 4..7; "implicit pipe argument")]
#[test_case("map([], (x,y)=>@x)", Kind::Arity, 0..3; "callback on empty list")]
fn well_formed_call(source: &str, kind: Kind, span: Range<usize>) {
    parse(source).unwrap();
    assert_eq!(helixexpr::parse(source).unwrap_err(), Error { kind, span });
}

// JSONata test/implementation-tests.js checks an error in the second
// interpolation. An earlier literal @ must not move the diagnostic.
#[test_case(r#"fmt("%%(@缺)\n%(@有) %(@缺)")"#, "%(@缺)\n7 9"; "escaped percent and newline")]
#[test_case(r#"fmt("𝄞%[@有:03]\t%%[@缺]%[@缺]")"#, "𝄞007\t%[@缺]9"; "brackets after a format specifier")]
#[test_case(r"fmt(q(%{@有}中\(@缺\)%{@缺}))", "7中(@缺)9"; "braces after escaped parentheses")]
fn second_template_reference(source: &str, text: &str) {
    let tree = parse(source).unwrap();
    assert!(matches!(tree, Expr::Call { name, args }
        if name == "fmt" && matches!(args.as_slice(), [Expr::String(_)])));
    let expression = helixexpr::parse(source).unwrap();
    let start = source.rfind("@缺").unwrap();
    assert_eq!(
        expression.bind(&["有"]).unwrap_err(),
        Error {
            kind: Kind::UnknownName,
            span: start..start + "@缺".len(),
        }
    );
    let p = expression.bind(&["有", "缺"]).unwrap();
    for program in [&p, &p.optimized()] {
        assert_eq!(
            program.eval(&[Value::Int(7), Value::Int(9)]),
            Ok(Some(Value::Text(text.into())))
        );
    }
}

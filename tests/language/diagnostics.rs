use helixexpr::{Kind, Kind::*, Value::*};
use std::ops::Range;
use test_case::test_case;

use crate::errors::{Stage, Stage::*, fails_at, fails_with_inputs};
use crate::support::check;

#[test_case("1 + )", Grammar, Syntax, 4..5; "unexpected close parenthesis")]
#[test_case("1 +", Grammar, Syntax, 3..3; "missing right operand")]
#[test_case("1 2", Grammar, Syntax, 2..3; "adjacent numbers")]
#[test_case("@x + @missing", Bind, UnknownName, 5..13; "missing input after known name")]
#[test_case("9223372036854775807 + 1", Eval, Overflow, 20..21; "addition overflow")]
#[test_case("-(-9223372036854775808)", Eval, Overflow, 0..1; "negated minimum integer")]
#[test_case("9223372036854775808", Grammar, Overflow, 0..19; "literal above maximum")]
#[test_case("@x % false", Eval, Type, 3..4; "remainder operand")]
#[test_case("@半径 % false", Eval, Type, 8..9; "remainder after unicode name")]
#[test_case("1%false + 2%false", Eval, Type, 1..2; "first of two failing remainders")]
fn numeric_diagnostics(source: &str, stage: Stage, kind: Kind, span: Range<usize>) {
    fails_with_inputs(source, stage, kind, span, &["x", "半径"], &[Int(1), Int(2)]);
}

#[test_case("", 0..0; "empty program")]
#[test_case("()", 1..2; "empty group")]
#[test_case("1e", 1..2; "incomplete exponent")]
#[test_case("1.", 1..2; "trailing period")]
#[test_case("1..2", 1..2; "repeated period")]
#[test_case("1***2", 2..3; "three stars")]
#[test_case("(2", 2..2; "unclosed group")]
#[test_case("2)", 1..2; "unmatched closing parenthesis")]
#[test_case("$x", 0..1; "dollar prefix")]
#[test_case("2x", 1..2; "number followed by name")]
#[test_case("1 + * 2", 4..5; "operator in operand position")]
#[test_case("1e--2", 1..2; "double exponent sign")]
fn malformed_expressions(source: &str, span: Range<usize>) {
    fails_at(source, Grammar, Syntax, span);
}

#[test_case("1 < 2 == true", Grammar, Syntax, 6..8; "chained ordering and equality")]
#[test_case("1 < 2 < 3", Grammar, Syntax, 6..7; "chained ordering")]
#[test_case("abs()", Check, Arity, 0..3; "abs without argument")]
#[test_case("true or abs()", Check, Arity, 8..11; "unselected call still checks arity")]
#[test_case("missing(abs())", Check, Arity, 8..11; "argument check precedes unknown outer name")]
#[test_case("if(true,1,missing(1 + ))", Grammar, Syntax, 22..23; "invalid argument precedes unknown name in unselected branch")]
#[test_case("if(true,1)", Check, Arity, 0..2; "if missing branch")]
#[test_case("@x as @x; @x", Bind, UnknownName, 0..2; "self reference before binding")]
#[test_case("let x=1; @x", Grammar, Syntax, 0..3; "unsupported declaration")]
#[test_case("int(NaN)", Eval, Domain, 0..3; "convert nan to integer")]
fn first_error(source: &str, stage: Stage, kind: Kind, span: Range<usize>) {
    fails_at(source, stage, kind, span);
}

#[test_case(r#""中"; "abc" / 2"#, Type, 13..14, "/"; "division operator")]
#[test_case(r#""中"; range(0,3,step=0)"#, Domain, 7..12, "range"; "range step")]
#[test_case(r#""中"; replace_nth([1],2,3)"#, Bounds, 7..18, "replace_nth"; "replace_nth index")]
fn diagnostic_spans_in_original_utf8_source(
    source: &str,
    kind: Kind,
    span: Range<usize>,
    token: &str,
) {
    fails_at(source, Eval, kind, span.clone());
    assert_eq!(&source[span.clone()], token, "{source:?} at {span:?}");
}

#[test]
fn missing_unicode_reference() {
    fails_at("@半径", Bind, UnknownName, 0..7);
}

#[test_case("!", 0..1; "by itself")]
#[test_case("!true", 0..1; "before boolean")]
#[test_case(r#""中"; !true"#, 7..8; "after unicode literal")]
fn unsupported_bang(source: &str, span: Range<usize>) {
    fails_at(source, Grammar, Syntax, span);
}

#[test]
fn bang_in_string_inequality_and_comment() {
    check(r#""!" != "中" // !"#, Bool(true));
}

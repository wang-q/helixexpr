use super::*;
use BinaryOp::{And, Or, Pow, Sub};
use Value::{Bool, Int};
use test_case::test_case;

// CEL-Go and CEL-C++ vary the deepest operand and the direction of a
// chain. Use the depth limit in docs/spec/diagnostics.md for both parsers.
const DEPTH: usize = 96;

#[test_case("and", And, 1, Bool(true); "conjunction")]
#[test_case("or", Or, 0, Bool(false); "disjunction")]
#[test_case("-", Sub, 1, Int(-95); "subtraction")]
fn left_chain_stops_at_the_next_operator(
    token: &str,
    op: BinaryOp,
    term: i64,
    expected: Value,
) {
    let step = format!(" {token} {term}");
    let source = format!("{term}{}", step.repeat(DEPTH));
    let tree = (0..DEPTH).fold(Expr::Int(term), |left, _| {
        Expr::binary(op, left, Expr::Int(term))
    });
    assert_eq!(parse(&source).unwrap(), tree);
    display::round_trip(&tree);
    value(&source, expected);
    let start = source.len() + 1;
    reject(&(source + &step), Kind::Limit, start..start + token.len());
}

#[test]
fn right_associated_powers_reach_the_last_operand_first() {
    let source = "1 ** ".repeat(DEPTH) + "1";
    let tree = (0..DEPTH).fold(Expr::Int(1), |right, _| {
        Expr::binary(Pow, Expr::Int(1), right)
    });
    assert_eq!(parse(&source).unwrap(), tree);
    display::round_trip(&tree);
    value(&source, Int(1));
    let longer = source + " ** 1";
    reject(&longer, Kind::Limit, longer.len() - 1..longer.len());
}

#[test_case("+ ", UnaryOp::Pos, Int(1); "unary plus")]
#[test_case("- ", UnaryOp::Neg, Int(1); "unary minus")]
#[test_case("not ", UnaryOp::Not, Bool(true); "logical negation")]
fn prefix_chain_counts_every_operator(token: &str, op: UnaryOp, expected: Value) {
    let source = token.repeat(DEPTH) + "1";
    let tree = (0..DEPTH).fold(Expr::Int(1), |operand, _| Expr::unary(op, operand));
    assert_eq!(parse(&source).unwrap(), tree);
    display::round_trip(&tree);
    value(&source, expected);
    let longer = token.repeat(DEPTH + 1) + "1";
    reject(&longer, Kind::Limit, longer.len() - 1..longer.len());
}

#[test_case(":键", 1, ":键", "键"; "field")]
#[test_case("()", 1, "()", "("; "call")]
#[test_case(":键()", 2, ":键", "键"; "field then call")]
#[test_case("():键", 2, "()", "("; "call then field")]
fn postfix_chain_counts_each_suffix(step: &str, nodes: usize, extra: &str, token: &str) {
    let source = format!("(@值){}", step.repeat(DEPTH / nodes));
    display::round_trip(&parse(&source).unwrap());
    helixexpr::parse(&source).unwrap();
    let start = source.len() + extra.find(token).unwrap();
    reject(&(source + extra), Kind::Limit, start..start + token.len());
}

#[test_case("max(", ",0)", Int(96); "first argument")]
#[test_case("max(0,", ",0)", Int(96); "middle argument")]
#[test_case("max(0,", ")", Int(96); "last argument")]
#[test_case("[", ",0]", Value::List([Int(96),Int(0)].into()); "first array element")]
fn enclosing_node_counts_the_deepest_child(start: &str, end: &str, expected: Value) {
    let sum = "1+".repeat(DEPTH - 1) + "1";
    let source = format!("{start}{sum}{end}");
    display::round_trip(&parse(&source).unwrap());
    value(&source, expected);
    let width = if start == "[" { 1 } else { 3 };
    reject(&format!("{start}{sum}+1{end}"), Kind::Limit, 0..width);
}

// Redundant groups around one operand may collapse. The final group
// still changes how the adjacent operator or suffix attaches.
#[test_case("1+2", "*3", Int(9); "sum before product")]
#[test_case("-2", "**2", Int(4); "signed base")]
#[test_case("1 or 0", " and 0", Bool(false); "disjunction before conjunction")]
#[test_case("1 < 2", " == true", Bool(true); "second comparison")]
#[test_case("-2 | abs()", "+3", Int(5); "pipe before sum")]
#[test_case("x=>@x+1", "(3)", Int(4); "lambda before call")]
#[test_case("[[['x',5]]] | first()", ":x", Int(5); "pipe before field")]
fn redundant_parentheses_keep_the_innermost_group(
    inner: &str,
    suffix: &str,
    expected: Value,
) {
    let group = format!("{}{inner}{}", "(".repeat(512), ")".repeat(512));
    let plain = format!("({inner}){suffix}");
    let wrapped = format!("{group}{suffix}");
    let tree = parse(&wrapped).unwrap();
    assert_eq!(tree, parse(&plain).unwrap());
    display::round_trip(&tree);
    value(&wrapped, expected);

    let incomplete = &group[..group.len() - 1];
    reject(incomplete, Kind::Syntax, incomplete.len()..incomplete.len());
    let end = group.len();
    reject(&(group + ")"), Kind::Syntax, end..end + 1);
}

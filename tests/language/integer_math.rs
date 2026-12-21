//! Overflow pairs from CEL-C++ internal/overflow_test.cc, CEL-Go int_test.go
//! and Perl t/opbasic/arith.t. Compute mathematical results in a wider type.
use crate::support::{check, values};
use helixexpr::{Error, Kind, Value, Value::*, parse};
use test_case::test_case;

const OPERANDS: &[i64] = &[
    i64::MIN,
    i64::MIN + 1,
    -9_007_199_254_740_993,
    -4_294_967_296,
    -3_037_000_500,
    -3_037_000_499,
    -3,
    -2,
    -1,
    0,
    1,
    2,
    3,
    3_037_000_499,
    3_037_000_500,
    4_294_967_296,
    9_007_199_254_740_993,
    i64::MAX - 1,
    i64::MAX,
];

fn calculate(op: &str, a: i64, b: i64) -> Result<Value, Kind> {
    let (a, b) = (i128::from(a), i128::from(b));
    let exact = match op {
        "+" => a + b,
        "-" => a - b,
        "*" => a * b,
        "%" if b == 0 => return Ok(Float(f64::NAN)),
        "%" => a - (a / b) * b,
        _ => unreachable!(),
    };
    i64::try_from(exact).map(Int).map_err(|_| Kind::Overflow)
}

#[test_case("+"; "addition")]
#[test_case("-"; "subtraction")]
#[test_case("*"; "multiplication")]
#[test_case("%"; "remainder")]
fn integer_pairs_as_literals_and_bound_inputs(op: &str) {
    let src = format!("@甲 {op} @乙");
    let bound = parse(&src).unwrap().bind(&["甲", "乙"]).unwrap();
    let optimized = bound.optimized();
    for &a in OPERANDS {
        for &b in OPERANDS {
            let expected = calculate(op, a, b).map(Some);
            let left = format!("({a}) ");
            let expr = format!("{left}{op} ({b})");
            let literal = parse(&expr).expect(&expr).bind(&[]).unwrap();
            let variables = [Int(a), Int(b)];
            for (program, inputs, at) in [
                (&literal, &[][..], left.len()),
                (&literal.optimized(), &[][..], left.len()),
                (&bound, &variables[..], "@甲 ".len()),
                (&optimized, &variables[..], "@甲 ".len()),
            ] {
                let result = expected.clone().map_err(|kind| Error {
                    kind,
                    span: at..at + 1,
                });
                values::same(&program.eval(inputs), &result, &expr);
            }
        }
    }
}

#[test_case(-10; "negative decimal base")]
#[test_case(-3; "negative odd base")]
#[test_case(-2; "negative power of two")]
#[test_case(2; "positive power of two")]
#[test_case(3; "positive odd base")]
#[test_case(10; "positive decimal base")]
#[test_case(i64::MIN; "smallest base")]
#[test_case(i64::MAX; "largest base")]
fn first_power_outside_the_integer_range(base: i64) {
    let mut product = 1_i128;
    for exponent in 0..=64 {
        let expr = format!("({base})**{exponent}");
        if let Ok(n) = i64::try_from(product) {
            check(&expr, Int(n));
        } else {
            // The first out-of-range product still fits in i128. Permit the
            // platform's last-bit variation for floating exponentiation.
            let actual = crate::support::both(&expr).unwrap();
            let Float(x) = actual else {
                panic!("{expr}: {actual:?}")
            };
            let expected = product as f64;
            assert!(
                (x - expected).abs() <= 2.0 * f64::EPSILON * expected.abs(),
                "{expr}: {x}"
            );
            return;
        }
        product *= i128::from(base);
    }
    panic!("missing transition for {base}");
}

// Above 2^53 the exponent's binary64 representation can lose the parity bit.
// Both spellings and pow() must still use the original integer exponent.
#[test_case(4_294_967_295, true; "largest u32")]
#[test_case(4_294_967_296, false; "first beyond u32")]
#[test_case(4_294_967_297, true; "first odd beyond u32")]
#[test_case(9_007_199_254_740_993, true; "odd integer rounded down")]
#[test_case(9_007_199_254_740_995, true; "odd integer rounded up")]
#[test_case(i64::MAX, true; "maximum")]
#[test_case(i64::MAX-1, false; "even near maximum")]
fn exponent_parity(exponent: i64, odd: bool) {
    let sign = if odd { -1 } else { 1 };
    let (unit, zero, inf) =
        (sign as f64, 0.0 * sign as f64, f64::INFINITY * sign as f64);
    check(
        &format!("[(-1)**{exponent},0**{exponent},1**{exponent}]"),
        List([Int(sign), Int(0), Int(1)].into()),
    );
    for (base, positive, negative) in [
        ("-1.0", unit, unit),
        ("-2", inf, zero),
        ("-0.5", zero, inf),
        ("-0.0", zero, inf),
    ] {
        for (n, result) in [(exponent, positive), (-exponent, negative)] {
            check(
                &format!("[({base})**({n}),pow({base},{n}),pow({base},'{n}')]"),
                List([Float(result), Float(result), Float(result)].into()),
            );
        }
    }
}

use helixexpr::{Kind, Kind::*, Value::*, parse};
use test_case::test_case;

use crate::errors::{Stage::Eval, fails_at_call};
use crate::support::{check, values};

const INF: f64 = f64::INFINITY;
const NAN: f64 = f64::NAN;
const NEG: f64 = f64::NEG_INFINITY;

#[test_case("1e309", INF; "literal overflow")]
#[test_case("1e308 * 1e308", INF; "multiplication overflow")]
#[test_case("max(float('NaN'),1)", NAN; "max propagates explicitly parsed nan")]
#[test_case("pow(0,-1)", INF; "pow zero to negative one")]
#[test_case("float('NaN')", NAN; "float nan text")]
#[test_case("Inf", INF; "positive infinity literal")]
#[test_case("-Inf", NEG; "negative infinity literal")]
#[test_case("NaN", NAN; "nan literal")]
#[test_case("1/0", INF; "positive divided by zero")]
#[test_case("-1/0", NEG; "negative divided by zero")]
#[test_case("1/-0.0", NEG; "division by negative zero")]
#[test_case("0/0", NAN; "zero divided by zero")]
#[test_case("1%0", NAN; "remainder by zero")]
#[test_case("0%0", NAN; "zero remainder by zero")]
#[test_case("1%(-0.0)", NAN; "remainder by negative zero")]
#[test_case("5.0%2", 1.0; "floating remainder")]
#[test_case("1.0%0", NAN; "floating remainder by zero")]
#[test_case("pow(0,-1)", INF; "zero to negative power")]
#[test_case("pow(-1,0.5)", NAN; "negative base fractional power")]
#[test_case("pow(-1,0.5)", NAN; "pow negative base fractional power")]
#[test_case("sqrt(-1)", NAN; "sqrt negative number")]
#[test_case("ln(0)", NEG; "ln zero")]
#[test_case("log10(0)", NEG; "log10 zero")]
#[test_case("ln(-1)", NAN; "ln negative number")]
#[test_case("exp(1000)", INF; "exp overflow")]
#[test_case("sin(Inf)", NAN; "sin infinity")]
#[test_case("exp(-Inf)", 0.; "exp negative infinity")]
#[test_case("Inf-Inf", NAN; "infinity minus infinity")]
#[test_case("0*Inf", NAN; "zero times infinity")]
#[test_case("1/Inf", 0.; "division by infinity")]
#[test_case("float('iNfiNity')", INF; "float mixed case infinity")]
#[test_case("float('-inf')", NEG; "float negative infinity")]
#[test_case("float('nan')", NAN; "float lower case nan")]
#[test_case("sum([1,Inf,3])", INF; "sum with infinity")]
#[test_case("sum([1e308,1e308])", INF; "sum overflow")]
#[test_case("mean([1e308,1e308])", 1e308; "mean avoids overflow")]
#[test_case("mean([1e308,1e308,-1e308,-1e308])", 0.; "mean cancels large terms")]
#[test_case("mean([1e308,1e308,-Inf])", NEG; "mean with negative infinity")]
#[test_case("mean([-Inf,2])", NEG; "mean negative infinity and integer")]
#[test_case("sum([Inf,-Inf])", NAN; "sum opposite infinities")]
#[test_case("mean([1,NaN])", NAN; "mean propagates nan")]
#[test_case("max(1,Inf)", INF; "max infinity")]
#[test_case("min(-Inf,1)", NEG; "min negative infinity")]
#[test_case("min(1,NaN,2)", NAN; "min nan between integers")]
#[test_case("max(NaN,1)", NAN; "max nan first")]
#[test_case("min([NaN,1])", NAN; "min list starts with nan")]
#[test_case("max([1,NaN])", NAN; "max list ends in nan")]
#[test_case(
    "[1,NaN,Inf,2]|filter(x=>is_finite(@x))|mean()",
    1.5;
    "mean after filtering nonfinite values"
)]
fn floating_results(source: &str, expected: f64) {
    check(source, Float(expected));
}

#[test_case("NaN != NaN"; "nan not equal")]
#[test_case("not (NaN == 0)"; "nan unequal to zero")]
#[test_case("not (NaN == NaN)"; "nan unequal to itself")]
#[test_case("not (NaN <= Inf)"; "nan not at most infinity")]
#[test_case("not (0 < NaN)"; "zero not below nan")]
#[test_case("not (NaN > 1)"; "nan not above one")]
#[test_case("not (NaN >= NaN)"; "nan not at least nan")]
#[test_case("Inf == Inf"; "infinity equality")]
#[test_case("-Inf < 0"; "negative infinity below zero")]
#[test_case("[NaN] != [NaN]"; "nan list inequality")]
#[test_case("[['a',NaN]] != [['a',NaN]]"; "nan association inequality")]
#[test_case("contains([NaN],NaN)"; "contains nan")]
#[test_case("len(unique([NaN,NaN,0]))==2"; "unique repeated nan")]
#[test_case("contains([[['a',[NaN,1]]]],[['a',[0/0,1.0]]])"; "contains nested nan")]
#[test_case("not contains([NaN],null)"; "nan differs from null")]
#[test_case("not contains([NaN],'NaN')"; "nan differs from text")]
#[test_case("len(unique([[['a',[NaN,1]]],[['a',[0/0,1.0]]]]))==1"; "unique nested nan")]
#[test_case("len(unique([null,NaN,null,NaN]))==2"; "unique null and nan")]
#[test_case("is_float(first(unique([1.0,1])))"; "unique preserves first float")]
#[test_case("len(unique([0,-0.0,false,'0']))==3"; "unique zero boolean and text")]
#[test_case(
    "len(unique([9007199254740993,9007199254740992.0]))==2";
    "unique distinct large numbers"
)]
#[test_case(
    "not contains([9007199254740993],9007199254740992.0)";
    "contains distinct large numbers"
)]
#[test_case("[['a',[1]]]==[['a',[1.0]]]"; "nested numeric equality")]
#[test_case("is_numeric(NaN)"; "nan is numeric")]
#[test_case("is_float(Inf)"; "infinity is float")]
#[test_case("is_inf(-Inf)"; "negative is infinite")]
#[test_case("not is_null(NaN)"; "nan is not null")]
#[test_case("not is_finite('1')"; "numeric text is not finite")]
#[test_case("not is_nan(null)"; "null is not nan")]
#[test_case("not is_inf(x=>@x)"; "function is not infinite")]
#[test_case("is_nan(last(sort([NaN,1,Inf])))"; "sort nan last")]
#[test_case("sort_by([1,2,3],x=>if(@x==2,1,NaN))==[2,1,3]"; "sort_by stable nan keys")]
#[test_case("first(sort([NaN,Inf,-Inf,0])) == -Inf"; "sort negative infinity first")]
fn comparisons_and_sorting(source: &str) {
    check(source, Bool(true));
}

#[test]
fn format_nonfinite_fields() {
    let p = parse("fmt('%() %(:.2) %()',@1,@2,@3)")
        .unwrap()
        .bind_row(&["", "", ""], &[])
        .unwrap();
    for q in [&p, &p.optimized()] {
        assert_eq!(
            q.eval_row(&["Infinity", "-inf", "nan"]),
            Ok(Some(Text("Inf -Inf NaN".into())))
        );
    }
}

#[test_case("range(0,Inf)", Domain; "range infinite end")]
#[test_case("nth([1],NaN)", Domain; "nth nan index")]
#[test_case("int(NaN)", Domain; "int nan")]
#[test_case("int(-Inf)", Overflow; "int negative infinity")]
#[test_case("int(Inf)", Overflow; "int positive infinity")]
#[test_case("sqrt('abc')", Type; "sqrt nonnumeric text")]
#[test_case("sum([NaN,'x'])", Type; "sum validates text after nan")]
fn nonfinite_diagnostics(source: &str, kind: Kind) {
    fails_at_call(source, Eval, kind);
}

#[test_case("sqrt(@x)"; "sqrt")]
#[test_case("exp(@x)"; "exp")]
fn non_finite_table_fields_propagate(source: &str) {
    let p = parse(source).unwrap().bind(&["x"]).unwrap();
    for x in [INF, NAN] {
        for q in [&p, &p.optimized()] {
            values::same(&q.eval(&[Float(x)]), &Ok(Some(Float(x))), source);
        }
    }
}

#[test]
fn bound_nan_remains_nan() {
    let p = parse("@note").unwrap().bind(&["note"]).unwrap();
    for q in [&p, &p.optimized()] {
        assert!(q.eval(&[Float(NAN)]).unwrap().expect("float").is_nan());
    }
}

#[test]
fn item_preserves_bound_infinity() {
    let p = parse("item(@values,0)").unwrap().bind(&["values"]).unwrap();
    for q in [&p, &p.optimized()] {
        assert_eq!(q.eval(&[List([Float(INF)].into())]), Ok(Some(Float(INF))));
    }
}

#[test]
fn distinct_nan_payloads_match_only_in_collections() {
    let p = parse("[@x==@y,contains([@x],@y),len(unique([@x,@y]))]")
        .unwrap()
        .bind(&["x", "y"])
        .unwrap();
    let args = [
        Float(f64::from_bits(0x7ff8000000000001)),
        Float(f64::from_bits(0xfff8000000000002)),
    ];
    for q in [&p, &p.optimized()] {
        assert_eq!(
            q.eval(&args),
            Ok(Some(List([Bool(false), Bool(true), Int(1)].into())))
        );
    }
}

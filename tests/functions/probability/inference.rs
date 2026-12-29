use crate::{
    errors::{Stage::Eval, fails_at_call},
    support::{both, check},
};
use helixexpr::{Kind, Value, Value::*, parse};
use test_case::test_case;

#[track_caller]
fn close(value: &Value, expected: f64) {
    let Float(x) = value else { panic!("{value:?}") };
    if expected.is_infinite() || expected == 0. {
        assert_eq!(*x, expected)
    } else {
        assert!((x / expected - 1.).abs() <= 1e-10, "{x} vs {expected}")
    }
}

// Independently computed with t.test and cor.test (R 4.4.2).
#[test_case(
    "stat:one_sample_t_test(@x)",
    2.5,
    3.872983346207417,
    3.,
    0.030466291662170977,
    0.44573974323947924,
    4.554260256760521
)]
#[test_case("stat:welch_t_test(@x,@y)",-1.75,-1.941450686788302,5.996057818659658,0.10027181769359748,-3.9559680944726963,0.455_968_094_472_695_9)]
#[test_case("stat:welch_t_test(@x,@y,alternative='greater')",-1.75,-1.941450686788302,5.996057818659658,0.9498640911532012,-3.5017652931755996,f64::INFINITY)]
#[test_case("stat:paired_t_test(@x,@y)",-1.75,-7.,3.,0.005986255697707095,-2.545611576320927,-0.9543884236790731)]
#[test_case("stat:paired_t_test(@x,@y,alternative='less')",-1.75,-7.,3.,0.0029931278488535473,f64::NEG_INFINITY,-1.1616591412995438)]
#[test_case("stat:pearson_cor_test(@x,@y)",0.9233805168766387,3.4016802570830444,2.,0.07661948312336134,-0.33501785723907596,0.9984203613006214)]
fn estimates(source: &str, estimate: f64, t: f64, df: f64, p: f64, low: f64, high: f64) {
    let s = format!(
        "[1,2,3,4] as @x; [3,4,4,6] as @y; {source} as @r; [@r:estimate,@r:statistic,@r:df,@r:p_value,first(@r:confidence_interval),last(@r:confidence_interval)]"
    );
    assert_list(&s, &[estimate, t, df, p, low, high]);
}

fn assert_list(source: &str, expected: &[f64]) {
    let List(xs) = both(source).unwrap() else {
        panic!("{source}")
    };
    assert_eq!(xs.len(), expected.len());
    for (v, &n) in xs.iter().zip(expected) {
        close(v, n)
    }
}

#[test_case("stat:one_sample_t_test([1,2,3,4],confidence=0.9,mu=1.5):confidence_interval",&[0.9809104349065082,4.019089565093491])]
#[test_case("stat:exact_binomial_test(0,10,0.2):confidence_interval",&[0.,0.30849710781876083])]
#[test_case("stat:exact_binomial_test(7,10,0.25):confidence_interval",&[0.3475471499400027,0.9332604888222655])]
#[test_case("stat:exact_binomial_test(7,10,0.25,alternative='greater'):confidence_interval",&[0.39337578389458655,1.])]
#[test_case("stat:adjust_p([0.06,0.01,0.06,0.4],method='bonferroni')",&[0.24,0.04,0.24,1.])]
#[test_case("stat:adjust_p([0.06,0.01,0.06,0.4])",&[0.18,0.04,0.18,0.4])]
#[test_case("stat:adjust_p([0.06,0.01,0.06,0.4],method='BH')",&[0.08,0.04,0.08,0.4])]
#[test_case("[[1,2,3,4],[-2,-2,-1,-2],[-1,0,1]] | map(stat:one_sample_t_test) | map(r=>@r:p_value) | stat:adjust_p(method='BH')",&[0.045699437493256466,0.017958767093121285,1.])]
// A representable one-sided confidence level can be lost in 1-level.
#[test_case("stat:one_sample_t_test([1,2,3,4],confidence=1e-20,alternative='less'):confidence_interval",&[f64::NEG_INFINITY,-3095334.667641519])]
#[test_case("stat:pearson_cor_test([1,2,3,4],[2,4,6,8],confidence=1e-20,alternative='less'):confidence_interval",&[-1.,1.])]
#[test_case("stat:exact_binomial_test(0,5,0.25,confidence=1e-20,alternative='less'):confidence_interval",&[0.,2e-21])]
fn intervals_and_adjustment(s: &str, xs: &[f64]) {
    assert_list(s, xs)
}

#[test_case(
    "stat:exact_binomial_test(299999,399999,0.75,alternative='less'):p_value",
    0.5002427886356728
)]
// For n=2^63-512 and failure probability 2^-53 the mode has 1023
// failures. Summing the probabilities of 0..=900 and 1152..=4096
// failures at 90 decimal digits leaves a remainder below 1e-1134.
#[test_case(
    "stat:exact_binomial_test(9223372036854774144,9223372036854775296,0.9999999999999999):p_value",
    8.745071870004361e-5
)]
#[test_case(
    "stat:exact_binomial_test(1152,9223372036854775296,1.1102230246251565e-16):p_value",
    8.745071870004361e-5
)]
#[test_case("stat:exact_binomial_test(0,9,0.1):p_value", 1.)]
#[test_case("stat:exact_binomial_test(0,10,0.2):p_value", 0.228248064)]
#[test_case("stat:exact_binomial_test(7,10,0.25):p_value", 0.003505706787109375)]
#[test_case(
    "stat:exact_binomial_test(0,10,0.2,alternative='less'):p_value",
    0.1073741824
)]
#[test_case(
    "stat:exact_binomial_test(7,10,0.25,alternative='greater'):p_value",
    0.003505706787109375
)]
#[test_case("stat:exact_binomial_test(10,10,1):p_value", 1.)]
#[test_case("stat:exact_binomial_test(1,10,0):p_value", 0.)]
#[test_case(
    "stat:chi_square_independence_test([[12,8],[3,17]]):p_value",
    0.00898067124189882
)]
#[test_case(
    "stat:chi_square_independence_test([[12,8],[3,17]],correct=false):p_value",
    0.0032886143038479295
)]
// For x=[0,1,2], y=[0,m,2m+1], Sxx*Syy-Sxy^2 = 1/3. Hence
// t=sqrt(3)*(2m+1) and the two-sided p-value is 2*atan(1/t)/pi.
#[test_case(
    "stat:pearson_cor_test([0,1,2],[0,100000000,200000001]):p_value",
    1.837762975550492e-9
)]
#[test_case(
    "stat:pearson_cor_test([0,1,2],[0,-100000000,-200000001]):statistic",
    -346410163.24582624
)]
#[test_case(
    "stat:pearson_cor_test([0,1,2],[0,1000000,2000001]):statistic",
    3464103.347188562
)]
#[test_case("stat:pearson_cor_test([1,2,3],[1,2,6]):p_value", 0.21229561500966)]
#[test_case("stat:pearson_cor_test([1,2,3],[1,2,3]):p_value", 0.)]
#[test_case("stat:pearson_cor_test([1,2,5],[3,6,15]):p_value", 0.)]
#[test_case(
    "stat:one_sample_t_test([9007199254740992,9007199254740993],mu=9007199254740992):statistic",
    1.
)]
// The means straddle a power of two. Subtract before rounding the
// variable group's mean, which lies halfway between adjacent floats.
#[test_case(
    "stat:welch_t_test([9007199254740992,9007199254740992],[9007199254740991,9007199254740990]):estimate",
    1.5
)]
#[test_case(
    "stat:welch_t_test([9007199254740991,9007199254740990],[9007199254740992,9007199254740992]):estimate",
    -1.5
)]
// A constant column contributes to the difference of means, but it
// must not determine the unit in which we square the varying column.
#[test_case("stat:paired_t_test([1e200,1e200],[1,3],mu=1e200):statistic", -2.)]
#[test_case("stat:paired_t_test([1,3],[1e200,1e200],mu=-1e200):statistic", 2.)]
#[test_case("stat:welch_t_test([1e200,1e200],[1e-200,3e-200],mu=1e200):statistic", -2.)]
#[test_case(
    "stat:welch_t_test([1e-200,3e-200],[1e200,1e200],mu=-1e200):statistic",
    2.
)]
#[test_case("stat:welch_t_test([0,0],[0,5e-324]):statistic", -1.)]
#[test_case(
    "stat:paired_t_test([1.5e308,-1.5e308],[-1.5e308,1.5e308]):estimate",
    0.
)]
#[test_case(
    "stat:paired_t_test([1.5e308,1e308],[-1.5e308,-1e308],mu=1e308):statistic",
    3.
)]
fn scalar_cases(source: &str, expected: f64) {
    close(&both(source).unwrap(), expected)
}

#[test_case(
    "stat:one_sample_t_test([1e-300,2e-300],mu=1e300):statistic",
    Float(f64::NEG_INFINITY)
)]
#[test_case("stat:one_sample_t_test([1e-300,2e-300],mu=-1e300):p_value", Float(0.))]
#[test_case("stat:adjust_p([])",List([].into()))]
#[test_case("stat:adjust_p([null,null])",List([Null,Null].into()))]
#[test_case("stat:adjust_p([0.01,null,0.5])",List([Float(0.02),Null,Float(0.5)].into()))]
#[test_case("stat:pearson_cor_test([1,2,3],[1,2,6]):confidence_interval", Null)]
#[test_case("stat:exact_binomial_test(2,5,0.4):df", Null)]
#[test_case("stat:one_sample_t_test([1,null,2]):n", Int(2))]
#[test_case("stat:paired_t_test([1,null,3,4],[3,5,null,5]):n", Int(2))]
#[test_case("stat:welch_t_test([1,2,3],[1,null,4,5,6]):n",List([Int(3),Int(4)].into()))]
fn missing_values(source: &str, expected: Value) {
    check(source, expected)
}

#[test_case("stat:one_sample_t_test([1])", Kind::Domain)]
#[test_case("stat:one_sample_t_test([2,2])", Kind::Domain)]
#[test_case("stat:one_sample_t_test([1,2],alternative='both')", Kind::Domain)]
#[test_case("stat:one_sample_t_test([1,2],mu=null)", Kind::Type)]
#[test_case("stat:paired_t_test([1,2],[3])", Kind::Domain)]
#[test_case("stat:paired_t_test([1,2],[2,3])", Kind::Domain)]
#[test_case("stat:welch_t_test([1,2],[3,4],confidence=1)", Kind::Domain)]
#[test_case("stat:welch_t_test([1,1],[2,2])", Kind::Domain)]
#[test_case("stat:pearson_cor_test([1,2,3],[1,1,1])", Kind::Domain)]
#[test_case("stat:pearson_cor_test([1,2],[2,3])", Kind::Domain)]
#[test_case("stat:exact_binomial_test(3,2,0.5)", Kind::Domain)]
#[test_case("stat:exact_binomial_test(0,0,0.5)", Kind::Domain)]
#[test_case("stat:exact_binomial_test(1,2,1.01)", Kind::Domain)]
#[test_case("stat:chi_square_independence_test([[1,2]])", Kind::Domain)]
#[test_case("stat:chi_square_independence_test([[1],[2]])", Kind::Domain)]
#[test_case("stat:chi_square_independence_test([[0,0],[1,2]])", Kind::Domain)]
#[test_case("stat:chi_square_independence_test([[1,2],[3]])", Kind::Domain)]
#[test_case("stat:chi_square_independence_test([[0,1],[0,1]])", Kind::Domain)]
#[test_case("stat:chi_square_independence_test([[1,2],[1,-1]])", Kind::Domain)]
#[test_case("stat:chi_square_independence_test([[1,2],[1,null]])", Kind::Type)]
#[test_case(
    "stat:chi_square_independence_test([[1,2],[1,2]],correct=0)",
    Kind::Type
)]
#[test_case("stat:adjust_p([0,1,1.1])", Kind::Domain)]
#[test_case("stat:adjust_p([],method='other')", Kind::Domain)]
#[test_case("stat:adjust_p([],method=false)", Kind::Type)]
#[test_case("stat:adjust_p([0.01,'2'])", Kind::Type)]
fn diagnostics(source: &str, kind: Kind) {
    fails_at_call(source, Eval, kind)
}

#[test]
fn large_binomial_estimate_and_interval_round_to_the_same_float() {
    let p = Float(1f64.next_down());
    check(
        "stat:exact_binomial_test(9223372036854774144,9223372036854775296,0.9999999999999999) as @r;
        [@r:estimate,first(@r:confidence_interval),last(@r:confidence_interval)]",
        List([p.clone(), p.clone(), p].into())
    );
}

// Pair before removing missing observations. Independently checked by
// t.test(arr_delay, dep_delay, paired=TRUE) on the original January data.
#[test]
fn paired_flights() {
    let (mut x, mut y) = (Vec::new(), Vec::new());
    for row in include_str!("../../../docs/data/nyc-flights-2013-01.tsv")
        .lines()
        .skip(1)
    {
        let cols: Vec<_> = row.split('\t').collect();
        let read = |s: &str| {
            if s == "NA" || s.is_empty() {
                Null
            } else {
                Int(s.parse().unwrap())
            }
        };
        x.push(read(cols[8]));
        y.push(read(cols[5]));
    }
    let expr = parse("stat:paired_t_test(@x,@y) as @r; [@r:n,@r:statistic]").unwrap();
    let p = expr.bind(&["x", "y"]).unwrap();
    let inputs = [List(x.into()), List(y.into())];
    for p in [&p, &p.optimized()] {
        let Some(List(xs)) = p.eval(&inputs).unwrap() else {
            panic!()
        };
        assert_eq!(xs[0], Int(26398));
        assert!((xs[1].as_float().unwrap() + 38.660816).abs() < 1e-6);
    }
}

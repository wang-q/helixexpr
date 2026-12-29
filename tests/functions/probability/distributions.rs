use crate::{
    errors::{Stage::Eval, fails_at_call},
    support::{both, check},
};
use helixexpr::{Kind, Value, Value::*};
use test_case::test_case;

// R 4.4.2 stats. Tiny probabilities are checked relatively on purpose.
#[test_case("dist:binomial_pmf(3,12,0.2)", 0.23622320128000002)]
#[test_case("dist:binomial_cdf(3,12,0.2)", 0.7945689497599998)]
#[test_case("dist:binomial_cdf(8,125,0.005,upper_tail=true)", 1.772332438872907e-8)]
#[test_case("dist:binomial_pmf(500000,1000000,0.5)", 0.0007978843613317499)]
#[test_case("dist:binomial_cdf(500000,1000000,0.5)", 0.5003989421806658)]
// At the switch between beta tails, the two products in the initial
// denominator can round to the same float. Sum the binomial recurrence
// at 90 decimal digits for n=2^63-1, p=2^-53, k=0..=1022.
#[test_case(
    "dist:binomial_cdf(1022,9223372036854775807,1.1102230246251565e-16)",
    0.4833783970079601
)]
#[test_case(
    "dist:beta_cdf(1.1102230246251565e-16,1023,9223372036854774784)",
    0.5166216029920399
)]
// For an integral floating-point observation at the mode, Stirling's
// leading term 1/sqrt(2*pi*lambda) is accurate even beyond i64::MAX.
#[test_case("dist:poisson_pmf(1e30,1e30)", 3.989_422_804_014_327e-16)]
#[test_case("dist:poisson_pmf(1e308,1e308)", 3.989_422_804_014_327e-155)]
#[test_case("dist:poisson_cdf(1e30,1e30)", 0.5)]
#[test_case("dist:poisson_cdf(1e30,1e30,upper_tail=true)", 0.5)]
#[test_case("dist:poisson_pmf(4,3)", 0.16803135574154082)]
#[test_case("dist:poisson_cdf(4,3)", 0.8152632445237722)]
#[test_case("dist:poisson_cdf(30,0.25,upper_tail=true)", 2.0699045209492004e-53)]
#[test_case("dist:poisson_cdf(1000000,1000000)", 0.5002659614862837)]
#[test_case(
    "dist:normal_cdf(9007199254740993,mean=9007199254740992)",
    0.8413447460685429
)]
#[test_case(
    "dist:normal_cdf(9007199254740992.0,mean=9007199254740993)",
    0.15865525393145707
)]
#[test_case(
    "dist:normal_pdf(9007199254740993,mean=9007199254740992)",
    0.24197072451914337
)]
#[test_case("dist:exponential_pdf(1,2)", 0.2706705664732254)]
#[test_case("dist:exponential_cdf(1,2,upper_tail=true)", 0.1353352832366127)]
#[test_case("dist:exponential_quantile(1e-20,2)", 5e-21)]
#[test_case("dist:gamma_pdf(2.3,0.7,3.4)", 0.12952862577909097)]
#[test_case("dist:gamma_cdf(2.3,0.7,3.4)", 0.6464001674344313)]
#[test_case("dist:gamma_quantile(0.3,0.7,3.4)", 0.586567321134269)]
#[test_case("dist:gamma_cdf(54,2.5,1,upper_tail=true)", 1.0840750016876477e-21)]
#[test_case("dist:gamma_quantile(1e-20,2.5,1,upper_tail=true)", 51.71448861887898)]
#[test_case("dist:gamma_cdf(1e6,1e6,1)", 0.5001329807608725)]
// In units of the smallest positive float, x=100000. At unit scale
// the 75th percentile is 100213.61084464728, rounding to 100214 here.
#[test_case("dist:gamma_cdf(4.94066e-319,100000.5,5e-324)", 0.49978973871703475)]
#[test_case("dist:gamma_quantile(0.75,100000.5,5e-324)/5e-324", 100214.)]
#[test_case("dist:beta_pdf(0.2,1.5,2.75)", 1.759103540246914)]
#[test_case("dist:beta_cdf(0.2,1.5,2.75)", 0.27776282694734294)]
#[test_case("dist:beta_quantile(0.1,1.5,2.75)", 0.09337569264697102)]
#[test_case("dist:beta_cdf(0.998,2,10,upper_tail=true)", 1.1243520000000151e-26)]
#[test_case("dist:beta_quantile(1e-20,2,10,upper_tail=true)", 0.9921264115792948)]
#[test_case("dist:beta_cdf(0.45,450,550)", 0.5008454080228809)]
#[test_case("dist:chi_square_pdf(7.8,3)", 0.02255323720989601)]
#[test_case("dist:chi_square_cdf(7.8,3)", 0.9496689021401467)]
#[test_case("dist:chi_square_quantile(0.95,3)", 7.814727903251179)]
#[test_case("dist:chi_square_cdf(120,3,upper_tail=true)", 7.716790355634158e-26)]
#[test_case("dist:chi_square_quantile(1e-20,3,upper_tail=true)", 96.23912393809383)]
// At the center of a skewed law, swapping the parameters can produce
// negative zero in log odds. The two tails there are still distinct.
#[test_case("dist:f_cdf(1,400000,200000)", 0.49982832248945064)]
#[test_case("dist:f_cdf(1,200000,400000,upper_tail=true)", 0.49982832248945064)]
#[test_case("dist:f_cdf(1,400000,200000,upper_tail=true)", 0.5001716775105494)]
#[test_case("dist:f_quantile(0.5,400000,200000)", 1.0000016666705762)]
#[test_case("dist:beta_quantile(0.5,300000,100000)", 0.750000416667001)]
#[test_case("dist:binomial_cdf(299999,399999,0.75)", 0.5002427886356728)]
#[test_case("dist:f_pdf(1.8,4,7)", 0.1892039904842213)]
#[test_case("dist:f_cdf(1.8,4,7)", 0.7666317270808817)]
#[test_case("dist:f_quantile(0.9,4,7)", 2.9605340887350966)]
#[test_case("dist:f_cdf(1e9,4,7,upper_tail=true)", 1.0088943291311697e-30)]
#[test_case("dist:f_quantile(1e-20,4,7,upper_tail=true)", 1393013.2358419318)]
// P(a,x) and I(x;a,b) round to one in these cases. At b=2 the exact
// lower probability is x^a (1 + a(1-x)), also used for the inverse.
#[test_case("dist:beta_cdf(0.25,1e-20,2,upper_tail=true)", 6.362943611198908e-21)]
#[test_case("dist:beta_cdf(0.25,1e-20,0.5,upper_tail=true)", 2.63391579384963e-20)]
#[test_case(
    "dist:beta_quantile(1e-20,1e-20,2,upper_tail=true)",
    0.15859433956303937
)]
#[test_case("dist:gamma_cdf(0.1,1e-20,1,upper_tail=true)", 1.8229239584193907e-20)]
#[test_case(
    "dist:gamma_quantile(1e-20,1e-20,1,upper_tail=true)",
    0.26473701045154363
)]
// Stirling limits at the mode. Neither a+b nor twice the mean fits in f64.
#[test_case("dist:beta_pdf(0.5,1e308,1e308)", 1.1283791670955126e154)]
#[test_case("dist:f_pdf(1,1e308,1e307)", 8.505477996612624e152)]
#[test_case("dist:f_cdf(1,1e308,1e307)", 0.5)]
// If Y ~ Beta(a,b), the law of b*Y tends to Gamma(a,1) as b grows.
#[test_case("dist:beta_quantile(0.5,1000,1e308)", 9.996666864269652e-306)]
#[test_case("dist:f_quantile(0.5,2000,1e308)", 0.9996666864269652)]
#[test_case("dist:f_cdf(1e-50,2,1e308)", 1e-50)]
#[test_case("dist:f_quantile(1e-50,2,1e308)", 1e-50)]
#[test_case("dist:f_cdf(1e50,1e308,2,upper_tail=true)", 1e-50)]
#[test_case("dist:f_quantile(1e-50,1e308,2,upper_tail=true)", 1e50)]
// High-precision checks on asymmetric F distributions.
#[test_case(
    "dist:f_pdf(3.5628264347228046e42,262733.5080100835,0.04537494007589721)",
    6.409161613549026e-46
)]
#[test_case(
    "dist:f_quantile(0.8371867852484342,0.025779821343577904,597.4092810917169)",
    4.538548031178886e-5
)]
fn references(source: &str, expected: f64) {
    let Float(x) = both(source).unwrap() else {
        panic!("{source}")
    };
    assert!(
        (x / expected - 1.).abs() <= 1e-10,
        "{source}: {x} != {expected}"
    );
}

// The log-coordinate shift must remain visible at large shape
// parameters. Each of these laws has several representable positions
// on both sides of its median, even within two standard deviations.
#[test_case("gamma", "1e30,1e-30")]
#[test_case("beta", "1e30,1e100")]
#[test_case("beta", "1e30,4e30")]
#[test_case("beta", "1e30,5e30")]
#[test_case("beta", "1e30,1.6e31")]
#[test_case("f", "2e30,2e100")]
#[test_case("f", "2e100,2e30")]
fn concentrated_quantiles(name: &str, params: &str) {
    for upper in [false, true] {
        let expr = format!(
            "map([0.025,0.5,0.975],p=>dist:{name}_quantile(@p,{params},upper_tail={upper}))"
        );
        let List(xs) = both(&expr).unwrap() else {
            panic!("{expr}")
        };
        let mut q = xs.iter().map(|v| v.as_float().unwrap()).collect::<Vec<_>>();
        if upper {
            q.reverse();
        }
        assert!(q[0] < q[1] && q[1] < q[2], "{expr}: {q:?}");
        for (x, p) in q.into_iter().zip([0.025, 0.5, 0.975]) {
            let f = |y: f64| {
                both(&format!("dist:{name}_cdf({y:e},{params})"))
                    .unwrap()
                    .as_float()
                    .unwrap()
            };
            assert!(
                f(x.next_down()) <= p && p <= f(x.next_up()),
                "{expr}: {p} outside bracket at {x:e}"
            );
        }
    }
}

// Even the nearest positive float has a CDF above 0.5 in the
// first case. Interchanging the F degrees reciprocates the median.
#[test_case("dist:f_quantile(0.5,1e-300,1e300)", Float(0.))]
#[test_case("dist:f_quantile(0.5,1e300,1e-300)", Float(f64::INFINITY))]
// The exact binary64 product 1e40*1e-40 lies over 4,000 standard
// deviations below 1. Likewise the binary64 literal 0.2 lies above 1/5.
#[test_case("dist:gamma_cdf(1,1e40,1e-40)", Float(1.))]
#[test_case("dist:gamma_pdf(1,1e40,1e-40)", Float(0.))]
#[test_case("dist:beta_cdf(0.2,1e40,4e40)", Float(1.))]
#[test_case("dist:beta_pdf(0.2,1e40,4e40)", Float(0.))]
#[test_case("dist:binomial_pmf(1.5,2,0.5)", Float(0.))]
#[test_case("dist:binomial_cdf(1.5,2,0.5)", Float(0.75))]
#[test_case("dist:binomial_cdf(1,2,0.5,upper_tail=true)", Float(0.25))]
#[test_case("dist:binomial_pmf(2,64,1e-162)", Float(2.016e-321))]
#[test_case("dist:binomial_quantile(0.5,399999,0.75)", Int(299999))]
#[test_case("dist:binomial_quantile(0.5,399999,0.75,upper_tail=true)", Int(299999))]
#[test_case("dist:binomial_quantile(0.25,1,0.75)", Int(0))]
#[test_case("dist:binomial_quantile(0.25000000000000006,1,0.75)", Int(1))]
#[test_case("dist:binomial_quantile(0.0625,2,0.75)", Int(0))]
#[test_case("dist:binomial_quantile(0.25,2,0.5)", Int(0))]
#[test_case("dist:binomial_quantile(0.250001,2,0.5)", Int(1))]
#[test_case("dist:binomial_quantile(0.75,2,0.5,upper_tail=true)", Int(0))]
#[test_case("dist:binomial_quantile(0.749999,2,0.5,upper_tail=true)", Int(1))]
#[test_case("dist:binomial_quantile(1e-20,100,0.5,upper_tail=true)", Int(93))]
#[test_case("dist:poisson_quantile(1e-20,2,upper_tail=true)", Int(26))]
#[test_case("dist:poisson_pmf(0.5,1)", Float(0.))]
#[test_case("dist:poisson_pmf(Inf,1)", Float(0.))]
#[test_case("dist:poisson_cdf(Inf,1)", Float(1.))]
#[test_case("dist:poisson_cdf(Inf,1,upper_tail=true)", Float(0.))]
#[test_case("dist:poisson_cdf(1e30,0)", Float(1.))]
#[test_case("dist:binomial_cdf(1e30,20,0.5)", Float(1.))]
#[test_case("dist:binomial_pmf(1e30,20,0.5)", Float(0.))]
#[test_case("dist:binomial_quantile(1,20,0.5)", Int(20))]
#[test_case("dist:binomial_quantile(0,20,0.5,upper_tail=true)", Int(20))]
// The first median is 2^(-1/a). Both medians lie closer to the
// predecessor of 1 than to 1 itself or to the next lower float.
#[test_case("dist:beta_quantile(0.5,5000000000000000,1)", Float(1f64.next_down()))]
#[test_case("dist:beta_quantile(0.5,1e21,1e5)", Float(1f64.next_down()))]
// The exact mean is within 0.01 ulp of this float and the standard
// deviation below 1e-9 ulp. The median must round to the same float.
#[test_case("dist:beta_quantile(0.5,5e50,1.8e51)", Float(0.21739130434782608))]
#[test_case("dist:beta_quantile(1,2,3)", Float(1.))]
#[test_case("dist:beta_quantile(0,2,3,upper_tail=true)", Float(1.))]
#[test_case("dist:f_quantile(1,2,3)", Float(f64::INFINITY))]
#[test_case("dist:f_cdf(Inf,2,3)", Float(1.))]
#[test_case("dist:f_pdf(2,2e5,2e5)", Float(0.))]
#[test_case("dist:gamma_pdf(Inf,2,1)", Float(0.))]
#[test_case(
    "dist:uniform_pdf(9007199254740993,min=0,max=9007199254740992)",
    Float(0.)
)]
#[test_case(
    "dist:uniform_pdf(9007199254740992,min=9007199254740992,max=9007199254740993)",
    Float(1.)
)]
#[test_case(
    "dist:uniform_cdf(9007199254740993,min=9007199254740992,max=9007199254740994)",
    Float(0.5)
)]
#[test_case("dist:uniform_quantile(0.5,min=-9223372036854775808,max=9223372036854775807)", Float(-0.5))]
#[test_case(
    "dist:normal_quantile(0.75,mean=9007199254740993)",
    Float(9007199254740994.)
)]
#[test_case("dist:uniform_cdf(0,min=-1e308,max=1e308,upper_tail=true)", Float(0.5))]
#[test_case("dist:poisson_cdf(-0.5,1)", Float(0.))]
#[test_case("dist:poisson_cdf(1.5,0)", Float(1.))]
#[test_case("dist:poisson_quantile(1,0)", Int(0))]
#[test_case("dist:poisson_quantile(0,2)", Int(0))]
#[test_case("dist:binomial_quantile(0,5,1)", Int(5))]
#[test_case("dist:binomial_quantile(1,5,0)", Int(0))]
#[test_case("dist:binomial_quantile(0.3,0,0.1)", Int(0))]
#[test_case("dist:gamma_pdf(0,0.5,3)", Float(f64::INFINITY))]
#[test_case("dist:gamma_pdf(0,1,2)", Float(0.5))]
#[test_case("dist:beta_pdf(1,3,1)", Float(3.))]
#[test_case("dist:beta_pdf(0,0.5,0.7)", Float(f64::INFINITY))]
#[test_case("dist:f_pdf(0,2,5)", Float(1.))]
#[test_case("dist:f_quantile(0.5,4,4)", Float(1.))]
#[test_case("dist:beta_quantile(0.5,2,2)", Float(0.5))]
#[test_case("dist:chi_square_cdf(2,2)==dist:gamma_cdf(2,1,2)", Bool(true))]
#[test_case("dist:exponential_cdf(2,0.5)==dist:gamma_cdf(2,1,2)", Bool(true))]
#[test_case("dist:binomial_quantile(0.31250000000000006,4,0.5)", Int(2))]
#[test_case("dist:binomial_quantile(0.6875,4,0.5)", Int(2))]
#[test_case("dist:binomial_quantile(0.3125,4,0.5,upper_tail=true)", Int(2))]
#[test_case("dist:exponential_pdf(0,1e308)", Float(1e308))]
// P(X>5409) = 1.2579692e-16 and P(X>5410) = 1.0647694e-16.
#[test_case("dist:binomial_quantile(0.9999999999999999,10000,0.5)", Int(5410))]
#[test_case(
    "dist:binomial_quantile(0.5,9223372036854775807,0.5)",
    Int(4611686018427387903)
)]
#[test_case("dist:poisson_quantile(0.5,9007199254740993)", Int(9007199254740993))]
#[test_case("dist:poisson_quantile(0.5,9223372036854775807)", Int(i64::MAX))]
#[test_case("dist:poisson_cdf(999999999999999999,1e18)<0.5", Bool(true))]
#[test_case("dist:poisson_cdf(1000000000000000000,1e18)>0.5", Bool(true))]
#[test_case("dist:beta_pdf(1e-20,1e300,1.7976931348623157e308)", Float(0.))]
fn support_and_jumps(source: &str, expected: Value) {
    check(source, expected)
}

#[test_case("dist:poisson_quantile(1,2)", Kind::Overflow)]
#[test_case("dist:poisson_quantile(0,2,upper_tail=true)", Kind::Overflow)]
#[test_case("dist:poisson_quantile(0.5,1e30)", Kind::Overflow)]
#[test_case("dist:binomial_cdf(0,1.5,0.2)", Kind::Domain)]
#[test_case("dist:binomial_sample(0,0,1,-1)", Kind::Domain)]
#[test_case("dist:binomial_pmf(0,-1,0.2)", Kind::Domain)]
#[test_case("dist:poisson_sample(0,0,-1)", Kind::Domain)]
#[test_case("dist:exponential_quantile(0,0)", Kind::Domain)]
#[test_case("dist:gamma_pdf(1,0,2)", Kind::Domain)]
#[test_case("dist:gamma_cdf(1,2,-1)", Kind::Domain)]
#[test_case("dist:beta_quantile(0.5,Inf,1)", Kind::Domain)]
#[test_case("dist:f_cdf(1,2,0)", Kind::Domain)]
#[test_case("dist:chi_square_pdf(1,'2')", Kind::Type)]
fn diagnostics(source: &str, kind: Kind) {
    fails_at_call(source, Eval, kind)
}

// At these steps the complementary probability only differs by rounding.
// Match the step itself but leave the next representable input distinct.
#[test_case("binomial", ",1,0.1", 0, false)]
#[test_case("binomial", ",10,0.3", 4, false)]
#[test_case("binomial", ",3,0.65", 0, true)]
#[test_case("poisson", ",0.001", 0, false)]
#[test_case("poisson", ",3", 0, true)]
fn isolated_jump(name: &str, params: &str, k: i64, upper: bool) {
    let args = format!("{params},upper_tail={upper}");
    let cdf = format!("dist:{name}_cdf({k}{args})");
    let p = both(&cdf).unwrap().as_float().unwrap();
    let beyond = if upper { p.next_down() } else { p.next_up() };
    check(&format!("dist:{name}_quantile({cdf}{args})"), Int(k));
    check(
        &format!("dist:{name}_quantile({beyond:e}{args})"),
        Int(k + 1),
    );
}

// At p = 1 - 2^-53, even a unique rounded CDF can hide a large
// discrepancy in the other tail. The exact binomial P(X > 17) is
// about 1.5571e-16. Poisson(35) has P(X > 93) = 1.26997e-16 and
// Poisson(37) has P(X <= 0) = exp(-37) = 8.53305e-17.
#[test_case("binomial", ",20,0.1", false, 18)]
#[test_case("binomial", ",20,0.9", true, 2)]
#[test_case("poisson", ",35", false, 94)]
#[test_case("poisson", ",37", true, 1)]
fn rounded_near_one(name: &str, params: &str, upper: bool, expected: i64) {
    let s =
        format!("dist:{name}_quantile(0.9999999999999999{params},upper_tail={upper})");
    check(&s, Int(expected));
}

#[test]
fn repeated_rounded_jumps_use_the_smaller_tail() {
    // F(5409) and F(5410) both round to 1 - 2^-53, but only the second
    // exceeds it. Reflect the two positions to also cover the upper tail.
    check(
        "0.9999999999999999 as @p;
         [dist:binomial_cdf(5409,10000,0.5)==@p,
          dist:binomial_cdf(5410,10000,0.5)==@p,
          dist:binomial_quantile(@p,10000,0.5),
          dist:binomial_quantile(@p,10000,0.5,upper_tail=true)]",
        List([Bool(true), Bool(true), Int(5410), Int(4590)].into()),
    );
}

#[test_case("binomial", ",10,0.4")]
#[test_case("poisson", ",1.5")]
fn discrete_inversion(name: &str, params: &str) {
    for upper in [false, true] {
        for p in ["1e-20", "0.001", "0.1", "0.5", "0.975", "0.999999999"] {
            let f = |k: &str| format!("dist:{name}_cdf({k}{params},upper_tail={upper})");
            let (before, at) = (f("@k-1"), f("@k"));
            let jump = if upper {
                format!("{at}<={p} and {before}>{p}")
            } else {
                format!("{at}>={p} and {before}<{p}")
            };
            check(
                &format!(
                    "dist:{name}_quantile({p}{params},upper_tail={upper}) as @k; {jump}"
                ),
                Bool(true),
            );
        }
    }
}

#[test_case("uniform", "")]
#[test_case("normal", ",mean=3,sd=4")]
#[test_case("t", ",2.5")]
#[test_case("binomial", ",12,0.2")]
#[test_case("poisson", ",4")]
#[test_case("exponential", ",1.5")]
#[test_case("gamma", ",2,0.5")]
#[test_case("beta", ",0.9,2.2")]
#[test_case("chi_square", ",4")]
#[test_case("f", ",3,10")]
fn replay_matches_uniform_positions(name: &str, params: &str) {
    let sample = |n| format!("dist:{name}_sample({n},-42{params})");
    check(
        &format!(
            "{} as @xs; [count(@xs), @xs==take({},10), @xs==map(dist:uniform_sample(10,-42),p=>dist:{name}_quantile(@p{params}))]",
            sample(10),
            sample(20)
        ),
        List([Int(10), Bool(true), Bool(true)].into()),
    );
    let List(xs) = both(&sample(1)).unwrap() else {
        panic!()
    };
    if matches!(name, "binomial" | "poisson") {
        assert!(matches!(xs[0], Int(_)))
    } else {
        assert!(matches!(xs[0], Float(_)))
    }
    check(&sample(0), List([].into()));
}

//! statrs 0.19.1 src/distribution and src/stats_tests/ttest_onesample.rs.
use super::{close, number, numbers, relative};
use crate::support::check;
use helixexpr::Value::{Float, Int};
use test_case::test_case;

// binomial::test_inverse_cdf (including issues #185 and #330) and test_cdf_inverse_cdf.
#[test_case("0.3456,5,0.4", 2)]
#[test_case("3.472e-4,465,0.018", 1)]
#[test_case("0.75,6,0.5", 4)]
#[test_case("0.5,2,0.05", 0)]
#[test_case("0.9,10,0.005", 0)]
#[test_case("dist:binomial_cdf(3,10,0.3),10,0.3", 3)]
#[test_case("dist:binomial_cdf(4,10,0.3),10,0.3", 4)]
#[test_case("dist:binomial_cdf(4,6,0.5),6,0.5", 4)]
fn binomial_inverse_cdf(args: &str, k: i64) {
    check(&format!("dist:binomial_quantile({args})"), Int(k));
}

// gamma::test_inverse_cdf_shape_below_one_is_finite (#361, #373).
#[test_case(0.01)]
#[test_case(0.05)]
#[test_case(0.1)]
#[test_case(0.18)]
#[test_case(0.3)]
#[test_case(0.5)]
#[test_case(0.8)]
fn gamma_shape_below_one_is_finite(shape: f64) {
    for p in [
        1e-8, 1e-6, 1e-4, 1e-3, 1e-2, 0.05, 0.1, 0.25, 0.5, 0.9, 0.999,
    ] {
        let s = format!("dist:gamma_quantile({p:e},{shape},1)");
        let q = number(&s);
        assert!(q.is_finite() && q >= 0., "{s}: {q}");
    }
}

// gamma::test_inverse_cdf_small_shape_reference (SciPy / mpmath, 60 digits).
#[test_case(0.5, 1.0, 0.01, 7.854_392_895_485_099e-5)]
#[test_case(0.5, 2.0, 0.01, 3.927_196_447_742_549_6e-5)]
#[test_case(0.3, 1.0, 0.05, 3.211_034_699_722_962e-5)]
#[test_case(0.8, 1.0, 0.001, 1.627_234_311_891_861e-4)]
#[test_case(0.1, 1.0, 0.5, 5.933_911_044_602_262e-4)]
#[test_case(0.5, 0.5, 0.1, 1.579_077_409_343_123e-2)]
#[test_case(0.18, 0.18, 0.25, 1.616_719_801_941_618_7e-3)]
fn gamma_inverse_small_shape(shape: f64, rate: f64, p: f64, expected: f64) {
    let s = format!("dist:gamma_quantile({p},{shape},1/{rate})");
    relative(number(&s), expected, 1e-10, &s);
}

#[test_case(0.3)]
#[test_case(0.5)]
#[test_case(0.8)]
#[test_case(1.0)]
#[test_case(2.5)]
#[test_case(10.0)]
fn gamma_inverse_round_trip_and_monotone(shape: f64) {
    for rate in [0.5, 1.0, 2.0] {
        let mut previous = f64::NEG_INFINITY;
        for p in [0.05, 0.1, 0.25, 0.5, 0.75, 0.9] {
            let s = format!(
                "dist:gamma_quantile({p},{shape},1/{rate}) as @q;
                [@q,dist:gamma_cdf(@q,{shape},1/{rate})]"
            );
            let [q, cdf] = numbers(&s);
            assert!(q > previous, "{s}: {q} <= {previous}");
            close(cdf, p, 1e-8, &s);
            previous = q;
        }
    }
}

#[test_case("dist:gamma_pdf(0,1+5e-10,1)", 0.)]
#[test_case("dist:gamma_pdf(0,1-5e-10,1)", f64::INFINITY)]
#[test_case("dist:beta_pdf(0,0.5,2)", f64::INFINITY)]
#[test_case("dist:beta_pdf(1,2,0.5)", f64::INFINITY)]
#[test_case("dist:beta_pdf(0,1,2)", 2.)]
#[test_case("dist:beta_pdf(0,2,3)", 0.)]
#[test_case("dist:beta_pdf(1,2,3)", 0.)]
fn density_at_boundaries(s: &str, expected: f64) {
    check(s, Float(expected))
}

#[test_case(2., 3., -38.961_625_081_668_686)]
#[test_case(0.05, 0.05, 16.002_056_822_547_67)]
#[test_case(5., 0.001, 13.796_869_938_301_04)]
fn beta_ln_pdf_near_upper_boundary(a: f64, b: f64, expected: f64) {
    let s = format!("dist:beta_pdf(1-1e-9,{a},{b})");
    close(number(&s).ln(), expected, 5e-14, &s);
}

#[test]
fn beta_near_uniform_shapes_are_not_uniform() {
    let a = 1. + 5e-10;
    let x = 0.5_f64;
    let s = "1+5e-10 as @a; [dist:beta_cdf(0.5,@a,1),dist:beta_cdf(0.5,@a,1,upper_tail=true),dist:beta_pdf(0.5,@a,1)]";
    let [cdf, sf, pdf] = numbers(s);
    close(cdf, x.powf(a), 5e-15, s);
    close(sf, 1. - x.powf(a), 5e-15, s);
    close(pdf, a * x.powf(a - 1.), 5e-15, s);
}

// students_t::test_inv_cdf_high_precision. mpsci with mpmath at 200 digits.
#[test_case(0.001, 1.0, -318.30883898555044)]
#[test_case(0.010, 1.0, -31.820515953773956)]
#[test_case(0.100, 1.0, -3.077683537175253)]
#[test_case(0.150, 1.0, -1.9626105055051506)]
#[test_case(0.200, 1.0, -1.3763819204711734)]
#[test_case(0.250, 1.0, -1.0)]
#[test_case(0.300, 1.0, -0.7265425280053609)]
#[test_case(0.350, 1.0, -0.5095254494944289)]
#[test_case(0.400, 1.0, -0.32491969623290623)]
#[test_case(0.450, 1.0, -0.15838444032453625)]
#[test_case(0.001, 10.0, -4.143700494046589)]
#[test_case(0.010, 10.0, -2.763769458112696)]
#[test_case(0.100, 10.0, -1.3721836411103356)]
#[test_case(0.150, 10.0, -1.093058073590526)]
#[test_case(0.200, 10.0, -0.8790578285505887)]
#[test_case(0.250, 10.0, -0.6998120613124317)]
#[test_case(0.300, 10.0, -0.5415280387550157)]
#[test_case(0.350, 10.0, -0.3965914937556218)]
#[test_case(0.400, 10.0, -0.26018482949208016)]
#[test_case(0.450, 10.0, -0.12889018929327375)]
#[test_case(0.001, 100.0, -3.173739493738783)]
#[test_case(0.010, 100.0, -2.364217366238482)]
#[test_case(0.100, 100.0, -1.290074761346516)]
#[test_case(0.150, 100.0, -1.041835900908347)]
#[test_case(0.200, 100.0, -0.845230424491016)]
#[test_case(0.250, 100.0, -0.6769510430114715)]
#[test_case(0.300, 100.0, -0.5260762706003463)]
#[test_case(0.350, 100.0, -0.3864289804076715)]
#[test_case(0.400, 100.0, -0.2540221824582278)]
#[test_case(0.450, 100.0, -0.12598088204153965)]
fn student_t_inverse_high_precision(p: f64, df: f64, expected: f64) {
    let s = format!(
        "[dist:t_quantile({p},{df}),dist:t_quantile(1-{p},{df}),dist:t_quantile({p},{df},upper_tail=true)]"
    );
    let [left, right, upper] = numbers(&s);
    relative(left, expected, 1e-12, &s);
    relative(right, -expected, 1e-12, &s);
    relative(upper, -expected, 1e-12, &s);
}

// ttest_onesample::test_jmp_example.
#[test_case("two_sided", 0.004552621060635401)]
#[test_case("greater", 0.0022763105303177005)]
#[test_case("less", 0.9977236894696823)]
fn jmp_example(alternative: &str, p: f64) {
    let s = format!(
        "stat:one_sample_t_test([
        20.70,27.46,22.15,19.85,21.29,24.75,20.75,22.91,25.34,20.33,
        21.54,21.08,22.14,19.56,21.10,18.04,24.12,19.95,19.72,18.28,
        16.26,17.46,20.53,22.12,25.06,22.44,19.08,19.88,21.39,22.33,25.79
    ],mu=20,alternative='{alternative}') as @r; [@r:statistic,@r:p_value]"
    );
    let [t, actual] = numbers(&s);
    relative(t, 3.066831635284081, 1e-14, &s);
    relative(actual, p, 1e-12, &s);
}

// beta::test_{pdf,cdf,sf}_input_*, fisher_snedecor::test_{cdf,sf}_lower_bound.
#[test_case("beta", "-1,1,1", 0.)]
#[test_case("beta", "2,1,1", 1.)]
#[test_case("f", "-1,0.1,0.1", 0.)]
fn outside_support(law: &str, args: &str, lower: f64) {
    let s = format!(
        "[dist:{law}_pdf({args}),dist:{law}_cdf({args}),dist:{law}_cdf({args},upper_tail=true)]"
    );
    assert_eq!(numbers(&s), [0., lower, 1. - lower], "{s}");
}

#[test_case(0.1)]
#[test_case(1.)]
#[test_case(10.)]
fn exponential_endpoints(rate: f64) {
    let s = format!(
        "[dist:exponential_pdf(0,{rate}),dist:exponential_cdf(0,{rate}),
        dist:exponential_pdf(Inf,{rate}),dist:exponential_cdf(Inf,{rate})]"
    );
    assert_eq!(numbers(&s), [rate, 0., 0., 1.]);
}

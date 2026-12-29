//! StatOxide so-dist, student_t_fisher_f_and_beta_prime_extreme_tail_regressions.
use super::{close, number, numbers, relative};
use test_case::test_case;

// Upstream's scipy.stats.t.cdf table straddles |t| = sqrt(3).
#[test_case(1e6, -1e-4, 4.999_601_057_819_999e-1)]
#[test_case(1e8, -1e-4, 4.999_601_057_721_261e-1)]
#[test_case(1e9, -1e-4, 4.999_601_057_720_363e-1)]
#[test_case(1e8, 1.70, 9.554_345_356_865_907e-1)]
#[test_case(1e8, 1.75, 9.599_408_416_027_384e-1)]
#[test_case(1e9, -2.25, 1.222_447_276_328_188e-2)]
fn student_t_large_df(df: f64, t: f64, expected: f64) {
    let s = format!(
        "[dist:t_cdf({t:e},{df:e}),dist:t_cdf({:e},{df:e},upper_tail=true)]",
        -t
    );
    let [cdf, sf] = numbers(&s);
    close(cdf, expected, 2e-15, &s);
    close(sf, expected, 2e-15, &s);
}

#[test_case(1e12)]
#[test_case(1e15)]
#[test_case(1e18)]
#[test_case(1e100)]
fn student_t_normal_limit(df: f64) {
    for upper in [false, true] {
        let opts = format!("upper_tail={upper}");
        assert_eq!(number(&format!("dist:t_cdf(0,{df:e},{opts})")), 0.5);
        for x in [-12.0, -2.25, -1.75, -1e-4, 1e-4, 1.75, 2.25, 12.0] {
            let s = format!(
                "[dist:t_cdf({x:e},{df:e},{opts}),dist:normal_cdf({x:e},{opts})]"
            );
            let [t, normal] = numbers(&s);
            close(t, normal, if df >= 1e15 { 5e-15 } else { 1e-11 }, &s);
        }
    }
}

#[test_case(-100.0)]
#[test_case(-1e100)]
fn student_t_tiny_df(x: f64) {
    let s = format!("dist:t_cdf({x:e},1e-17)");
    let p = number(&s);
    assert!(p < 0.5, "{s}: {p}");
    close(p, 0.5 * (1e-17 / (1e-17 + x * x)).powf(0.5e-17), 1e-14, &s);
}

#[test_case(1.0)]
#[test_case(1e4)]
#[test_case(1e12)]
#[test_case(1e40)]
fn fisher_f_upper_tail(x: f64) {
    let s = format!("[dist:f_cdf({x:e},2,5),dist:f_cdf({x:e},2,5,upper_tail=true)]");
    let [cdf, sf] = numbers(&s);
    let exact = (1.0 + 0.4 * x).powf(-2.5);
    relative(sf, exact, 1e-13, &s);
    close(cdf, 1.0 - exact, 1e-14, &s);
}

#[test]
fn fisher_f_product_overflows() {
    let [cdf, sf] =
        numbers("[dist:f_cdf(1e305,1000,10),dist:f_cdf(1e305,1000,10,upper_tail=true)]");
    assert_eq!(cdf, 1.0);
    assert!(sf.is_finite() && sf >= 0.0);
}

#[test]
fn fisher_f_symmetric_midpoint() {
    let tails =
        numbers("[dist:f_cdf(1,1e100,1e100),dist:f_cdf(1,1e100,1e100,upper_tail=true)]");
    assert_eq!(tails, [0.5, 0.5]);
}

#[test_case(2e-25, 8.094_379_124_341_005e-26)]
#[test_case(8e-25, 1.892_036_873_467_980_7e-25)]
fn fisher_f_tiny_denominator_df(x: f64, expected: f64) {
    let s = format!("dist:f_cdf({x:e},4,2e-25)");
    relative(number(&s), expected, 1e-14, &s);
}

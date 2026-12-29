//! StatOxide so-stats, tests from descriptive, correlation, parametric,
//! nonparametric and multiple_testing.
use super::{bind, close, number, numbers, relative, with_budget};
use crate::support::{both, check};
use helixexpr::{Value, Value::*};
use test_case::test_case;

#[test]
fn compensated_moments_resist_catastrophic_cancellation() {
    let s = "map([1,2,3,4,5],v=>1e9+@v) as @x; [mean(@x),stat:var(@x),stat:sd(@x)]";
    let [avg, variance, sd] = numbers(s);
    close(avg, 1e9 + 3., 1e-12, s);
    close(variance, 2.5, 1e-12, s);
    close(sd, 2.5_f64.sqrt(), 1e-12, s);
}

#[test]
fn hyndman_fan_r7_and_average_ranks() {
    assert_eq!(
        numbers(
            "[10,20,30,40] as @x; [stat:quantile(@x,0.25),stat:quantile(@x,0.5),
        stat:quantile(@x,0.75),stat:median(@x)]"
        ),
        [17.5, 25., 32.5, 25.]
    );
    assert_eq!(
        numbers("stat:rank([10,30,20,20,40])"),
        [1., 4., 2.5, 2.5, 5.]
    );
}

#[test]
fn large_median_absolute_deviations() {
    // HelixExpr reports raw MAD, so no normal-consistency scale factor.
    let [q, mad] = numbers(
        "[-1.5e308,-1.5e308,0.5e308,1.5e308,1.5e308] as @xs;
        [stat:quantile(@xs,0.25),stat:median_abs_dev(@xs)]",
    );
    assert_eq!(q, -1.5e308);
    relative(mad, 1e308, 1e-14, "raw MAD");
    check(
        "stat:median_abs_dev([-1.5e308,-1.5e308,0,1.5e308,1.5e308])",
        Float(1.5e308),
    );
}

#[test_case(1e-300, 1e-300, 0.)]
#[test_case(1e-160, 1e-160, 0.)]
#[test_case(1e-100, 1e-100, 0.)]
#[test_case(1., 1., 0.)]
#[test_case(1e100, 1e100, 0.)]
#[test_case(1e160, 1e160, 0.)]
#[test_case(1e300, 1e300, 0.)]
#[test_case(1e-300, 1e300, 0.)]
#[test_case(1., 1., 1e13)]
fn pearson_scale_and_shift_invariance(a: f64, b: f64, shift: f64) {
    let s = format!("map([1,2,3,4,5],v=>@v*{a:e}+{shift:e}) as @x;
        map([1,3,2,5,4],v=>@v*{b:e}+{shift:e}) as @y;
        stat:pearson_cor_test(@x,@y) as @r;
        [stat:cor(@x,@y),@r:estimate,@r:p_value,first(@r:confidence_interval),last(@r:confidence_interval)]");
    let [cor, estimate, p, lo, hi] = numbers(&s);
    close(cor, 0.8, 1e-14, &s);
    assert_eq!(cor, estimate);
    close(p, 0.104_088_038_661_827_82, 1e-13, &s);
    assert!(lo < estimate && estimate < hi, "{s}");
}

#[test]
fn covariance_extreme_scales_and_shifts() {
    let s = "[1,2,3,4,5] as @x; [2.5,4,5.25,8.75,9.5] as @y;
        [stat:cov(@x,@y),stat:cov([3,3,3,3,3],@y),
        stat:cov(map(@x,v=>@v*1e-300),map(@y,v=>@v*1e300)),
        stat:cov(map(@x,v=>@v+1e12),map(@y,v=>@v+1e12))]";
    let [cov, constant, mixed, shifted] = numbers(s);
    assert_eq!(cov, 4.6875);
    assert_eq!(constant, 0.);
    relative(mixed, cov, 1e-12, s);
    relative(shifted, cov, 1e-11, s);
}

// Issue #11. The Pearson estimate, t statistic and interval are separate
// fields in HelixExpr. Only n=3 has a null interval.
#[test]
fn exact_monotone_unity_inference() {
    check(
        "stat:pearson_cor_test([1,2,3],[1,2,3]) as @r;
        [@r:estimate,@r:statistic,@r:p_value,@r:confidence_interval]",
        List([Float(1.), Float(f64::INFINITY), Float(0.), Null].into()),
    );
    let s = "[1,2,3,4] as @x; [10,20,30,40] as @y;
        stat:pearson_cor_test(@x,@y) as @r;
        [stat:cor(@x,@y),@r:estimate,@r:p_value,first(@r:confidence_interval),last(@r:confidence_interval)]";
    assert_eq!(numbers(s), [1., 1., 0., 1., 1.]);
    for pow in [-300, 0, 300] {
        let scale = 2_f64.powi(pow);
        let s = format!(
            "[1,2,3,4] as @x; {scale:e} as @s;
            [stat:cor(@x,map(@x,v=>(3.5+@v)*@s)),stat:cor(@x,map(@x,v=>(3.5-@v)*@s))]"
        );
        assert_eq!(numbers(&s), [1., -1.]);
    }
    let tied = "stat:cor(stat:rank([1,2,3]),stat:rank([10,10,20]))";
    close(number(tied), 3_f64.sqrt() / 2., 1e-15, tied);
}

#[test_case(100)]
#[test_case(1_000)]
#[test_case(10_000)]
#[test_case(480_000)]
fn single_adjacent_swap(n: usize) {
    // The input permutations are their own rank vectors. At 480,000
    // the expected correlation is just one representable step below 1.
    let x: Vec<Value> = (1..=n).map(|i| Float(i as f64)).collect();
    let x = List(x.into());
    let expected = 1. - 12. / (n as u64 * (n as u64 * n as u64 - 1)) as f64;
    assert!(expected < 1.);
    for reversed in [false, true] {
        let mut y: Vec<Value> = (1..=n).map(|i| Float(i as f64)).collect();
        if reversed {
            y.reverse();
        }
        y.swap(n - 1, n - 2);
        // Two units per pair for host inputs and six for paired observations.
        let result = with_budget(
            "stat:cor(@x,@y)",
            &["x", "y"],
            &[x.clone(), List(y.into())],
            8 * n + 100,
        );
        assert_eq!(result, Float(if reversed { -expected } else { expected }));
    }
}

#[test]
fn t_tests_match_exact_identities() {
    let s = "[2.1,2.5,2.9,3.1,2.8,2.6] as @x; [1.0,1.3,1.5,1.1,1.4,1.2] as @y;
        stat:one_sample_t_test(@x,mu=2) as @one;
        [@one:p_value,@one:estimate,first(@one:confidence_interval),last(@one:confidence_interval),
         stat:welch_t_test(@x,@y):df,stat:paired_t_test(@x,@y):p_value]";
    let [one, mean, lo, hi, df, paired] = numbers(s);
    assert!(one < 0.01 && lo < mean && mean < hi);
    assert!(df <= 10. + 1e-12);
    assert!(paired < 1e-3);
}

#[test]
fn contingency_with_yates_correction() {
    let s = "stat:chi_square_independence_test([[30,10],[5,35]]) as @r;
        [@r:statistic,@r:p_value]";
    let [chi, p] = numbers(s);
    close(chi, 2. * 12_f64.powi(2) * (1. / 17.5 + 1. / 22.5), 1e-13, s);
    assert!(p < 1e-6);
}

#[test]
fn asymmetric_exact_binomial_matches_enumeration() {
    // Expand the upstream (k=7,n=10,p=0.25) check to all observations.
    // The weights C(n,k) * 3^(n-k) count equiprobable outcomes exactly.
    let weights: Vec<u64> = (0..=10)
        .scan(1_u64, |c, k| {
            let weight = *c * 3_u64.pow(10 - k);
            *c = *c * u64::from(10 - k) / u64::from(k + 1);
            Some(weight)
        })
        .collect();
    assert_eq!(weights.iter().sum::<u64>(), 4_u64.pow(10));
    for (k, observed) in weights.iter().enumerate() {
        let mass = weights.iter().filter(|w| *w <= observed).sum::<u64>();
        let s = format!(
            "stat:exact_binomial_test({k},10,0.25) as @r;
            [@r:p_value,first(@r:confidence_interval),last(@r:confidence_interval)]"
        );
        let [p, lo, hi] = numbers(&s);
        close(p, mass as f64 / 4_f64.powi(10), 1e-13, &s);
        assert!((lo..=hi).contains(&(k as f64 / 10.)));
    }
}

#[test]
fn fwer_and_fdr_dominance_ordering() {
    let s = "[0.001,0.01,0.024,0.035,0.055,0.40,0.72,0.91] as @ps;
        [@ps,stat:adjust_p(@ps,method='BH'),stat:adjust_p(@ps),stat:adjust_p(@ps,method='bonferroni')]";
    let List(rows) = both(s).unwrap() else {
        panic!()
    };
    for pair in rows.windows(2) {
        let (List(a), List(b)) = (&pair[0], &pair[1]) else {
            panic!()
        };
        assert_eq!((a.len(), b.len()), (8, 8));
        for (x, y) in a.iter().zip(b.iter()) {
            assert!(
                x.as_float().unwrap() <= y.as_float().unwrap() + 1e-15,
                "{x:?} > {y:?}"
            );
        }
    }
}

#[test_case("holm")]
#[test_case("BH")]
#[test_case("bonferroni")]
fn adjust_pvalues_ties_and_edge_cases(method: &str) {
    let s = format!("stat:adjust_p(@ps,method='{method}')");
    let eval = bind(&s, &["ps"]);
    for n in [1, 64, 256, 10_000] {
        let ps: Vec<f64> = (0..n)
            .map(|i| match i % 11 {
                0 => -0.0,
                1 => 0.0,
                2 => 1.0,
                3 => 1e-315,
                4 => 0.01,
                5 => 0.5,
                _ => (i * 73 % n) as f64 / n as f64,
            })
            .collect();
        let input = List(ps.iter().copied().map(Float).collect::<Vec<_>>().into());
        let List(values) = eval(&[input]) else {
            panic!()
        };
        assert_eq!(values.len(), n);
        let mut order: Vec<_> = (0..n).collect();
        order.sort_by(|&a, &b| ps[a].total_cmp(&ps[b]));
        let mut previous: Option<(f64, f64)> = None;
        for i in order {
            let p = ps[i];
            let q = values[i].as_float().unwrap();
            assert!((p..=1.).contains(&q), "{method} n={n}: {p} -> {q}");
            // HelixExpr treats both zero signs as numerically equal. bind()
            // still checks all output bits across evaluation modes.
            if p == 0. {
                assert_eq!(q, 0., "{method} n={n}");
            }
            if let Some((last_p, last_q)) = previous {
                assert!(last_q <= q, "{method} n={n}: {last_q} > {q}");
                if p == last_p {
                    assert_eq!(q, last_q);
                }
            }
            previous = Some((p, q));
        }
    }
}

#[test_case("holm")]
#[test_case("BH")]
#[test_case("bonferroni")]
fn adjustments_restore_the_original_order(method: &str) {
    // Upstream permutes 300 probabilities in [0.5,1). Repeat at a
    // smaller scale so Holm and Bonferroni do not clip every value to 1.
    let s = format!("stat:adjust_p(@ps,method='{method}')");
    let adjust = bind(&s, &["ps"]);
    for scale in [1.0, 0.001] {
        let ps: Vec<_> = (0..300)
            .map(|i| (0.5 + 0.49 * f64::from(i * 73 % 300) / 300.) * scale)
            .collect();
        let input = List(ps.iter().copied().map(Float).collect::<Vec<_>>().into());
        let List(actual) = adjust(&[input]) else {
            panic!()
        };
        let mut sorted = ps.clone();
        sorted.sort_by(f64::total_cmp);
        let n = sorted.len();
        assert_eq!(actual.len(), n);
        for (i, &p) in ps.iter().enumerate() {
            let expected = match method {
                "bonferroni" => (n as f64 * p).min(1.),
                "holm" => sorted
                    .iter()
                    .enumerate()
                    .filter(|&(_, &q)| q <= p)
                    .map(|(j, &q)| (n - j) as f64 * q)
                    .fold(0., f64::max)
                    .min(1.),
                "BH" => sorted
                    .iter()
                    .enumerate()
                    .filter(|&(_, &q)| q >= p)
                    .map(|(j, &q)| (n as f64 / (j + 1) as f64) * q)
                    .fold(1., f64::min),
                _ => unreachable!(),
            };
            relative(
                actual[i].as_float().unwrap(),
                expected,
                4. * f64::EPSILON,
                &s,
            );
        }
    }
}

#[test]
fn bh_identical_p_values() {
    check(
        "stat:adjust_p(map(range(0,512),i=>0.02),method='BH')",
        List(vec![Float(0.02); 512].into()),
    );
}

//! epistat-stats tests/{gamma,beta}_mpmath.rs. The grids contain both
//! original rounded tails, even when subtracting one of them from 1 gives 0.
use super::{bind, close, number, numbers, relative};
use helixexpr::Value::{Float, List};
use test_case::test_case;

fn rows<const N: usize>(data: &str, count: usize) -> impl Iterator<Item = [f64; N]> {
    assert_eq!(data.lines().count(), count + 1);
    data.lines().skip(1).map(|line| {
        let mut fields = line.split('\t');
        let row =
            std::array::from_fn(|_| fields.next().expect(line).parse().expect(line));
        assert!(fields.next().is_none(), "{line}");
        row
    })
}

fn tails(law: &str) -> impl Fn(f64, f64, f64) -> [f64; 2] {
    let source = match law {
        "gamma" => "[dist:gamma_cdf(@x,@a,@b),dist:gamma_cdf(@x,@a,@b,upper_tail=true)]",
        "beta" => "[dist:beta_cdf(@x,@a,@b),dist:beta_cdf(@x,@a,@b,upper_tail=true)]",
        _ => unreachable!(),
    };
    let eval = bind(source, &["x", "a", "b"]);
    move |x, a, b| {
        let List(values) = eval(&[Float(x), Float(a), Float(b)]) else {
            panic!("{law}")
        };
        std::array::from_fn(|i| values[i].as_float().expect(law))
    }
}

// Use the project's probability accuracy target on each tail. The reference
// library's internal error bounds depend on its particular iteration scheme.
#[test]
fn beta_grid() {
    let beta = tails("beta");
    for [a, b, x, lower, upper] in rows(include_str!("beta.tsv"), 2053) {
        let check = |a, b, x, p, q| {
            let label = format!("Beta({a},{b}) at {x:e}");
            let [cdf, sf] = beta(x, a, b);
            relative(cdf, p, 1e-10, &label);
            relative(sf, q, 1e-10, &label);
        };
        check(a, b, x, lower, upper);
        // Only pass 1-x as a single input when that subtraction was exact.
        if 1.0 - (1.0 - x) == x {
            check(b, a, 1.0 - x, upper, lower);
        }
    }
}

#[test]
fn gamma_grid_and_closed_forms() {
    let gamma = tails("gamma");
    for [a, x, lower, upper] in rows(include_str!("gamma.tsv"), 324 + 112) {
        let label = format!("Gamma({a},1) at {x:e}");
        let [cdf, sf] = gamma(x, a, 1.);
        relative(cdf, lower, 1e-10, &label);
        relative(sf, upper, 1e-10, &label);
    }
}

#[test]
fn recurrence() {
    let gamma = tails("gamma");
    for [a, x, d] in rows(include_str!("recurrence.tsv"), 299) {
        let [p, q] = gamma(x, a, 1.);
        let [pp, qq] = gamma(x, a + 1., 1.);
        let label = format!("Gamma({a},1) at {x:e}");
        // DLMF 8.8.5-6. Allow rounding on both sides of each difference.
        let error = 1e-10 * (p.min(q) + pp.min(qq));
        close(pp, p - d, error + 4. * f64::EPSILON * (p + pp), &label);
        close(qq, q + d, error + 4. * f64::EPSILON * (q + qq), &label);
    }
}

#[test]
fn edges() {
    for shape in [1e-300, 0.5, 3.0, 1e10] {
        for (x, expected) in [("0.0", [0., 1.]), ("-0.0", [0., 1.]), ("Inf", [1., 0.])] {
            let s = format!(
                "[dist:gamma_cdf({x},{shape:e},1),dist:gamma_cdf({x},{shape:e},1,upper_tail=true)]"
            );
            assert_eq!(
                numbers(&s).map(f64::to_bits),
                expected.map(f64::to_bits),
                "{s}"
            );
        }
    }
    let tiny = f64::from_bits(1);
    for (x, want) in [
        (1e-300, "3.4100327489208971387e-321"),
        (1.0, "1.0839006523431638578e-324"),
        (5.0, "5.673334029200999105e-327"),
    ] {
        let s = format!(
            "[dist:gamma_cdf({x:e},{tiny:e},1),dist:gamma_cdf({x:e},{tiny:e},1,upper_tail=true)]"
        );
        let [cdf, sf] = numbers(&s);
        assert_eq!(cdf, 1.0, "{s}");
        close(sf, want.parse().unwrap(), tiny, &s);
    }
    let s = "dist:gamma_cdf(745,3,1,upper_tail=true)";
    close(
        number(s),
        "7.8534308073502550296e-319".parse().unwrap(),
        tiny,
        s,
    );
}

#[test_case(1e15)]
#[test_case(1e300)]
fn the_centre_of_a_very_large_shape(a: f64) {
    // DLMF 8.12.15 and 8.12.17, through the 1 / a correction.
    let delta = (1. / 3. + 1. / (540. * a)) / (std::f64::consts::TAU.sqrt() * a.sqrt());
    let label = format!("Gamma({a},1) at {a:e}");
    let [p, q] = tails("gamma")(a, a, 1.);
    close(p, 0.5 + delta, 16. * f64::EPSILON, &label);
    close(q, 0.5 - delta, 16. * f64::EPSILON, &label);
}

#[test_case(1e-300)]
#[test_case(1e-12)]
#[test_case(0.1)]
#[test_case(0.5)]
#[test_case(0.9)]
#[test_case(1.0 - 1e-12)]
fn exponential_quantiles(p: f64) {
    let s = format!(
        "[dist:gamma_quantile({p:e},1,1),dist:chi_square_quantile({p:e},2),dist:exponential_quantile({p:e},1)]"
    );
    let [g, c, e] = numbers(&s);
    let expected = -(-p).ln_1p();
    for x in [g, c * 0.5, e] {
        relative(x, expected, 8. * f64::EPSILON, &s);
    }
}

#[test_case(1e-3)]
#[test_case(0.02)]
#[test_case(0.3)]
#[test_case(1.)]
#[test_case(2.5)]
#[test_case(11.)]
#[test_case(12.5)]
#[test_case(80.)]
#[test_case(1000.)]
#[test_case(1e5)]
#[test_case(1e7)]
fn the_quantile_inverts_both_tails(shape: f64) {
    let gamma = tails("gamma");
    let inverse = bind(
        "dist:gamma_quantile(@p,@shape,1,upper_tail=@up)",
        &["p", "shape", "up"],
    );
    for p in [1e-300_f64, 1e-100, 1e-20, 1e-8, 1e-3, 0.05, 0.3, 0.5] {
        for upper in [false, true] {
            // HelixExpr accepts an upper tail directly, even below 2^-53.
            let q = inverse(&[Float(p), Float(shape), helixexpr::Value::Bool(upper)])
                .as_float()
                .unwrap();
            let label = format!("Gamma({shape},1) p={p:e}, upper={upper}: q={q:e}");
            assert!(q.is_finite() && q >= 0., "{label}");
            if q == 0. {
                assert!(
                    !upper && gamma(f64::from_bits(1), shape, 1.)[0] >= p,
                    "{label}"
                );
                continue;
            }
            // Bracket in x, since even a one-ulp move can noticeably
            // change the probability at the steepest parts of the grid.
            let lo =
                gamma((q * (1. - 1e-10)).next_down(), shape, 1.)[usize::from(upper)];
            let hi = gamma((q * (1. + 1e-10)).next_up(), shape, 1.)[usize::from(upper)];
            let (lo, hi) = if upper { (hi, lo) } else { (lo, hi) };
            assert!(lo <= p && p <= hi, "{label}: {lo:e} <= {p:e} <= {hi:e}");
        }
    }
}

// Reuse the grid in the inverse direction. If B ~ Beta(a,b), then
// b*B/(a*(1-B)) ~ F(2a,2b). Reflection also exercises the reversed shapes.
#[test]
fn large_shape_beta_and_fisher_quantiles() {
    let eval = bind(
        "[dist:beta_quantile(@p,@a,@b,upper_tail=@up),
          dist:beta_quantile(@p,@b,@a,upper_tail=not @up),
          dist:f_quantile(@p,2*@a,2*@b,upper_tail=@up),
          dist:f_quantile(@p,2*@b,2*@a,upper_tail=not @up)]",
        &["p", "a", "b", "up"],
    );
    let mut count = 0;
    for [a, b, x, lower, upper] in rows(include_str!("beta.tsv"), 2053) {
        if a.min(b) < 1e5 {
            continue;
        }
        count += 1;
        let label = format!("a={a}, b={b}, x={x:e}");
        let f = b * x / (a * (1. - x));
        let List(values) = eval(&[
            Float(lower.min(upper)),
            Float(a),
            Float(b),
            helixexpr::Value::Bool(lower > upper),
        ]) else {
            panic!("{label}")
        };
        assert_eq!(values.len(), 4);
        for (value, expected) in values.iter().zip([x, 1. - x, f, 1. / f]) {
            relative(value.as_float().unwrap(), expected, 1e-10, &label);
        }
    }
    assert_eq!(count, 66);
}

//! StatOxide so-dist, verify_continuous_dist and verify_discrete_dist.
//! Retain the original parameters, seed indices and sample sizes. Analytic
//! moments are independent of HelixExpr's quantiles and statistics.
use super::{bind, close, numbers, relative, with_budget};
use helixexpr::Value::*;
use test_case::test_case;

// Map the open unit interval onto the support. The fourth power smooths
// the integrable singularity of Gamma(0.65, 2) at the origin.
fn transform(name: &str, t: f64) -> (f64, f64) {
    match name {
        "uniform" => (6.5 * t - 2.5, 6.5),
        "beta" => (t * t * (3. - 2. * t), 6. * t * (1. - t)),
        "normal" | "t" => ((1. - t).recip() - t.recip(), (1. - t).powi(-2) + t.powi(-2)),
        _ => {
            let x = (t / (1. - t)).powi(4);
            (x, 4. * x / (t * (1. - t)))
        }
    }
}

#[test_case("normal", ",mean=1.5,sd=2.3")]
#[test_case("t", ",7")]
#[test_case("uniform", ",min=-2.5,max=4")]
#[test_case("exponential", ",1.7")]
#[test_case("gamma", ",3.2,1/1.5")]
#[test_case("gamma", ",0.65,2")]
#[test_case("chi_square", ",5.5")]
#[test_case("f", ",6,14")]
#[test_case("beta", ",2.3,4.1")]
fn continuous(name: &str, args: &str) {
    let density = format!("dist:{name}_pdf(@x{args})");
    let pdf = bind(&density, &["x"]);
    let mut area = 0.;
    for i in 0..4096 {
        let (x, jacobian) = transform(name, (f64::from(i) + 0.5) / 4096.);
        let y = pdf(&[Float(x)]).as_float().unwrap();
        assert!(y.is_finite() && y >= 0., "{density} at {x:e}: {y:e}");
        area += y * jacobian;
    }
    close(area / 4096., 1., 1e-6, &density);

    let lower = [1e-5, 0.01, 0.1, 0.25, 0.5, 0.75, 0.9, 0.99, 1. - 1e-5];
    let upper = [1e-8, 1e-5, 0.01, 0.25, 0.5, 0.9];
    for (up, grid, tol) in [(false, &lower[..], 1e-7), (true, &upper[..], 1e-6)] {
        let s = format!(
            "dist:{name}_quantile(@p{args},upper_tail={up}) as @x;
            [@x,dist:{name}_cdf(@x{args}),dist:{name}_cdf(@x{args},upper_tail=true)]"
        );
        let eval = bind(&s, &["p"]);
        for &p in grid {
            let label = format!("{name}{args}, p={p}, upper={up}");
            let List(xs) = eval(&[Float(p)]) else {
                panic!("{label}")
            };
            let [x, cdf, sf] = std::array::from_fn(|i| xs[i].as_float().unwrap());
            assert!(x.is_finite(), "{label}: {x}");
            close(cdf + sf, 1., 1e-10, &label);
            relative(if up { sf } else { cdf }, p, tol, &label);
        }
    }
}

#[test_case("binomial", ",1,0.35", 0, 1)]
#[test_case("binomial", ",15,0.3", 0, 15)]
#[test_case("binomial", ",200,0.37", 0, 200)]
#[test_case("poisson", ",4.5", 0, 40)]
#[test_case("poisson", ",60", 20, 120)]
fn discrete(name: &str, args: &str, lo: i64, hi: i64) {
    let s = format!(
        "[dist:{name}_pmf(@k{args}),dist:{name}_cdf(@k-1{args}),
        dist:{name}_cdf(@k{args}),dist:{name}_cdf(@k{args},upper_tail=true)]"
    );
    let eval = bind(&s, &["k"]);
    let mut total = 0.;
    for k in lo..=hi {
        let List(xs) = eval(&[Int(k)]) else {
            panic!("{s}")
        };
        let [pmf, previous, cdf, sf] =
            std::array::from_fn(|i| xs[i].as_float().unwrap());
        let label = format!("{name}{args} at {k}");
        assert!((0.0..=1.0).contains(&pmf), "{label}: {pmf}");
        close(cdf + sf, 1., 1e-10, &label);
        close(cdf - previous, pmf, 1e-9, &label);
        total += pmf;
        if name == "poisson" {
            if k == lo {
                total += previous;
            }
            if k == hi {
                total += sf;
            }
        }
    }
    close(total, 1., 1e-8, &s);
    for p in [0.01, 0.1, 0.25, 0.5, 0.75, 0.9, 0.99] {
        let s = format!(
            "dist:{name}_quantile({p}{args}) as @k;
            [dist:{name}_cdf(@k-1{args}),dist:{name}_cdf(@k{args})]"
        );
        let [previous, cdf] = numbers(&s);
        assert!(previous < p && p <= cdf, "{s}: {previous} < {p} <= {cdf}");
    }
}

enum Support {
    Continuous(f64, f64),
    Count(i64),
}
use Support::{Continuous, Count};

const REAL: Support = Continuous(f64::NEG_INFINITY, f64::INFINITY);
const NONNEGATIVE: Support = Continuous(0., f64::INFINITY);

#[test_case("dist:normal_sample(25000,1000,mean=1.5,sd=2.3)", REAL, 1.5, 2.3*2.3)]
#[test_case("map(dist:t_sample(25000,1005,7),x=>-0.5+1.3*@x)", REAL, -0.5, 1.3*1.3*7./5.)]
#[test_case("dist:uniform_sample(25000,1010,min=-2.5,max=4)", Continuous(-2.5,4.), 0.75, 6.5*6.5/12.)]
#[test_case("dist:exponential_sample(25000,1011,1.7)", NONNEGATIVE, 1./1.7, 1./(1.7*1.7))]
#[test_case("dist:gamma_sample(25000,1012,3.2,1/1.5)", NONNEGATIVE, 3.2/1.5, 3.2/(1.5*1.5))]
#[test_case("dist:gamma_sample(25000,1013,0.65,2)", NONNEGATIVE, 1.3, 2.6)]
#[test_case("dist:chi_square_sample(25000,1015,5.5)", NONNEGATIVE, 5.5, 11.)]
#[test_case("dist:f_sample(25000,1017,6,14)", NONNEGATIVE, 14./12., 2.*14.*14.*18./(6.*12.*12.*10.))]
#[test_case("dist:beta_sample(25000,1019,2.3,4.1)", Continuous(0.,1.), 2.3/6.4, 2.3*4.1/(6.4*6.4*7.4))]
#[test_case("dist:binomial_sample(25000,2000,1,0.35)", Count(1), 0.35, 0.35*0.65)]
#[test_case("dist:binomial_sample(25000,2001,15,0.3)", Count(15), 4.5, 4.5*0.7)]
#[test_case("dist:binomial_sample(25000,2002,200,0.37)", Count(200), 74., 74.*0.63)]
#[test_case("dist:poisson_sample(25000,2004,4.5)", Count(i64::MAX), 4.5, 4.5)]
#[test_case("dist:poisson_sample(25000,2005,60)", Count(i64::MAX), 60., 60.)]
fn sampling(source: &str, support: Support, mean: f64, variance: f64) {
    // The largest sample costs 25,000 * (256 + 1) units plus call overhead.
    let List(xs) = with_budget(source, &[], &[], 7_000_000) else {
        panic!("{source}")
    };
    assert_eq!(xs.len(), 25_000);
    let values = xs.iter().map(|x| match (x, &support) {
        (Int(k), Count(hi)) if 0 <= *k && k <= hi => *k as f64,
        (Float(v), Continuous(lo, hi)) if v.is_finite() && lo <= v && v <= hi => *v,
        _ => panic!("{source}: outside support or wrong type: {x:?}"),
    });
    let n = xs.len() as f64;
    let average = values.clone().sum::<f64>() / n;
    let var = values.map(|x| (x - average).powi(2)).sum::<f64>() / (n - 1.);
    close(average, mean, 6. * (variance / n).sqrt(), source);
    relative(var, variance, 0.12, source);
}

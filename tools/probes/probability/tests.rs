//! Fixed references from R and high-precision calculations in the design plan.
use super::*;

fn close(value: f64, expected: f64) {
    if expected == 0.0 || expected.is_infinite() {
        assert_eq!(value, expected);
    } else {
        assert!(
            (value / expected - 1.0).abs() <= 1e-10,
            "{value} vs {expected}"
        );
    }
}

#[test]
fn normal() {
    let b = &mut Meter(5000);
    close(normal_density(0.0), 0.3989422804014327);
    close(normal_prob(9.0, true, b).unwrap(), 1.1285884059538408e-19);
    close(
        normal_quantile(0.975, false, b).unwrap(),
        1.9599639845400536,
    );
    close(normal_quantile(1e-20, true, b).unwrap(), 9.262340089798405);
    close(
        normal_quantile(f64::from_bits(1), true, b).unwrap(),
        38.467405617144344,
    );
}

#[test]
fn student() {
    let b = &mut Meter(20000);
    close(t_density(0.0, 4.0, b).unwrap(), 0.375);
    close(t_prob(2.0, 4.0, false, b).unwrap(), 0.9419417382415922);
    close(t_prob(40.0, 4.0, true, b).unwrap(), 1.1670081613006347e-6);
    for (df, q) in [
        (4.0, 2.7764451051977934),
        (8.0, 2.306_004_135_204_166),
        (2.5, 3.574654842003692),
    ] {
        close(t_quantile(0.975, df, false, b).unwrap(), q);
    }
    let q = t_quantile(1e-20, 4.0, true, b).unwrap();
    close(q, 131607.40128258528);
    close(t_prob(q, 4.0, true, b).unwrap(), 1e-20);
}

#[test]
fn extreme_degrees_and_tails() {
    let b = &mut Meter(20000);
    let q = t_quantile(1e-20, 0.1, true, b).unwrap();
    close(q, 1.60442570566653e196);
    close(t_prob(q, 0.1, true, b).unwrap(), 1e-20);
    close(t_density(1e155, 0.001, b).unwrap(), 3.484730149196818e-159);
    close(
        t_prob(f64::MAX, 0.001, true, b).unwrap(),
        0.24485807859019467,
    );
    close(t_quantile(0.975, 0.001, false, b).unwrap(), f64::INFINITY);
    close(t_density(0.0, 1e-310, b).unwrap(), 5e-156);
    close(t_quantile(0.975, 1e-310, false, b).unwrap(), f64::INFINITY);
    close(t_prob(1e-8, 1e308, false, b).unwrap(), 0.5000000039894228);
    // The ratio df/(df+x^2) is close to 1. Its complement needs its own formula.
    close(t_prob(36.0, 1e10, true, b).unwrap(), 4.182799970468148e-284);
    let q = t_quantile(1e-290, 1e10, true, b).unwrap();
    assert!((q - 36.420732881893464).abs() <= 1e-10);
    close(t_prob(q, 1e10, true, b).unwrap(), 1e-290);
    close(
        t_quantile(0.4999999999999999, 1e-16, true, b).unwrap(),
        4.551439015188661e-8,
    );
}

#[test]
fn tails_across_formula_boundaries() {
    let b = &mut Meter(5000);
    for x in [2.5_f64.next_down(), 2.5, 2.5_f64.next_up()] {
        close(normal_prob(x, true, b).unwrap(), 0.006209665325776135);
    }
    // z = 1/2 and a(1-z) = 3/2 respectively.
    for (df, cut, expected) in [
        (5.0, 5_f64.sqrt(), 0.03779340921080621),
        (9.1, 2.1155164466544742, 0.03158287823248281),
    ] {
        for x in [cut.next_down(), cut, cut.next_up()] {
            close(t_prob(x, df, true, b).unwrap(), expected);
            close(t_prob(-x, df, false, b).unwrap(), expected);
        }
    }
}

#[test]
fn endpoints() {
    let b = &mut Meter(5000);
    for upper in [false, true] {
        for x in [f64::NEG_INFINITY, 0.0, f64::INFINITY] {
            let p = if x == 0.0 {
                0.5
            } else if (x > 0.0) ^ upper {
                1.0
            } else {
                0.0
            };
            assert_eq!(normal_prob(x, upper, b), Ok(p));
            assert_eq!(normal_quantile(p, upper, b), Ok(x));
            for df in [f64::from_bits(1), 0.1, 2.5, 1e308] {
                assert_eq!(t_prob(x, df, upper, b), Ok(p));
                assert_eq!(t_quantile(p, df, upper, b), Ok(x));
                if !x.is_finite() {
                    assert_eq!(t_density(x, df, b), Ok(0.0));
                }
            }
        }
    }
}

#[test]
fn bounded_work() {
    let mut b = Meter(100_000);
    let calc = |b: &mut Meter| t_quantile(0.975, 2.5, false, b);
    let q = calc(&mut b).unwrap();
    let cost = 100_000 - b.0;
    assert!(cost > 0);
    assert_eq!(calc(&mut Meter(cost)), Ok(q));
    assert_eq!(calc(&mut Meter(cost - 1)), Err(Error::Limit));
    assert_eq!(
        student_inverse(0.025, 2.5, &mut b, 1),
        Err(Error::NoConvergence)
    );
    let mut b = Meter(2 * cost - 1);
    assert_eq!(calc(&mut b), Ok(q));
    assert_eq!(calc(&mut b), Err(Error::Limit));
    assert_eq!(calc(&mut Meter(cost)), Ok(q));
    // The rare overflow check must honor the same budget.
    assert_eq!(
        t_quantile(0.24485807859019465, 0.001, true, &mut Meter(0)),
        Err(Error::Limit)
    );
}

#[test]
fn plot_positions() {
    let mut b = Meter(1_000_000 - 52_016);
    let mut last = f64::NEG_INFINITY;
    for i in 0..4000 {
        let q = normal_quantile((i as f64 + 0.5) / 4000.0, false, &mut b).unwrap();
        assert!(q > last);
        if i == 0 {
            close(q, -3.6622599308877004);
        }
        last = q;
    }
    close(last, 3.662_259_930_887_615);
    println!("QQ estimated combined cost {}", 1_000_000 - b.0);
}

#[test]
fn replay() {
    let mut rng = Stream::new(42);
    for w in [
        0x1578_0b2e_0c2e_c716,
        0x6104_d986_6d11_3a7e,
        0xae17_5332_39e4_99a1,
    ] {
        assert_eq!(rng.word(), w);
    }
    assert_eq!(unit(0), 2f64.powi(-53));
    assert_eq!(unit(u64::MAX), 1.0 - 2f64.powi(-53));
    // First and eighth words from the authors' C reference generators.
    for (seed, first, eighth) in [
        (0, 0x99ec5f36cb75f2b4, 0x8920ad648fc30a3f),
        (1, 0xb3f2af6d0fc710c5, 0x61954dcc47b1e89d),
        (-1, 0x8f5520d52a7ead08, 0xc487398fc9de9ae2),
        (42, 0x15780b2e0c2ec716, 0xd99a2743ebe60087),
        (43, 0x9067b493704a17c8, 0x13dccd49750dc7c0),
        (
            9_007_199_254_740_992,
            0x60efd3ac3e0b5b57,
            0xf5a65d8efc171808,
        ),
        (
            9_007_199_254_740_993,
            0xa20e7d914a611f76,
            0x7302b2af7895aa4f,
        ),
        (i64::MIN, 0xd01bfa9b44a998c3, 0x6d11e27bbf34f857),
        (i64::MAX, 0x0e1c2b4b82e8c0c5, 0x134e81d9c55b497c),
    ] {
        let take = |n| {
            let mut rng = Stream::new(seed);
            (0..n).map(|_| rng.word()).collect::<Vec<_>>()
        };
        let short = take(8);
        assert_eq!(short, take(12)[..8]);
        assert_eq!((short[0], short[7]), (first, eighth));
    }
}

#[test]
fn sample_counts() {
    let mut rng = Stream::new(42);
    let mut counts = [0; 3];
    // Reserve one unit per sample before doing any numerical work.
    let mut n = Meter(1_000_000 - 10_000);
    let mut t = Meter(1_000_000 - 10_000);
    for _ in 0..10000 {
        let u = unit(rng.word());
        let x = normal_quantile(u, false, &mut n).unwrap();
        let y = t_quantile(u, 4.0, false, &mut t).unwrap();
        counts[0] += usize::from((0.25..=0.75).contains(&u));
        counts[1] += usize::from(x.abs() <= 1.0);
        counts[2] += usize::from(y.abs() <= 1.0);
    }
    assert_eq!(counts, [4964, 6836, 6273]);
    println!(
        "10,000 samples including output, normal {} t4 {}",
        1_000_000 - n.0,
        1_000_000 - t.0
    );
}

#[test]
fn uniform() {
    let u = Uniform(-1e308, 1e308);
    assert_eq!(u.prob(0.0, false), 0.5);
    assert_eq!(u.quantile(0.5, true), 0.0);
    assert_eq!(u.density(0.0), 5e-309);
    let u = Uniform(2.0, 6.0);
    for (x, p) in [(2.0, 0.0), (3.0, 0.25), (6.0, 1.0)] {
        assert_eq!(u.density(x), 0.25);
        assert_eq!(u.prob(x, false), p);
        assert_eq!(u.quantile(p, false), x);
        assert_eq!(u.prob(x, true), 1.0 - p);
        assert_eq!(u.quantile(p, true), 8.0 - x);
    }
    let u = Uniform(-1e308, 1.0);
    close(u.prob(0.0, true), 1e-308);
    let u = Uniform(-f64::MAX, f64::MAX);
    assert_eq!(u.quantile(0.0, true), f64::MAX);
    assert_eq!(u.quantile(1.0, true), -f64::MAX);
    close(u.quantile(0.25, true), 0.5 * f64::MAX);
}

#[test]
fn student_overflow_neighbors() {
    // Bracket P(T > f64::MAX) with adjacent representable probabilities.
    for (df, below) in [
        (0.0001, 0.4654943687833234_f64),
        (0.001, 0.24485807859019465),
        (0.01, 0.0004012640746830277),
        (0.05, 1.7341544358863128e-16),
        (0.75, 1.9995616507105562e-232),
    ] {
        let b = &mut Meter(5000);
        close(t_quantile(below, df, true, b).unwrap(), f64::INFINITY);
        close(t_quantile(below.next_up(), df, true, b).unwrap(), f64::MAX);
    }
}

#[test]
fn scaled_intervals_and_normal() {
    // The interval width, x-mean and sd*q can overflow independently.
    let u = Uniform(-1e308, 1e308);
    let p = 0.5_f64.next_up();
    close(u.quantile(p, false), 1e308 * f64::EPSILON);
    close(u.quantile(p, true), -1e308 * f64::EPSILON);
    let b = &mut Meter(1000);
    let n = Normal(-1e308, 1e308);
    close(n.density(1e308), 5.3990966513188e-310);
    close(n.prob(1e308, true, b).unwrap(), 0.02275013194817921);
    close(n.quantile(0.975, false, b).unwrap(), 9.599639845400536e307);
    // At 40 deviations the standard density has already underflowed.
    close(Normal(0.0, 1e-300).density(4e-299), 1.4632702508383808e-48);
    let n = Normal(10.0, 2.0);
    close(n.quantile(0.975, false, b).unwrap(), 13.919927969080106);
    close(n.quantile(0.025, true, b).unwrap(), 13.919927969080106);
}

#[test]
fn both_student_tails_are_monotone_and_round_trip() {
    for df in [0.1, 1.0, 2.0, 2.5, 4.0, 8.0, 30.0, 1e10, 1e17] {
        for upper in [false, true] {
            let mut work = Meter(1_000_000);
            let mut last = f64::NEG_INFINITY;
            for p in [1e-20, 1e-8, 0.025, 0.25, 0.5, 0.975, 1.0 - 1e-12] {
                let x = t_quantile(p, df, upper, &mut work).unwrap();
                let ordered = if upper { -x } else { x };
                assert!(ordered > last);
                last = ordered;
                close(t_prob(x, df, upper, &mut work).unwrap(), p);
            }
        }
    }
}

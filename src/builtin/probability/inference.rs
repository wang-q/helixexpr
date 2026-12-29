//! Inference from observations and counts. Tails and confidence bounds
//! use the same algorithms as the public distribution functions.
use super::{
    Options, Probability,
    Probability::*,
    boolean,
    core::{self, Meter},
    discrete::Count,
    nonnegative_int,
    precise::Pair,
    probability,
    special::{self, Fraction, Number},
    statistics::{Centered, list, observed, paired, sample, sort_cost},
};
use crate::{Kind, LimitReason, Value, Value::*, diagnostic::EvalState};

fn text<'a>(v: &'a Value, budget: &mut EvalState) -> Result<&'a str, Kind> {
    let Text(s) = v else { return Err(Kind::Type) };
    budget.spend(s.len())?;
    Ok(s.as_str())
}

#[derive(PartialEq, Clone, Copy)]
enum Side {
    Both,
    Less,
    Greater,
}

struct Settings {
    side: Side,
    critical_p: f64,
    critical_upper: bool,
}

impl Settings {
    fn new(
        options: Options<'_>,
        offset: usize,
        budget: &mut EvalState,
    ) -> Result<Self, Kind> {
        let side = match options.get(offset).map(|v| text(v, budget)).transpose()? {
            None | Some("two_sided") => Side::Both,
            Some("less") => Side::Less,
            Some("greater") => Side::Greater,
            _ => return Err(Kind::Domain),
        };
        let level = options.get(offset + 1).map_or(Ok(0.95), probability)?;
        if level == 0. || level == 1. {
            return Err(Kind::Domain);
        }
        // The upper confidence bound uses the lower level-quantile
        // directly for one-sided tests, even when 1-level rounds to 1.
        let critical_upper = side == Side::Both;
        let critical_p = if critical_upper {
            (1. - level) / 2.
        } else {
            level
        };
        Ok(Self {
            side,
            critical_p,
            critical_upper,
        })
    }

    fn t_probability(&self, t: f64, df: f64) -> Number {
        let mut work = Meter(8500);
        match self.side {
            Side::Both => Ok(2. * core::t_prob(t.abs(), df, true, &mut work)?),
            Side::Less => core::t_prob(t, df, false, &mut work),
            Side::Greater => core::t_prob(t, df, true, &mut work),
        }
    }

    fn interval(&self, lo: f64, hi: f64, min: f64, max: f64) -> Value {
        let lower = if self.side == Side::Less { min } else { lo };
        let upper = if self.side == Side::Greater { max } else { hi };
        List([Float(lower), Float(upper)].into())
    }
}

fn entry(name: &str, v: Value) -> Value {
    List([Text(name.into()), v].into())
}

fn result(estimate: f64, t: f64, df: f64, p: f64, interval: Value, n: Value) -> Value {
    List(
        [
            entry("estimate", Float(estimate)),
            entry("statistic", Float(t)),
            entry("df", Float(df)),
            entry("p_value", Float(p)),
            entry("confidence_interval", interval),
            entry("n", n),
        ]
        .into(),
    )
}

fn numerical(x: Number, budget: &mut EvalState) -> Result<f64, Kind> {
    x.map_err(|_| budget.limit(LimitReason::Iterations))
}

pub(super) fn apply(
    op: Probability,
    args: &[Value],
    options: Options<'_>,
    budget: &mut EvalState,
) -> Result<Value, Kind> {
    match op {
        AdjustP => adjust(&args[0], options, budget),
        ChiSquareIndependence => independence(&args[0], options, budget),
        ExactBinomial => exact(args, options, budget),
        PearsonCor => pearson(args, options, budget),
        OneSampleT | WelchT | PairedT => t_test(op, args, options, budget),
        _ => unreachable!(),
    }
}

fn t_test(
    op: Probability,
    args: &[Value],
    options: Options<'_>,
    budget: &mut EvalState,
) -> Result<Value, Kind> {
    let mu = observed(options.get(0).unwrap_or(&Int(0)))?.ok_or(Kind::Type)?;
    let settings = Settings::new(options, 1, budget)?;
    // Keep the estimate and standard error in a common unit through the
    // final division. Squaring raw standard errors can easily overflow.
    let (mean, scale, error, df, n) = if op == WelchT {
        let x = Centered::new(&sample(&args[0], budget)?)?;
        let y = Centered::new(&sample(&args[1], budget)?)?;
        let (nx, ny) = (x.values.len(), y.values.len());
        let scale = x.scale.max(y.scale);
        let (sx, sy) = (x.scale / scale, y.scale / scale);
        let mean = x.mean.times(Pair(sx, 0.)).minus(y.mean.times(Pair(sy, 0.)));
        let a = sx * (x.variance() / nx as f64).sqrt();
        let b = sy * (y.variance() / ny as f64).sqrt();
        let se = a.hypot(b);
        if se == 0. {
            return Err(Kind::Domain);
        }
        let df = 1.
            / ((a / se).powi(4) / (nx - 1) as f64 + (b / se).powi(4) / (ny - 1) as f64);
        (
            mean,
            scale,
            se,
            df,
            List([Int(nx as i64), Int(ny as i64)].into()),
        )
    } else {
        let (values, unit) = if op == PairedT {
            let (mut xs, ys) = paired(args, budget)?;
            let unit = if xs.iter().zip(&ys).any(|(a, b)| !(a.0 - b.0).is_finite()) {
                2.
            } else {
                1.
            };
            for (x, y) in xs.iter_mut().zip(ys) {
                *x = x.scaled(unit).minus(y.scaled(unit));
            }
            (xs, unit)
        } else {
            (sample(&args[0], budget)?, 1.)
        };
        let x = Centered::new(&values)?;
        let n = values.len();
        let se = (x.variance() / n as f64).sqrt();
        if se == 0. {
            return Err(Kind::Domain);
        }
        // A paired difference can exceed f64::MAX. Keep the extra
        // factor of two in the normalized quantities, not the scale.
        (
            x.mean.times(Pair(unit, 0.)),
            x.scale,
            se * unit,
            (n - 1) as f64,
            Int(n as i64),
        )
    };
    budget.spend(192)?;
    let null = mu.scaled(scale);
    let t = if null.0.is_infinite() {
        -null.0
    } else {
        mean.minus(null).0 / error
    };
    let p = numerical(settings.t_probability(t, df), budget)?;
    let critical = numerical(
        core::t_quantile(
            settings.critical_p,
            df,
            settings.critical_upper,
            &mut Meter(8500),
        ),
        budget,
    )?;
    let ci = settings.interval(
        (-critical).mul_add(error, mean.0) * scale,
        critical.mul_add(error, mean.0) * scale,
        f64::NEG_INFINITY,
        f64::INFINITY,
    );
    Ok(result(mean.0 * scale, t, df, p, ci, n))
}

fn pearson(
    args: &[Value],
    options: Options<'_>,
    budget: &mut EvalState,
) -> Result<Value, Kind> {
    let settings = Settings::new(options, 0, budget)?;
    let (xs, ys) = paired(args, budget)?;
    let n = xs.len();
    if n < 3 {
        return Err(Kind::Domain);
    }
    let r = Centered::new(&xs)?
        .cor(&Centered::new(&ys)?)
        .ok_or(Kind::Domain)?;
    budget.spend(192)?;
    let df = (n - 2) as f64;
    let t = r * (df / ((1. - r) * (1. + r))).sqrt();
    let p = numerical(settings.t_probability(t, df), budget)?;
    // Fisher's z interval needs a strictly positive n-3.
    let ci = if n > 3 {
        let z = r.atanh();
        let half = numerical(
            core::normal_quantile(
                settings.critical_p,
                settings.critical_upper,
                &mut Meter(8500),
            ),
            budget,
        )? / ((n - 3) as f64).sqrt();
        settings.interval((z - half).tanh(), (z + half).tanh(), -1., 1.)
    } else {
        Null
    };
    Ok(result(r, t, df, p, ci, Int(n as i64)))
}

// The counts with mass greater than the observed mass form one interval
// containing a mode. Locate its edges in O(log n), then add the two tails.
fn two_sided_binomial(k: i64, n: i64, p: f64) -> Number {
    let law = Count::Binomial(n, p);
    let mode = (((n as f64 + 1.) * p) as i64).min(n);
    let log = law.log_mass(k);
    if log == f64::NEG_INFINITY {
        return Ok(0.);
    }
    let cutoff = log + 64. * f64::EPSILON * log.abs().max(1.);
    if law.log_mass(mode) <= cutoff {
        return Ok(1.);
    }
    let (mut lo, mut hi) = (0, mode);
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        if law.log_mass(mid) > cutoff {
            hi = mid
        } else {
            lo = mid + 1
        }
    }
    let left = law.tail(lo - 1, false)?;
    (lo, hi) = (mode, n);
    while lo < hi {
        let mid = hi - (hi - lo) / 2;
        if law.log_mass(mid) > cutoff {
            lo = mid
        } else {
            hi = mid - 1
        }
    }
    Ok((left + law.tail(lo, true)?).min(1.))
}

fn exact(
    args: &[Value],
    options: Options<'_>,
    budget: &mut EvalState,
) -> Result<Value, Kind> {
    let k = nonnegative_int(&args[0])?;
    let n = nonnegative_int(&args[1])?;
    let prob = probability(&args[2])?;
    if n == 0 || k > n {
        return Err(Kind::Domain);
    }
    let settings = Settings::new(options, 0, budget)?;
    budget.spend(768)?;
    let law = Count::Binomial(n, prob);
    let p = numerical(
        match settings.side {
            Side::Less => law.tail(k, false),
            Side::Greater => law.tail(k - 1, true),
            Side::Both => two_sided_binomial(k, n, prob),
        },
        budget,
    )?;
    // Clopper-Pearson limits; the two endpoints have different beta shapes.
    let lower = if k == 0 || settings.side == Side::Less {
        0.
    } else {
        Fraction::odds(numerical(
            special::beta_inverse_odds(
                k as f64,
                (n - k) as f64 + 1.,
                settings.critical_p,
                !settings.critical_upper,
            ),
            budget,
        )?)
        .x
    };
    let upper = if k == n || settings.side == Side::Greater {
        1.
    } else {
        Fraction::odds(numerical(
            special::beta_inverse_odds(
                k as f64 + 1.,
                (n - k) as f64,
                settings.critical_p,
                settings.critical_upper,
            ),
            budget,
        )?)
        .x
    };
    Ok(List(
        [
            entry("estimate", Float(k as f64 / n as f64)),
            entry("statistic", Int(k)),
            entry("p_value", Float(p)),
            entry(
                "confidence_interval",
                List([Float(lower), Float(upper)].into()),
            ),
            entry("n", Int(n)),
        ]
        .into(),
    ))
}

fn independence(
    input: &Value,
    options: Options<'_>,
    budget: &mut EvalState,
) -> Result<Value, Kind> {
    let correct = options.get(0).map_or(Ok(true), boolean)?;
    let rows = list(input)?;
    if rows.len() < 2 {
        return Err(Kind::Domain);
    }
    let width = list(&rows[0])?.len();
    if width < 2 {
        return Err(Kind::Domain);
    }
    let corrected = correct && rows.len() == 2 && width == 2;
    budget.spend(rows.len().saturating_mul(width).saturating_mul(3))?;
    let mut cols = vec![0i64; width];
    let mut sums = Vec::with_capacity(rows.len());
    let mut total = 0i64;
    for row in rows {
        let cells = list(row)?;
        if cells.len() != width {
            return Err(Kind::Domain);
        }
        let mut sum = 0i64;
        for (col, cell) in cols.iter_mut().zip(cells) {
            let n = nonnegative_int(cell)?;
            total = total.checked_add(n).ok_or(Kind::Overflow)?;
            *col += n;
            sum += n;
        }
        if sum == 0 {
            return Err(Kind::Domain);
        }
        sums.push(sum);
    }
    if cols.contains(&0) {
        return Err(Kind::Domain);
    }
    budget.spend(96)?;
    let mut statistic = 0.;
    for (row, sum) in rows.iter().zip(sums) {
        for (v, &col) in list(row)?.iter().zip(&cols) {
            // Subtract counts before rounding to f64, even for large margins.
            let expected = i128::from(sum) * i128::from(col);
            let observed = i128::from(nonnegative_int(v)?) * i128::from(total);
            let difference = observed.abs_diff(expected) as f64 / total as f64;
            let d = if corrected {
                (difference - 0.5).max(0.)
            } else {
                difference
            };
            statistic += d * d / (expected as f64 / total as f64);
        }
    }
    let df = (rows.len() - 1) as f64 * (width - 1) as f64;
    let x = statistic * 0.5;
    let p = numerical(special::gamma_tail(df * 0.5, x, x.ln(), true), budget)?;
    Ok(List(
        [
            entry("statistic", Float(statistic)),
            entry("df", Float(df)),
            entry("p_value", Float(p)),
            entry("n", Int(total)),
            entry("corrected", Bool(corrected)),
        ]
        .into(),
    ))
}

fn adjust(
    input: &Value,
    options: Options<'_>,
    budget: &mut EvalState,
) -> Result<Value, Kind> {
    let xs = list(input)?;
    let method = options
        .get(0)
        .map(|v| text(v, budget))
        .transpose()?
        .unwrap_or("holm");
    if !matches!(method, "holm" | "bonferroni" | "BH") {
        return Err(Kind::Domain);
    }
    budget.spend(xs.len().saturating_mul(3))?;
    let mut sorted = Vec::new();
    for (i, v) in xs.iter().enumerate() {
        if !matches!(v, Null) {
            sorted.push((probability(v)?, i))
        }
    }
    let n = sorted.len();
    let mut out = vec![Null; xs.len()];
    if method == "bonferroni" {
        for (p, i) in sorted {
            out[i] = Float((p * n as f64).min(1.))
        }
    } else {
        sort_cost(n, budget)?;
        sorted.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        if method == "holm" {
            let mut highest = 0f64;
            for (j, (p, i)) in sorted.into_iter().enumerate() {
                highest = highest.max(p * (n - j) as f64);
                out[i] = Float(highest.min(1.));
            }
        } else {
            let mut lowest = 1f64;
            for (j, (p, i)) in sorted.into_iter().enumerate().rev() {
                lowest = lowest.min(p * n as f64 / (j + 1) as f64);
                out[i] = Float(lowest);
            }
        }
    }
    Ok(List(out.into()))
}

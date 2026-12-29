//! Observed samples. Keep original positions until missing pairs have been
//! removed, and retain integer low bits until after subtraction.
use super::{Probability, Probability::*, precise::Pair, probability};
use crate::{Kind, Value, Value::*, diagnostic::EvalState};

pub(super) fn list(v: &Value) -> Result<&[Value], Kind> {
    if let List(xs) = v {
        Ok(xs)
    } else {
        Err(Kind::Type)
    }
}

pub(super) fn observed(v: &Value) -> Result<Option<Pair>, Kind> {
    if *v == Null {
        return Ok(None);
    }
    Ok(Some(super::precise_number(v)?))
}

pub(super) fn sample(v: &Value, budget: &mut EvalState) -> Result<Vec<Pair>, Kind> {
    let xs = list(v)?;
    budget.spend(xs.len().saturating_mul(3))?;
    xs.iter().filter_map(|x| observed(x).transpose()).collect()
}

pub(super) fn paired(
    args: &[Value],
    budget: &mut EvalState,
) -> Result<(Vec<Pair>, Vec<Pair>), Kind> {
    let (xs, ys) = (list(&args[0])?, list(&args[1])?);
    if xs.len() != ys.len() {
        return Err(Kind::Domain);
    }
    budget.spend(xs.len().saturating_mul(6))?;
    let (mut x, mut y) = (Vec::new(), Vec::new());
    for (a, b) in xs.iter().zip(ys) {
        if let (Some(a), Some(b)) = (observed(a)?, observed(b)?) {
            x.push(a);
            y.push(b);
        }
    }
    Ok((x, y))
}

pub(super) fn sort_cost(n: usize, budget: &mut EvalState) -> Result<(), Kind> {
    if n > 1 {
        budget.spend(n.saturating_mul(n.ilog2() as usize + 1))?;
    }
    Ok(())
}

fn ranks(v: &Value, budget: &mut EvalState) -> Result<Value, Kind> {
    let xs = list(v)?;
    budget.spend(xs.len().saturating_mul(3))?;
    let mut order = Vec::new();
    for (i, item) in xs.iter().enumerate() {
        if let Some(value) = observed(item)? {
            order.push((value, i));
        }
    }
    sort_cost(order.len(), budget)?;
    order.sort_unstable_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
    let mut ranks = vec![Null; xs.len()];
    let mut start = 0;
    while start < order.len() {
        let mut end = start + 1;
        while end < order.len() && order[end].0 == order[start].0 {
            end += 1;
        }
        let rank = 0.5 * (start + 1 + end) as f64;
        for &(_, i) in &order[start..end] {
            ranks[i] = Float(rank);
        }
        start = end;
    }
    Ok(List(ranks.into()))
}

fn quantile(xs: &mut [Pair], p: f64, budget: &mut EvalState) -> Result<Pair, Kind> {
    sort_cost(xs.len(), budget)?;
    xs.sort_unstable_by(|a, b| a.partial_cmp(b).unwrap());
    let pos = p * (xs.len() - 1) as f64;
    let index = pos as usize;
    let a = xs[index];
    let f = pos.fract();
    if f == 0. {
        return Ok(a);
    }
    let b = xs[index + 1];
    if a == b {
        return Ok(a);
    }
    // Form the weights separately so b-a cannot overflow. For tiny
    // observations round to a subnormal only after combining both terms.
    let scale = unit(a.0.abs().max(b.0.abs())).min(1.);
    let t = Pair(f, 0.);
    let value = a
        .scaled(scale)
        .times(Pair(1., 0.).minus(t))
        .add(b.scaled(scale).times(t));
    Ok(Pair(value.0 * scale, value.1 * scale))
}

// An exact power of two for rescaling without rounding the significand.
pub(super) fn unit(max: f64) -> f64 {
    if max == 0. {
        1.
    } else {
        f64::from_bits(max.to_bits() & (0x7ff << 52)).max(f64::MIN_POSITIVE)
    }
}

pub(super) struct Centered {
    pub scale: f64,
    pub mean: Pair,
    pub values: Vec<f64>,
    pub squares: f64,
}

impl Centered {
    pub fn new(xs: &[Pair]) -> Result<Self, Kind> {
        if xs.len() < 2 {
            return Err(Kind::Domain);
        }
        let scale = unit(xs.iter().map(|x| x.0.abs()).fold(0., f64::max));
        let origin = xs[0].scaled(scale);
        let shifted = || xs.iter().map(|v| v.scaled(scale).minus(origin));
        let delta = shifted()
            .fold(Pair::default(), Pair::add)
            .over(Pair(xs.len() as f64, 0.));
        let values: Vec<_> = shifted().map(|d| d.minus(delta).0).collect();
        let squares = products(&values, &values);
        Ok(Self {
            scale,
            mean: origin.add(delta),
            values,
            squares,
        })
    }

    pub fn variance(&self) -> f64 {
        self.squares / (self.values.len() - 1) as f64
    }

    pub fn cor(&self, other: &Self) -> Option<f64> {
        let denominator = (self.squares * other.squares).sqrt();
        if denominator == 0. {
            return None;
        }
        let r = products(&self.values, &other.values) / denominator;
        if r.abs() < 0.9 {
            return Some(r);
        }
        // Near ±1, compute 1-|r| from the distance of the normalized
        // vectors. Rounding the dot product and the norms separately
        // can otherwise give a nonzero p-value for a perfect line.
        let x = self.squares.sqrt();
        let y = other.squares.sqrt().copysign(r);
        let distance: f64 = self
            .values
            .iter()
            .zip(&other.values)
            .map(|(a, b)| (a / x - b / y).powi(2))
            .sum();
        Some((1. - 0.5 * distance).copysign(r))
    }
}

fn products(xs: &[f64], ys: &[f64]) -> f64 {
    xs.iter()
        .zip(ys)
        .fold(Pair::default(), |sum, (&x, &y)| {
            sum.add(Pair(x, 0.).times(Pair(y, 0.)))
        })
        .0
}

pub(super) fn apply(
    op: Probability,
    args: &[Value],
    budget: &mut EvalState,
) -> Result<Value, Kind> {
    if op == Rank {
        return ranks(&args[0], budget);
    }
    if matches!(op, Cov | Cor) {
        let (xs, ys) = paired(args, budget)?;
        if xs.len() < 2 {
            return Ok(Null);
        }
        let (x, y) = (Centered::new(&xs)?, Centered::new(&ys)?);
        if op == Cor {
            return Ok(x.cor(&y).map_or(Null, Float));
        }
        let cov = products(&x.values, &y.values) / (xs.len() - 1) as f64;
        // Combine opposing exponents before restoring the original units.
        let (lo, hi) = (x.scale.min(y.scale), x.scale.max(y.scale));
        return Ok(Float(if lo < 1. && hi > 1. {
            cov * (hi * lo)
        } else {
            cov * hi * lo
        }));
    }
    let p = if op == Quantile {
        probability(&args[1])?
    } else {
        0.5
    };
    let mut xs = sample(&args[0], budget)?;
    if xs.is_empty() {
        return Ok(Null);
    }
    match op {
        Median | Quantile => Ok(Float(quantile(&mut xs, p, budget)?.0)),
        MedianAbsDev => {
            let middle = quantile(&mut xs, 0.5, budget)?;
            for x in &mut xs {
                // A distant outlier can have a distance above f64::MAX.
                let d = if *x < middle {
                    middle.minus(*x)
                } else {
                    x.minus(middle)
                };
                *x = if d.0.is_finite() {
                    d
                } else {
                    Pair(f64::INFINITY, 0.)
                };
            }
            Ok(Float(quantile(&mut xs, 0.5, budget)?.0))
        }
        Var | Sd if xs.len() == 1 => Ok(Null),
        Var | Sd => {
            let x = Centered::new(&xs)?;
            Ok(Float(if op == Var {
                x.variance() * x.scale * x.scale
            } else {
                x.variance().sqrt() * x.scale
            }))
        }
        _ => unreachable!(),
    }
}

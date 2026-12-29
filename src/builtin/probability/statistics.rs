//! Observed samples. Keep original positions until missing pairs have been
//! removed, and retain integer low bits until after subtraction.
use super::{
    Probability,
    Probability::*,
    precise::{Pair, unit},
    probability,
};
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
    let f = pos.fract();
    if f == 0. {
        return Ok(xs[index]);
    }
    Ok(xs[index].interpolate(xs[index + 1], f))
}

pub(super) struct Centered {
    pub scale: f64,
    pub mean: Pair,
    pub values: Vec<Pair>,
    squares: Pair,
}

pub(super) struct Correlation {
    pub r: f64,
    // sqrt(1-r²), retained even when r rounds to 1 or -1.
    pub residual: f64,
}

impl Centered {
    pub fn new(mut values: Vec<Pair>) -> Result<Self, Kind> {
        if values.len() < 2 {
            return Err(Kind::Domain);
        }
        let scale = unit(values.iter().map(|x| x.0.abs()).fold(0., f64::max));
        let origin = values[0].scaled(scale);
        let mut sum = Pair::default();
        for v in &mut values {
            *v = v.scaled(scale).minus(origin);
            sum = sum.add(*v);
        }
        let delta = sum.over(Pair(values.len() as f64, 0.));
        // Discarding the low words here can erase the entire covariance.
        for v in &mut values {
            *v = v.minus(delta);
        }
        let squares = products(&values, &values);
        Ok(Self {
            scale,
            mean: origin.add(delta),
            values,
            squares,
        })
    }

    pub fn variance(&self) -> f64 {
        self.squares.0 / (self.values.len() - 1) as f64
    }

    pub fn cor(&self, other: &Self) -> Option<Correlation> {
        let denominator = (self.squares.0 * other.squares.0).sqrt();
        if denominator == 0. {
            return None;
        }
        let xy = products(&self.values, &other.values);
        let r = xy.0 / denominator;
        if r.abs() < 0.9 {
            return Some(Correlation {
                r,
                residual: ((1. - r) * (1. + r)).sqrt(),
            });
        }
        // Compute 1-r² as the fraction of variance left after projecting
        // the second column onto the first, without subtracting near equals.
        let slope = xy.over(self.squares);
        let rss: f64 = self
            .values
            .iter()
            .zip(&other.values)
            .map(|(&x, &y)| y.minus(x.times(slope)).0.powi(2))
            .sum();
        let mut residual = (rss / other.squares.0).sqrt();
        // An exactly straight line can leave roundoff in the low words.
        if residual <= 8. * f64::EPSILON.powi(2) {
            residual = 0.;
        }
        Some(Correlation {
            // Round 1-|r| just once, even for almost identical columns.
            r: (1. - residual * residual / (1. + r.abs())).copysign(r),
            residual,
        })
    }
}

fn products(xs: &[Pair], ys: &[Pair]) -> Pair {
    xs.iter()
        .zip(ys)
        .fold(Pair::default(), |sum, (&x, &y)| sum.add(x.times(y)))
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
        let (x, y) = (Centered::new(xs)?, Centered::new(ys)?);
        if op == Cor {
            return Ok(x.cor(&y).map_or(Null, |c| Float(c.r)));
        }
        let cov = products(&x.values, &y.values).0 / (x.values.len() - 1) as f64;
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
            let x = Centered::new(xs)?;
            Ok(Float(if op == Var {
                x.variance() * x.scale * x.scale
            } else {
                x.variance().sqrt() * x.scale
            }))
        }
        _ => unreachable!(),
    }
}

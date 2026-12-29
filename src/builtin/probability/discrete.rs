//! Count laws. Tests and quantile searches use the same inclusive lower
//! tail and strict upper tail as the public functions.
use super::{
    Action,
    precise::Pair,
    special::{self, Number},
};
use crate::{Kind, Value, Value::*};

#[derive(Clone, Copy)]
pub(super) enum Count {
    Binomial(i64, f64),
    Poisson(Pair),
}

// If p is a small dyadic rational, weight each outcome by an integer
// number of elementary events. A rounded beta tail can otherwise move
// a quantile one step at a jump. Keep the sum <= 2^64 and leave room
// for the factor n in the recurrence.
fn exact_binomial(k: i64, n: i64, p: f64, cumulative: bool, upper: bool) -> Option<f64> {
    if !(1..=64).contains(&n) || p == 0. || p == 1. {
        return None;
    }
    let bits = 64 / n;
    let unit = 1_u128 << bits;
    let weight = p * unit as f64;
    if weight.fract() != 0. {
        return None;
    }
    let (mut a, mut b) = (weight as u128, unit - weight as u128);
    let end = if upper {
        std::mem::swap(&mut a, &mut b);
        n - k - 1
    } else {
        k
    };
    let mut term = b.pow(n as u32);
    let mut sum = term;
    for i in 1..=end {
        term = term / b * a * (n - i + 1) as u128 / i as u128;
        sum += term;
    }
    let events = if cumulative { sum } else { term };
    Some(events as f64 / (1_u128 << (bits * n)) as f64)
}

impl Count {
    fn atom(self) -> Option<i64> {
        match self {
            Self::Poisson(Pair(0., _))
            | Self::Binomial(0, _)
            | Self::Binomial(_, 0.) => Some(0),
            Self::Binomial(n, 1.) => Some(n),
            _ => None,
        }
    }

    pub fn log_mass(self, k: i64) -> f64 {
        if k < 0 || matches!(self, Self::Binomial(n, _) if k > n) {
            return f64::NEG_INFINITY;
        }
        if let Some(point) = self.atom() {
            return if k == point { 0. } else { f64::NEG_INFINITY };
        }
        match self {
            Self::Binomial(n, p) => special::log_binomial(k, n, p),
            Self::Poisson(rate) => special::log_poisson(Pair::from(k), rate),
        }
    }

    pub fn tail(self, k: i64, upper: bool) -> Number {
        if k < 0 {
            return Ok(if upper { 1. } else { 0. });
        }
        if let Some(point) = self.atom() {
            return Ok(if (k >= point) ^ upper { 1. } else { 0. });
        }
        match self {
            Self::Binomial(n, _) if k >= n => Ok(if upper { 0. } else { 1. }),
            Self::Binomial(n, p) => match exact_binomial(k, n, p, true, upper) {
                Some(q) => Ok(q),
                None => special::binomial_tail(k, n, p, upper),
            },
            Self::Poisson(rate) => special::poisson_tail(Pair::from(k), rate, upper),
        }
    }

    pub fn observe(self, v: &Value, action: Action, upper: bool) -> Number {
        let k = match v {
            Int(k) => *k,
            Float(x) if *x < 0. => -1,
            Float(x) if *x >= -(i64::MIN as f64) => {
                if let Self::Poisson(rate) = self
                    && rate.0 > 0.
                    && x.is_finite()
                {
                    return if action == Action::Density {
                        // At this magnitude every finite binary64 is integral.
                        Ok(special::log_poisson(Pair(*x, 0.), rate).exp())
                    } else {
                        special::poisson_tail(Pair(*x, 0.), rate, upper)
                    };
                }
                return Ok(if action == Action::Density || upper {
                    0.
                } else {
                    1.
                });
            }
            Float(x) if action == Action::Density && x.fract() != 0. => return Ok(0.),
            Float(x) => *x as i64,
            _ => unreachable!("validated numeric input"),
        };
        if action == Action::Density {
            if let Self::Binomial(n, p) = self
                && (0..=n).contains(&k)
                && let Some(q) = exact_binomial(k, n, p, false, false)
            {
                return Ok(q);
            }
            Ok(self.log_mass(k).exp())
        } else {
            self.tail(k, upper)
        }
    }

    pub fn quantile(self, p: f64, upper: bool) -> Result<i64, Kind> {
        if let Some(k) = self.atom() {
            return Ok(k);
        }
        if p == 0. || p == 1. {
            return if (p == 0.) ^ upper {
                Ok(0)
            } else {
                match self {
                    Self::Binomial(n, _) => Ok(n),
                    Self::Poisson(_) => Err(Kind::Overflow),
                }
            };
        }
        let tail = |k, upper| self.tail(k, upper).map_err(|_| Kind::Limit);
        let reached = |k| -> Result<bool, Kind> {
            let value = tail(k, upper)?;
            // At a jump, 1 - cdf(k) can round below sf(k). Preserve an
            // exact match unless rounding near one has erased a difference
            // larger than the relative accuracy target in the smaller tail.
            // Never apply a tolerance to distinct input probabilities.
            if p > 0.5 && value == p {
                let q = 1. - p;
                let other = tail(k, !upper)?;
                if (other - q).abs() > 1e-10 * q {
                    return Ok(if upper { other >= q } else { other <= q });
                }
            }
            Ok(if upper { value <= p } else { value >= p })
        };
        let mut hi = match self {
            Self::Binomial(n, _) => n,
            Self::Poisson(rate) => {
                let mut end = rate.0.ceil() as i64;
                while !reached(end)? {
                    if end == i64::MAX {
                        return Err(Kind::Overflow);
                    }
                    end = end.saturating_mul(2);
                }
                end
            }
        };
        let mut lo = 0;
        while lo < hi {
            let k = lo + (hi - lo) / 2;
            if reached(k)? { hi = k } else { lo = k + 1 }
        }
        Ok(lo)
    }
}

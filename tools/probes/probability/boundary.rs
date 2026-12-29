//! Resolve Student quantiles within a narrow band of log(f64::MAX).
//! Adjacent probabilities can have identical f64 logs. Keep a rounding
//! residual through the sign test, without evaluating the quantile first.

use super::{Meter, Number};
use std::f64::consts::{LN_2, SQRT_2};

#[derive(Clone, Copy)]
struct Pair(f64, f64);

// High part round(c) and low part round(c-round(c)) from 90 decimal digits.
const LOG_TWO: Pair = Pair(LN_2, 2.3190468138462996e-17);
const LOG_MAX: Pair = Pair(709.782712893384, 2.3636017071323592e-14);
const LOG_SQRT_PI: Pair = Pair(0.5723649429247001, 5.132975581353913e-18);

impl Pair {
    fn add(self, other: Self) -> Self {
        let s = self.0 + other.0;
        let a = s - self.0;
        let e = (self.0 - (s - a)) + (other.0 - a) + (self.1 + other.1);
        let h = s + e;
        Self(h, (s - h) + e)
    }

    fn times(self, other: Self) -> Self {
        let p = self.0 * other.0;
        let e = self.0.mul_add(other.0, -p) + self.0 * other.1 + self.1 * other.0;
        Self(p, 0.0).add(Self(e, 0.0))
    }

    fn over(self, other: Self) -> Self {
        let q = self.0 / other.0;
        let e = self.add(other.times(Self(-q, 0.0)));
        Self(q, 0.0).add(Self(e.0 / other.0, 0.0))
    }

    fn log(self) -> Self {
        // Scale into [1/sqrt(2),sqrt(2)], including subnormal inputs.
        let x = self.times(Self(2f64.powi(54), 0.0));
        let e = ((x.0.to_bits() >> 52) as i32) - 1023;
        let mut m = x.over(Self(2f64.powi(e), 0.0));
        let mut k = e - 54;
        if m.0 > SQRT_2 {
            m = m.times(Self(0.5, 0.0));
            k += 1;
        }
        // log(m) = 2 atanh(t), |t| < 0.172.
        let t = m.add(Self(-1.0, 0.0)).over(m.add(Self(1.0, 0.0)));
        let z = t.times(t);
        let mut s = Self(0.0, 0.0);
        for i in (0..18).rev() {
            s = s
                .times(z)
                .add(Self(2.0, 0.0).over(Self(f64::from(2 * i + 1), 0.0)));
        }
        LOG_TWO.times(Self(f64::from(k), 0.0)).add(t.times(s))
    }
}

fn normalizer(df: Pair) -> Pair {
    if df.0 <= 0.01 {
        let extra = super::small_df_correction(df.0);
        return df.times(LOG_TWO.add(Pair(extra, 0.0)));
    }
    // Apply the same beta recurrence shifted to a >= 16. Combine all
    // factors before taking logs to keep the number of log calls small.
    let mut prod = Pair(1.0, 0.0);
    for j in 1..=16 {
        let top = df.add(Pair(f64::from(2 * j - 1), 0.0));
        prod = prod.times(top).over(top.add(Pair(1.0, 0.0)));
    }
    let a = df.times(Pair(0.5, 0.0)).add(Pair(16.0, 0.0));
    let first = Pair(0.125, 0.0).over(a);
    let rest = super::stirling_tail(a.0);
    LOG_SQRT_PI
        .add(a.log().times(Pair(0.5, 0.0)))
        .add(prod.log())
        .add(first)
        .add(Pair(rest, 0.0))
}

pub(super) fn quantile(u: f64, df: f64, work: &mut Meter) -> Number {
    // Reserve the longer path up front, 16 shifts and 4 logarithms.
    work.spend(16 + 4 * 18)?;
    let d = Pair(df, 0.0);
    let rhs = LOG_MAX.add(d.log().times(Pair(-0.5, 0.0))).times(d);
    // log(2u) + L + df * log(MAX/sqrt(df)). The omitted tail
    // corrections at MAX are of order df / MAX^2.
    let margin = Pair(2.0 * u, 0.0).log().add(normalizer(d)).add(rhs);
    if margin.0 < 0.0 {
        return Ok(f64::INFINITY);
    }
    Ok(f64::MAX * (-margin.0 / df).exp())
}

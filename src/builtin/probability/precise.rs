//! A leading value and its rounding residual. Used for close quantile
//! boundaries and for retaining significant bits when centering samples.
#[derive(Clone, Copy, Debug, Default, PartialEq, PartialOrd)]
pub(super) struct Pair(pub f64, pub f64);

impl From<i64> for Pair {
    fn from(i: i64) -> Self {
        let hi = i as f64;
        Self(hi, (i128::from(i) - hi as i128) as f64)
    }
}

impl Pair {
    pub(super) fn add(self, other: Self) -> Self {
        let s = self.0 + other.0;
        let a = s - self.0;
        let e = (self.0 - (s - a)) + (other.0 - a) + (self.1 + other.1);
        let h = s + e;
        Self(h, (s - h) + e)
    }

    pub(super) fn times(self, other: Self) -> Self {
        let p = self.0 * other.0;
        let e = self.0.mul_add(other.0, -p) + self.0 * other.1 + self.1 * other.0;
        Self(p, 0.0).add(Self(e, 0.0))
    }

    pub(super) fn over(self, other: Self) -> Self {
        let q = self.0 / other.0;
        let e = self.add(other.times(Self(-q, 0.0)));
        Self(q, 0.0).add(Self(e.0 / other.0, 0.0))
    }

    pub(super) fn minus(self, other: Self) -> Self {
        self.add(Self(-other.0, -other.1))
    }

    pub(super) fn scaled(self, unit: f64) -> Self {
        Self(self.0 / unit, self.1 / unit)
    }

    // Preserve a large integer offset through the final rounding. The
    // usual single-word case also covers cancellation after overflow.
    pub(super) fn add_product(self, a: f64, b: f64) -> f64 {
        if self.1 == 0. || !(a * b).is_finite() {
            a.mul_add(b, self.0)
        } else {
            self.add(Self(a, 0.).times(Self(b, 0.))).0
        }
    }

    pub(super) fn interpolate(self, end: Self, weight: f64) -> Self {
        if weight == 0. || self == end {
            return self;
        }
        if weight == 1. {
            return end;
        }
        // Form the weights separately so end-self cannot overflow.
        // Rescale tiny positions before rounding to a subnormal.
        let scale = unit(self.0.abs().max(end.0.abs())).min(1.);
        let t = Self(weight, 0.);
        let value = self
            .scaled(scale)
            .times(Self(1., 0.).minus(t))
            .add(end.scaled(scale).times(t));
        Self(value.0 * scale, value.1 * scale)
    }
}

// An exact power of two for rescaling without rounding the significand.
pub(super) fn unit(max: f64) -> f64 {
    if max == 0. {
        1.
    } else {
        f64::from_bits(max.to_bits() & (0x7ff << 52)).max(f64::MIN_POSITIVE)
    }
}

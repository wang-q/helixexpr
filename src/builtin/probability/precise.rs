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
}

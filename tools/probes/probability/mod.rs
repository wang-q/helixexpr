//! Numerical experiment for docs/design/probability-plan.md.
//! See the plan for native and WASI test commands.
//! The caller supplies valid distribution parameters and probabilities.
//! Only numerical iterations are metered here. The evaluator owns argument
//! checks, output budgets, and error spans.
#![forbid(unsafe_code)]

mod boundary;
use std::f64::consts::{LN_2, PI};

#[derive(Debug, PartialEq)]
pub enum Error {
    Limit,
    NoConvergence,
}

type Number = Result<f64, Error>;

pub struct Meter(pub usize);

impl Meter {
    fn spend(&mut self, n: usize) -> Result<(), Error> {
        self.0 = self.0.checked_sub(n).ok_or(Error::Limit)?;
        Ok(())
    }
}

// SplitMix64 (Vigna, 2015) and xoshiro256** 1.0 (Blackman & Vigna, 2018).
// https://prng.di.unimi.it/splitmix64.c
// https://prng.di.unimi.it/xoshiro256starstar.c
pub struct Stream([u64; 4]);

impl Stream {
    pub fn new(seed: i64) -> Self {
        let mut state = seed as u64;
        Self(std::array::from_fn(|_| {
            state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
            let a = (state ^ (state >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            let b = (a ^ (a >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
            b ^ (b >> 31)
        }))
    }

    pub fn word(&mut self) -> u64 {
        let [a, b, c, d] = self.0;
        self.0 = [
            a ^ (d ^ b),
            b ^ (c ^ a),
            c ^ a ^ (b << 17),
            (d ^ b).rotate_left(45),
        ];
        b.wrapping_mul(5).rotate_left(7).wrapping_mul(9)
    }
}

pub fn unit(word: u64) -> f64 {
    ((word >> 12) as f64 + 0.5) / (1u64 << 52) as f64
}

pub struct Uniform(pub f64, pub f64);

impl Uniform {
    pub fn density(&self, x: f64) -> f64 {
        let Self(l, r) = *self;
        if x < l || x > r {
            return 0.0;
        }
        if (r - l).is_finite() {
            1.0 / (r - l)
        } else {
            0.5 / (r * 0.5 - l * 0.5)
        }
    }

    pub fn prob(&self, x: f64, upper: bool) -> f64 {
        let Self(l, r) = *self;
        if x <= l {
            return if upper { 1.0 } else { 0.0 };
        }
        if x >= r {
            return if upper { 0.0 } else { 1.0 };
        }
        let d = if upper { r - x } else { x - l };
        if (r - l).is_finite() {
            d / (r - l)
        } else {
            let d2 = if upper {
                r * 0.5 - x * 0.5
            } else {
                x * 0.5 - l * 0.5
            };
            d2 / (r * 0.5 - l * 0.5)
        }
    }

    pub fn quantile(&self, p: f64, upper: bool) -> f64 {
        let (a, b) = if upper {
            (self.1, self.0)
        } else {
            (self.0, self.1)
        };
        if p == 0.0 {
            return a;
        }
        if p == 1.0 {
            return b;
        }
        let (a, b, p) = if p <= 0.5 { (a, b, p) } else { (b, a, 1.0 - p) };
        if a.is_sign_negative() == b.is_sign_negative() {
            return (b - a).mul_add(p, a);
        }
        // The two terms can nearly cancel. Keep the rounding error in
        // a*(1-p) without ever forming b-a, which could overflow.
        let left = (-p).mul_add(a, a);
        let error = (-p).mul_add(a, a - left);
        (p.mul_add(b, left) + error).clamp(self.0, self.1)
    }
}

// Both standard laws are symmetric. Keep the smaller tail intact.
fn tail(x: f64, upper: bool, small: f64) -> f64 {
    if (x > 0.0) == upper {
        small
    } else {
        1.0 - small
    }
}

fn signed(p: f64, upper: bool, x: f64) -> f64 {
    if (p < 0.5) == upper { x } else { -x }
}

// Log of the standard normal density at zero.
const LOG_PHI_0: f64 = -0.9189385332046727;

pub struct Normal(pub f64, pub f64);

impl Normal {
    fn standardize(&self, x: f64) -> f64 {
        let d = x - self.0;
        if d.is_finite() {
            d / self.1
        } else {
            ((0.5 * x - 0.5 * self.0) / self.1) * 2.0
        }
    }

    pub fn density(&self, x: f64) -> f64 {
        let z = self.standardize(x);
        (LOG_PHI_0 - 0.5 * z * z - self.1.ln()).exp()
    }

    pub fn prob(&self, x: f64, upper: bool, work: &mut Meter) -> Number {
        normal_prob(self.standardize(x), upper, work)
    }

    pub fn quantile(&self, p: f64, upper: bool, work: &mut Meter) -> Number {
        Ok(normal_quantile(p, upper, work)?.mul_add(self.1, self.0))
    }
}

pub fn normal_density(x: f64) -> f64 {
    Normal(0.0, 1.0).density(x)
}

// Return log(2 P(Z>x)) and the Mills ratio P(Z>x) / density(x), for x>=0.
fn normal_tail(x: f64, work: &mut Meter) -> Result<(f64, f64), Error> {
    let log_pdf = LOG_PHI_0 - 0.5 * x * x;
    if x < 2.5 {
        // DLMF 7.6.2, with z=x/sqrt(2). All terms are positive.
        let mut sum = 1.0;
        let mut term = 1.0;
        for i in 1..=48 {
            work.spend(1)?;
            term *= x * x / f64::from(2 * i + 1);
            sum += term;
            if term <= f64::EPSILON * sum {
                let pdf = log_pdf.exp();
                let center = 2.0 * x * pdf * sum;
                return Ok(((-center).ln_1p(), (0.5 - 0.5 * center) / pdf));
            }
        }
        return Err(Error::NoConvergence);
    }
    // DLMF 7.9.1, backward evaluation of the Laplace continued fraction.
    let depth = if x < 4.0 {
        72
    } else if x < 8.0 {
        32
    } else {
        16
    };
    work.spend(depth)?;
    let mut t = 0.0;
    for k in (1..=depth).rev() {
        t = k as f64 / (x + t);
    }
    let mills = 1.0 / (x + t);
    Ok((LN_2 + log_pdf + mills.ln(), mills))
}

pub fn normal_prob(x: f64, upper: bool, work: &mut Meter) -> Number {
    let small = if x.abs() >= 39.0 {
        0.0
    } else {
        (normal_tail(x.abs(), work)?.0 - LN_2).exp()
    };
    Ok(tail(x, upper, small))
}

pub fn normal_quantile(p: f64, upper: bool, work: &mut Meter) -> Number {
    if p == 0.5 {
        return Ok(0.0);
    }
    let u = p.min(1.0 - p);
    if u == 0.0 {
        return Ok(signed(p, upper, f64::INFINITY));
    }
    let log_q = (2.0 * u).ln();
    let mut x = if u > 0.25 {
        (0.5 - u) * (2.0 * PI).sqrt()
    } else {
        (-2.0 * log_q).sqrt() * 0.9
    };
    // Each step solves log(2 P(Z>x)) = log(2u) using its exact derivative.
    for _ in 0..10 {
        work.spend(1)?;
        let (log, mills) = normal_tail(x, work)?;
        let change = (log - log_q) * mills;
        x += change;
        if change.abs() <= 2e-14 * x {
            return Ok(signed(p, upper, x));
        }
    }
    Err(Error::NoConvergence)
}

// L = log(a B(a, 1/2)), a = df / 2. DLMF 5.5, 5.7, 5.11.
fn small_df_correction(df: f64) -> f64 {
    // The coefficient of df^k in L is (-1)^k (2^(1-k)-1) zeta(k) / k.
    let poly = [
        -0.4112335167120566,
        0.30051422578989856,
        -0.23675820737431147,
        0.19442395408938187,
        -0.1642585152162392,
        0.1417991171318329,
        -0.12452912523158098,
        0.11089936639351171,
    ];
    df * poly.into_iter().rev().fold(0.0, |s, c| s * df + c)
}

fn stirling_tail(a: f64) -> f64 {
    let poly = [
        -1.0 / 192.0,
        1.0 / 640.0,
        -17.0 / 14336.0,
        31.0 / 18432.0,
        -691.0 / 180224.0,
        5461.0 / 425984.0,
        -929569.0 / 15728640.0,
        3202291.0 / 8912896.0,
    ];
    let z = 1.0 / (a * a);
    z * poly.into_iter().rev().fold(0.0, |s, c| s * z + c) / a
}

fn log_norm(df: f64, work: &mut Meter) -> Number {
    if df <= 0.01 {
        return Ok(df * (LN_2 + small_df_correction(df)));
    }
    let mut a = df * 0.5;
    let mut delta = 0.0;
    // The caller supplied positive df, so this requires at most ten shifts.
    while a < 10.0 {
        work.spend(1)?;
        delta -= (0.5 / (a + 0.5)).ln_1p();
        a += 1.0;
    }
    // Gamma duplication gives 0.5 log(pi a) + 2 R(a) - R(2 a),
    // with R the remainder of the leading Stirling formula.
    Ok(0.5 * (PI * a).ln() + delta + 0.125 / a + stirling_tail(a))
}

fn log_z(x: f64, df: f64) -> f64 {
    let ratio = x * x / df;
    if ratio.is_finite() {
        -ratio.ln_1p()
    } else {
        df.ln() - 2.0 * x.ln()
    }
}

// For df < 1e-20, the mass between zero and any finite positive x is
// below half an ulp at 0.5. For df >= 1e17, use the normal limit.
const TINY_DF: f64 = 1e-20;
const NORMAL_LIMIT: f64 = 1e17;

pub fn t_density(x: f64, df: f64, work: &mut Meter) -> Number {
    if df >= NORMAL_LIMIT {
        return Ok(normal_density(x));
    }
    if df < TINY_DF {
        let s = df.sqrt();
        return Ok((0.5 * s) * (s / s.hypot(x)));
    }
    let log_pdf0 = 0.5 * df.ln() - LN_2 - log_norm(df, work)?;
    Ok((log_pdf0 + 0.5 * (df + 1.0) * log_z(x.abs(), df)).exp())
}

// Combine two consecutive levels of the incomplete beta continued fraction.
// Both 1 + d_odd and its correction by d_even stay well-scaled as z approaches 1.
fn beta_denominator(a: f64, z: f64, w: f64, work: &mut Meter) -> Number {
    // DLMF 8.17.22-23. Each numerator is -d_(2m-1) d_(2m)
    // and each denominator is 1 + d_(2m+1) + d_(2m).
    let mut h = w + 0.5 * z / (a + 1.0);
    let mut c = h;
    let mut d = 0.0;
    for m in 1..=128 {
        work.spend(1)?;
        let m = f64::from(m);
        let j = a + 2.0 * m;
        let even = -m * (m - 0.5) * z / ((j - 1.0) * j);
        let prev = -(a + m - 1.0) * (a + m - 0.5) * z / ((j - 2.0) * (j - 1.0));
        let num = -prev * even;
        let den =
            w + z * ((2.0 * m + 0.5) * a + 3.0 * m * (m + 0.5)) / (j * (j + 1.0)) + even;
        d = 1.0 / (den + num * d);
        c = den + num / c;
        let scale = c * d;
        h *= scale;
        if (scale - 1.0).abs() <= 4.0 * f64::EPSILON {
            return Ok(h);
        }
    }
    Err(Error::NoConvergence)
}

// Log of twice the smaller tail. Subtracting ln(2) here would lose
// information about probabilities right next to the median.
fn student_tail(x: f64, df: f64, log_c: f64, work: &mut Meter) -> Number {
    let a = df * 0.5;
    let lz = log_z(x, df);
    let z = lz.exp();
    if z <= 0.5 {
        // I_z(a,1/2) = z^a exp(-L) * (1 + correction), DLMF 8.17.7.
        let mut c = 1.0;
        let mut sum = 0.0;
        for n in 1..=80 {
            work.spend(1)?;
            let n = f64::from(n);
            c *= z * (n - 0.5) / n;
            let term = c * a / (a + n);
            sum += term;
            if term <= sum * f64::EPSILON {
                return Ok(a * lz - log_c + sum.ln_1p());
            }
        }
        return Err(Error::NoConvergence);
    }
    let w = -lz.exp_m1();
    if a * w <= 1.5 {
        // Evaluate the central mass with positive terms, DLMF 8.17.8.
        let mut term = 1.0;
        let mut sum = 1.0;
        for n in 1..=96 {
            work.spend(1)?;
            let n = f64::from(n);
            term *= w * (a + n - 0.5) / (n + 0.5);
            sum += term;
            if term <= sum * f64::EPSILON {
                let center = df * w.sqrt() * (a * lz - log_c).exp() * sum;
                return Ok((-center).ln_1p());
            }
        }
        return Err(Error::NoConvergence);
    }
    let d = beta_denominator(a, z, w, work)?;
    Ok(a * lz - log_c + 0.5 * w.ln() - d.ln())
}

pub fn t_prob(x: f64, df: f64, upper: bool, work: &mut Meter) -> Number {
    if x.is_infinite() {
        return Ok(tail(x, upper, 0.0));
    }
    if x == 0.0 || df < TINY_DF {
        return Ok(0.5);
    }
    if df >= NORMAL_LIMIT {
        return normal_prob(x, upper, work);
    }
    let small = (student_tail(x.abs(), df, log_norm(df, work)?, work)? - LN_2).exp();
    Ok(tail(x, upper, small))
}

fn t4(u: f64) -> f64 {
    // s = x / hypot(2, x), 4u = (1-s)^2 (2+s).
    if u >= 0.25 {
        let s = 2.0 * ((1.0 - 2.0 * u).asin() / 3.0).sin();
        return 2.0 * s / (1.0 - s * s).sqrt();
    }
    let h = (2.0 / 3.0) * u.sqrt().asin();
    let d = 2.0 * (0.5 * h).sin().powi(2) + 3f64.sqrt() * h.sin();
    2.0 * (1.0 - d) / (d * (2.0 - d)).sqrt()
}

fn student_inverse(u: f64, df: f64, work: &mut Meter, steps: usize) -> Number {
    let log_c = log_norm(df, work)?;
    let goal = (2.0 * u).ln();
    let scale = df.ln() * 0.5;
    let power = -(goal + log_c) / df;
    // When x/sqrt(df) is large, the first beta term suffices.
    if power > 20.0 {
        let v = scale + power;
        if (v - f64::MAX.ln()).abs() < 1e-10 {
            return boundary::quantile(u, df, work);
        }
        return Ok(v.exp());
    }
    let center = ((0.5 - u) * 2.0).ln() - scale + log_c;
    let mut v = if power > 1.0 {
        scale + power
    } else if u > 0.25 || df <= 1.0 {
        center
    } else {
        ((-2.0 * goal / df).exp_m1() * df).ln() * 0.5
    };
    // The closest f64 below 1/2 is 2^-54 away. No positive quantile
    // here can be below exp(-40), as the density is bounded by 1/sqrt(2 pi).
    let mut lo = -40.0;
    let mut hi = f64::MAX.ln();
    for _ in 0..steps {
        work.spend(1)?;
        let x = v.exp();
        let log = student_tail(x, df, log_c, work)?;
        let diff = log - goal;
        // Newton step in v=log(x). The slope magnitude is x*f(x)/P(T>x).
        let slope = (v + scale - log_c + 0.5 * (df + 1.0) * log_z(x, df) - log).exp();
        let step = diff / slope;
        if step.abs() <= 2e-14 * v.abs().max(1.0) {
            return Ok((v + step).exp());
        }
        if diff > 0.0 {
            lo = v;
        } else {
            hi = v;
        }
        if hi - lo <= 2e-14 * v.abs().max(1.0) {
            return Ok(x);
        }
        let next = v + step;
        v = if lo < next && next < hi {
            next
        } else {
            0.5 * (lo + hi)
        };
    }
    Err(Error::NoConvergence)
}

pub fn t_quantile(p: f64, df: f64, upper: bool, work: &mut Meter) -> Number {
    if p == 0.5 {
        return Ok(0.0);
    }
    if df >= NORMAL_LIMIT {
        return normal_quantile(p, upper, work);
    }
    let u = p.min(1.0 - p);
    let x = if u == 0.0 || df < TINY_DF {
        f64::INFINITY
    } else if df == 1.0 {
        if u < 0.25 {
            1.0 / (PI * u).tan()
        } else {
            (PI * (0.5 - u)).tan()
        }
    } else if df == 2.0 {
        (1.0 - 2.0 * u) / (2.0 * u * (1.0 - u)).sqrt()
    } else if df == 4.0 {
        t4(u)
    } else {
        student_inverse(u, df, work, 64)?
    };
    Ok(signed(p, upper, x))
}

#[cfg(test)]
mod tests;

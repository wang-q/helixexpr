//! Regularized incomplete gamma and beta functions. The same tails serve
//! count laws, continuous laws and hypothesis tests. See DLMF 5.11, 8.7,
//! 8.9 and 8.17. No iteration count depends unboundedly on a parameter.
use super::core::Error::{self, NoConvergence};
use super::precise::{Pair, unit};
use std::f64::consts::PI;

pub(super) type Number = Result<f64, Error>;
const LOG_SQRT_TAU: f64 = 0.9189385332046727;

const STIRLING: [f64; 8] = [
    1. / 12.,
    -1. / 360.,
    1. / 1260.,
    -1. / 1680.,
    1. / 1188.,
    -691. / 360360.,
    1. / 156.,
    -3617. / 122400.,
];

// Remainder in log Gamma(x) after the leading Stirling terms, x >= 8.
fn remainder(x: f64) -> f64 {
    let z = 1.0 / (x * x);
    STIRLING.into_iter().rev().fold(0., |r, c| r * z + c) / x
}

fn log_gamma(mut x: f64) -> f64 {
    if x < 0.001 {
        return log_gamma_one_plus(x) - x.ln();
    }
    let mut sum = 0.;
    while x < 8. {
        sum -= x.ln();
        x += 1.;
    }
    (x - 0.5) * x.ln() - x + LOG_SQRT_TAU + remainder(x) + sum
}

fn log_gamma_one_plus(x: f64) -> f64 {
    if x < 0.001 {
        // DLMF 5.7.3. Avoid subtracting log(x) twice near zero.
        let c = [
            -std::f64::consts::EULER_GAMMA,
            PI * PI / 12.,
            -0.40068563438653143,
            0.27058080842778454,
            -0.20738555102867398,
            0.1695571769974082,
        ];
        return x * c.into_iter().rev().fold(0., |r, c| r * x + c);
    }
    log_gamma(x + 1.)
}

// x log(x / mean) + mean - x. Retain the quadratic term at the mode.
fn deviance(x: f64, mean: f64) -> f64 {
    deviance_at(x, mean, x - mean)
}

// When evaluating a count law, the exact residual can contain integer
// information absent from both rounded operands.
fn deviance_at(x: f64, mean: f64, delta: f64) -> f64 {
    if !mean.is_finite() {
        return f64::INFINITY;
    }
    if delta == 0. {
        return 0.;
    }
    if x == 0. {
        return mean;
    }
    let v = if (x + mean).is_finite() {
        delta / (x + mean)
    } else {
        (delta * 0.5) / (x * 0.5 + mean * 0.5)
    };
    if v.abs() < 0.2 {
        let mut sum = delta * v;
        let mut term = x * v * 2.;
        for k in 1..=16 {
            term *= v * v;
            let next = sum + term / f64::from(2 * k + 1);
            if next == sum {
                break;
            }
            sum = next;
        }
        sum
    } else {
        let ratio = x / mean;
        let log = if ratio == 0. || ratio.is_infinite() {
            x.ln() - mean.ln()
        } else {
            ratio.ln()
        };
        x * (log - 1.) + mean
    }
}

fn stirling_error(x: f64) -> f64 {
    if x >= 8. {
        remainder(x)
    } else {
        log_gamma_one_plus(x) - ((x + 0.5) * x.ln() - x + LOG_SQRT_TAU)
    }
}

pub(super) fn log_poisson(k: Pair, rate: Pair) -> f64 {
    let delta = k.minus(rate).0;
    let (k, rate) = (k.0, rate.0);
    if k == 0. {
        return -rate;
    }
    if k < 8. {
        return k * rate.ln() - rate - log_gamma_one_plus(k);
    }
    -deviance_at(k, rate, delta) - stirling_error(k) - LOG_SQRT_TAU - 0.5 * k.ln()
}

pub(super) fn log_binomial(k: i64, n: i64, p: f64) -> f64 {
    let delta = Pair::from(k).minus(Pair::from(n).times(Pair(p, 0.))).0;
    let (a, b, n) = (k as f64, (n - k) as f64, n as f64);
    if a == 0. {
        return n * (-p).ln_1p();
    }
    if b == 0. {
        return n * p.ln();
    }
    let log_scale = 0.5 * (n.ln() - a.ln() - b.ln()) - LOG_SQRT_TAU;
    log_scale + stirling_error(n)
        - stirling_error(a)
        - stirling_error(b)
        - deviance_at(a, n * p, delta)
        - deviance_at(b, n * (1. - p), -delta)
}

// The difference between k and its mean is significant even if both
// values round to the same f64. Center before entering log coordinates.
pub(super) fn poisson_tail(k: Pair, rate: Pair, upper: bool) -> Number {
    let shape = k.add(Pair(1., 0.));
    if shape.0 < 1e5 {
        return gamma_tail(shape.0, rate.0, rate.0.ln(), !upper);
    }
    let h = (rate.minus(shape).0 / shape.0).max(-1.).ln_1p();
    large_tail(shape.0, f64::INFINITY, h * shape.0.sqrt(), !upper)
}

pub(super) fn binomial_tail(k: i64, n: i64, p: f64, upper: bool) -> Number {
    let a = Pair::from(k + 1);
    let b = Pair::from(n - k);
    if a.0.min(b.0) < 1e5 {
        return beta_tail(a.0, b.0, Fraction::new(p), !upper);
    }
    let delta = a.add(b).times(Pair(p, 0.)).minus(a).0;
    if delta == 0. && a == b {
        return Ok(0.5);
    }
    let step = (1. / a.0 + 1. / b.0).sqrt();
    if a <= b {
        let h = (delta / a.0 / (1. - p)).max(-1.).ln_1p();
        large_tail(a.0, b.0, h / step, !upper)
    } else {
        let h = (-delta / b.0 / p).max(-1.).ln_1p();
        large_tail(b.0, a.0, h / step, upper)
    }
}

fn from_log(log: f64, complement: bool) -> Number {
    if log.is_nan() || log > 1e-12 {
        return Err(NoConvergence);
    }
    let log = log.min(0.);
    Ok(if complement { -log.exp_m1() } else { log.exp() })
}

// x^a exp(-x) / Gamma(a), in log space.
pub(super) fn gamma_kernel(a: f64, x: f64, log_x: f64) -> f64 {
    if x == f64::INFINITY {
        return f64::NEG_INFINITY;
    }
    if a >= 8. {
        -deviance(a, x) + 0.5 * a.ln() - LOG_SQRT_TAU - remainder(a)
    } else {
        a * log_x - x - log_gamma(a)
    }
}

pub(super) fn gamma_tail(a: f64, x: f64, log_x: f64, upper: bool) -> Number {
    if x == f64::INFINITY {
        return Ok(if upper { 0. } else { 1. });
    }
    if log_x == f64::NEG_INFINITY {
        return Ok(if upper { 1. } else { 0. });
    }
    if a == 1. {
        return Ok(if upper { (-x).exp() } else { -(-x).exp_m1() });
    }
    if a < 0.1 && x <= 1. {
        // Integrate the power series of exp(-t) on [0,x]. All terms
        // after the leading 1 share a factor a. Keeping it outside the
        // sum preserves Q when P rounds to 1 even before exponentiation.
        let (mut term, mut sum) = (1., 0.);
        for n in 1..=32 {
            let n = f64::from(n);
            term *= -x / n;
            sum += term / (a + n);
            if term.abs() <= f64::EPSILON {
                return from_log(
                    a * log_x - log_gamma_one_plus(a) + (a * sum).ln_1p(),
                    upper,
                );
            }
        }
        return Err(NoConvergence);
    }
    if a >= 1e5 {
        let t = ((x - a) / a).ln_1p() * a.sqrt();
        return large_tail(a, f64::INFINITY, t, upper);
    }
    if x < a + 1. {
        // Positive series for P(a,x), starting after its leading one.
        let mut sum = 0.;
        let mut term = 1.;
        for n in 1..=4096 {
            term *= x / (a + f64::from(n));
            sum += term;
            if term <= f64::EPSILON * (1. + sum) {
                let leading = if a < 1. {
                    a * log_x - x - log_gamma_one_plus(a)
                } else {
                    gamma_kernel(a, x, log_x) - a.ln()
                };
                return from_log(leading + sum.ln_1p(), upper);
            }
        }
    } else {
        // Q(a,x) via the continued fraction with numerators j(a-j).
        let mut den = x - a + 1.;
        let mut c = 1e300;
        let mut d = 1. / den;
        let mut h = d;
        for j in 1..=1024 {
            let j = f64::from(j);
            let num = j * (a - j);
            den += 2.;
            d = 1. / (den + num * d);
            c = den + num / c;
            let factor = c * d;
            h *= factor;
            if (factor - 1.).abs() <= 4. * f64::EPSILON {
                return from_log(gamma_kernel(a, x, log_x) + h.ln(), !upper);
            }
        }
    }
    Err(NoConvergence)
}

// x and y=1-x and their logs. Log odds allow the F distribution to retain a
// nonzero tail even if the beta argument would round to exactly 0 or 1.
#[derive(Clone, Copy)]
pub(super) struct Fraction {
    pub x: f64,
    pub y: f64,
    pub lx: f64,
    pub ly: f64,
}
impl Fraction {
    pub fn new(x: f64) -> Self {
        Self {
            x,
            y: 1. - x,
            lx: x.ln(),
            ly: (-x).ln_1p(),
        }
    }
    pub fn odds(log: f64) -> Self {
        let r = (-log.abs()).exp();
        let h = r.ln_1p();
        // Compute the smaller fraction first. Rounding 1+r before
        // reciprocation can skip the nearest float below one.
        let x = r / (1. + r);
        let pair = Self {
            x,
            y: 1. - x,
            lx: -log.abs() - h,
            ly: -h,
        };
        if log <= 0. { pair } else { pair.flip() }
    }
    pub fn flip(self) -> Self {
        Self {
            x: self.y,
            y: self.x,
            lx: self.ly,
            ly: self.lx,
        }
    }
}

fn log_beta(a: f64, b: f64) -> f64 {
    let (a, b) = (a.min(b), a.max(b));
    if b < 8. {
        return log_gamma(a) + log_gamma(b) - log_gamma(a + b);
    }
    // A small shape may be lost in the rounded sum a+b.
    let log = (a / b).ln_1p();
    log_gamma(a) - a * b.ln() + a - (b - 0.5) * log - a * log + remainder(b)
        - remainder(a + b)
}

// log(a B(a,b)) for small a. Shift b into the Stirling range, keeping
// each difference proportional to a even when b+a rounds back to b.
fn log_scaled_beta(a: f64, mut b: f64) -> f64 {
    let mut sum = log_gamma_one_plus(a);
    while b < 8. {
        sum += if (a / b).is_infinite() {
            a.ln() - b.ln()
        } else {
            (a / b).ln_1p()
        };
        b += 1.;
    }
    let h = (a / b).ln_1p();
    sum += a - a * b.ln() - (b - 0.5 + a) * h;
    let mut power = b.recip();
    for (j, coefficient) in STIRLING.into_iter().enumerate() {
        sum -= coefficient * power * (-((2 * j + 1) as f64) * h).exp_m1();
        power /= b * b;
    }
    sum
}

// Expand (1-t)^(b-1) in the defining integral for I_x(a,b).
// The chosen end has x <= 1/2 and b*x <= 1, so terms decrease rapidly.
fn small_beta(a: f64, b: f64, f: Fraction, upper: bool) -> Number {
    let (mut term, mut sum) = (1., 0.);
    for j in 1..=96 {
        let j = f64::from(j);
        term *= ((j - b) * f.x) / j;
        sum += term / (a + j);
        if term.abs() <= f64::EPSILON {
            return from_log(
                a * f.lx - log_scaled_beta(a, b) + (a * sum).ln_1p(),
                upper,
            );
        }
    }
    Err(NoConvergence)
}

// (a+b)*x-a with the low bits of both products, for a <= b.
fn beta_residual(a: f64, b: f64, x: f64) -> f64 {
    let bx = b * x;
    a.mul_add(x, bx - a) + b.mul_add(x, -bx)
}

pub(super) fn beta_kernel(a: f64, b: f64, f: Fraction) -> f64 {
    if a >= 8. && b >= 8. {
        let n = a + b;
        let norm = 0.5 * ((a.min(b)).ln() - (a.min(b) / a.max(b)).ln_1p())
            - LOG_SQRT_TAU
            + remainder(n)
            - remainder(a)
            - remainder(b);
        // Direct subtraction of log B from a log x + b log y would
        // lose precision in the center of a sharply concentrated law.
        let scaled = |x: f64| if n.is_finite() { n * x } else { a * x + b * x };
        let delta = if a <= b {
            beta_residual(a, b, f.x)
        } else {
            -beta_residual(b, a, f.y)
        };
        return norm
            - deviance_at(a, scaled(f.x), -delta)
            - deviance_at(b, scaled(f.y), delta);
    }
    a * f.lx + b * f.ly - log_beta(a, b)
}

pub(super) fn beta_tail(a: f64, b: f64, f: Fraction, upper: bool) -> Number {
    if f.lx == f64::NEG_INFINITY {
        return Ok(if upper { 1. } else { 0. });
    }
    if f.ly == f64::NEG_INFINITY {
        return Ok(if upper { 0. } else { 1. });
    }
    if a == b && f.x == 0.5 && f.y == 0.5 {
        return Ok(0.5);
    }
    if a.min(b) >= 1e5 {
        let (a, b, f, upper) = if a <= b {
            (a, b, f, upper)
        } else {
            (b, a, f.flip(), !upper)
        };
        // log((b*x)/(a*(1-x))) from the residual of the cross product.
        let residual = beta_residual(a, b, f.x);
        let h = ((residual / a / f.y).max(-1.)).ln_1p();
        return large_tail(a, b, h / (1. / a + 1. / b).sqrt(), upper);
    }
    // In the extreme shape-ratio limit the scaled beta variable is
    // gamma. The first correction is O((a+x*b)^2/b) near the smaller
    // shape. Avoid subnormal denominators in the continued fraction.
    if a.max(b) > 1e20 * a.min(b).max(1.).powi(2) {
        let (a, b, f, upper) = if a < b {
            (a, b, f, upper)
        } else {
            (b, a, f.flip(), !upper)
        };
        // F odds can underflow even though the scaled variable is normal.
        let log_x = b.ln() + f.lx;
        let x = if f.x.is_normal() {
            b * f.x
        } else {
            log_x.exp()
        };
        return gamma_tail(a, x, log_x, upper);
    }
    if b == 1. {
        return from_log(a * f.lx, upper);
    }
    if a == 1. {
        return from_log(b * f.ly, !upper);
    }
    if a < 0.1 && f.x <= 0.5 && b * f.x <= 1. {
        return small_beta(a, b, f, upper);
    }
    if b < 0.1 && f.y <= 0.5 && a * f.y <= 1. {
        return small_beta(b, a, f.flip(), !upper);
    }
    let balance = (a + 1.) * f.y - (b + 1.) * f.x;
    let (a, b, f, complement) = if balance < 0. {
        (b, a, f.flip(), !upper)
    } else {
        (a, b, f, upper)
    };
    // DLMF 8.17.22-23. Contract the two adjacent levels into one
    // denominator to keep the small difference when x is close to 1.
    // After the swap the balance is nonnegative. Add 2*x separately
    // so the initial denominator stays positive even when b-1 and b+1
    // round to the same value at the switch between tails.
    let base = balance.abs() + 2. * f.x;
    let mut h = base / (a + 1.);
    let mut c = h;
    let mut d = 0.;
    let mut odd = -((a * f.x + b * f.x) / (a + 1.));
    for m in 1..=1024 {
        let m = f64::from(m);
        let j = a + 2. * m;
        let even = m / (j - 1.) * ((b - m) * f.x / j);
        let num = -odd * even;
        let den = (a / j) * (base / (j + 1.))
            + (m / j)
                * ((4. - 2. * f.x) * (a / (j + 1.))
                    + (2. - b * f.x + (4. - f.x) * m) / (j + 1.))
            + even;
        d = 1. / (den + num * d);
        c = den + num / c;
        let factor = c * d;
        h *= factor;
        if (factor - 1.).abs() <= 4. * f64::EPSILON {
            return from_log(beta_kernel(a, b, f) - a.ln() - h.ln(), complement);
        }
        odd = -(a + m) / j * ((a * f.x + b * f.x + m * f.x) / (j + 1.));
    }
    Err(NoConvergence)
}

// Positive abscissae and weights of the 16-point Gauss-Legendre rule.
// Generated from the roots of P16 and 2/((1-x^2) P16'(x)^2).
const RULE: [(f64, f64); 8] = [
    (0.09501250983763744, 0.18945061045506864),
    (0.2816035507792589, 0.18260341504492364),
    (0.45801677765722737, 0.16915651939500265),
    (0.6178762444026438, 0.1495959888165767),
    (0.755404408355003, 0.12462897125553407),
    (0.8656312023878318, 0.0951585116824926),
    (0.9445750230732326, 0.062253523938647456),
    (0.9894009349916499, 0.027152459411754176),
];

// Log density in standardized log odds at a log shift v from the center.
// The two linear terms in a v - (a+b) log(1 + u) cancel analytically.
// Here a <= b, |v| <= 0.27 and |u| <= 0.156.
fn centered_density(a: f64, b: f64) -> impl Fn(f64) -> f64 {
    let ratio = (a / b) / (1. + a / b);
    let constant = -LOG_SQRT_TAU - remainder(a) - remainder(b) + remainder(a + b);
    move |v: f64| {
        let w = v.exp_m1();
        let u = ratio * w;
        let mut e = 0.;
        let mut l = 0.;
        for i in (2..=22).rev() {
            e = (1. + v * e) / f64::from(i);
            l = 1. / f64::from(i) - u * l;
        }
        constant + (a * v) * (-v * e) + (a * w) * (u * l)
    }
}

// Compute the center and its residual with a normal scale. For the
// smallest subnormal scale, a half-unit residual otherwise rounds to zero.
fn gamma_scale(scale: f64) -> (f64, f64) {
    if scale.is_subnormal() {
        (scale / f64::EPSILON, f64::EPSILON)
    } else {
        (scale, 1.)
    }
}

// Center before division. With a concentrated gamma law, rounding
// x/scale first can shift the observation by many standard deviations.
pub(super) fn large_gamma(
    a: f64,
    scale: f64,
    x: f64,
    upper: bool,
    density: bool,
) -> Number {
    let (scale, unit) = gamma_scale(scale);
    let delta = (-a).mul_add(scale, x / unit) / scale;
    let h = (delta / a).max(-1.).ln_1p();
    large_observation(a, f64::INFINITY, h, x, upper, density)
}

// For F the centered log odds are exactly log(x). Adding log(a/b) and
// subtracting it again can lose the entire offset for large degrees.
pub(super) fn large_f(a: f64, b: f64, x: f64, upper: bool, density: bool) -> Number {
    let (a, b, h, upper) = if a <= b {
        (a, b, x.ln(), upper)
    } else {
        (b, a, -x.ln(), !upper)
    };
    large_observation(a, b, h, x, upper, density)
}

fn large_observation(
    a: f64,
    b: f64,
    h: f64,
    x: f64,
    upper: bool,
    density: bool,
) -> Number {
    let step = (1. / a + 1. / b).sqrt();
    if !density {
        return large_tail(a, b, h / step, upper);
    }
    if h.abs() > 60. * step {
        return Ok(0.);
    }
    Ok((centered_density(a, b)(h) - step.ln() - x.ln()).exp())
}

// For large shapes the raw series or continued fraction can take thousands
// of steps near the mode. Integrate instead in centered log odds divided
// by sqrt(1/a + 1/b). Gamma is the b -> infinity log-coordinate limit.
// Here a <= b and a >= 1e5. For |t| <= 42 the log shift is below 0.19.
fn large_tail(a: f64, b: f64, t: f64, upper: bool) -> Number {
    if t.is_nan() {
        return Err(NoConvergence);
    }
    // Use the same sign as the integration step, including when a
    // reflected law puts the center at -0. The tails need not be equal.
    let complement = upper != t.is_sign_positive();
    if t.abs() >= 42. {
        return Ok(if complement { 1. } else { 0. });
    }
    let step = (1. / a + 1. / b).sqrt().copysign(t);
    let log_density = centered_density(a, b);
    let density = |r: f64| log_density(r * step).exp();
    // Each panel moves at most two standard units, or about twelve log
    // probability units in the far tail. The omitted mass rounds to zero.
    let mut left = t.abs();
    let mut total = 0.;
    for _ in 0..96 {
        let right = (left + 2f64.min(12. / left)).min(42.);
        let mid = (left + right) * 0.5;
        let half = (right - left) * 0.5;
        let part = half
            * RULE
                .iter()
                .map(|&(x, w)| w * (density(mid - half * x) + density(mid + half * x)))
                .sum::<f64>();
        total += part;
        if right == 42. || part <= f64::EPSILON * total {
            return Ok(if complement { 1. - total } else { total });
        }
        left = right;
    }
    Err(NoConvergence)
}

// F log odds include both log(x) and log(df1/df2). A bracket of
// +/-3000 keeps even their sum outside the binary64 range at both ends.
fn inverse(p: f64, upper: bool, tail: impl Fn(f64, bool) -> Number) -> Number {
    let (p, upper) = if p > 0.5 {
        (1. - p, !upper)
    } else {
        (p, upper)
    };
    if p == 0. {
        return Ok(if upper {
            f64::INFINITY
        } else {
            f64::NEG_INFINITY
        });
    }
    let (mut lo, mut hi) = (-3000., 3000.);
    for _ in 0..80 {
        let mid = 0.5 * (lo + hi);
        let q = tail(mid, upper)?;
        if q == p || hi - lo <= 4. * f64::EPSILON * mid.abs().max(1.) {
            return Ok(mid);
        }
        if (q < p) ^ upper { lo = mid } else { hi = mid }
    }
    Err(NoConvergence)
}

// Return the log displacement from the center, never the log of the
// absolute position. Adding a large log location could erase the spread.
fn large_inverse(a: f64, b: f64, p: f64, upper: bool) -> Number {
    let t = inverse(p, upper, |t, up| {
        if a <= b {
            large_tail(a, b, t, up)
        } else {
            large_tail(b, a, -t, !up)
        }
    })?;
    Ok(t * (1. / a + 1. / b).sqrt())
}

pub(super) fn gamma_inverse(a: f64, scale: f64, p: f64, upper: bool) -> Number {
    if a >= 1e5 {
        let delta = large_inverse(a, f64::INFINITY, p, upper)?;
        let (scale, unit) = gamma_scale(scale);
        let center = a * scale;
        if !center.is_finite() || !delta.is_finite() {
            return Ok(a * delta.exp() * scale * unit);
        }
        let error = a.mul_add(scale, -center);
        return Ok((center + center.mul_add(delta.exp_m1(), error)) * unit);
    }
    let log = inverse(p, upper, |t, up| gamma_tail(a, t.exp(), t, up))?;
    Ok((log + scale.ln()).exp())
}

fn inverse_odds(a: f64, b: f64, p: f64, upper: bool) -> Number {
    inverse(p, upper, |t, up| beta_tail(a, b, Fraction::odds(t), up))
}

pub(super) fn beta_inverse(a: f64, b: f64, p: f64, upper: bool) -> Number {
    if a.min(b) >= 1e5 {
        let d = large_inverse(a, b, p, upper)?;
        if d.is_infinite() {
            return Ok(if d < 0. { 0. } else { 1. });
        }
        // Evaluate a*exp(d)/(a*exp(d)+b) in a common power-of-two
        // unit. Keep both the displacement and the denominator's low
        // bits until division, even when exp(d) would round to one.
        let scale = unit(a.max(b));
        let a = Pair(a / scale, 0.);
        let shifted = a.add(a.times(Pair(d.exp_m1(), 0.)));
        return Ok(shifted.over(shifted.add(Pair(b / scale, 0.))).0);
    }
    Ok(Fraction::odds(inverse_odds(a, b, p, upper)?).x)
}

pub(super) fn f_inverse(a: f64, b: f64, p: f64, upper: bool) -> Number {
    if a.min(b) >= 1e5 {
        return Ok(large_inverse(a, b, p, upper)?.exp());
    }
    Ok((inverse_odds(a, b, p, upper)? - (a.ln() - b.ln())).exp())
}

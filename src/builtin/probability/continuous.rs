//! Scale and support transformations for continuous laws.
use super::{
    Action,
    special::{self, Fraction, Number},
};

pub(super) fn exponential(rate: f64, action: Action, x: f64, upper: bool) -> Number {
    Ok(match action {
        Action::Density if x < 0. => 0.,
        Action::Density if x == 0. => rate,
        Action::Density => (rate.ln() - x * rate).exp(),
        Action::Cdf if x <= 0. => {
            if upper {
                1.
            } else {
                0.
            }
        }
        Action::Cdf if upper => (-x * rate).exp(),
        Action::Cdf => -(-x * rate).exp_m1(),
        Action::Quantile if upper => -x.ln() / rate,
        Action::Quantile => -(-x).ln_1p() / rate,
        _ => unreachable!(),
    })
}

fn boundary(shape: f64, unit: f64) -> f64 {
    if shape == 1. {
        unit
    } else if shape < 1. {
        f64::INFINITY
    } else {
        0.
    }
}

pub(super) fn gamma(a: f64, scale: f64, action: Action, x: f64, upper: bool) -> Number {
    if action == Action::Quantile {
        if a == 1. {
            return Ok(if upper {
                -x.ln() * scale
            } else {
                -(-x).ln_1p() * scale
            });
        }
        return special::gamma_inverse(a, scale, x, upper);
    }
    if x <= 0. {
        return Ok(if action == Action::Cdf {
            if upper { 1. } else { 0. }
        } else if x == 0. {
            boundary(a, 1. / scale)
        } else {
            0.
        });
    }
    if a >= 1e5 {
        return special::large_gamma(a, scale, x, upper, action == Action::Density);
    }
    let y = x / scale;
    let log_y = if y == 0. { x.ln() - scale.ln() } else { y.ln() };
    if action == Action::Cdf {
        special::gamma_tail(a, y, log_y, upper)
    } else {
        Ok((special::gamma_kernel(a, y, log_y) - x.ln()).exp())
    }
}

pub(super) fn beta(a: f64, b: f64, action: Action, x: f64, upper: bool) -> Number {
    if action == Action::Quantile {
        return special::beta_inverse(a, b, x, upper);
    }
    if x <= 0. || x >= 1. {
        return Ok(if action == Action::Cdf {
            if (x >= 1.) ^ upper { 1. } else { 0. }
        } else if x == 0. {
            boundary(a, b)
        } else if x == 1. {
            boundary(b, a)
        } else {
            0.
        });
    }
    let f = Fraction::new(x);
    if action == Action::Cdf {
        special::beta_tail(a, b, f, upper)
    } else {
        Ok((special::beta_kernel(a, b, f) - f.lx - f.ly).exp())
    }
}

pub(super) fn fisher(a: f64, b: f64, action: Action, x: f64, upper: bool) -> Number {
    if action == Action::Quantile {
        return special::f_inverse(a, b, x, upper);
    }
    if x <= 0. || x.is_infinite() {
        return Ok(if action == Action::Cdf {
            if (x > 0.) ^ upper { 1. } else { 0. }
        } else if x == 0. {
            boundary(a, 1.)
        } else {
            0.
        });
    }
    if a.min(b) >= 1e5 {
        return special::large_f(a, b, x, upper, action == Action::Density);
    }
    let f = Fraction::odds(x.ln() + (a.ln() - b.ln()));
    if action == Action::Cdf {
        special::beta_tail(a, b, f, upper)
    } else {
        Ok((special::beta_kernel(a, b, f) - x.ln()).exp())
    }
}

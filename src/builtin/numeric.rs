//! Numeric conversions, scalar math and aggregation.
use crate::{
    EvaluationReason, Kind, NumericTarget, Value,
    Value::*,
    diagnostic::EvalState,
    value::{self, Conversion, compare, number},
};
use std::cmp::Ordering;

// Charge text only when the function reaches that conversion. In particular,
// pow can finish or fail before attempting to parse its exponent.
fn charge_text(input: &Value, budget: &mut EvalState) -> Result<(), Kind> {
    if let Text(s) = input {
        budget.spend(s.len())?;
    }
    Ok(())
}

fn scalar(input: &Value, budget: &mut EvalState) -> Result<Value, Kind> {
    charge_text(input, budget)?;
    value::scalar(input)
}

pub(super) fn convert(
    conversion: Conversion,
    input: &Value,
    budget: &mut EvalState,
) -> Result<Value, Kind> {
    charge_text(input, budget)?;
    value::convert(conversion, input).map_err(|(kind, problem)| {
        let target = match conversion {
            Conversion::Float => NumericTarget::Float,
            Conversion::Integer
            | Conversion::Ceil
            | Conversion::Floor
            | Conversion::Round => NumericTarget::Integer,
        };
        budget.failure(
            kind,
            EvaluationReason::NumericConversion { target, problem },
        )
    })
}

pub(super) fn abs(input: &Value, budget: &mut EvalState) -> Result<Value, Kind> {
    match scalar(input, budget)? {
        Null => Ok(Null),
        Int(n) => n.checked_abs().map(Int).ok_or(Kind::Overflow),
        Float(n) => Ok(Float(n.abs())),
        _ => unreachable!(),
    }
}

pub(super) fn unary_float(
    input: &Value,
    budget: &mut EvalState,
    op: fn(f64) -> f64,
) -> Result<Value, Kind> {
    if input.is_null() {
        return Ok(Null);
    }
    let x = number(&scalar(input, budget)?)?;
    Ok(Float(op(x)))
}

pub(super) fn sin_deg(degrees: f64) -> f64 {
    degrees.to_radians().sin()
}

pub(super) fn pow(
    base: &Value,
    exponent: &Value,
    budget: &mut EvalState,
) -> Result<Value, Kind> {
    if base.is_null() {
        return Ok(Null);
    }
    // Validate the base first. Keep integer exponents exact for their parity.
    let base = Float(number(&scalar(base, budget)?)?);
    if exponent.is_null() {
        return Ok(Null);
    }
    base.pow(&scalar(exponent, budget)?)
}

pub(super) fn aggregate(
    input: &Value,
    mean: bool,
    budget: &mut EvalState,
) -> Result<Value, Kind> {
    let List(items) = input else {
        return Err(Kind::Type);
    };
    budget.spend(items.len())?;
    let mut count = 0usize;
    let mut integers = true;
    let mut total = 0i128;
    for item in items {
        match item {
            Null => continue,
            Int(n) => total += i128::from(*n),
            Float(_) => integers = false,
            _ => return Err(Kind::Type),
        }
        count += 1;
    }
    if count == 0 {
        return Ok(if mean { Null } else { Int(0) });
    }
    if integers {
        return integer_total(total, count, mean);
    }
    let mut sum = compensated_sum(items, 1.0)?;
    if !sum.is_finite() && count > 1 {
        // A finite subtotal can overflow before cancellation or division.
        // Scale by a power of two to preserve binary significands.
        let scale = count.next_power_of_two() as f64;
        sum = compensated_sum(items, scale)?;
        return Ok(Float(sum * if mean { scale / count as f64 } else { scale }));
    }
    Ok(Float(if mean { sum / count as f64 } else { sum }))
}

fn integer_total(total: i128, count: usize, mean: bool) -> Result<Value, Kind> {
    if mean {
        Ok(Float(total as f64 / count as f64))
    } else {
        i64::try_from(total).map(Int).map_err(|_| Kind::Overflow)
    }
}

#[derive(Clone, Copy)]
enum Number {
    Integer(i64),
    Float(f64),
}

#[derive(Clone, Copy, Default)]
struct FloatSum {
    sum: f64,
    correction: f64,
}

impl FloatSum {
    #[inline]
    fn add(&mut self, number: Number, scale: f64) {
        // Neumaier summation also retains the low bits lost by the cast.
        let raw = match number {
            Number::Integer(n) => {
                let raw = n as f64;
                self.correction += (i128::from(n) - raw as i128) as f64 / scale;
                raw
            }
            Number::Float(x) => x,
        };
        self.add_raw(raw / scale);
    }

    #[inline]
    fn add_raw(&mut self, x: f64) {
        let next = self.sum + x;
        // Compensation would subtract infinity from itself.
        if !next.is_finite() {
            self.sum = next;
            self.correction = 0.;
            return;
        }
        self.correction += if self.sum.abs() >= x.abs() {
            (self.sum - next) + x
        } else {
            (x - next) + self.sum
        };
        self.sum = next;
    }

    fn total(self) -> f64 {
        self.sum + self.correction
    }
}

const EXACT_INTEGER: u64 = 1 << f64::MANTISSA_DIGITS;

#[derive(Default)]
struct FloatSuffix {
    values: Vec<f64>,
    // Allocated from the first integer in the suffix. Applying its low bits
    // to the compensation still precedes adding the rounded value.
    residuals: Vec<Option<i16>>,
}

impl FloatSuffix {
    #[inline]
    fn push(&mut self, number: Number) {
        let (value, residual) = match number {
            Number::Float(x) => (x, None),
            Number::Integer(n) => {
                let raw = n as f64;
                // The rounding error for an i64 fits in an i16.
                let low = if n.unsigned_abs() <= EXACT_INTEGER {
                    0
                } else {
                    (i128::from(n) - raw as i128) as i16
                };
                (raw, Some(low))
            }
        };
        self.values.push(value);
        if !self.residuals.is_empty() || residual.is_some() {
            self.residuals.push(residual);
        }
    }

    #[inline]
    fn sum(&self, mut prefix: FloatSum, scale: f64) -> f64 {
        prefix.sum /= scale;
        prefix.correction /= scale;
        let (floats, mixed) = self
            .values
            .split_at(self.values.len() - self.residuals.len());
        for &value in floats {
            prefix.add_raw(value / scale);
        }
        for (&value, &residual) in mixed.iter().zip(&self.residuals) {
            if let Some(low) = residual {
                prefix.correction += f64::from(low) / scale;
            }
            prefix.add_raw(value / scale);
        }
        prefix.total()
    }
}

fn compensated_sum(items: &[Value], scale: f64) -> Result<f64, Kind> {
    let mut sum = FloatSum::default();
    for item in items {
        let number = match item {
            Int(n) => Number::Integer(*n),
            Float(x) => Number::Float(*x),
            Null => continue,
            _ => return Err(Kind::Type),
        };
        sum.add(number, scale);
    }
    Ok(sum.total())
}

/// Numeric outputs of an eager map. Buffer the suffix after the first
/// float so that it can still be summed with or without scaling.
#[derive(Default)]
pub(crate) struct MappedNumbers {
    count: usize,
    invalid: bool,
    integer: i128,
    prefix: Option<FloatSum>,
    suffix: FloatSuffix,
}

impl MappedNumbers {
    #[inline]
    pub fn push(&mut self, value: &Value) {
        if self.invalid {
            return;
        }
        let number = match value {
            Null => return,
            Int(n) => Number::Integer(*n),
            Float(x) => Number::Float(*x),
            _ => {
                self.invalid = true;
                self.suffix = FloatSuffix::default();
                return;
            }
        };
        self.count += 1;
        if !self.suffix.values.is_empty() {
            self.suffix.push(number);
            return;
        }
        match number {
            Number::Integer(n) => {
                // A prefix made of exact integers and exact partial sums has
                // zero compensation. Begin recording it if it leaves that range.
                let previous = self.integer;
                self.integer += i128::from(n);
                if let Some(prefix) = &mut self.prefix {
                    prefix.add(number, 1.0);
                } else if n.unsigned_abs() > EXACT_INTEGER
                    || (previous as i64 + n).unsigned_abs() > EXACT_INTEGER
                {
                    let mut prefix = FloatSum {
                        sum: previous as f64,
                        correction: 0.,
                    };
                    prefix.add(number, 1.0);
                    self.prefix = Some(prefix);
                }
            }
            Number::Float(_) => self.suffix.push(number),
        }
    }

    pub fn finish(self, mean: bool) -> Result<Value, Kind> {
        if self.invalid {
            return Err(Kind::Type);
        }
        let count = self.count;
        if count == 0 {
            return Ok(if mean { Null } else { Int(0) });
        }
        if self.suffix.values.is_empty() {
            return integer_total(self.integer, count, mean);
        }
        let prefix = self.prefix.unwrap_or(FloatSum {
            sum: self.integer as f64,
            correction: 0.,
        });
        // An integer-only prefix stays finite, and each nonzero addend,
        // sum and correction remains normal under the permitted scales.
        // Power-of-two scaling commutes with every rounded step in it.
        let sum = self.suffix.sum(prefix, 1.0);
        if sum.is_finite() || count == 1 {
            return Ok(Float(if mean { sum / count as f64 } else { sum }));
        }
        let scale = count.next_power_of_two() as f64;
        Ok(Float(
            self.suffix.sum(prefix, scale)
                * if mean { scale / count as f64 } else { scale },
        ))
    }
}

pub(super) fn extrema(
    values: &[Value],
    preferred: Ordering,
    budget: &mut EvalState,
) -> Result<Value, Kind> {
    let mut best = Null;
    let mut consider = |candidate: Value| -> Result<(), Kind> {
        match candidate {
            Null => return Ok(()),
            Int(_) | Float(_) | DateTime(_) => {}
            _ => return Err(Kind::Type),
        }
        let replace = if matches!(best, Null) {
            true
        } else {
            // Reject a mix of datetimes and numbers even when one is NaN.
            let order = compare(&candidate, &best)?;
            candidate.is_nan() || (!best.is_nan() && order == preferred)
        };
        if replace {
            best = candidate;
        }
        Ok(())
    };
    for item in values {
        match item {
            List(items) => {
                budget.spend(items.len())?;
                items.iter().cloned().try_for_each(&mut consider)?;
            }
            Text(_) | Bool(_) => consider(scalar(item, budget)?)?,
            item => consider(item.clone())?,
        }
    }
    Ok(best)
}

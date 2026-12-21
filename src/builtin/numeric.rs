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
        return if mean {
            Ok(Float(total as f64 / count as f64))
        } else {
            i64::try_from(total).map(Int).map_err(|_| Kind::Overflow)
        };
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

fn compensated_sum(items: &[Value], scale: f64) -> Result<f64, Kind> {
    // Neumaier summation also retains the low bits lost by the i64 to f64 cast.
    let mut sum = 0.0_f64;
    let mut correction = 0.0;
    for item in items {
        if item.is_null() {
            continue;
        }
        let raw = number(item)?;
        let x = raw / scale;
        if let Int(n) = item {
            correction += (i128::from(*n) - raw as i128) as f64 / scale;
        }
        let next = sum + x;
        // Compensation would subtract infinity from itself.
        if !next.is_finite() {
            sum = next;
            correction = 0.;
            continue;
        }
        correction += if sum.abs() >= x.abs() {
            (sum - next) + x
        } else {
            (x - next) + sum
        };
        sum = next;
    }
    Ok(sum + correction)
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

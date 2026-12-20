//! Numeric conversions, scalar math, aggregation and range generation.
use crate::{
    EvaluationReason, Kind, LimitReason, NumericTarget, Value,
    Value::*,
    diagnostic::EvalState,
    value::{self, Conversion, compare, number, scalar},
};
use std::cmp::Ordering;

pub(super) fn convert(
    conversion: Conversion,
    input: &Value,
    budget: &mut EvalState,
) -> Result<Value, Kind> {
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

pub(super) fn abs(input: &Value) -> Result<Value, Kind> {
    match scalar(input)? {
        Null => Ok(Null),
        Int(n) => n.checked_abs().map(Int).ok_or(Kind::Overflow),
        Float(n) => Ok(Float(n.abs())),
        _ => unreachable!(),
    }
}

pub(super) fn unary_float(input: &Value, op: fn(f64) -> f64) -> Result<Value, Kind> {
    if input.is_null() {
        return Ok(Null);
    }
    let x = number(&scalar(input)?)?;
    Ok(Float(op(x)))
}

pub(super) fn sin_deg(degrees: f64) -> f64 {
    degrees.to_radians().sin()
}

pub(super) fn pow(base: &Value, exponent: &Value) -> Result<Value, Kind> {
    if base.is_null() {
        return Ok(Null);
    }
    // Validate the base first. Keep integer exponents exact for their parity.
    let base = Float(number(&scalar(base)?)?);
    if exponent.is_null() {
        return Ok(Null);
    }
    base.pow(&scalar(exponent)?)
}

pub(super) fn aggregate(mut args: Vec<Value>, mean: bool) -> Result<Value, Kind> {
    let Some(List(mut items)) = args.pop() else {
        return Err(Kind::Type);
    };
    items.retain(|v| !v.is_null());
    if items.is_empty() {
        return Ok(if mean { Null } else { Int(0) });
    }
    if items.iter().all(|x| matches!(x, Int(_))) {
        let sum: i128 = items
            .iter()
            .map(|x| match x {
                Int(n) => i128::from(*n),
                _ => unreachable!(),
            })
            .sum();
        return if mean {
            Ok(Float(sum as f64 / items.len() as f64))
        } else {
            i64::try_from(sum).map(Int).map_err(|_| Kind::Overflow)
        };
    }
    let mut sum = compensated_sum(&items, 1.0)?;
    let count = items.len() as f64;
    if !sum.is_finite() && items.len() > 1 {
        // A finite subtotal can overflow before cancellation or division.
        // Scale by a power of two to preserve binary significands.
        let scale = items.len().next_power_of_two() as f64;
        sum = compensated_sum(&items, scale)?;
        return Ok(Float(sum * if mean { scale / count } else { scale }));
    }
    Ok(Float(if mean { sum / count } else { sum }))
}

fn compensated_sum(items: &[Value], scale: f64) -> Result<f64, Kind> {
    // Neumaier summation also retains the low bits lost by the i64 to f64 cast.
    let mut sum = 0.0_f64;
    let mut correction = 0.0;
    for item in items {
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

pub(super) fn extrema(values: Vec<Value>, preferred: Ordering) -> Result<Value, Kind> {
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
            List(items) => items.into_iter().try_for_each(&mut consider)?,
            Bool(_) | Text(_) => consider(scalar(&item)?)?,
            item => consider(item)?,
        }
    }
    Ok(best)
}

fn float_range(
    start: f64,
    end: f64,
    step: f64,
    budget: &mut EvalState,
) -> Result<Value, Kind> {
    if !start.is_finite() || !end.is_finite() || !step.is_finite() || step == 0. {
        return Err(Kind::Domain);
    }
    if start == end || (step > 0.) != (start < end) {
        return Ok(List(Vec::new()));
    }
    if start + step == start {
        return Err(Kind::Domain);
    }
    let distance = end - start;
    let steps = if distance.is_finite() {
        distance / step
    } else {
        end / step - start / step
    };
    // A decimal step may put the exclusive endpoint just beyond an integer.
    let nearest = steps.round();
    let count =
        if nearest >= 1. && (steps - nearest).abs() <= 4. * f64::EPSILON * nearest {
            nearest
        } else {
            steps.ceil().max(1.)
        };
    if !count.is_finite() || count > budget.remaining as f64 {
        return Err(budget.limit(LimitReason::Work));
    }
    let mut out = Vec::with_capacity(count as usize);
    let mut last = start;
    for i in 0..count as usize {
        let x = step.mul_add(i as f64, start);
        if (step > 0. && x >= end) || (step < 0. && x <= end) {
            break;
        }
        if i > 0 && x == last {
            return Err(Kind::Domain);
        }
        out.push(Float(x));
        last = x;
    }
    budget.spend(out.len())?;
    Ok(List(out))
}

pub(super) fn range(args: &[Value], budget: &mut EvalState) -> Result<Value, Kind> {
    let (start, end, step) = match args {
        [end] => (&Int(0), end, &Int(1)),
        [start, end] => (start, end, &Int(1)),
        [start, end, step] => (start, end, step),
        _ => return Err(Kind::Type),
    };
    let (&Int(start), &Int(end), &Int(step)) = (start, end, step) else {
        return float_range(number(start)?, number(end)?, number(step)?, budget);
    };
    if step == 0 {
        return Err(Kind::Domain);
    }
    if (step > 0) != (start < end) {
        return Ok(List(Vec::new()));
    }
    let count = usize::try_from(start.abs_diff(end).div_ceil(step.unsigned_abs()))
        .map_err(|_| budget.limit(LimitReason::Work))?;
    budget.spend(count)?;
    Ok(List(
        std::iter::successors(Some(start), |n| n.checked_add(step))
            .take(count)
            .map(Int)
            .collect(),
    ))
}

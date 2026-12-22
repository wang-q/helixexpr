//! Validate and charge the complete range before any consumer visits it.
use super::Builtin;
use crate::{
    Kind, LimitReason, SharedList, Value, Value::*, diagnostic::EvalState, value::number,
};

pub(crate) enum Series {
    List(SharedList),
    Integers { start: i64, step: i64, count: usize },
}

// The offset may exceed i64. The sum lies inside the endpoints.
#[inline]
fn integer_at(start: i64, step: i64, index: usize) -> Value {
    Int((i128::from(start) + i128::from(step) * index as i128) as i64)
}

impl Series {
    pub fn range(args: &[Value], budget: &mut EvalState) -> Result<Self, Kind> {
        let (start, end, step) = match args {
            [end] => (&Int(0), end, &Int(1)),
            [start, end] => (start, end, &Int(1)),
            [start, end, step] => (start, end, step),
            _ => return Err(Kind::Type),
        };
        let (&Int(start), &Int(end), &Int(step)) = (start, end, step) else {
            // A float can stall after several successful steps. Even a
            // short-circuiting caller must see that error before its first item.
            return float_range(number(start)?, number(end)?, number(step)?, budget)
                .map(Self::List);
        };
        if step == 0 {
            return Err(Kind::Domain);
        }
        let count = if (step > 0) == (start < end) {
            usize::try_from(start.abs_diff(end).div_ceil(step.unsigned_abs()))
                .map_err(|_| budget.limit(LimitReason::Work))?
        } else {
            0
        };
        budget.spend(count)?;
        Ok(Self::Integers { start, step, count })
    }

    pub fn len(&self) -> usize {
        match self {
            Self::List(items) => items.len(),
            Self::Integers { count, .. } => *count,
        }
    }

    #[inline]
    pub fn item(&self, index: usize) -> Value {
        debug_assert!(index < self.len());
        match self {
            Self::List(items) => items[index].clone(),
            Self::Integers { start, step, .. } => integer_at(*start, *step, index),
        }
    }

    pub(super) fn materialize(self) -> Value {
        match self {
            Self::List(items) => List(items),
            Self::Integers { start, step, count } => {
                List((0..count).map(|i| integer_at(start, step, i)).collect())
            }
        }
    }
}

pub(crate) enum RangeQuery {
    Length,
    Empty,
    First,
    Last,
}

impl RangeQuery {
    pub fn for_builtin(op: Builtin) -> Option<Self> {
        match op {
            Builtin::Len | Builtin::Count => Some(Self::Length),
            Builtin::IsEmpty => Some(Self::Empty),
            Builtin::First => Some(Self::First),
            Builtin::Last => Some(Self::Last),
            _ => None,
        }
    }

    pub fn apply(&self, items: Series) -> Value {
        match self {
            Self::Length => Int(items.len() as i64),
            Self::Empty => Bool(items.len() == 0),
            Self::First | Self::Last if items.len() == 0 => Null,
            Self::First => items.item(0),
            Self::Last => items.item(items.len() - 1),
        }
    }
}

fn float_range(
    start: f64,
    end: f64,
    step: f64,
    budget: &mut EvalState,
) -> Result<SharedList, Kind> {
    if !start.is_finite() || !end.is_finite() || !step.is_finite() || step == 0. {
        return Err(Kind::Domain);
    }
    if start == end || (step > 0.) != (start < end) {
        return Ok(Vec::new().into());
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
    Ok(out.into())
}

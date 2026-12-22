//! Validate and charge a complete series before generating individual items.
use super::{
    ListQuery,
    sequences::{optional_list, positive_size},
};
use crate::{
    Kind, LimitReason, SharedList, Value,
    Value::*,
    diagnostic::{EvalState, MAX_DEPTH},
    value::number,
};

pub(crate) enum Series {
    List(SharedList),
    Integers {
        start: i64,
        step: i64,
        count: usize,
    },
    Windows {
        items: SharedList,
        width: usize,
        step: usize,
        count: usize,
    },
    Zip {
        columns: Vec<SharedList>,
        count: usize,
    },
}

// The offset may exceed i64. The sum lies inside the endpoints.
#[inline]
pub(crate) fn integer_at(start: i64, step: i64, index: usize) -> Value {
    Int((i128::from(start) + i128::from(step) * index as i128) as i64)
}

impl Series {
    pub(super) fn range(args: &[Value], budget: &mut EvalState) -> Result<Self, Kind> {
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

    pub(super) fn window(
        args: &[Value],
        budget: &mut EvalState,
    ) -> Result<Option<Self>, Kind> {
        let items = optional_list(&args[0])?;
        let width = positive_size(&args[1])?;
        let step = args.get(2).map_or(Ok(1), positive_size)?;
        let Some(items) = items else { return Ok(None) };
        let windows = items.windows(width).step_by(step);
        let count = windows.len();
        // Charge overlapping positions even for queries and short circuits.
        budget.spend(count.saturating_mul(width.saturating_add(1)))?;
        // Only selected items gain a level. The deepest item might be in a
        // gap or the incomplete tail, outside every returned window.
        if args[0].info().depth >= MAX_DEPTH
            && windows
                .flatten()
                .any(|item| item.info().depth >= MAX_DEPTH - 1)
        {
            return Err(budget.limit(LimitReason::Depth));
        }
        Ok(Some(Self::Windows {
            items: items.clone(),
            width,
            step,
            count,
        }))
    }

    pub(super) fn zip(args: &[Value], budget: &mut EvalState) -> Result<Self, Kind> {
        let mut columns = Vec::with_capacity(args.len());
        let mut count = usize::MAX;
        for arg in args {
            // A null column is empty, but later columns must still be valid.
            if let Some(items) = optional_list(arg)? {
                count = count.min(items.len());
                columns.push(items.clone());
            } else {
                count = 0;
            }
        }
        if count == 0 {
            return Ok(Self::List([].into()));
        }
        budget.spend(count.saturating_mul(columns.len() + 1))?;
        // Only the common prefix is nested inside a row and the output list.
        for (arg, items) in args.iter().zip(&columns) {
            if arg.info().depth >= MAX_DEPTH
                && items[..count]
                    .iter()
                    .any(|item| item.info().depth >= MAX_DEPTH - 1)
            {
                return Err(budget.limit(LimitReason::Depth));
            }
        }
        Ok(Self::Zip { columns, count })
    }

    pub fn len(&self) -> usize {
        match self {
            Self::List(items) => items.len(),
            Self::Integers { count, .. }
            | Self::Windows { count, .. }
            | Self::Zip { count, .. } => *count,
        }
    }

    #[inline]
    pub fn item(&self, index: usize) -> Value {
        debug_assert!(index < self.len());
        match self {
            Self::List(items) => items[index].clone(),
            Self::Integers { start, step, .. } => integer_at(*start, *step, index),
            Self::Windows {
                items, width, step, ..
            } => {
                let start = index * step;
                List(items[start..start + width].to_vec().into())
            }
            Self::Zip { columns, .. } => {
                List(columns.iter().map(|items| items[index].clone()).collect())
            }
        }
    }

    pub(super) fn materialize(self) -> Value {
        match self {
            Self::List(items) => List(items),
            Self::Integers { start, step, count } => {
                List((0..count).map(|i| integer_at(start, step, i)).collect())
            }
            Self::Windows { count, .. } | Self::Zip { count, .. } => {
                List((0..count).map(|i| self.item(i)).collect())
            }
        }
    }
}

impl ListQuery {
    pub fn series(&self, items: Series) -> Value {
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

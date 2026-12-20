//! Text operations, Unicode scalar positions and output byte accounting.
use crate::{
    Kind, LimitReason, Value,
    Value::{Bool, Int, List, Null, Text},
    diagnostic::EvalState,
    value::{exact_index, output_text, scalar_text},
};

pub(super) fn map_scalar(
    input: &Value,
    op: fn(&str) -> String,
    budget: &mut EvalState,
) -> Result<Value, Kind> {
    if input.is_null() {
        return Ok(Null);
    }
    let out = op(&scalar_text(input)?);
    budget.spend(out.len())?;
    Ok(Text(out))
}

pub(super) fn trim(s: &str) -> String {
    s.trim().to_owned()
}

pub(super) fn char_len(input: &Value) -> Result<Value, Kind> {
    let Text(s) = input else {
        return Err(Kind::Type);
    };
    Ok(Int(s.chars().count() as i64))
}

pub(super) fn wordcount(input: &Value) -> Result<Value, Kind> {
    let Text(s) = input else {
        return Err(Kind::Type);
    };
    Ok(Int(s.split_whitespace().count() as i64))
}

pub(super) fn split(args: &[Value], budget: &mut EvalState) -> Result<Value, Kind> {
    let [Text(s), Text(sep)] = args else {
        return Err(Kind::Type);
    };
    let mut parts = Vec::new();
    for part in s.split(sep) {
        if sep.is_empty() && part.is_empty() {
            continue;
        }
        budget.spend(part.len() + 1)?;
        parts.push(Text(part.to_owned()));
    }
    Ok(List(parts))
}

pub(super) fn join(args: &[Value], budget: &mut EvalState) -> Result<Value, Kind> {
    let [input, Text(sep)] = args else {
        return Err(Kind::Type);
    };
    if input.is_null() {
        return Ok(Null);
    }
    let List(items) = input else {
        return Err(Kind::Type);
    };
    let mut out = String::new();
    for (i, item) in items.iter().enumerate() {
        let part = output_text(item)?;
        let prefix = if i == 0 { "" } else { sep.as_str() };
        budget.spend(prefix.len() + part.len())?;
        out.push_str(prefix);
        out.push_str(&part);
    }
    Ok(Text(out))
}

pub(super) fn has_affix(args: &[Value], prefix: bool) -> Result<Value, Kind> {
    let [Text(s), Text(part)] = args else {
        return Err(Kind::Type);
    };
    Ok(Bool(if prefix {
        s.starts_with(part)
    } else {
        s.ends_with(part)
    }))
}

pub(super) fn substr(args: &[Value]) -> Result<Value, Kind> {
    let [Text(s), start, rest @ ..] = args else {
        return Err(Kind::Type);
    };
    let start = exact_index(start)?;
    let len = rest.first().map(exact_index).transpose()?;
    // Resolve both endpoints before clipping a partially overlapping span.
    let size = if start < 0 || len.is_some_and(|n| n < 0) {
        s.chars().count() as i64
    } else {
        i64::MAX
    };
    let start = if start < 0 { size + start } else { start };
    let end = match len {
        None => size,
        Some(n) if n < 0 => size + n,
        Some(n) => start.saturating_add(n),
    };
    let offset = start.max(0);
    let count = end.saturating_sub(offset).max(0);
    Ok(Text(
        s.chars()
            .skip(usize::try_from(offset).unwrap_or(usize::MAX))
            .take(usize::try_from(count).unwrap_or(usize::MAX))
            .collect(),
    ))
}

pub(super) fn truncate(args: &[Value]) -> Result<Value, Kind> {
    let [Text(s), len, rest @ ..] = args else {
        return Err(Kind::Type);
    };
    let len = exact_index(len)?;
    let suffix = match rest {
        [] => "...",
        [Text(s)] => s.as_str(),
        _ => return Err(Kind::Type),
    };
    if len < 0 {
        return Err(Kind::Bounds);
    }
    let len = usize::try_from(len).unwrap_or(usize::MAX);
    if s.chars().count() <= len {
        return Ok(Text(s.clone()));
    }
    let mut out: String = s
        .chars()
        .take(len.saturating_sub(suffix.chars().count()))
        .collect();
    out.push_str(suffix);
    Ok(Text(out))
}

pub(super) fn replace(args: &[Value], budget: &mut EvalState) -> Result<Value, Kind> {
    let [Text(s), Text(from), Text(to)] = args else {
        return Err(Kind::Type);
    };
    // Bound the expanded result before allocating, including empty patterns.
    let n = s.matches(from).count();
    let size = (s.len() - n * from.len())
        .checked_add(
            n.checked_mul(to.len())
                .ok_or_else(|| budget.limit(LimitReason::Work))?,
        )
        .ok_or_else(|| budget.limit(LimitReason::Work))?;
    budget.spend(size)?;
    Ok(Text(s.replace(from, to)))
}

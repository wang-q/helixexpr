//! Text operations, Unicode scalar positions and output byte accounting.
use super::ListQuery;
use crate::{
    Kind, LimitReason, SharedText, Value,
    Value::{Bool, Int, List, Null, Text},
    diagnostic::EvalState,
    value::{exact_index, output_text},
};
use std::cmp::Ordering;

pub(super) fn map_text(
    input: &Value,
    op: fn(&str) -> String,
    budget: &mut EvalState,
) -> Result<Value, Kind> {
    let Text(text) = input else {
        return Err(Kind::Type);
    };
    budget.spend(text.len())?;
    budget.output(op(text.as_str()))
}

pub(super) fn trim(s: &str) -> String {
    s.trim().to_owned()
}

pub(super) fn require(input: &Value) -> Result<&SharedText, Kind> {
    let Text(s) = input else {
        return Err(Kind::Type);
    };
    Ok(s)
}

pub(super) fn compare(args: &[Value], budget: &mut EvalState) -> Result<Ordering, Kind> {
    let [Text(a), Text(b)] = args else {
        return Err(Kind::Type);
    };
    budget.spend(a.len().min(b.len()))?;
    Ok(a.cmp(b))
}

pub(super) fn extrema(
    args: &[Value],
    preferred: Ordering,
    budget: &mut EvalState,
) -> Result<Value, Kind> {
    let take_second = compare(args, budget)?.reverse() == preferred;
    Ok(args[usize::from(take_second)].clone())
}

pub(super) fn reverse(input: &Value, budget: &mut EvalState) -> Result<Value, Kind> {
    let Text(s) = input else {
        return Err(Kind::Type);
    };
    // Charge the scan and the equal-sized output before allocating.
    budget.spend(s.len())?;
    budget.spend(s.len())?;
    let mut reversed = String::with_capacity(s.len());
    reversed.extend(s.chars().rev());
    Ok(Text(reversed.into()))
}

pub(super) fn concat(args: &[Value], budget: &mut EvalState) -> Result<Value, Kind> {
    let mut out = String::new();
    for arg in args {
        let Text(s) = arg else {
            return Err(Kind::Type);
        };
        budget.append_text(&mut out, s.as_str())?;
    }
    Ok(Text(out.into()))
}

pub(super) fn contains(args: &[Value], budget: &mut EvalState) -> Result<Value, Kind> {
    let [Text(s), Text(part)] = args else {
        return Err(Kind::Type);
    };
    budget.spend(s.len() + part.len())?;
    Ok(Bool(s.as_str().contains(part.as_str())))
}

pub(super) fn wordcount(input: &Value, budget: &mut EvalState) -> Result<Value, Kind> {
    let Text(s) = input else {
        return Err(Kind::Type);
    };
    budget.spend(s.len())?;
    Ok(Int(s.split_whitespace().count() as i64))
}

fn split_input<'a>(
    args: &'a [Value],
    budget: &mut EvalState,
) -> Result<(&'a SharedText, &'a str), Kind> {
    let [Text(s), Text(sep)] = args else {
        return Err(Kind::Type);
    };
    budget.spend(s.len() + sep.len())?;
    Ok((s, sep))
}

// Both paths charge every field in forward order, even for first and last.
fn visit_parts<'a>(
    s: &'a str,
    sep: &str,
    budget: &mut EvalState,
    mut visit: impl FnMut(&'a str),
) -> Result<(), Kind> {
    for part in s.split(sep) {
        if sep.is_empty() && part.is_empty() {
            continue;
        }
        budget.spend(part.len() + 1)?;
        visit(part);
    }
    Ok(())
}

pub(super) fn split(args: &[Value], budget: &mut EvalState) -> Result<Value, Kind> {
    let (s, sep) = split_input(args, budget)?;
    // Keep the first allocation small even when the separator never occurs.
    let mut parts = Vec::with_capacity((s.len() + 1).min(8));
    visit_parts(s, sep, budget, |part| parts.push(Text(part.into())))?;
    Ok(List(parts.into()))
}

impl ListQuery {
    pub fn split(&self, args: &[Value], budget: &mut EvalState) -> Result<Value, Kind> {
        let (s, sep) = split_input(args, budget)?;
        // Each scalar accounts for its bytes and one list slot. Fall back
        // to individual charges if the full result might exceed the budget.
        let scalar_cost = s.len() + s.char_len();
        if sep.is_empty() && scalar_cost <= budget.remaining {
            budget.spend(scalar_cost)?;
            return Ok(match self {
                Self::Length => Int(s.char_len() as i64),
                Self::Empty => Bool(s.is_empty()),
                Self::First => s
                    .chars()
                    .next()
                    .map_or(Null, |c| Text(c.to_string().into())),
                Self::Last => s
                    .chars()
                    .next_back()
                    .map_or(Null, |c| Text(c.to_string().into())),
            });
        }
        let mut count = 0;
        let mut selected = None;
        visit_parts(s, sep, budget, |part| {
            if matches!(self, Self::Last) || (count == 0 && matches!(self, Self::First))
            {
                selected = Some(part);
            }
            count += 1;
        })?;
        Ok(match self {
            Self::Length => Int(count),
            Self::Empty => Bool(count == 0),
            Self::First | Self::Last => selected.map_or(Null, |part| Text(part.into())),
        })
    }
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
    budget.spend(items.len())?;
    let mut out = String::new();
    for (i, item) in items.iter().enumerate() {
        let part = output_text(item)?;
        let prefix = if i == 0 { "" } else { sep.as_str() };
        budget.spend(prefix.len() + part.len())?;
        out.push_str(prefix);
        out.push_str(&part);
    }
    Ok(Text(out.into()))
}

pub(super) fn has_affix(
    args: &[Value],
    prefix: bool,
    budget: &mut EvalState,
) -> Result<Value, Kind> {
    let [Text(s), Text(part)] = args else {
        return Err(Kind::Type);
    };
    budget.spend(s.len().min(part.len()))?;
    Ok(Bool(if prefix {
        s.starts_with(part.as_str())
    } else {
        s.ends_with(part.as_str())
    }))
}

pub(super) fn substr(
    input: &Value,
    start: &Value,
    length: Option<&Value>,
    budget: &mut EvalState,
) -> Result<Value, Kind> {
    let Text(s) = input else {
        return Err(Kind::Type);
    };
    let start = exact_index(start)?;
    let len = length.map(exact_index).transpose()?;
    // Resolve both endpoints before clipping a partially overlapping span.
    let size = s.char_len() as i64;
    let start = if start < 0 { size + start } else { start };
    let end = match len {
        None => size,
        Some(n) if n < 0 => size + n,
        Some(n) => start.saturating_add(n),
    };
    let start = start.clamp(0, size);
    let end = end.clamp(start, size);
    budget.spend(s.len())?;
    let part = scalar_slice(s, start as usize, end as usize);
    budget.spend(part.len())?;
    Ok(Text(if part.len() == s.len() {
        s.clone()
    } else {
        part.into()
    }))
}

// Both scalar indices have already been clipped. Keep the original UTF-8
// and locate the end from the nearer side of the remaining text.
fn scalar_slice(s: &SharedText, start: usize, end: usize) -> &str {
    if start == end {
        return "";
    }
    if s.len() == s.char_len() {
        return &s[start..end];
    }
    let mut chars = s.chars();
    if start > 0 {
        chars.nth(start - 1);
    }
    let suffix = s.char_len() - end;
    if suffix < end - start {
        if suffix > 0 {
            chars.nth_back(suffix - 1);
        }
        chars.as_str()
    } else {
        let rest = chars.as_str();
        chars.nth(end - start - 1);
        &rest[..rest.len() - chars.as_str().len()]
    }
}

// Both scalar counts have been checked. Return the first `count` scalars.
fn scalar_prefix(raw: &str, count: usize) -> &str {
    if count == 0 {
        return "";
    }
    raw.char_indices()
        .nth(count)
        .map_or(raw, |(end, _)| &raw[..end])
}

pub(super) fn truncate(args: &[Value], budget: &mut EvalState) -> Result<Value, Kind> {
    let [Text(s), len, rest @ ..] = args else {
        return Err(Kind::Type);
    };
    let len = exact_index(len)?;
    let (suffix, suffix_len) = match rest {
        [] => ("...", 3),
        [Text(s)] => (s.as_str(), s.char_len()),
        _ => return Err(Kind::Type),
    };
    if len < 0 {
        return Err(Kind::Bounds);
    }
    let len = usize::try_from(len).unwrap_or(usize::MAX);
    if s.char_len() <= len {
        return Ok(Text(s.clone()));
    }
    budget.spend(s.len())?;
    let kept = suffix_len.min(len);
    let kept_suffix = scalar_prefix(suffix, kept);
    let prefix = scalar_slice(s, 0, len - kept);
    budget.spend(prefix.len())?;
    budget.spend(kept_suffix.len())?;
    let mut out = String::with_capacity(prefix.len() + kept_suffix.len());
    out.push_str(prefix);
    out.push_str(kept_suffix);
    Ok(Text(out.into()))
}

pub(super) fn replace(args: &[Value], budget: &mut EvalState) -> Result<Value, Kind> {
    let [Text(s), Text(from), Text(to)] = args else {
        return Err(Kind::Type);
    };
    // Bound the expanded result before allocating, including empty patterns.
    budget.spend(s.len() + from.len())?;
    let n = s.matches(from.as_str()).count();
    let size = (s.len() - n * from.len())
        .checked_add(
            n.checked_mul(to.len())
                .ok_or_else(|| budget.limit(LimitReason::Work))?,
        )
        .ok_or_else(|| budget.limit(LimitReason::Work))?;
    budget.spend(size)?;
    Ok(Text(s.replace(from.as_str(), to).into()))
}

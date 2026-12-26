//! Array operations and the rules shared by arrays and text.
use crate::{
    Kind, SharedList, Value,
    Value::*,
    diagnostic::{EvalState, LIMIT},
    value::{compare_int_float, exact_index, output_text, scalar_text},
};

use std::sync::{
    OnceLock,
    atomic::{AtomicUsize, Ordering},
};

pub(super) fn is_empty(input: &Value) -> Result<Value, Kind> {
    match input {
        List(items) => Ok(Bool(items.is_empty())),
        Text(s) => Ok(Bool(s.is_empty())),
        Null => Ok(Bool(true)),
        Int(_) | Float(_) | Bool(_) | DateTime(_) => Ok(Bool(false)),
        Lambda(_) => Err(Kind::Type),
    }
}

pub(super) fn length(input: &Value, list_only: bool) -> Result<Value, Kind> {
    let len = match input {
        List(items) => items.len(),
        Text(s) if !list_only => s.char_len(),
        _ if list_only => return Err(Kind::Type),
        Null => 0,
        v => scalar_text(v)?.chars().count(),
    };
    Ok(Int(len as i64))
}

// Validate the receiver first. A missing array still requires valid indices.
pub(super) fn optional_list(input: &Value) -> Result<Option<&SharedList>, Kind> {
    match input {
        List(items) => Ok(Some(items)),
        Null => Ok(None),
        _ => Err(Kind::Type),
    }
}

pub(super) fn endpoint(
    input: &Value,
    first: bool,
    budget: &mut EvalState,
) -> Result<Value, Kind> {
    if let Text(s) = input {
        let mut chars = s.chars();
        let endpoint = if first {
            chars.next()
        } else {
            chars.next_back()
        };
        let Some(ch) = endpoint else { return Ok(Null) };
        budget.spend(ch.len_utf8())?;
        return budget.output(ch.to_string());
    }
    let Some(items) = optional_list(input)? else {
        return Ok(Null);
    };
    let item = if first { items.first() } else { items.last() };
    Ok(item.cloned().unwrap_or(Null))
}

fn relative_index(index: i64, size: usize) -> i64 {
    if index < 0 {
        size as i64 + index
    } else {
        index
    }
}

fn clamped_index(index: i64, size: usize) -> usize {
    relative_index(index, size).clamp(0, size as i64) as usize
}

fn element_index(index: i64, size: usize) -> Result<usize, Kind> {
    let i = relative_index(index, size);
    if i < 0 || i >= size as i64 {
        return Err(Kind::Bounds);
    }
    Ok(i as usize)
}

pub(super) fn item(input: &Value, index: &Value, strict: bool) -> Result<Value, Kind> {
    let items = optional_list(input)?;
    if strict && items.is_none() {
        return Err(Kind::Type);
    }
    let index = exact_index(index)?;
    let Some(items) = items else { return Ok(Null) };
    let item = match element_index(index, items.len()) {
        Ok(i) => &items[i],
        Err(Kind::Bounds) if !strict => return Ok(Null),
        Err(kind) => return Err(kind),
    };
    Ok(item.clone())
}

pub(super) fn replace_nth(
    args: &[Value],
    budget: &mut EvalState,
) -> Result<Value, Kind> {
    let items = optional_list(&args[0])?;
    let index = exact_index(&args[1])?;
    let Some(items) = items else { return Ok(Null) };
    let i = element_index(index, items.len())?;
    budget.spend(items.len())?;
    let mut out = items.to_vec();
    out[i] = args[2].clone();
    Ok(List(out.into()))
}

pub(super) fn positive_size(size: &Value) -> Result<usize, Kind> {
    let size = exact_index(size)?;
    if size < 1 {
        return Err(Kind::Domain);
    }
    // Even on 32-bit targets, a larger size still exceeds every possible list.
    Ok(usize::try_from(size).unwrap_or(usize::MAX))
}

pub(super) fn grouped(
    input: &Value,
    size: &Value,
    budget: &mut EvalState,
) -> Result<Value, Kind> {
    let items = optional_list(input)?;
    let size = positive_size(size)?;
    let Some(items) = items else { return Ok(Null) };
    let chunks = items.chunks(size);
    budget.spend(items.len() + chunks.len())?;
    Ok(List(chunks.map(|c| List(c.to_vec().into())).collect()))
}

pub(super) fn slice(args: &[Value], budget: &mut EvalState) -> Result<Value, Kind> {
    let items = optional_list(&args[0])?;
    let start = exact_index(&args[1])?;
    let end = args.get(2).map(exact_index).transpose()?;
    let Some(items) = items else { return Ok(Null) };
    let start = clamped_index(start, items.len());
    let end = end.map_or(items.len(), |i| clamped_index(i, items.len()));
    copy_slice(&items[start..end.max(start)], budget)
}

fn copy_slice(items: &[Value], budget: &mut EvalState) -> Result<Value, Kind> {
    budget.spend(items.len())?;
    Ok(List(items.to_vec().into()))
}

pub(super) fn cut(
    input: &Value,
    index: &Value,
    take: bool,
    budget: &mut EvalState,
) -> Result<Value, Kind> {
    let split = |size| exact_index(index).map(|i| clamped_index(i, size));
    match input {
        Null => exact_index(index).map(|_| Null),
        List(items) => {
            let (prefix, suffix) = items.split_at(split(items.len())?);
            copy_slice(if take { prefix } else { suffix }, budget)
        }
        v => {
            let s = scalar_text(v)?;
            let size = if let Text(t) = v {
                t.char_len()
            } else {
                s.chars().count()
            };
            let position = split(size)?;
            budget.spend(s.len())?;
            let byte = s.char_indices().nth(position).map_or(s.len(), |(i, _)| i);
            let (prefix, suffix) = s.split_at(byte);
            let part = if take { prefix } else { suffix };
            budget.spend(part.len())?;
            Ok(Text(part.into()))
        }
    }
}

// Deduplication and counting compare integer and float keys exactly.
#[derive(Eq, PartialEq, Ord, PartialOrd)]
enum Key<'a> {
    Integer(i64),
    FloatBits(u64),
    NaN,
    Boolean(bool),
    DateTime(chrono::DateTime<chrono::Utc>),
    String(&'a str),
    Array(Vec<Key<'a>>),
    Null,
}

// Collection keys group all NaN signs and payloads, including nested values.
fn key(v: &Value) -> Key<'_> {
    match v {
        Float(f) if f.is_nan() => Key::NaN,
        Int(n) => Key::Integer(*n),
        Float(f) if compare_int_float(*f as i64, *f).is_eq() => Key::Integer(*f as i64),
        Float(f) => Key::FloatBits(f.to_bits()),
        DateTime(dt) => Key::DateTime(*dt),
        Bool(b) => Key::Boolean(*b),
        Text(s) => Key::String(s),
        List(xs) => Key::Array(xs.iter().map(key).collect()),
        Null => Key::Null,
        Lambda(_) => unreachable!("function keys rejected before comparison"),
    }
}

fn checked_keys<'a>(
    input: &'a Value,
    budget: &mut EvalState,
) -> Result<Option<&'a SharedList>, Kind> {
    let items = optional_list(input)?;
    if items.is_some() {
        budget.charge(input)?;
        input.check_key()?;
    }
    Ok(items)
}

pub(super) fn unique(input: &Value, budget: &mut EvalState) -> Result<Value, Kind> {
    let Some(items) = checked_keys(input, budget)? else {
        return Ok(Null);
    };
    let mut seen = std::collections::BTreeSet::new();
    let mut out = Vec::new();
    for item in items {
        if seen.insert(key(item)) {
            budget.spend(1)?;
            out.push(item.clone());
        }
    }
    Ok(List(out.into()))
}

pub(super) fn frequency(input: &Value, budget: &mut EvalState) -> Result<Value, Kind> {
    let Some(items) = checked_keys(input, budget)? else {
        return Ok(Null);
    };
    let mut counts = std::collections::BTreeMap::new();
    for item in items {
        // Remember the first representative and its position for each key.
        let next = counts.len();
        let (_, _, count) = counts.entry(key(item)).or_insert((next, item, 0));
        if *count == 0 {
            budget.spend(3)?;
        }
        *count += 1;
    }
    let mut out = vec![Null; counts.len()];
    for (index, value, count) in counts.into_values() {
        out[index] = List([value.clone(), Int(count)].into());
    }
    Ok(List(out.into()))
}

// This index belongs to one immutable, source-ordered literal list.
// Store offsets so indexing does not copy values or change their order.
#[derive(Default)]
pub(crate) struct MemberIndex {
    excess_scans: AtomicUsize,
    offsets: OnceLock<Box<[usize]>>,
}

impl MemberIndex {
    #[cfg(test)]
    pub fn is_ready(&self) -> bool {
        self.offsets.get().is_some()
    }

    fn record(&self, items: &[Value], scanned: usize) {
        const MIN_ITEMS: usize = 32;
        let n = items.len();
        if n < MIN_ITEMS {
            return;
        }
        // Compare excess linear work to an estimated n log n sort. A hit
        // within the cost of a binary search never advances the counter.
        let levels = n.ilog2() as usize + 1;
        if scanned <= levels {
            return;
        }
        // Only OnceLock publishes the index. The counter is a heuristic.
        let previous = self
            .excess_scans
            .fetch_add(scanned - levels, Ordering::Relaxed);
        if previous >= n * levels {
            self.offsets.get_or_init(|| {
                let mut offsets: Vec<_> = (0..n).collect();
                offsets.sort_unstable_by(|&a, &b| items[a].key_order(&items[b]));
                offsets.into_boxed_slice()
            });
        }
    }
}

pub(crate) fn contains(
    input: &Value,
    target: &Value,
    budget: &mut EvalState,
    index: Option<&MemberIndex>,
) -> Result<Value, Kind> {
    let List(items) = input else {
        let text = scalar_text(input)?;
        let part = scalar_text(target)?;
        budget.spend(text.len() + part.len())?;
        return Ok(Bool(text.contains(part.as_ref())));
    };
    // A match must not hide a function in a later item.
    budget.charge(input)?;
    input.check_key()?;
    budget.charge(target)?;
    target.check_key()?;
    if let Some(offsets) = index.and_then(|cache| cache.offsets.get()) {
        return Ok(Bool(
            offsets
                .binary_search_by(|&i| items[i].key_order(target))
                .is_ok(),
        ));
    }
    // A text key can only equal another text. Comparing bytes avoids a
    // full ordering comparison and can reject unequal lengths immediately.
    let found = match target {
        Text(text) => items
            .iter()
            .position(|v| matches!(v, Text(s) if s.as_str() == text.as_str())),
        _ => items.iter().position(|item| item.key_order(target).is_eq()),
    };
    if let Some(index) = index {
        index.record(items, found.map_or(items.len(), |i| i + 1));
    }
    Ok(Bool(found.is_some()))
}

pub(super) fn flatten(input: &Value, budget: &mut EvalState) -> Result<Value, Kind> {
    let Some(items) = optional_list(input)? else {
        return Ok(Null);
    };
    budget.spend(items.len())?;
    let mut out = Vec::new();
    for v in items {
        match v {
            List(xs) => {
                budget.spend(xs.len())?;
                out.extend_from_slice(xs);
            }
            other => {
                budget.spend(1)?;
                out.push(other.clone());
            }
        }
    }
    Ok(List(out.into()))
}

pub(super) fn reorder(
    arg: Value,
    sort: bool,
    budget: &mut EvalState,
) -> Result<Value, Kind> {
    match arg {
        Null => Ok(Null),
        Text(s) if !sort => {
            // Charge the scan and the equal-sized output before allocating.
            budget.spend(s.len())?;
            budget.spend(s.len())?;
            let mut reversed = String::with_capacity(s.len());
            reversed.extend(s.chars().rev());
            Ok(Text(reversed.into()))
        }
        List(items) => {
            budget.spend(items.len())?;
            if sort {
                for key in &items {
                    budget.charge(key)?;
                    key.check_key()?;
                }
            }
            let mut items = items.into_vec();
            if sort {
                items.sort_by(Value::key_order);
            } else {
                items.reverse();
            }
            Ok(List(items.into()))
        }
        _ => Err(Kind::Type),
    }
}

pub(super) fn concat(args: &[Value], budget: &mut EvalState) -> Result<Value, Kind> {
    if !matches!(args[0], List(_)) {
        let mut out = String::new();
        for v in args {
            budget.append_text(&mut out, &output_text(v)?)?;
        }
        return Ok(Text(out.into()));
    }
    // A later type error takes precedence over the cost of earlier copies.
    let mut len = 0usize;
    for arg in args {
        if let Some(items) = optional_list(arg)? {
            len = len.saturating_add(items.len());
        }
    }
    if len <= budget.remaining {
        budget.spend(len)?;
    } else {
        // Replay the original charges up to the first array that won't fit.
        for arg in args {
            if let List(items) = arg {
                budget.spend(items.len())?;
            }
        }
    }
    let mut out = Vec::with_capacity(len);
    for arg in args {
        if let List(items) = arg {
            out.extend_from_slice(items);
        }
    }
    Ok(List(out.into()))
}

impl Value {
    /// Apply the two-argument form of `concat` with a fresh work budget.
    /// As in an expression, the result must fit [crate::MAX_DEPTH].
    pub fn concat(&self, other: &Self) -> Result<Self, Kind> {
        let mut budget = EvalState::new(LIMIT);
        let result = concat(&[self.clone(), other.clone()], &mut budget)?;
        budget.check_depth(&result)?;
        Ok(result)
    }
}

//! Array operations and the rules shared by arrays and text.
use crate::{
    Kind, Value,
    Value::*,
    diagnostic::{EvalState, LIMIT},
    value::{compare_int_float, exact_index, output_text, scalar_text},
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
        _ if list_only => return Err(Kind::Type),
        Null => 0,
        v => scalar_text(v)?.chars().count(),
    };
    Ok(Int(len as i64))
}

// Validate the receiver first. A missing array still requires valid indices.
fn optional_list(input: &Value) -> Result<Option<&[Value]>, Kind> {
    match input {
        List(items) => Ok(Some(items)),
        Null => Ok(None),
        _ => Err(Kind::Type),
    }
}

pub(super) fn endpoint(input: &Value, first: bool) -> Result<Value, Kind> {
    let items = optional_list(input)?.unwrap_or_default();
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

pub(super) fn item(
    input: &Value,
    index: &Value,
    strict: bool,
    copy_budget: Option<&mut EvalState>,
) -> Result<Value, Kind> {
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
    // Only a borrowed receiver skipped the charge for copying the input.
    if let Some(budget) = copy_budget {
        budget.charge(item)?;
    }
    Ok(item.clone())
}

pub(super) fn replace_nth(args: &[Value]) -> Result<Value, Kind> {
    let items = optional_list(&args[0])?;
    let index = exact_index(&args[1])?;
    let Some(items) = items else { return Ok(Null) };
    let i = element_index(index, items.len())?;
    let mut out = items.to_vec();
    out[i] = args[2].clone();
    Ok(List(out))
}

pub(super) fn grouped(
    input: &Value,
    size: &Value,
    budget: &mut EvalState,
) -> Result<Value, Kind> {
    let items = optional_list(input)?;
    let size = exact_index(size)?;
    if size < 1 {
        return Err(Kind::Domain);
    }
    let Some(items) = items else { return Ok(Null) };
    let chunks = items.chunks(usize::try_from(size).unwrap_or(usize::MAX));
    budget.spend(chunks.len())?;
    Ok(List(chunks.map(|c| List(c.to_vec())).collect()))
}

pub(super) fn slice(args: &[Value]) -> Result<Value, Kind> {
    let items = optional_list(&args[0])?;
    let start = exact_index(&args[1])?;
    let end = args.get(2).map(exact_index).transpose()?;
    let Some(items) = items else { return Ok(Null) };
    let start = clamped_index(start, items.len());
    let end = end.map_or(items.len(), |i| clamped_index(i, items.len()));
    Ok(List(items[start..end.max(start)].to_vec()))
}

pub(super) fn cut(input: &Value, index: &Value, take: bool) -> Result<Value, Kind> {
    let split = |size| exact_index(index).map(|i| clamped_index(i, size));
    match input {
        Null => exact_index(index).map(|_| Null),
        List(items) => {
            let (prefix, suffix) = items.split_at(split(items.len())?);
            Ok(List(if take { prefix } else { suffix }.to_vec()))
        }
        v => {
            let s = scalar_text(v)?;
            let position = split(s.chars().count())?;
            let byte = s.char_indices().nth(position).map_or(s.len(), |(i, _)| i);
            let (prefix, suffix) = s.split_at(byte);
            Ok(Text(if take { prefix } else { suffix }.to_owned()))
        }
    }
}

// Membership and deduplication compare integer and float keys exactly.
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

pub(super) fn unique(input: &Value) -> Result<Value, Kind> {
    let Some(items) = optional_list(input)? else {
        return Ok(Null);
    };
    input.check_key()?;
    let mut seen = std::collections::BTreeSet::new();
    Ok(List(
        items
            .iter()
            .filter(|v| seen.insert(key(v)))
            .cloned()
            .collect(),
    ))
}

pub(super) fn contains(input: &Value, target: &Value) -> Result<Value, Kind> {
    let List(items) = input else {
        return Ok(Bool(
            scalar_text(input)?.contains(scalar_text(target)?.as_ref()),
        ));
    };
    // A match must not hide a function in a later item.
    input.check_key()?;
    target.check_key()?;
    let target = key(target);
    Ok(Bool(items.iter().any(|item| key(item) == target)))
}

pub(super) fn flatten(input: &Value) -> Result<Value, Kind> {
    let Some(items) = optional_list(input)? else {
        return Ok(Null);
    };
    let mut out = Vec::new();
    for v in items {
        match v {
            List(xs) => out.extend_from_slice(xs),
            other => out.push(other.clone()),
        }
    }
    Ok(List(out))
}

pub(super) fn reorder(mut args: Vec<Value>, sort: bool) -> Result<Value, Kind> {
    match args.pop() {
        Some(Null) => Ok(Null),
        Some(List(mut items)) => {
            if sort {
                items.iter().try_for_each(Value::check_key)?;
                items.sort_by(Value::key_order);
            } else {
                items.reverse();
            }
            Ok(List(items))
        }
        _ => Err(Kind::Type),
    }
}

pub(super) fn zip(args: &[Value], budget: &mut EvalState) -> Result<Value, Kind> {
    let lists = list_arguments(args)?;
    let len = lists.iter().map(|xs| xs.len()).min().unwrap_or(0);
    budget.spend(len)?;
    Ok(List(
        (0..len)
            .map(|i| List(lists.iter().map(|xs| xs[i].clone()).collect()))
            .collect(),
    ))
}

fn list_arguments(args: &[Value]) -> Result<Vec<&[Value]>, Kind> {
    args.iter()
        .map(|v| Ok(optional_list(v)?.unwrap_or_default()))
        .collect()
}

pub(super) fn concat(args: &[Value], budget: &mut EvalState) -> Result<Value, Kind> {
    if !matches!(args[0], List(_)) {
        let mut out = String::new();
        for v in args {
            budget.append_text(&mut out, &output_text(v)?)?;
        }
        return Ok(Text(out));
    }
    Ok(List(
        list_arguments(args)?
            .into_iter()
            .flatten()
            .cloned()
            .collect(),
    ))
}

impl Value {
    /// Apply the two-argument form of `concat` with a fresh work budget.
    pub fn concat(&self, other: &Self) -> Result<Self, Kind> {
        let mut budget = EvalState::new(LIMIT);
        concat(&[self.clone(), other.clone()], &mut budget)
    }
}

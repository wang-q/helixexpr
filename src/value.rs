use super::{
    EvalState, EvaluationReason, FormatError, Kind, LimitReason, NumericError,
    NumericTarget,
};
use Value::*;
use std::cmp::Ordering;
use std::fmt;

/// An expression result or a typed host input. Rust `PartialEq` distinguishes
/// variants, so `Int(1)` and `Float(1.0)` differ here even though expression
/// equality and [Self::compare] treat them as numerically equal.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Lambda(super::Function),
    Int(i64),
    Float(f64),
    Bool(bool),
    DateTime(chrono::DateTime<chrono::Utc>),
    Text(String),
    /// An ordered array. Association lists contain two-element arrays with text keys.
    List(Vec<Value>),
    Null,
}

pub(super) fn truthy(value: &Value) -> bool {
    match value {
        Null | Bool(false) | Int(0) | Float(0.0) => false,
        Text(s) => !s.is_empty(),
        List(xs) => !xs.is_empty(),
        _ => true,
    }
}

fn number(x: &Value) -> Result<f64, Kind> {
    match x {
        Int(i) => Ok(*i as f64),

        Float(f) => Ok(*f),
        _ => Err(Kind::Type),
    }
}

// Compare the integral parts before looking at the fraction. Casting i to f64
// first would collapse adjacent genomic identifiers above 2^53.
fn mixed(i: i64, f: f64) -> Ordering {
    if f.is_nan() || f >= -(i64::MIN as f64) {
        return Ordering::Less;
    }
    if f < i64::MIN as f64 {
        return Ordering::Greater;
    }
    i.cmp(&(f as i64))
        .then_with(|| 0.0f64.partial_cmp(&f.fract()).unwrap_or(Ordering::Equal))
}

pub(super) fn compare(a: &Value, b: &Value) -> Result<Ordering, Kind> {
    Ok(match (a, b) {
        (Int(x), Int(y)) => x.cmp(y),
        (Int(i), Float(f)) => mixed(*i, *f),
        (Float(f), Int(i)) => mixed(*i, *f).reverse(),
        (Float(x), Float(y)) => x
            .partial_cmp(y)
            .unwrap_or_else(|| x.is_nan().cmp(&y.is_nan())),
        (DateTime(x), DateTime(y)) => x.cmp(y),
        (Text(x), Text(y)) => x.cmp(y),
        _ => return Err(Kind::Type),
    })
}

// Equality, membership and deduplication share numeric equality, including nested values.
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
        Float(f) if mixed(*f as i64, *f).is_eq() => Key::Integer(*f as i64),
        Float(f) => Key::FloatBits(f.to_bits()),
        DateTime(dt) => Key::DateTime(*dt),
        Bool(b) => Key::Boolean(*b),
        Text(s) => Key::String(s),
        List(xs) => Key::Array(xs.iter().map(key).collect()),
        Null => Key::Null,
        Lambda(_) => unreachable!("function keys rejected before comparison"),
    }
}

// Ordinary equality keeps IEEE NaN semantics at every nesting level.
fn equal(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Int(i), Float(f)) | (Float(f), Int(i)) => mixed(*i, *f).is_eq(),
        (List(xs), List(ys)) => {
            xs.len() == ys.len() && xs.iter().zip(ys).all(|(x, y)| equal(x, y))
        }
        _ => a == b,
    }
}

fn scalar_text(v: &Value) -> Result<std::borrow::Cow<'_, str>, Kind> {
    match v {
        Text(s) => Ok(s.as_str().into()),
        _ => Ok(text(v)?.into()),
    }
}

fn output_text(v: &Value) -> Result<std::borrow::Cow<'_, str>, Kind> {
    if matches!(v, Null) {
        Ok("".into())
    } else {
        scalar_text(v)
    }
}

pub(super) fn stringify(v: &Value, budget: &mut EvalState) -> Result<String, Kind> {
    // Explicit display uses the same function marker at every nesting depth.
    if matches!(v, List(_) | Lambda(_)) {
        return super::format::structured(v, budget);
    }
    let s = output_text(v)?;
    budget.spend(s.len())?;
    Ok(s.into_owned())
}

fn text(v: &Value) -> Result<String, Kind> {
    Ok(match v {
        DateTime(dt) => dt.to_rfc3339(),
        Text(s) => s.clone(),
        Int(n) => n.to_string(),
        Float(_) => v.to_string(),
        Bool(b) => b.to_string(),
        _ => return Err(Kind::Type),
    })
}

// An integer parse can overflow before reaching a non-numeric suffix.
// Only a complete integer token should preclude a float or text result.
fn numeric_text(s: &str) -> Result<Option<Value>, Kind> {
    use std::num::IntErrorKind;
    match s.parse::<i64>() {
        Ok(n) => Ok(Some(Int(n))),
        Err(e)
            if matches!(
                e.kind(),
                IntErrorKind::PosOverflow | IntErrorKind::NegOverflow
            ) && s
                .strip_prefix(['+', '-'])
                .unwrap_or(s)
                .bytes()
                .all(|b| b.is_ascii_digit()) =>
        {
            Err(Kind::Overflow)
        }
        _ => Ok(s.parse().ok().map(Float)),
    }
}

fn scalar(v: &Value) -> Result<Value, Kind> {
    match v {
        Null | Int(_) => Ok(v.clone()),
        Bool(b) => Ok(Int(i64::from(*b))),
        Float(x) => Ok(Float(*x)),
        Text(s) => numeric_text(s)?.ok_or(Kind::Type),
        _ => Err(Kind::Type),
    }
}

fn convert(name: &str, v: &Value) -> Result<Value, (Kind, NumericError)> {
    if name == "float"
        && let Text(s) = v
    {
        return Ok(Float(
            s.parse()
                .map_err(|_| (Kind::Type, NumericError::InvalidText))?,
        ));
    }
    let x = match scalar(v).map_err(|kind| {
        let problem = match (kind, v) {
            (Kind::Overflow, _) => NumericError::OutOfRange,
            (_, Text(_)) => NumericError::InvalidText,
            _ => NumericError::UnsupportedType(v.type_name()),
        };
        (kind, problem)
    })? {
        Null => return Ok(Null),
        Int(i) if name != "float" => return Ok(Int(i)),
        value => number(&value)
            .map_err(|kind| (kind, NumericError::UnsupportedType(v.type_name())))?,
    };
    let rounded = match name {
        "float" => return Ok(Float(x)),
        "ceil" => x.ceil(),
        "floor" => x.floor(),
        "round" => x.round(),
        _ => x.trunc(),
    };
    if rounded.is_nan() {
        return Err((Kind::Domain, NumericError::NaN));
    }
    if rounded < i64::MIN as f64 || rounded >= -(i64::MIN as f64) {
        let problem = if rounded.is_infinite() {
            NumericError::Infinite
        } else {
            NumericError::OutOfRange
        };
        return Err((Kind::Overflow, problem));
    }
    Ok(Int(rounded as i64))
}

fn power(a: &Value, b: &Value) -> Result<Value, Kind> {
    if let (Int(x), Int(y)) = (a, b)
        && *y >= 0
    {
        // For huge exponents only 0 and ±1 fit. Keep parity for negative bases.
        let exp = u32::try_from(*y).unwrap_or(u32::MAX - 1 + (*y % 2) as u32);
        if let Some(result) = x.checked_pow(exp) {
            return Ok(Int(result));
        }
    }
    let (x, y) = (number(a)?, number(b)?);
    // Preserve integer exponent parity above 2^53.
    if let Int(n) = b {
        let mag = x.abs().powf(y);
        return Ok(Float(if x.is_sign_negative() && n % 2 != 0 {
            -mag
        } else {
            mag
        }));
    }
    Ok(Float(x.powf(y)))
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

pub(super) fn select_item<'a>(
    input: &'a Value,
    index: &Value,
    strict: bool,
) -> Result<Option<&'a Value>, Kind> {
    let items = match input {
        List(items) => Some(items),
        Null if !strict => None,
        _ => return Err(Kind::Type),
    };
    let index = numeric_index(index)?;
    let Some(items) = items else { return Ok(None) };
    match element_index(index, items.len()) {
        Ok(i) => Ok(Some(&items[i])),
        Err(Kind::Bounds) if !strict => Ok(None),
        Err(kind) => Err(kind),
    }
}

/// Keep one copy of each key and restore first-seen order when emitting pairs.
#[derive(Default)]
pub(super) struct Groups(std::collections::BTreeMap<String, (usize, Vec<Value>)>);

impl Groups {
    pub(super) fn push(
        &mut self,
        key: Value,
        item: Value,
        budget: &mut EvalState,
    ) -> Result<(), Kind> {
        let Text(key) = key else {
            return Err(Kind::Type);
        };
        // Charge the text inspected on each lookup. A new key also creates
        // a text value, a key/value pair and a list of original records.
        budget.spend(key.len())?;
        let next = self.0.len();
        let (_, items) = match self.0.entry(key) {
            std::collections::btree_map::Entry::Occupied(entry) => entry.into_mut(),
            std::collections::btree_map::Entry::Vacant(entry) => {
                budget.spend(3)?;
                entry.insert((next, Vec::new()))
            }
        };
        items.push(item);
        Ok(())
    }

    pub(super) fn finish(self) -> Value {
        let mut out = vec![Null; self.0.len()];
        for (key, (index, items)) in self.0 {
            out[index] = List(vec![Text(key), List(items)]);
        }
        List(out)
    }
}

// The first match wins, but every entry must be a text-keyed pair.
// A row can be borrowed from an input or a lambda parameter.
pub(super) fn lookup(
    row: &Value,
    key: &str,
    whole_pair: bool,
    budget: &mut EvalState,
) -> Result<Value, Kind> {
    let List(entries) = row else {
        return Err(Kind::Type);
    };
    let mut found = None;
    for entry in entries {
        budget.spend(1)?;
        let List(pair) = entry else {
            return Err(Kind::Type);
        };
        let [Text(k), value] = pair.as_slice() else {
            return Err(Kind::Type);
        };
        if found.is_none() && k == key {
            found = Some(if whole_pair { entry } else { value });
        }
    }
    let Some(value) = found else { return Ok(Null) };
    budget.charge(value)?;
    Ok(value.clone())
}

// Consume a placeholder after its leading percent. None denotes a literal percent.
pub(super) fn placeholder<'a>(
    tail: &mut &'a str,
) -> Result<Option<&'a str>, FormatError> {
    let close = match tail.as_bytes().first() {
        Some(b'%') => {
            *tail = &tail[1..];
            return Ok(None);
        }
        Some(b'(') => ')',
        Some(b'[') => ']',
        Some(b'{') => '}',
        _ => return Err(FormatError::ExpectedDelimiter),
    };
    let (key, after) = tail[1..]
        .split_once(close)
        .ok_or(FormatError::MissingClose(close))?;
    *tail = after;
    Ok(Some(key))
}

fn append(out: &mut String, text: &str, budget: &mut EvalState) -> Result<(), Kind> {
    budget.spend(text.len())?;
    out.push_str(text);
    Ok(())
}

pub(super) fn format_args(
    args: &[Value],
    captures: &[Value],
    budget: &mut EvalState,
) -> Result<Value, Kind> {
    let mut captures = captures.iter();
    let [Text(template), values @ ..] = args else {
        return Err(match args.first() {
            Some(value) => budget.failure(
                Kind::Type,
                EvaluationReason::Format {
                    problem: FormatError::TemplateType(value.type_name()),
                    template_offset: None,
                },
            ),
            None => Kind::Type,
        });
    };
    let mut rest = template.as_str();
    let mut next = 0;
    let mut out = String::new();
    while let Some((prefix, tail)) = rest.split_once('%') {
        append(&mut out, prefix, budget)?;
        let offset = template.len() - tail.len() - 1;
        let fail = |budget: &mut EvalState, kind, problem| {
            budget.failure(
                kind,
                EvaluationReason::Format {
                    problem,
                    template_offset: Some(offset),
                },
            )
        };
        rest = tail;
        let Some(key) = placeholder(&mut rest)
            .map_err(|problem| fail(budget, Kind::Syntax, problem))?
        else {
            append(&mut out, "%", budget)?;
            continue;
        };
        let (key, spec) = key
            .split_once(':')
            .map_or((key, None), |(k, s)| (k, Some(s)));
        let arg = if key.starts_with('@') {
            captures
                .next()
                .ok_or_else(|| fail(budget, Kind::Syntax, FormatError::MissingCapture))?
        } else {
            let index = if key.is_empty() {
                next += 1;
                next - 1
            } else {
                if !key.bytes().all(|b| b.is_ascii_digit()) {
                    return Err(fail(
                        budget,
                        Kind::Syntax,
                        FormatError::InvalidPosition,
                    ));
                }
                key.parse::<usize>()
                    .map_err(|_| {
                        fail(budget, Kind::Bounds, FormatError::InvalidPosition)
                    })?
                    .checked_sub(1)
                    .ok_or_else(|| {
                        fail(budget, Kind::Bounds, FormatError::InvalidPosition)
                    })?
            };
            values.get(index).ok_or_else(|| {
                fail(budget, Kind::Arity, FormatError::MissingArgument(index + 1))
            })?
        };
        let rendered = if let Some(spec) = spec {
            super::format::field(arg, spec, offset, budget)?.into()
        } else {
            output_text(arg).map_err(|kind| {
                fail(budget, kind, FormatError::ArgumentType(arg.type_name()))
            })?
        };
        append(&mut out, &rendered, budget)?;
    }
    append(&mut out, rest, budget)?;
    Ok(Text(out))
}

fn aggregate(name: &str, items: &[Value]) -> Result<Value, Kind> {
    if items.is_empty() {
        return Ok(if name == "sum" { Int(0) } else { Null });
    }
    if items.iter().all(|x| matches!(x, Int(_))) {
        let sum: i128 = items
            .iter()
            .map(|x| match x {
                Int(n) => i128::from(*n),
                _ => unreachable!(),
            })
            .sum();
        return if name == "mean" {
            Ok(Float(sum as f64 / items.len() as f64))
        } else {
            i64::try_from(sum).map(Int).map_err(|_| Kind::Overflow)
        };
    }
    let mut sum = compensated_sum(items, 1.0)?;
    let count = items.len() as f64;
    if !sum.is_finite() && items.len() > 1 {
        // A finite subtotal can overflow before cancellation or division.
        // Scale by a power of two to preserve binary significands.
        let scale = items.len().next_power_of_two() as f64;
        sum = compensated_sum(items, scale)?;
        return Ok(Float(
            sum * if name == "mean" { scale / count } else { scale },
        ));
    }
    Ok(Float(if name == "mean" { sum / count } else { sum }))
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

fn extrema(values: Vec<Value>, preferred: Ordering) -> Result<Value, Kind> {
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

pub(super) fn exact_index(value: &Value) -> Result<i64, Kind> {
    if let Float(n) = value
        && n.is_finite()
        && n.fract() != 0.0
    {
        return Err(Kind::Domain);
    }
    numeric_index(value)
}

fn numeric_index(value: &Value) -> Result<i64, Kind> {
    match value {
        Int(n) => Ok(*n),
        Float(f) if !f.is_finite() => Err(Kind::Domain),
        Float(_) => match convert("int", value).map_err(|(kind, _)| kind)? {
            Int(n) => Ok(n),
            _ => unreachable!(),
        },
        _ => Err(Kind::Type),
    }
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

fn range(args: &[Value], budget: &mut EvalState) -> Result<Value, Kind> {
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

pub(super) fn apply(
    name: &str,
    mut values: Vec<Value>,
    budget: &mut EvalState,
) -> Result<Value, Kind> {
    if matches!(name, "unique" | "contains") && values.iter().any(Value::has_function) {
        return Err(Kind::Type);
    }
    let args = values.as_slice();
    match (name, args) {
        ("md5" | "sha256" | "base64" | "unbase64" | "strptime" | "strftime", _) => {
            return super::transform::apply(name, args, budget);
        }
        ("range", _) => return range(args, budget),
        ("lookup" | "assoc", [row, Text(key)]) => {
            return lookup(row, key, name == "assoc", budget);
        }
        ("lookup" | "assoc", _) => return Err(Kind::Type),
        ("str", [v]) => return stringify(v, budget).map(Text),
        (
            "upper" | "lower" | "trim" | "first" | "last" | "sort" | "reverse"
            | "unique" | "flatten",
            [Null, ..],
        ) => return Ok(Null),
        ("upper" | "lower" | "trim", [v]) => {
            let s = scalar_text(v)?;
            let out = match name {
                "upper" => s.to_uppercase(),
                "lower" => s.to_lowercase(),
                _ => s.trim().to_owned(),
            };
            budget.spend(out.len())?;
            return Ok(Text(out));
        }
        ("split", [Text(s), Text(sep)]) => {
            let mut parts = Vec::new();
            for part in s.split(sep) {
                if sep.is_empty() && part.is_empty() {
                    continue;
                }
                budget.spend(part.len() + 1)?;
                parts.push(Text(part.to_owned()));
            }
            return Ok(List(parts));
        }
        ("join", [List(items), Text(sep)]) => {
            let mut out = String::new();
            for (i, item) in items.iter().enumerate() {
                let part = output_text(item)?;
                let prefix = if i == 0 { "" } else { sep.as_str() };
                budget.spend(prefix.len() + part.len())?;
                out.push_str(prefix);
                out.push_str(&part);
            }
            return Ok(Text(out));
        }
        ("join", [Null, Text(_)]) => return Ok(Null),
        ("reverse", [List(_)]) => {
            let List(mut items) = values.pop().unwrap() else {
                unreachable!()
            };
            items.reverse();
            return Ok(List(items));
        }
        ("eq" | "ne" | "lt" | "le" | "gt" | "ge", [a, b]) => {
            let order = text(a)?.cmp(&text(b)?);
            return Ok(Bool(match name {
                "eq" => order.is_eq(),
                "ne" => order.is_ne(),
                "lt" => order.is_lt(),
                "le" => order.is_le(),
                "gt" => order.is_gt(),
                _ => order.is_ge(),
            }));
        }
        ("list", _) => return Ok(List(values)),
        ("not", [v]) => return Ok(Bool(!truthy(v))),
        ("+", [v @ (Int(_) | Float(_))]) => return Ok(v.clone()),
        ("abs", [v]) => {
            return match scalar(v)? {
                Null => Ok(Null),
                Int(n) => n.checked_abs().map(Int).ok_or(Kind::Overflow),
                Float(n) => Ok(Float(n.abs())),
                _ => unreachable!(),
            };
        }
        ("-", [Int(n)]) => return n.checked_neg().map(Int).ok_or(Kind::Overflow),
        ("-", [Float(n)]) => return Ok(Float(-n)),
        (
            "sqrt" | "sin" | "sin_rad" | "sin_deg" | "cos" | "tan" | "exp" | "ln"
            | "log10",
            [v],
        ) => {
            if *v == Null {
                return Ok(Null);
            }
            let x = number(&scalar(v)?)?;
            return Ok(Float(match name {
                "sqrt" => x.sqrt(),
                "sin" | "sin_rad" => x.sin(),
                "sin_deg" => x.to_radians().sin(),
                "cos" => x.cos(),
                "tan" => x.tan(),
                "exp" => x.exp(),
                "ln" => x.ln(),
                "log10" => x.log10(),
                _ => unreachable!(),
            }));
        }
        ("int" | "float" | "ceil" | "floor" | "round", [v]) => {
            return convert(name, v).map_err(|(kind, problem)| {
                let target = if name == "float" {
                    NumericTarget::Float
                } else {
                    NumericTarget::Integer
                };
                budget.failure(
                    kind,
                    EvaluationReason::NumericConversion { target, problem },
                )
            });
        }
        ("default", [v, fallback]) => {
            return Ok(if truthy(v) { v } else { fallback }.clone());
        }
        ("pow", [Null, _]) => return Ok(Null),
        ("pow", [a, b]) => {
            let base = number(&scalar(a)?)?;
            if *b == Null {
                return Ok(Null);
            }
            return power(&Float(base), &scalar(b)?);
        }
        ("count" | "len", [List(v)]) => return Ok(Int(v.len() as i64)),
        ("type", [v]) => return Ok(Text(v.type_name().into())),
        ("is_inf", [v]) => return Ok(Bool(matches!(v, Float(n) if n.is_infinite()))),
        ("is_nan", [v]) => return Ok(Bool(v.is_nan())),
        ("is_finite", [v]) => {
            return Ok(Bool(
                matches!(v, Int(_)) || matches!(v, Float(n) if n.is_finite()),
            ));
        }
        ("is_null", [v]) => return Ok(Bool(matches!(v, Null))),
        ("is_bool", [v]) => return Ok(Bool(matches!(v, Bool(_)))),
        ("is_int", [v]) => return Ok(Bool(matches!(v, Int(_)))),
        ("is_float", [v]) => return Ok(Bool(matches!(v, Float(_)))),
        ("is_numeric", [v]) => return Ok(Bool(matches!(v, Int(_) | Float(_)))),
        ("is_string", [v]) => return Ok(Bool(matches!(v, Text(_)))),
        ("is_list", [v]) => return Ok(Bool(matches!(v, List(_)))),
        ("unique", [List(items)]) => {
            let mut seen = std::collections::BTreeSet::new();
            return Ok(List(
                items
                    .iter()
                    .filter(|v| seen.insert(key(v)))
                    .cloned()
                    .collect(),
            ));
        }
        ("contains", [List(items), v]) => {
            let target = key(v);
            return Ok(Bool(items.iter().any(|item| key(item) == target)));
        }
        ("contains", [s, part]) => {
            return Ok(Bool(scalar_text(s)?.contains(scalar_text(part)?.as_ref())));
        }
        ("starts_with", [Text(s), Text(part)]) => return Ok(Bool(s.starts_with(part))),
        ("ends_with", [Text(s), Text(part)]) => return Ok(Bool(s.ends_with(part))),
        ("wordcount", [Text(s)]) => return Ok(Int(s.split_whitespace().count() as i64)),
        ("substr", [Text(s), start, rest @ ..]) => {
            let start = numeric_index(start)?;
            let len = rest.first().map(numeric_index).transpose()?;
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
            return Ok(Text(
                s.chars()
                    .skip(usize::try_from(offset).unwrap_or(usize::MAX))
                    .take(usize::try_from(count).unwrap_or(usize::MAX))
                    .collect(),
            ));
        }
        ("truncate", [Text(s), len, rest @ ..]) => {
            let len = numeric_index(len)?;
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
            return Ok(Text(out));
        }
        ("replace", [Text(s), Text(from), Text(to)]) => {
            // Bound the expanded result before allocating, including empty patterns.
            let n = s.matches(from).count();
            let size = (s.len() - n * from.len())
                .checked_add(
                    n.checked_mul(to.len())
                        .ok_or_else(|| budget.limit(LimitReason::Work))?,
                )
                .ok_or_else(|| budget.limit(LimitReason::Work))?;
            budget.spend(size)?;
            return Ok(Text(s.replace(from, to)));
        }
        ("contains" | "starts_with" | "ends_with" | "truncate", _) => {
            return Err(Kind::Type);
        }
        ("len", [Null]) => return Ok(Int(0)),
        ("len" | "char_len", [Text(v)]) => return Ok(Int(v.chars().count() as i64)),
        ("len", [v]) => return Ok(Int(text(v)?.chars().count() as i64)),
        ("is_empty", [List(v)]) => return Ok(Bool(v.is_empty())),
        ("is_empty", [Text(v)]) => return Ok(Bool(v.is_empty())),
        ("is_empty", [Null]) => return Ok(Bool(true)),
        ("is_empty", [Int(_) | Float(_) | Bool(_) | DateTime(_)]) => {
            return Ok(Bool(false));
        }
        ("item" | "nth", [input, index]) => {
            return select_item(input, index, name == "item")
                .map(|item| item.cloned().unwrap_or(Null));
        }
        ("replace_nth", [input @ (List(_) | Null), index, new]) => {
            let index = numeric_index(index)?;
            let List(items) = input else { return Ok(Null) };
            let i = element_index(index, items.len())?;
            let mut out = items.clone();
            out[i] = new.clone();
            return Ok(List(out));
        }
        ("grouped", [input @ (List(_) | Null), n]) => {
            let n = numeric_index(n)?;
            if n < 1 {
                return Err(Kind::Domain);
            }
            let List(items) = input else { return Ok(Null) };
            let chunks = items.chunks(usize::try_from(n).unwrap_or(usize::MAX));
            budget.spend(chunks.len())?;
            return Ok(List(chunks.map(|c| List(c.to_vec())).collect()));
        }
        ("take" | "drop", [v, n]) => {
            let split = |size| numeric_index(n).map(|n| clamped_index(n, size));
            return match v {
                Null => numeric_index(n).map(|_| Null),
                List(items) => {
                    let (a, b) = items.split_at(split(items.len())?);
                    Ok(List(if name == "take" { a } else { b }.to_vec()))
                }
                v => {
                    let s = scalar_text(v)?;
                    let n = split(s.chars().count())?;
                    let (a, b) =
                        s.split_at(s.char_indices().nth(n).map_or(s.len(), |x| x.0));
                    Ok(Text(if name == "take" { a } else { b }.to_owned()))
                }
            };
        }
        ("flatten", [List(items)]) => {
            let mut out = Vec::new();
            for v in items {
                match v {
                    List(xs) => out.extend_from_slice(xs),
                    other => out.push(other.clone()),
                }
            }
            return Ok(List(out));
        }
        ("concat", [v, ..]) if !matches!(v, List(_)) => {
            let mut out = String::new();
            for v in args {
                append(&mut out, &output_text(v)?, budget)?;
            }
            return Ok(Text(out));
        }
        ("concat" | "zip", _) => {
            let lists = args
                .iter()
                .map(|v| match v {
                    List(xs) => Ok(xs.as_slice()),
                    Null => Ok(&[][..]),
                    _ => Err(Kind::Type),
                })
                .collect::<Result<Vec<_>, _>>()?;
            if name == "concat" {
                return Ok(List(lists.into_iter().flatten().cloned().collect()));
            }
            let len = lists.iter().map(|xs| xs.len()).min().unwrap_or(0);
            budget.spend(len)?;
            return Ok(List(
                (0..len)
                    .map(|i| List(lists.iter().map(|xs| xs[i].clone()).collect()))
                    .collect(),
            ));
        }
        ("first", [List(v)]) => return Ok(v.first().cloned().unwrap_or(Null)),
        ("last", [List(v)]) => return Ok(v.last().cloned().unwrap_or(Null)),
        ("slice", [input @ (List(_) | Null), start, rest @ ..]) => {
            let start = numeric_index(start)?;
            let end = rest.first().map(numeric_index).transpose()?;
            let List(items) = input else { return Ok(Null) };
            let start = clamped_index(start, items.len());
            let end = end.map_or(items.len(), |i| clamped_index(i, items.len()));
            return Ok(List(items[start..end.max(start)].to_vec()));
        }
        ("sum" | "mean", [List(_)]) => {
            let List(mut items) = values.pop().unwrap() else {
                unreachable!()
            };
            items.retain(|v| !matches!(v, Null));
            return aggregate(name, &items);
        }
        ("min", _) => return extrema(values, Ordering::Less),
        ("max", _) => return extrema(values, Ordering::Greater),
        ("sort", [List(_)]) => {
            let List(mut list) = values.pop().unwrap() else {
                unreachable!()
            };
            list.iter().try_for_each(Value::check_key)?;
            list.sort_by(Value::key_order);
            return Ok(List(list));
        }
        _ => {}
    }
    Err(Kind::Type)
}

pub(super) fn binary(name: &str, a: &Value, b: &Value) -> Result<Value, Kind> {
    if name == "**" {
        return power(a, b);
    }
    if matches!(name, "==" | "!=") {
        if a.has_function() || b.has_function() {
            return Err(Kind::Type);
        }
        let eq = equal(a, b);
        return Ok(Bool(eq == (name == "==")));
    }
    match name {
        "<" | "<=" | ">" | ">="
            if a.is_numeric() && b.is_numeric() && (a.is_nan() || b.is_nan()) =>
        {
            return Ok(Bool(false));
        }
        // Text ordering uses lt/le/gt/ge. Sorting still compares text keys.
        "<" | "<=" | ">" | ">=" if matches!((a, b), (Text(_), Text(_))) => {
            return Err(Kind::Type);
        }
        "<" => return Ok(Bool(compare(a, b)?.is_lt())),
        ">" => return Ok(Bool(compare(a, b)?.is_gt())),
        "<=" => return Ok(Bool(compare(a, b)?.is_le())),
        ">=" => return Ok(Bool(compare(a, b)?.is_ge())),
        _ => {}
    }
    if let (Int(x), Int(y)) = (a, b)
        && name != "/"
    {
        return match name {
            "+" => x.checked_add(*y),
            "-" => x.checked_sub(*y),
            "*" => x.checked_mul(*y),
            "%" if *y == 0 => return Ok(Float(f64::NAN)),
            "%" if *y == -1 => Some(0),
            "%" => x.checked_rem(*y),
            _ => unreachable!(),
        }
        .map(Int)
        .ok_or(Kind::Overflow);
    }
    let (x, y) = (number(a)?, number(b)?);
    Ok(Float(match name {
        "+" => x + y,
        "-" => x - y,
        "*" => x * y,
        "%" => x % y,
        "/" => x / y,
        _ => unreachable!(),
    }))
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Lambda(_) => f.write_str("<lambda>"),
            Value::Null => write!(f, "null"),
            Value::Bool(b) => write!(f, "{b}"),
            Value::Int(i) => write!(f, "{i}"),
            Float(n) if n.is_infinite() => {
                f.write_str(if n.is_sign_negative() { "-Inf" } else { "Inf" })
            }
            Value::Float(fl) => write!(f, "{fl}"),
            Value::Text(s) => write!(f, "{s}"),
            Value::List(list) => write!(f, "{list:?}"),
            Value::DateTime(dt) => write!(f, "{}", dt.to_rfc3339()),
        }
    }
}

impl Value {
    /// Render as `str(value)` with a fresh output budget. A standalone null
    /// produces an empty string. Lists use compact expression text.
    pub fn expression_text(&self) -> Result<String, Kind> {
        let mut budget = EvalState::new(crate::LIMIT);
        stringify(self, &mut budget)
    }

    pub(crate) fn has_function(&self) -> bool {
        match self {
            Lambda(_) => true,
            List(xs) => xs.iter().any(Self::has_function),
            _ => false,
        }
    }

    /// Infer a table field without converting out-of-range integers to floats.
    /// Pass identifiers as Text directly to keep leading zeroes.
    pub fn parse_field(s: &str) -> Result<Self, Kind> {
        if s.is_empty() {
            return Ok(Null);
        }
        Ok(numeric_text(s)?.unwrap_or_else(|| Text(s.into())))
    }
    /// Return only a stored float, without coercion.
    pub fn as_float(&self) -> Option<f64> {
        if let Float(v) = self { Some(*v) } else { None }
    }
    /// Read a float or convert an integer to `f64`. Text and booleans return
    /// `None`. Integer precision can be lost above 2^53.
    pub fn as_f64(&self) -> Option<f64> {
        number(self).ok()
    }
    /// Apply expression truthiness, including to non-boolean values.
    pub fn as_bool(&self) -> bool {
        truthy(self)
    }
    /// Convert as `int(value)`, including numeric text and booleans.
    /// Null, invalid input and overflow all yield `None`.
    pub fn as_int(&self) -> Option<i64> {
        if let Ok(Int(i)) = convert("int", self) {
            Some(i)
        } else {
            None
        }
    }
    pub fn is_numeric(&self) -> bool {
        matches!(self, Int(_) | Float(_))
    }
    pub fn is_nan(&self) -> bool {
        matches!(self, Float(n) if n.is_nan())
    }
    pub fn is_null(&self) -> bool {
        matches!(self, Null)
    }
    /// Return the name used by the expression function `type`.
    pub fn type_name(&self) -> &'static str {
        match self {
            Lambda(_) => "lambda",
            DateTime(_) => "datetime",
            Null => "null",
            Bool(_) => "bool",
            Int(_) => "int",
            Float(_) => "float",
            Text(_) => "string",
            List(_) => "list",
        }
    }

    /// Ordering for `sort` and `sort_by` keys. Lists compare lexicographically.
    /// All NaNs sort together. A function, even inside a list, yields `None`.
    pub fn compare(&self, other: &Self) -> Option<Ordering> {
        self.check_key().ok()?;
        other.check_key().ok()?;
        Some(self.key_order(other))
    }
    pub(super) fn check_key(&self) -> Result<(), Kind> {
        match self {
            Lambda(_) => Err(Kind::Type),
            List(xs) => xs.iter().try_for_each(Self::check_key),
            _ => Ok(()),
        }
    }
    pub(super) fn key_order(&self, other: &Self) -> Ordering {
        let rank = |x: &Self| match x {
            Null => 0,
            Bool(_) => 1,
            Int(_) | Float(_) => 2,
            Text(_) => 3,
            List(_) => 4,
            DateTime(_) => 5,
            Lambda(_) => unreachable!(),
        };
        rank(self)
            .cmp(&rank(other))
            .then_with(|| match (self, other) {
                (Null, Null) => Ordering::Equal,
                (Bool(a), Bool(b)) => a.cmp(b),
                (List(a), List(b)) => a
                    .iter()
                    .zip(b)
                    .map(|(x, y)| x.key_order(y))
                    .find(|o| !o.is_eq())
                    .unwrap_or_else(|| a.len().cmp(&b.len())),
                _ => compare(self, other).expect("validated sort keys"),
            })
    }
    /// Apply `**`, preserving exact integer results when possible.
    /// The expression function `pow` produces floating-point numeric results.
    pub fn pow(&self, other: &Self) -> Result<Self, Kind> {
        power(self, other)
    }
    pub fn modulo(&self, other: &Self) -> Result<Self, Kind> {
        binary("%", self, other)
    }
    pub fn concat(&self, other: &Self) -> Result<Self, Kind> {
        let mut budget = EvalState::new(super::LIMIT);
        apply("concat", vec![self.clone(), other.clone()], &mut budget)
    }
}

macro_rules! arithmetic {
    ($trait:ident,$method:ident,$op:literal) => {
        impl std::ops::$trait for Value {
            type Output = Result<Self, Kind>;
            fn $method(self, other: Self) -> Self::Output {
                binary($op, &self, &other)
            }
        }
    };
}
arithmetic!(Add, add, "+");
arithmetic!(Sub, sub, "-");
arithmetic!(Mul, mul, "*");
arithmetic!(Div, div, "/");
arithmetic!(Rem, rem, "%");

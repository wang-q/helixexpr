use crate::{
    Kind, NumericError,
    ast::{BinaryOp, UnaryOp},
    diagnostic::{EvalState, LIMIT},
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

pub(super) fn number(x: &Value) -> Result<f64, Kind> {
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

pub(super) fn unique(items: &[Value]) -> Result<Value, Kind> {
    if items.iter().any(Value::has_function) {
        return Err(Kind::Type);
    }
    let mut seen = std::collections::BTreeSet::new();
    Ok(List(
        items
            .iter()
            .filter(|v| seen.insert(key(v)))
            .cloned()
            .collect(),
    ))
}

pub(super) fn contains(items: &[Value], target: &Value) -> Result<bool, Kind> {
    if items.iter().any(Value::has_function) || target.has_function() {
        return Err(Kind::Type);
    }
    let target = key(target);
    Ok(items.iter().any(|item| key(item) == target))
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

pub(super) fn scalar_text(v: &Value) -> Result<std::borrow::Cow<'_, str>, Kind> {
    match v {
        Text(s) => Ok(s.as_str().into()),
        _ => Ok(text(v)?.into()),
    }
}

pub(super) fn output_text(v: &Value) -> Result<std::borrow::Cow<'_, str>, Kind> {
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

pub(super) fn text(v: &Value) -> Result<String, Kind> {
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

pub(super) fn scalar(v: &Value) -> Result<Value, Kind> {
    match v {
        Null | Int(_) => Ok(v.clone()),
        Bool(b) => Ok(Int(i64::from(*b))),
        Float(x) => Ok(Float(*x)),
        Text(s) => numeric_text(s)?.ok_or(Kind::Type),
        _ => Err(Kind::Type),
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Conversion {
    Integer,
    Float,
    Ceil,
    Floor,
    Round,
}

pub(super) fn convert(
    conversion: Conversion,
    v: &Value,
) -> Result<Value, (Kind, NumericError)> {
    if conversion == Conversion::Float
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
        Int(i) if conversion != Conversion::Float => return Ok(Int(i)),
        value => number(&value)
            .map_err(|kind| (kind, NumericError::UnsupportedType(v.type_name())))?,
    };
    let rounded = match conversion {
        Conversion::Float => return Ok(Float(x)),
        Conversion::Ceil => x.ceil(),
        Conversion::Floor => x.floor(),
        Conversion::Round => x.round(),
        Conversion::Integer => x.trunc(),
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

pub(super) fn power(a: &Value, b: &Value) -> Result<Value, Kind> {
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

pub(super) fn clamped_index(index: i64, size: usize) -> usize {
    relative_index(index, size).clamp(0, size as i64) as usize
}

pub(super) fn element_index(index: i64, size: usize) -> Result<usize, Kind> {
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
    let index = exact_index(index)?;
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

pub(super) fn exact_index(value: &Value) -> Result<i64, Kind> {
    match value {
        Int(n) => Ok(*n),
        Float(f) if !f.is_finite() || f.fract() != 0.0 => Err(Kind::Domain),
        Float(_) => {
            match convert(Conversion::Integer, value).map_err(|(kind, _)| kind)? {
                Int(n) => Ok(n),
                _ => unreachable!(),
            }
        }
        _ => Err(Kind::Type),
    }
}

pub(super) fn unary(op: UnaryOp, value: &Value) -> Result<Value, Kind> {
    match (op, value) {
        (UnaryOp::Not, v) => Ok(Bool(!truthy(v))),
        (UnaryOp::Pos, v @ (Int(_) | Float(_))) => Ok(v.clone()),
        (UnaryOp::Neg, Int(n)) => n.checked_neg().map(Int).ok_or(Kind::Overflow),
        (UnaryOp::Neg, Float(n)) => Ok(Float(-n)),
        _ => Err(Kind::Type),
    }
}

pub(super) fn binary(op: BinaryOp, a: &Value, b: &Value) -> Result<Value, Kind> {
    use BinaryOp::*;
    match op {
        Pow => power(a, b),
        Eq | Ne => {
            if a.has_function() || b.has_function() {
                return Err(Kind::Type);
            }
            Ok(Bool(equal(a, b) == (op == Eq)))
        }
        Lt | Le | Gt | Ge => {
            if a.is_numeric() && b.is_numeric() && (a.is_nan() || b.is_nan()) {
                return Ok(Bool(false));
            }
            // Text ordering uses lt/le/gt/ge. Sorting still compares text keys.
            if matches!((a, b), (Text(_), Text(_))) {
                return Err(Kind::Type);
            }
            let order = compare(a, b)?;
            Ok(Bool(match op {
                Lt => order.is_lt(),
                Le => order.is_le(),
                Gt => order.is_gt(),
                Ge => order.is_ge(),
                _ => unreachable!(),
            }))
        }
        StrEq | StrNe | StrLt | StrLe | StrGt | StrGe => {
            let order = text(a)?.cmp(&text(b)?);
            Ok(Bool(match op {
                StrEq => order.is_eq(),
                StrNe => order.is_ne(),
                StrLt => order.is_lt(),
                StrLe => order.is_le(),
                StrGt => order.is_gt(),
                StrGe => order.is_ge(),
                _ => unreachable!(),
            }))
        }
        Add | Sub | Mul | Div | Mod => {
            if let (Int(x), Int(y)) = (a, b)
                && op != Div
            {
                return match op {
                    Add => x.checked_add(*y),
                    Sub => x.checked_sub(*y),
                    Mul => x.checked_mul(*y),
                    Mod if *y == 0 => return Ok(Float(f64::NAN)),
                    Mod if *y == -1 => Some(0),
                    Mod => x.checked_rem(*y),
                    _ => unreachable!(),
                }
                .map(Int)
                .ok_or(Kind::Overflow);
            }
            let (x, y) = (number(a)?, number(b)?);
            Ok(Float(match op {
                Add => x + y,
                Sub => x - y,
                Mul => x * y,
                Mod => x % y,
                Div => x / y,
                _ => unreachable!(),
            }))
        }
        And | Or => unreachable!("logical operands are evaluated on demand"),
    }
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
        let mut budget = EvalState::new(LIMIT);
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
        if let Ok(Int(i)) = convert(Conversion::Integer, self) {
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
        binary(BinaryOp::Mod, self, other)
    }
}

macro_rules! arithmetic {
    ($trait:ident,$method:ident,$op:ident) => {
        impl std::ops::$trait for Value {
            type Output = Result<Self, Kind>;
            fn $method(self, other: Self) -> Self::Output {
                binary(BinaryOp::$op, &self, &other)
            }
        }
    };
}
arithmetic!(Add, add, Add);
arithmetic!(Sub, sub, Sub);
arithmetic!(Mul, mul, Mul);
arithmetic!(Div, div, Div);
arithmetic!(Rem, rem, Mod);

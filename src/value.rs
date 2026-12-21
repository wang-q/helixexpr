use crate::{
    Kind, NumericError, SharedList, SharedText,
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
    /// Shared UTF-8 text with a cached character count.
    Text(SharedText),
    /// An ordered array. Association lists contain two-element arrays with text keys.
    List(SharedList),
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
pub(super) fn compare_int_float(i: i64, f: f64) -> Ordering {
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
        (Int(i), Float(f)) => compare_int_float(*i, *f),
        (Float(f), Int(i)) => compare_int_float(*i, *f).reverse(),
        (Float(x), Float(y)) => x
            .partial_cmp(y)
            .unwrap_or_else(|| x.is_nan().cmp(&y.is_nan())),
        (DateTime(x), DateTime(y)) => x.cmp(y),
        (Text(x), Text(y)) => x.cmp(y),
        _ => return Err(Kind::Type),
    })
}

// Ordinary equality keeps IEEE NaN semantics at every nesting level.
fn equal(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Int(i), Float(f)) | (Float(f), Int(i)) => compare_int_float(*i, *f).is_eq(),
        (List(xs), List(ys)) => {
            xs.len() == ys.len() && xs.iter().zip(ys).all(|(x, y)| equal(x, y))
        }
        _ => a == b,
    }
}

pub(super) fn scalar_text(v: &Value) -> Result<std::borrow::Cow<'_, str>, Kind> {
    Ok(match v {
        Text(s) => s.as_str().into(),
        DateTime(dt) => dt.to_rfc3339().into(),
        Int(n) => n.to_string().into(),
        Float(_) => v.to_string().into(),
        Bool(b) => b.to_string().into(),
        _ => return Err(Kind::Type),
    })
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

// The first match wins, but every entry must be a text-keyed pair.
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
        if found.is_none() && k.len() == key.len() {
            budget.spend(key.len())?;
            if k.as_str() == key {
                found = Some(if whole_pair { entry } else { value });
            }
        }
    }
    let Some(value) = found else { return Ok(Null) };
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

pub(super) fn eval_binary(
    op: BinaryOp,
    a: &Value,
    b: &Value,
    budget: &mut EvalState,
) -> Result<Value, Kind> {
    use BinaryOp::*;
    match op {
        Eq | Ne if matches!(a, List(_)) || matches!(b, List(_)) => {
            // Validate the complete keys, even if an early item differs.
            budget.charge(a)?;
            budget.charge(b)?;
        }
        Eq | Ne | StrEq | StrNe | StrLt | StrLe | StrGt | StrGe => {
            if let (Text(x), Text(y)) = (a, b) {
                budget.spend(x.len().min(y.len()))?;
            }
        }
        _ => {}
    }
    binary(op, a, b)
}

fn binary(op: BinaryOp, a: &Value, b: &Value) -> Result<Value, Kind> {
    use BinaryOp::*;
    match op {
        Pow => power(a, b),
        Eq | Ne => {
            a.check_key()?;
            b.check_key()?;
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
            let order = scalar_text(a)?.cmp(&scalar_text(b)?);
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
    /// Maximum UTF-8 bytes returned by [Self::expression_text] per call.
    pub const EXPRESSION_TEXT_LIMIT: usize = LIMIT;

    /// Render as `str(value)` with a fresh output budget. A standalone null
    /// produces an empty string. Lists use compact expression text.
    pub fn expression_text(&self) -> Result<String, Kind> {
        let mut budget = EvalState::new(Self::EXPRESSION_TEXT_LIMIT);
        stringify(self, &mut budget)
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
        if let (List(a), List(b)) = (self, other)
            && self.info().units > LIMIT
            && other.info().units > LIMIT
        {
            return a.compare_shared(b, |a, b| Some(a.key_order(b)));
        }
        Some(self.key_order(other))
    }

    pub(super) fn check_key(&self) -> Result<(), Kind> {
        if self.info().has_function {
            return Err(Kind::Type);
        }
        Ok(())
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

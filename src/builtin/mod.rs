//! Signatures and application of named built-ins.
mod numeric;
mod sequences;

use crate::{
    Kind, LimitReason, Value,
    Value::{Bool, DateTime, Float, Int, List, Null, Text},
    diagnostic::EvalState,
    format, higher_order, transform,
    value::{
        Conversion, exact_index, lookup, output_text, scalar_text, stringify, truthy,
    },
};
use std::{cmp::Ordering, ops::RangeInclusive};

macro_rules! builtins {
    ($($op:ident => $name:literal, $arity:expr;)+) => {
        #[derive(Clone, Copy, PartialEq, Eq)]
        pub(super) enum Builtin {
            $($op,)+
        }

        impl Builtin {
            fn lookup(name: &str) -> Option<Self> {
                match name {
                    $($name => Some(Self::$op),)+
                    _ => None,
                }
            }

            pub fn name(self) -> &'static str {
                match self {
                    $(Self::$op => $name,)+
                }
            }

            fn arity(self) -> RangeInclusive<usize> {
                match self {
                    $(Self::$op => $arity,)+
                }
            }

            #[cfg(test)]
            pub const NAMES: &[&str] = &[$($name,)+];
        }
    };
}

builtins! {
    // Evaluation and type queries.
    If => "if", 3..=3;
    Default => "default", 2..=2;
    Type => "type", 1..=1;
    IsNull => "is_null", 1..=1;
    IsBool => "is_bool", 1..=1;
    IsInt => "is_int", 1..=1;
    IsFloat => "is_float", 1..=1;
    IsNumeric => "is_numeric", 1..=1;
    IsString => "is_string", 1..=1;
    IsList => "is_list", 1..=1;
    IsEmpty => "is_empty", 1..=1;

    // Numeric conversion, calculation and aggregation.
    Int => "int", 1..=1;
    Float => "float", 1..=1;
    Ceil => "ceil", 1..=1;
    Floor => "floor", 1..=1;
    Round => "round", 1..=1;
    Abs => "abs", 1..=1;
    Sqrt => "sqrt", 1..=1;
    Sin => "sin", 1..=1;
    SinRad => "sin_rad", 1..=1;
    SinDeg => "sin_deg", 1..=1;
    Cos => "cos", 1..=1;
    Tan => "tan", 1..=1;
    Exp => "exp", 1..=1;
    Ln => "ln", 1..=1;
    Log10 => "log10", 1..=1;
    Pow => "pow", 2..=2;
    IsInf => "is_inf", 1..=1;
    IsNaN => "is_nan", 1..=1;
    IsFinite => "is_finite", 1..=1;
    Sum => "sum", 1..=1;
    Mean => "mean", 1..=1;
    Min => "min", 1..=usize::MAX;
    Max => "max", 1..=usize::MAX;
    Range => "range", 1..=3;

    // Arrays and shared operations on sequences.
    Count => "count", 1..=1;
    Len => "len", 1..=1;
    First => "first", 1..=1;
    Last => "last", 1..=1;
    Item => "item", 2..=2;
    Nth => "nth", 2..=2;
    ReplaceNth => "replace_nth", 3..=3;
    Lookup => "lookup", 2..=2;
    Assoc => "assoc", 2..=2;
    Grouped => "grouped", 2..=2;
    Slice => "slice", 2..=3;
    Take => "take", 2..=2;
    Drop => "drop", 2..=2;
    Unique => "unique", 1..=1;
    Contains => "contains", 2..=2;
    Flatten => "flatten", 1..=1;
    Reverse => "reverse", 1..=1;
    Sort => "sort", 1..=1;
    Concat => "concat", 1..=usize::MAX;
    Zip => "zip", 2..=usize::MAX;

    // Text, formats and transformations.
    Str => "str", 1..=1;
    Upper => "upper", 1..=1;
    Lower => "lower", 1..=1;
    Trim => "trim", 1..=1;
    CharLen => "char_len", 1..=1;
    Wordcount => "wordcount", 1..=1;
    Split => "split", 2..=2;
    Join => "join", 2..=2;
    StartsWith => "starts_with", 2..=2;
    EndsWith => "ends_with", 2..=2;
    Substr => "substr", 2..=3;
    Truncate => "truncate", 2..=3;
    Replace => "replace", 3..=3;
    Fmt => "fmt", 1..=usize::MAX;
    RegexMatch => "regex_match", 2..=2;
    RegexExtract => "regex_extract", 2..=3;
    RegexReplace => "regex_replace", 3..=3;
    Strptime => "strptime", 2..=2;
    Strftime => "strftime", 2..=2;
    Base64 => "base64", 1..=1;
    Unbase64 => "unbase64", 1..=1;
    Md5 => "md5", 1..=1;
    Sha256 => "sha256", 1..=1;
}

pub(super) enum Resolved {
    Ordinary(Builtin),
    Array(higher_order::Operation),
}

impl Resolved {
    pub fn lookup(name: &str) -> Option<Self> {
        if let Some(builtin) = Builtin::lookup(name) {
            Some(Self::Ordinary(builtin))
        } else {
            higher_order::Operation::lookup(name).map(Self::Array)
        }
    }

    pub fn arity(&self) -> RangeInclusive<usize> {
        match *self {
            Self::Ordinary(op) => op.arity(),
            Self::Array(op) => op.signature().arity(),
        }
    }
}

/// Accepted argument counts for a built-in, before host overrides.
pub fn builtin_arity(name: &str) -> Option<RangeInclusive<usize>> {
    Resolved::lookup(name).map(|call| call.arity())
}

impl Builtin {
    pub fn is_regex(self) -> bool {
        matches!(
            self,
            Self::RegexMatch | Self::RegexExtract | Self::RegexReplace
        )
    }

    pub fn can_borrow_receiver(self) -> bool {
        matches!(self, Self::Item | Self::Nth | Self::Assoc | Self::Lookup)
    }

    // These queries can answer without materializing a lexically known lambda.
    pub fn on_known_lambda(self) -> Option<Value> {
        match self {
            Self::Type => Some(Text("lambda".into())),
            Self::IsFinite
            | Self::IsNaN
            | Self::IsInf
            | Self::IsNull
            | Self::IsInt
            | Self::IsFloat
            | Self::IsNumeric
            | Self::IsString
            | Self::IsList
            | Self::IsBool => Some(Bool(false)),
            _ => None,
        }
    }

    // A borrowed receiver skipped input cloning and charging at its use site.
    pub fn select(
        self,
        input: &Value,
        index: &Value,
        budget: &mut EvalState,
        borrowed: bool,
    ) -> Result<Value, Kind> {
        match self {
            Self::Lookup | Self::Assoc => {
                let Text(key) = index else {
                    return Err(Kind::Type);
                };
                lookup(input, key, self == Self::Assoc, budget)
            }
            Self::Item | Self::Nth => sequences::item(
                input,
                index,
                self == Self::Item,
                borrowed.then_some(budget),
            ),
            _ => unreachable!("not a selection operation"),
        }
    }

    // Arity is checked before a built-in call enters the executable tree.
    pub fn apply(
        self,
        values: Vec<Value>,
        budget: &mut EvalState,
        pattern: Option<&transform::Pattern>,
    ) -> Result<Value, Kind> {
        let args = values.as_slice();
        match self {
            Self::If => unreachable!("conditional branches are evaluated on demand"),
            Self::Default => {
                Ok(if truthy(&args[0]) { &args[0] } else { &args[1] }.clone())
            }
            Self::Type => Ok(Text(args[0].type_name().into())),
            Self::IsNull => Ok(Bool(matches!(args[0], Null))),
            Self::IsBool => Ok(Bool(matches!(args[0], Bool(_)))),
            Self::IsInt => Ok(Bool(matches!(args[0], Int(_)))),
            Self::IsFloat => Ok(Bool(matches!(args[0], Float(_)))),
            Self::IsNumeric => Ok(Bool(matches!(args[0], Int(_) | Float(_)))),
            Self::IsString => Ok(Bool(matches!(args[0], Text(_)))),
            Self::IsList => Ok(Bool(matches!(args[0], List(_)))),
            Self::IsEmpty => match &args[0] {
                List(v) => Ok(Bool(v.is_empty())),
                Text(v) => Ok(Bool(v.is_empty())),
                Null => Ok(Bool(true)),
                Int(_) | Float(_) | Bool(_) | DateTime(_) => Ok(Bool(false)),
                _ => Err(Kind::Type),
            },
            Self::Int => numeric::convert(Conversion::Integer, &args[0], budget),
            Self::Float => numeric::convert(Conversion::Float, &args[0], budget),
            Self::Ceil => numeric::convert(Conversion::Ceil, &args[0], budget),
            Self::Floor => numeric::convert(Conversion::Floor, &args[0], budget),
            Self::Round => numeric::convert(Conversion::Round, &args[0], budget),
            Self::Abs => numeric::abs(&args[0]),
            Self::Sqrt => numeric::unary_float(&args[0], f64::sqrt),
            Self::Sin | Self::SinRad => numeric::unary_float(&args[0], f64::sin),
            Self::SinDeg => numeric::unary_float(&args[0], |x| x.to_radians().sin()),
            Self::Cos => numeric::unary_float(&args[0], f64::cos),
            Self::Tan => numeric::unary_float(&args[0], f64::tan),
            Self::Exp => numeric::unary_float(&args[0], f64::exp),
            Self::Ln => numeric::unary_float(&args[0], f64::ln),
            Self::Log10 => numeric::unary_float(&args[0], f64::log10),
            Self::Pow => numeric::pow(&args[0], &args[1]),
            Self::IsInf => Ok(Bool(matches!(args[0], Float(n) if n.is_infinite()))),
            Self::IsNaN => Ok(Bool(args[0].is_nan())),
            Self::IsFinite => Ok(Bool(
                matches!(args[0], Int(_))
                    || matches!(args[0], Float(n) if n.is_finite()),
            )),
            Self::Sum | Self::Mean => numeric::aggregate(values, self == Self::Mean),
            Self::Min => numeric::extrema(values, Ordering::Less),
            Self::Max => numeric::extrema(values, Ordering::Greater),
            Self::Range => numeric::range(args, budget),
            Self::Count | Self::Len => sequences::length(&args[0], self == Self::Count),
            Self::First | Self::Last => {
                sequences::endpoint(&args[0], self == Self::First)
            }
            Self::Lookup | Self::Assoc | Self::Item | Self::Nth => {
                self.select(&args[0], &args[1], budget, false)
            }
            Self::ReplaceNth => sequences::replace_nth(args),
            Self::Grouped => sequences::grouped(&args[0], &args[1], budget),
            Self::Slice => sequences::slice(args),
            Self::Take | Self::Drop => {
                sequences::cut(&args[0], &args[1], self == Self::Take)
            }
            Self::Unique => sequences::unique(&args[0]),
            Self::Contains => sequences::contains(&args[0], &args[1]),
            Self::Flatten => sequences::flatten(&args[0]),
            Self::Reverse | Self::Sort => sequences::reorder(values, self == Self::Sort),
            Self::Concat => sequences::concat(args, budget),
            Self::Zip => sequences::zip(args, budget),
            Self::Str => stringify(&args[0], budget).map(Text),
            Self::Upper | Self::Lower | Self::Trim => {
                if matches!(args[0], Null) {
                    return Ok(Null);
                }
                let s = scalar_text(&args[0])?;
                let out = match self {
                    Self::Upper => s.to_uppercase(),
                    Self::Lower => s.to_lowercase(),
                    Self::Trim => s.trim().to_owned(),
                    _ => unreachable!(),
                };
                budget.spend(out.len())?;
                Ok(Text(out))
            }
            Self::CharLen => match &args[0] {
                Text(s) => Ok(Int(s.chars().count() as i64)),
                _ => Err(Kind::Type),
            },
            Self::Wordcount => match &args[0] {
                Text(s) => Ok(Int(s.split_whitespace().count() as i64)),
                _ => Err(Kind::Type),
            },
            Self::Split => {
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
            Self::Join => match args {
                [List(items), Text(sep)] => {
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
                [Null, Text(_)] => Ok(Null),
                _ => Err(Kind::Type),
            },
            Self::StartsWith | Self::EndsWith => match args {
                [Text(s), Text(part)] if self == Self::StartsWith => {
                    Ok(Bool(s.starts_with(part)))
                }
                [Text(s), Text(part)] => Ok(Bool(s.ends_with(part))),
                _ => Err(Kind::Type),
            },
            Self::Substr => {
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
            Self::Truncate => {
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
            Self::Replace => {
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
            Self::Fmt => format::render(args, &[], budget),
            Self::RegexMatch | Self::RegexExtract | Self::RegexReplace => {
                transform::pattern(self, args, budget, pattern)
            }
            Self::Strptime
            | Self::Strftime
            | Self::Base64
            | Self::Unbase64
            | Self::Md5
            | Self::Sha256 => transform::apply(self, args, budget),
        }
    }
}

//! Signatures and application of named built-ins.
mod numeric;
#[cfg(feature = "probability")]
mod probability;
mod sequences;
mod series;
mod text;

pub(super) use numeric::MappedNumbers;
pub(super) use sequences::{MemberIndex, contains};
pub(super) use series::{Series, integer_at};

use crate::{
    Kind, Value,
    Value::{Bool, Float, Int, List, Null, Text},
    diagnostic::EvalState,
    higher_order, transform,
    value::{Conversion, lookup, stringify},
};
use std::{cmp::Ordering, ops::RangeInclusive};

/// The two parts of a registered function's call signature. Only hosts with
/// an explicit option list receive an extra argument, even when it is empty.
pub(super) struct RegisteredSignature {
    pub positional: RangeInclusive<usize>,
    pub options: Option<&'static [&'static str]>,
}

// Option values stay in evaluation order. The corresponding indices point
// into the declaration, so an absent key never needs a sentinel value.
#[derive(Clone, Copy)]
pub(super) struct Options<'a> {
    indices: &'a [usize],
    values: &'a [Value],
}

impl<'a> Options<'a> {
    pub fn new(indices: &'a [usize], values: &'a [Value]) -> Self {
        debug_assert_eq!(indices.len(), values.len());
        Self { indices, values }
    }

    pub fn get(self, index: usize) -> Option<&'a Value> {
        self.indices
            .iter()
            .position(|&i| i == index)
            .map(|i| &self.values[i])
    }
}

macro_rules! builtins {
    ($kind:ident, $($op:ident => $name:literal, $arity:expr $(, $option:literal)*;)+
     $(#[$feature:meta] + $group:ident;)? ) => {
        #[derive(Clone, Copy, PartialEq, Eq)]
        pub(super) enum $kind {
            $($op,)+
            $(#[$feature] $group($group),)?
        }

        impl $kind {
            pub(super) fn lookup(name: &str) -> Option<Self> {
                match name {
                    $($name => Some(Self::$op),)+
                    _ => {
                        $(#[$feature] if let Some(op) = $group::lookup(name) {
                            return Some(Self::$group(op));
                        })?
                        None
                    }
                }
            }

            pub fn name(self) -> &'static str {
                match self {
                    $(Self::$op => $name,)+
                    $(#[$feature] Self::$group(op) => op.name(),)?
                }
            }

            fn signature(self) -> RegisteredSignature {
                match self {
                    $(Self::$op => RegisteredSignature {
                        positional: $arity,
                        options: builtins!(@options $($option)*),
                    },)+
                    $(#[$feature] Self::$group(op) => op.signature(),)?
                }
            }

            #[cfg(test)]
            pub const NAMES: &[&str] = &[$($name,)+];
        }
    };
    (@options) => { None };
    (@options $($option:literal)+) => { Some(&[$($option),+]) };
}

// These calls need their own executable nodes for branches and captures.
builtins! {
    Special,
    If => "if", 3..=3;
    Default => "default", 2..=2;
    Fmt => "fmt", 1..=usize::MAX;
}

builtins! {
    Builtin,
    // Evaluation and type queries.
    Type => "type", 1..=1;
    IsNull => "is_null", 1..=1;
    IsBool => "is_bool", 1..=1;
    IsInt => "is_int", 1..=1;
    IsFloat => "is_float", 1..=1;
    IsNumeric => "is_numeric", 1..=1;
    IsString => "is_string", 1..=1;
    IsList => "is_list", 1..=1;
    IsEmpty => "is_empty", 1..=1;
    ToList => "list", 1..=1;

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
    Range => "range", 2..=2, "step";

    // Lists and item counts.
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
    Window => "window", 2..=2, "step";
    Slice => "slice", 2..=2, "end";
    Take => "take", 2..=2;
    Drop => "drop", 2..=2;
    Unique => "unique", 1..=1;
    Frequency => "frequency", 1..=1;
    Contains => "contains", 2..=2;
    Flatten => "flatten", 1..=1;
    Reverse => "reverse", 1..=1;
    Sort => "sort", 1..=1;
    Concat => "concat", 1..=usize::MAX;
    Zip => "zip", 2..=usize::MAX;

    // Text conversion, rendering and dates.
    Str => "str", 1..=1;
    Join => "join", 2..=2;
    DateParse => "date:parse", 2..=2;
    DateFromRfc3339 => "date:from_rfc3339", 1..=1;
    DateFormat => "date:format", 2..=2;
    DateMake => "date:make", 3..=3;
    DateDaysInMonth => "date:days_in_month", 2..=2;
    DateWeekday => "date:weekday", 1..=1;
    DateAddSeconds => "date:add_seconds", 2..=2;
    DateFloor => "date:floor", 2..=2;
    DateYear => "date:year", 1..=1;
    DateMonth => "date:month", 1..=1;
    DateDay => "date:day", 1..=1;
    DateDayOfYear => "date:day_of_year", 1..=1;
    DateHour => "date:hour", 1..=1;
    DateMinute => "date:minute", 1..=1;
    DateSecond => "date:second", 1..=1;

    // Text operations always require the string namespace.
    Base64 => "str:base64", 1..=1;
    ByteLen => "str:byte_len", 1..=1;
    StrConcat => "str:concat", 1..=usize::MAX;
    StrContains => "str:contains", 2..=2;
    StrDrop => "str:drop", 2..=2;
    EndsWith => "str:ends_with", 2..=2;
    StrEq => "str:eq", 2..=2;
    StrGe => "str:ge", 2..=2;
    StrGt => "str:gt", 2..=2;
    StrIsEmpty => "str:is_empty", 1..=1;
    StrLe => "str:le", 2..=2;
    StrLen => "str:len", 1..=1;
    Lower => "str:lower", 1..=1;
    StrLt => "str:lt", 2..=2;
    StrMax => "str:max", 2..=2;
    Md5 => "str:md5", 1..=1;
    StrMin => "str:min", 2..=2;
    StrNe => "str:ne", 2..=2;
    Replace => "str:replace", 3..=3;
    StrReverse => "str:reverse", 1..=1;
    Sha256 => "str:sha256", 1..=1;
    Split => "str:split", 2..=2;
    StartsWith => "str:starts_with", 2..=2;
    Substr => "str:substr", 2..=2, "length";
    StrTake => "str:take", 2..=2;
    Trim => "str:trim", 1..=1;
    Truncate => "str:truncate", 2..=2, "suffix";
    Unbase64 => "str:unbase64", 1..=1;
    Upper => "str:upper", 1..=1;
    Wordcount => "str:wordcount", 1..=1;

    #[cfg(feature = "probability")] + Probability;
}

#[cfg(feature = "probability")]
builtins! {
    Probability,
    UniformPdf => "dist:uniform_pdf", 1..=1, "min", "max";
    UniformCdf => "dist:uniform_cdf", 1..=1, "min", "max", "upper_tail";
    UniformQuantile => "dist:uniform_quantile", 1..=1, "min", "max", "upper_tail";
    UniformSample => "dist:uniform_sample", 2..=2, "min", "max";
    NormalPdf => "dist:normal_pdf", 1..=1, "mean", "sd";
    NormalCdf => "dist:normal_cdf", 1..=1, "mean", "sd", "upper_tail";
    NormalQuantile => "dist:normal_quantile", 1..=1, "mean", "sd", "upper_tail";
    NormalSample => "dist:normal_sample", 2..=2, "mean", "sd";
    TPdf => "dist:t_pdf", 2..=2;
    TCdf => "dist:t_cdf", 2..=2, "upper_tail";
    TQuantile => "dist:t_quantile", 2..=2, "upper_tail";
    TSample => "dist:t_sample", 3..=3;

    BinomialPmf => "dist:binomial_pmf", 3..=3;
    BinomialCdf => "dist:binomial_cdf", 3..=3, "upper_tail";
    BinomialQuantile => "dist:binomial_quantile", 3..=3, "upper_tail";
    BinomialSample => "dist:binomial_sample", 4..=4;

    PoissonPmf => "dist:poisson_pmf", 2..=2;
    PoissonCdf => "dist:poisson_cdf", 2..=2, "upper_tail";
    PoissonQuantile => "dist:poisson_quantile", 2..=2, "upper_tail";
    PoissonSample => "dist:poisson_sample", 3..=3;

    ExponentialPdf => "dist:exponential_pdf", 2..=2;
    ExponentialCdf => "dist:exponential_cdf", 2..=2, "upper_tail";
    ExponentialQuantile => "dist:exponential_quantile", 2..=2, "upper_tail";
    ExponentialSample => "dist:exponential_sample", 3..=3;

    GammaPdf => "dist:gamma_pdf", 3..=3;
    GammaCdf => "dist:gamma_cdf", 3..=3, "upper_tail";
    GammaQuantile => "dist:gamma_quantile", 3..=3, "upper_tail";
    GammaSample => "dist:gamma_sample", 4..=4;

    BetaPdf => "dist:beta_pdf", 3..=3;
    BetaCdf => "dist:beta_cdf", 3..=3, "upper_tail";
    BetaQuantile => "dist:beta_quantile", 3..=3, "upper_tail";
    BetaSample => "dist:beta_sample", 4..=4;

    ChiSquarePdf => "dist:chi_square_pdf", 2..=2;
    ChiSquareCdf => "dist:chi_square_cdf", 2..=2, "upper_tail";
    ChiSquareQuantile => "dist:chi_square_quantile", 2..=2, "upper_tail";
    ChiSquareSample => "dist:chi_square_sample", 3..=3;

    FPdf => "dist:f_pdf", 3..=3;
    FCdf => "dist:f_cdf", 3..=3, "upper_tail";
    FQuantile => "dist:f_quantile", 3..=3, "upper_tail";
    FSample => "dist:f_sample", 4..=4;

    Median => "stat:median", 1..=1;
    Quantile => "stat:quantile", 2..=2;
    MedianAbsDev => "stat:median_abs_dev", 1..=1;
    Rank => "stat:rank", 1..=1;
    Var => "stat:var", 1..=1;
    Sd => "stat:sd", 1..=1;
    Cov => "stat:cov", 2..=2;
    Cor => "stat:cor", 2..=2;

    OneSampleT => "stat:one_sample_t_test", 1..=1, "mu", "alternative", "confidence";
    PairedT => "stat:paired_t_test", 2..=2, "mu", "alternative", "confidence";
    WelchT => "stat:welch_t_test", 2..=2, "mu", "alternative", "confidence";
    PearsonCor => "stat:pearson_cor_test", 2..=2, "alternative", "confidence";
    ExactBinomial => "stat:exact_binomial_test", 3..=3, "alternative", "confidence";
    ChiSquareIndependence => "stat:chi_square_independence_test", 1..=1, "correct";
    AdjustP => "stat:adjust_p", 1..=1, "method";
}

builtins! {
    RegexOp,
    Match => "str:regex_match", 2..=2;
    Extract => "str:regex_extract", 2..=2, "group";
    Replace => "str:regex_replace", 3..=3;
}

pub(super) enum ListQuery {
    Length,
    Empty,
    First,
    Last,
}

impl ListQuery {
    pub fn for_builtin(op: Builtin) -> Option<Self> {
        match op {
            Builtin::Len | Builtin::Count => Some(Self::Length),
            Builtin::IsEmpty => Some(Self::Empty),
            Builtin::First => Some(Self::First),
            Builtin::Last => Some(Self::Last),
            _ => None,
        }
    }
}

#[derive(Clone, Copy)]
pub(super) enum Resolved {
    Ordinary(Builtin),
    Regex(RegexOp),
    Special(Special),
    Array(higher_order::Operation),
}

impl Resolved {
    pub fn lookup(name: &str) -> Option<Self> {
        let name = match name.split_once(':') {
            Some(("std", member)) if !member.contains(':') => member,
            Some(("str" | "date", _)) => name,
            #[cfg(feature = "probability")]
            Some(("dist" | "stat", _)) => name,
            Some(_) => return None,
            None => name,
        };
        if let Some(builtin) = Builtin::lookup(name) {
            Some(Self::Ordinary(builtin))
        } else if let Some(regex) = RegexOp::lookup(name) {
            Some(Self::Regex(regex))
        } else if let Some(special) = Special::lookup(name) {
            Some(Self::Special(special))
        } else {
            higher_order::Operation::lookup(name).map(Self::Array)
        }
    }

    pub fn signature(&self) -> RegisteredSignature {
        match *self {
            Self::Ordinary(op) => op.signature(),
            Self::Regex(op) => op.signature(),
            Self::Special(op) => op.signature(),
            Self::Array(op) => RegisteredSignature {
                positional: op.signature().arity(),
                options: None,
            },
        }
    }
}

/// Named options accepted by a built-in, before host overrides. Each option
/// is independent of the required positional count in [builtin_arity].
/// Both `window` and `std:window` accept `step`. String functions require
/// their full names, e.g. `str:substr` accepts `length`. With `probability`,
/// `dist:normal_quantile` accepts `mean`, `sd` and `upper_tail` in any order.
/// This function lists them in declaration order.
pub fn builtin_named_arguments(name: &str) -> Option<&'static [&'static str]> {
    Resolved::lookup(name)?.signature().options
}

/// Accepted positional argument counts for a built-in, before host overrides.
/// The `std:` prefix is optional. The `str:` and `date:` prefixes are required,
/// so `str:upper` takes one argument and `upper` and `std:upper` return `None`.
/// `date:now` is registered by a standard environment and always returns
/// `None` here. The `probability` feature enables fully qualified `dist:`
/// and `stat:` names. When disabled this function returns `None` for them.
pub fn builtin_arity(name: &str) -> Option<RangeInclusive<usize>> {
    Resolved::lookup(name).map(|call| call.signature().positional)
}

impl Builtin {
    pub fn is_series(self) -> bool {
        matches!(self, Self::Range | Self::Window | Self::Zip)
    }

    pub fn can_fold(self) -> bool {
        #[cfg(feature = "probability")]
        if let Self::Probability(op) = self {
            return op.can_fold();
        }
        !self.is_series() && self != Self::Split
    }

    pub fn series(
        self,
        args: &[Value],
        budget: &mut EvalState,
    ) -> Result<Option<Series>, Kind> {
        match self {
            Self::Range => Series::range(args, budget).map(Some),
            Self::Window => Series::window(args, budget),
            Self::Zip => Series::zip(args, budget).map(Some),
            _ => unreachable!("expected a series producer"),
        }
    }

    // These queries can answer without materializing a lexically known lambda.
    pub fn on_known_lambda(self) -> Option<Value> {
        match self {
            Self::Type => Some(Text("lambda".into())),
            Self::Len => Some(Int(1)),
            Self::IsEmpty
            | Self::IsFinite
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

    // Arity is checked before a built-in call enters the executable tree.
    pub fn apply(
        self,
        args: &mut [Value],
        indices: &[usize],
        budget: &mut EvalState,
    ) -> Result<Value, Kind> {
        let (positional, supplied) = args.split_at(args.len() - indices.len());
        let options = Options::new(indices, supplied);
        match self {
            #[cfg(feature = "probability")]
            Self::Probability(op) => op.apply(positional, options, budget),
            Self::Type => Ok(Text(args[0].type_name().into())),
            Self::IsNull => Ok(Bool(matches!(args[0], Null))),
            Self::IsBool => Ok(Bool(matches!(args[0], Bool(_)))),
            Self::IsInt => Ok(Bool(matches!(args[0], Int(_)))),
            Self::IsFloat => Ok(Bool(matches!(args[0], Float(_)))),
            Self::IsNumeric => Ok(Bool(matches!(args[0], Int(_) | Float(_)))),
            Self::IsString => Ok(Bool(matches!(args[0], Text(_)))),
            Self::IsList => Ok(Bool(matches!(args[0], List(_)))),
            Self::IsEmpty => Ok(Bool(sequences::item_count(&args[0]) == 0)),
            Self::ToList => match std::mem::replace(&mut args[0], Null) {
                Null => Ok(List([].into())),
                list @ List(_) => Ok(list),
                value => {
                    budget.spend(1)?;
                    Ok(List([value].into()))
                }
            },
            Self::Int => numeric::convert(Conversion::Integer, &args[0], budget),
            Self::Float => numeric::convert(Conversion::Float, &args[0], budget),
            Self::Ceil => numeric::rounding(Conversion::Ceil, &args[0], budget),
            Self::Floor => numeric::rounding(Conversion::Floor, &args[0], budget),
            Self::Round => numeric::rounding(Conversion::Round, &args[0], budget),
            Self::Abs => numeric::abs(&args[0]),
            Self::Sqrt => numeric::unary_float(&args[0], f64::sqrt),
            Self::Sin | Self::SinRad => numeric::unary_float(&args[0], f64::sin),
            Self::SinDeg => numeric::unary_float(&args[0], numeric::sin_deg),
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
            Self::Sum | Self::Mean => {
                numeric::aggregate(&args[0], self == Self::Mean, budget)
            }
            Self::Min => numeric::extrema(args, Ordering::Less, budget),
            Self::Max => numeric::extrema(args, Ordering::Greater, budget),
            Self::Range | Self::Window | Self::Zip => {
                Ok(self.series(args, budget)?.map_or(Null, Series::materialize))
            }
            Self::Len => Ok(Int(sequences::item_count(&args[0]) as i64)),
            Self::Count => match &args[0] {
                List(items) => Ok(Int(items.len() as i64)),
                _ => Err(Kind::Type),
            },
            Self::First | Self::Last => {
                sequences::endpoint(&args[0], self == Self::First)
            }
            Self::Lookup | Self::Assoc => {
                let Text(key) = &args[1] else {
                    return Err(Kind::Type);
                };
                lookup(&args[0], key, self == Self::Assoc, budget)
            }
            Self::Item | Self::Nth => {
                sequences::item(&args[0], &args[1], self == Self::Item)
            }
            Self::ReplaceNth => sequences::replace_nth(args, budget),
            Self::Grouped => sequences::grouped(&args[0], &args[1], budget),
            Self::Slice => sequences::slice(args, budget),
            Self::Take | Self::Drop => {
                sequences::cut(&args[0], &args[1], self == Self::Take, budget)
            }
            Self::Unique => sequences::unique(&args[0], budget),
            Self::Frequency => sequences::frequency(&args[0], budget),
            Self::Contains => sequences::contains(&args[0], &args[1], budget, None),
            Self::Flatten => sequences::flatten(&args[0], budget),
            Self::Reverse | Self::Sort => sequences::reorder(
                std::mem::replace(&mut args[0], Null),
                self == Self::Sort,
                budget,
            ),
            Self::Concat => sequences::concat(args, budget),
            Self::StrConcat => text::concat(args, budget),
            Self::StrContains => text::contains(args, budget),
            Self::StrIsEmpty => Ok(Bool(text::require(&args[0])?.is_empty())),
            Self::StrLen => Ok(Int(text::require(&args[0])?.char_len() as i64)),
            Self::ByteLen => Ok(Int(text::require(&args[0])?.len() as i64)),
            Self::StrEq => Ok(Bool(text::compare(args, budget)?.is_eq())),
            Self::StrNe => Ok(Bool(text::compare(args, budget)?.is_ne())),
            Self::StrLt => Ok(Bool(text::compare(args, budget)?.is_lt())),
            Self::StrLe => Ok(Bool(text::compare(args, budget)?.is_le())),
            Self::StrGt => Ok(Bool(text::compare(args, budget)?.is_gt())),
            Self::StrGe => Ok(Bool(text::compare(args, budget)?.is_ge())),
            Self::StrMin => text::extrema(args, Ordering::Less, budget),
            Self::StrMax => text::extrema(args, Ordering::Greater, budget),
            Self::StrReverse => text::reverse(&args[0], budget),
            Self::StrTake => text::substr(&args[0], &Int(0), Some(&args[1]), budget),
            Self::StrDrop | Self::Substr => {
                text::substr(&positional[0], &positional[1], options.get(0), budget)
            }
            Self::Str => stringify(&args[0], budget).map(|s| Text(s.into())),
            Self::Upper => text::map_text(&args[0], str::to_uppercase, budget),
            Self::Lower => text::map_text(&args[0], str::to_lowercase, budget),
            Self::Trim => text::map_text(&args[0], text::trim, budget),
            Self::Wordcount => text::wordcount(&args[0], budget),
            Self::Split => text::split(args, budget),
            Self::Join => text::join(args, budget),
            Self::StartsWith | Self::EndsWith => {
                text::has_affix(args, self == Self::StartsWith, budget)
            }
            Self::Truncate => text::truncate(args, budget),
            Self::Replace => text::replace(args, budget),
            Self::DateParse => transform::date_parse(args, budget),
            Self::DateFromRfc3339 => transform::date_from_rfc3339(args, budget),
            Self::DateFormat => transform::date_format(args, budget),
            Self::DateMake => transform::date_make(args),
            Self::DateDaysInMonth => transform::date_days_in_month(args),
            Self::DateWeekday => transform::date_weekday(args),
            Self::DateAddSeconds => transform::date_add_seconds(args),
            Self::DateFloor => transform::date_floor(args, budget),
            Self::DateYear => transform::date_year(args),
            Self::DateMonth => transform::date_month(args),
            Self::DateDay => transform::date_day(args),
            Self::DateDayOfYear => transform::date_day_of_year(args),
            Self::DateHour => transform::date_hour(args),
            Self::DateMinute => transform::date_minute(args),
            Self::DateSecond => transform::date_second(args),
            Self::Base64 => transform::base64(&args[0], budget),
            Self::Unbase64 => transform::unbase64(&args[0], budget),
            Self::Md5 => transform::md5(&args[0], budget),
            Self::Sha256 => transform::sha256(&args[0], budget),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn option_indices_retain_omissions_and_explicit_nulls() {
        let args = [Int(3), Null];
        let options = Options::new(&[2, 0], &args);
        assert_eq!(options.get(0), Some(&Null));
        assert_eq!(options.get(1), None);
        assert_eq!(options.get(2), Some(&Int(3)));
        let options = Options::new(&[2], &args[..1]);
        assert_eq!(options.get(0), None);
        assert_eq!(options.get(2), Some(&Int(3)));
    }
}

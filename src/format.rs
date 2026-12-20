use super::{
    EvalState, EvaluationReason, FormatError, Kind, LimitReason, Value, Value::*,
};
use std::iter::Peekable;
use std::str::Chars;

enum SpecError {
    Limit,
    Syntax(FormatError),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum TypeCode {
    Default,
    Binary,
    Octal,
    LowerHex,
    UpperHex,
    LowerExp,
    UpperExp,
    Decimal,
    Fixed,
    Debug,
    Unknown,
}

struct Specifier {
    fill: char,
    align: Option<char>,
    plus: bool,
    alt: bool,
    zero: bool,
    width: usize,
    precision: Option<usize>,
    code: TypeCode,
}

impl Specifier {
    fn parse(spec: &str, limit: usize) -> Result<Self, SpecError> {
        let mut chars = spec.chars().peekable();
        let mut fill = ' ';
        if matches!(chars.clone().nth(1), Some('<' | '>' | '^')) {
            fill = chars.next().unwrap();
        }
        let align = chars.next_if(|c| matches!(c, '<' | '>' | '^'));
        let plus = chars.next_if(|c| matches!(c, '+' | '-')) == Some('+');
        let alt = chars.next_if_eq(&'#').is_some();
        let zero = chars.peek() == Some(&'0') && align.is_none();
        let width = digits(&mut chars, limit)?;
        let precision = if chars.next_if_eq(&'.').is_some() {
            if !chars.peek().is_some_and(char::is_ascii_digit) {
                return Err(SpecError::Syntax(FormatError::MissingPrecision));
            }
            Some(digits(&mut chars, limit)?)
        } else {
            None
        };
        let code = match chars.next() {
            None => TypeCode::Default,
            Some('b') => TypeCode::Binary,
            Some('o') => TypeCode::Octal,
            Some('x') => TypeCode::LowerHex,
            Some('X') => TypeCode::UpperHex,
            Some('e') => TypeCode::LowerExp,
            Some('E') => TypeCode::UpperExp,
            Some('d' | 'i') => TypeCode::Decimal,
            Some('f' | 'g' | 'G') => TypeCode::Fixed,
            Some('?') => TypeCode::Debug,
            Some(_) => TypeCode::Unknown,
        };
        if chars.next().is_some() {
            return Err(SpecError::Syntax(FormatError::TrailingSpecifier));
        }
        Ok(Self {
            fill,
            align,
            plus,
            alt,
            zero,
            width,
            precision,
            code,
        })
    }
}

fn digits(chars: &mut Peekable<Chars<'_>>, limit: usize) -> Result<usize, SpecError> {
    let mut n = 0usize;
    while let Some(c) = chars.next_if(char::is_ascii_digit) {
        // Inspection accepts any magnitude for width and precision.
        n = n
            .saturating_mul(10)
            .saturating_add((c as u8 - b'0') as usize);
        if n > limit {
            return Err(SpecError::Limit);
        }
    }
    Ok(n)
}

pub(super) fn specifier_problem(spec: &str) -> Option<FormatError> {
    match Specifier::parse(spec, usize::MAX) {
        Ok(spec) if spec.code == TypeCode::Unknown => Some(FormatError::UnknownTypeCode),
        Err(SpecError::Syntax(problem)) => Some(problem),
        _ => None,
    }
}

pub(super) fn field(
    v: &Value,
    spec: &str,
    offset: usize,
    budget: &mut EvalState,
) -> Result<String, Kind> {
    let fail = |budget: &mut EvalState, kind, problem| {
        budget.failure(
            kind,
            EvaluationReason::Format {
                problem,
                template_offset: Some(offset),
            },
        )
    };
    let unsupported = FormatError::UnsupportedSpecifier(v.type_name());
    let Specifier {
        fill,
        align,
        plus,
        alt,
        zero,
        width,
        precision,
        code,
    } = Specifier::parse(spec, budget.remaining).map_err(|err| match err {
        SpecError::Limit => budget.limit(LimitReason::Work),
        SpecError::Syntax(problem) => fail(budget, Kind::Syntax, problem),
    })?;
    use TypeCode::*;
    let mut out = match v {
        Int(n) => {
            let (prefix, mut val) = match code {
                Binary => ("0b", format!("{n:b}")),
                Octal => ("0o", format!("{n:o}")),
                LowerHex => ("0x", format!("{n:x}")),
                UpperHex => ("0X", format!("{n:X}")),
                LowerExp => ("", format!("{n:e}")),
                UpperExp => ("", format!("{n:E}")),
                Default | Decimal | Debug => ("", n.to_string()),
                _ => return Err(fail(budget, Kind::Syntax, unsupported)),
            };
            if alt {
                val.insert_str(0, prefix)
            }
            if plus && *n >= 0 {
                val.insert(0, '+')
            }
            let head = usize::from(val.starts_with(['+', '-']))
                + if alt { prefix.len() } else { 0 };
            let zeros = precision.unwrap_or(0).saturating_sub(val.len() - head);
            val.insert_str(head, &"0".repeat(zeros));
            val
        }
        Float(f) => {
            let p = precision.unwrap_or(6);
            // Rust formatting stores the precision in a u16.
            if p > u16::MAX as usize {
                return Err(budget.limit(LimitReason::Precision));
            }
            let mut val = match code {
                LowerExp => format!("{f:.p$e}"),
                UpperExp => format!("{f:.p$E}"),
                Debug => format!("{f:?}"),
                Default | Fixed => format!("{f:.p$}"),
                _ => return Err(fail(budget, Kind::Syntax, unsupported)),
            };
            if !f.is_finite() {
                val = v.to_string();
            }
            if plus && !f.is_sign_negative() {
                val.insert(0, '+')
            }
            val
        }
        Text(s) if code == Default => {
            s.chars().take(precision.unwrap_or(usize::MAX)).collect()
        }
        Bool(b) if code == Default => b.to_string(),
        Null if code == Default => String::new(),
        _ => {
            let problem = match v {
                Text(_) | Bool(_) | Null => unsupported,
                _ => FormatError::ArgumentType(v.type_name()),
            };
            return Err(fail(budget, Kind::Type, problem));
        }
    };
    let pad = width.saturating_sub(out.chars().count());
    if out.len() + pad * fill.len_utf8() > budget.remaining {
        return Err(budget.limit(LimitReason::Work));
    }
    if zero && v.is_numeric() {
        let sign = usize::from(out.starts_with(['+', '-']));
        let prefix = if alt && matches!(code, Binary | Octal | LowerHex | UpperHex) {
            2
        } else {
            0
        };
        out.insert_str(sign + prefix, &"0".repeat(pad));
        return Ok(out);
    }
    let left = match align {
        None if v.is_numeric() => pad,
        Some('>') => pad,
        Some('^') => pad / 2,
        _ => 0,
    };
    out.insert_str(0, &fill.to_string().repeat(left));
    out.extend(std::iter::repeat_n(fill, pad - left));
    Ok(out)
}

// Charge escaped bytes and punctuation before growing the output.
struct Output<'a> {
    text: String,
    budget: &'a mut EvalState,
}

impl std::fmt::Write for Output<'_> {
    fn write_str(&mut self, part: &str) -> std::fmt::Result {
        self.budget.spend(part.len()).map_err(|_| std::fmt::Error)?;
        self.text.push_str(part);
        Ok(())
    }
}

pub(super) fn structured(v: &Value, budget: &mut EvalState) -> Result<String, Kind> {
    let mut out = Output {
        text: String::new(),
        budget,
    };
    out.value(v).map_err(|_| Kind::Limit)?;
    Ok(out.text)
}

impl Output<'_> {
    fn quoted(&mut self, s: &str) -> std::fmt::Result {
        use std::fmt::Write;
        self.write_char('"')?;
        for ch in s.chars() {
            match ch {
                '"' | '\\' => write!(self, "\\{ch}")?,
                '\n' => self.write_str("\\n")?,
                '\r' => self.write_str("\\r")?,
                '\t' => self.write_str("\\t")?,
                c if c.is_control() => write!(self, "\\u{:04x}", c as u32)?,
                c => self.write_char(c)?,
            }
        }
        self.write_char('"')
    }

    fn value(&mut self, v: &Value) -> std::fmt::Result {
        use std::fmt::Write;
        match v {
            List(items) => {
                self.write_char('[')?;
                for (i, item) in items.iter().enumerate() {
                    if i > 0 {
                        self.write_char(',')?;
                    }
                    self.value(item)?;
                }
                self.write_char(']')
            }
            Text(s) => self.quoted(s),
            DateTime(d) => self.quoted(&d.to_rfc3339()),
            Float(n) if n.is_finite() => write!(self, "{n:?}"),
            _ => write!(self, "{v}"),
        }
    }
}

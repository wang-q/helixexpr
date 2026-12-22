use super::{
    EvaluationReason, FormatError, Kind, LimitReason, Value, Value::*,
    diagnostic::EvalState, value,
};
use std::borrow::Cow;
use std::iter::Peekable;
use std::str::Chars;

type TemplateProblem = (Kind, FormatError, usize);

struct Template<'a> {
    remaining: &'a str,
    len: usize,
}

struct Field<'a> {
    key: &'a str,
    spec: Option<&'a str>,
}

impl<'a> Field<'a> {
    fn capture(&self) -> Option<&'a str> {
        self.key.starts_with('@').then_some(self.key)
    }
}

impl<'a> Template<'a> {
    fn new(source: &'a str) -> Self {
        Self {
            remaining: source,
            len: source.len(),
        }
    }

    // The renderer charges literal text before reading the next placeholder.
    fn next_prefix(&mut self) -> (&'a str, Option<usize>) {
        if let Some((prefix, tail)) = self.remaining.split_once('%') {
            self.remaining = tail;
            (prefix, Some(self.len - tail.len() - 1))
        } else {
            (std::mem::take(&mut self.remaining), None)
        }
    }

    // Consume a placeholder after its leading percent. None denotes a literal percent.
    fn read_field(&mut self) -> Result<Option<Field<'a>>, FormatError> {
        let close = match self.remaining.as_bytes().first() {
            Some(b'%') => {
                self.remaining = &self.remaining[1..];
                return Ok(None);
            }
            Some(b'(') => ')',
            Some(b'[') => ']',
            Some(b'{') => '}',
            _ => return Err(FormatError::ExpectedDelimiter),
        };
        let (field, after) = self.remaining[1..]
            .split_once(close)
            .ok_or(FormatError::MissingClose(close))?;
        self.remaining = after;
        let (key, spec) = field
            .split_once(':')
            .map_or((field, None), |(k, s)| (k, Some(s)));
        Ok(Some(Field { key, spec }))
    }
}

/// Capture keys and their byte positions in the decoded literal. The parser
/// resolves them in the caller's scope and maps positions back to source.
pub(super) fn captures(source: &str) -> impl Iterator<Item = (usize, &str)> {
    let mut template = Template::new(source);
    std::iter::from_fn(move || {
        loop {
            let percent = template.next_prefix().1?;
            if let Some(key) = template
                .read_field()
                .ok()?
                .and_then(|field| field.capture())
            {
                // The percent and opening delimiter each take one byte.
                return Some((percent + 2, key));
            }
        }
    })
    .fuse()
}

// Explicit positions do not advance the counter for sequential fields.
fn argument_index(
    key: &str,
    next: &mut usize,
    count: usize,
) -> Result<usize, (Kind, FormatError)> {
    let position = if key.is_empty() {
        *next += 1;
        *next
    } else {
        if !key.bytes().all(|b| b.is_ascii_digit()) {
            return Err((Kind::Syntax, FormatError::InvalidPosition));
        }
        key.parse::<usize>()
            .map_err(|_| (Kind::Bounds, FormatError::InvalidPosition))?
    };
    match position {
        0 => Err((Kind::Bounds, FormatError::InvalidPosition)),
        p if p > count => Err((Kind::Arity, FormatError::MissingArgument(p))),
        p => Ok(p - 1),
    }
}

pub(super) fn check_template(source: &str, count: usize) -> Result<(), TemplateProblem> {
    let mut template = Template::new(source);
    let mut next = 0;
    while let Some(offset) = template.next_prefix().1 {
        let Some(field) = template
            .read_field()
            .map_err(|problem| (Kind::Syntax, problem, offset))?
        else {
            continue;
        };
        if field.capture().is_none() {
            argument_index(field.key, &mut next, count)
                .map_err(|(kind, problem)| (kind, problem, offset))?;
        }
        if let Some(problem) = field.spec.and_then(specifier_problem) {
            return Err((Kind::Syntax, problem, offset));
        }
    }
    Ok(())
}

/// Only literal call sites own a cache. None in an initialized cache
/// selects streaming parsing (malformed or unusually long templates).
pub(super) type Cache = std::sync::OnceLock<Option<Box<[Step]>>>;

#[derive(Debug)]
pub(super) struct Step {
    offset: usize,
    after: usize,
    field: Option<Placeholder>,
}

#[derive(Clone, Copy, Debug)]
struct Placeholder {
    index: usize,
    spec: Option<Specifier>,
}

// Values are supplied in two consecutive groups: positional arguments
// followed by one capture per written reference, including repetitions.
struct Scanner<'a> {
    template: Template<'a>,
    next: usize,
    positional: usize,
    capture: usize,
    total: usize,
}

impl<'a> Scanner<'a> {
    fn new(source: &'a str, positional: usize, total: usize) -> Self {
        Self {
            template: Template::new(source),
            next: 0,
            positional,
            capture: positional,
            total,
        }
    }

    fn read(
        &mut self,
        offset: usize,
        budget: &mut EvalState,
    ) -> Result<Option<Placeholder>, Kind> {
        let Some(field) = self
            .template
            .read_field()
            .map_err(|problem| failure(budget, offset, Kind::Syntax, problem))?
        else {
            return Ok(None);
        };
        let index = if field.capture().is_some() {
            if self.capture >= self.total {
                return Err(failure(
                    budget,
                    offset,
                    Kind::Syntax,
                    FormatError::MissingCapture,
                ));
            }
            let index = self.capture;
            self.capture += 1;
            index
        } else {
            argument_index(field.key, &mut self.next, self.positional)
                .map_err(|(kind, problem)| failure(budget, offset, kind, problem))?
        };
        let spec = field
            .spec
            .map(|spec| Specifier::parse(spec, budget.remaining))
            .transpose()
            .map_err(|err| match err {
                SpecError::Limit => budget.limit(LimitReason::Work),
                SpecError::Syntax(problem) => {
                    failure(budget, offset, Kind::Syntax, problem)
                }
            })?;
        Ok(Some(Placeholder { index, spec }))
    }

    fn prepare(mut self) -> Option<Box<[Step]>> {
        // Bound retained metadata per literal. Larger templates remain valid.
        const MAX_STEPS: usize = 512;
        let mut steps = Vec::new();
        let mut budget = EvalState::new(crate::diagnostic::LIMIT);
        while let Some(offset) = self.template.next_prefix().1 {
            if steps.len() == MAX_STEPS {
                return None;
            }
            let field = self.read(offset, &mut budget).ok()?;
            steps.push(Step {
                offset,
                after: self.template.len - self.template.remaining.len(),
                field,
            });
        }
        Some(steps.into_boxed_slice())
    }
}

fn failure(
    budget: &mut EvalState,
    offset: usize,
    kind: Kind,
    problem: FormatError,
) -> Kind {
    budget.failure(
        kind,
        EvaluationReason::Format {
            problem,
            template_offset: Some(offset),
        },
    )
}

pub(super) fn render(
    args: &[Value],
    explicit: usize,
    cache: Option<&Cache>,
    budget: &mut EvalState,
) -> Result<Value, Kind> {
    let [Text(source), values @ ..] = args else {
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
    budget.spend(source.len())?;
    let scanner = || Scanner::new(source, explicit - 1, values.len());
    let mut prepared =
        cache.and_then(|cache| cache.get_or_init(|| scanner().prepare()).as_deref());
    let mut input = scanner();
    let mut start = 0;
    let mut out = String::new();
    loop {
        let (offset, field) = match prepared {
            Some([step, rest @ ..]) => {
                budget.append_text(&mut out, &source[start..step.offset])?;
                start = step.after;
                prepared = Some(rest);
                (step.offset, step.field)
            }
            Some([]) => {
                budget.append_text(&mut out, &source[start..])?;
                break;
            }
            None => {
                let (prefix, offset) = input.template.next_prefix();
                budget.append_text(&mut out, prefix)?;
                let Some(offset) = offset else { break };
                (offset, input.read(offset, budget)?)
            }
        };
        let Some(Placeholder { index, spec }) = field else {
            budget.append_text(&mut out, "%")?;
            continue;
        };
        let arg = &values[index];
        let rendered = if let Some(spec) = spec {
            render_field(arg, spec, offset, budget)?
        } else {
            value::output_text(arg).map_err(|kind| {
                failure(
                    budget,
                    offset,
                    kind,
                    FormatError::ArgumentType(arg.type_name()),
                )
            })?
        };
        budget.append_text(&mut out, &rendered)?;
    }
    Ok(Text(out.into()))
}

enum SpecError {
    Limit,
    Syntax(FormatError),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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

#[derive(Clone, Copy, Debug)]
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

fn specifier_problem(spec: &str) -> Option<FormatError> {
    match Specifier::parse(spec, usize::MAX) {
        Ok(spec) if spec.code == TypeCode::Unknown => Some(FormatError::UnknownTypeCode),
        Err(SpecError::Syntax(problem)) => Some(problem),
        _ => None,
    }
}

fn render_field<'a>(
    v: &'a Value,
    spec: Specifier,
    offset: usize,
    budget: &mut EvalState,
) -> Result<Cow<'a, str>, Kind> {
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
    } = spec;
    // A prepared specifier must pass the same checks as a newly parsed
    // one, with the budget remaining after the literal prefix.
    if width > budget.remaining || precision.is_some_and(|n| n > budget.remaining) {
        return Err(budget.limit(LimitReason::Work));
    }
    use TypeCode::*;
    let mut out: Cow<str> = match v {
        Int(n) => {
            let (prefix, mut val) = match code {
                Binary => ("0b", format!("{n:b}")),
                Octal => ("0o", format!("{n:o}")),
                LowerHex => ("0x", format!("{n:x}")),
                UpperHex => ("0X", format!("{n:X}")),
                LowerExp => ("", format!("{n:e}")),
                UpperExp => ("", format!("{n:E}")),
                Default | Decimal | Debug => ("", n.to_string()),
                _ => return Err(failure(budget, offset, Kind::Syntax, unsupported)),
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
            val.into()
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
                _ => return Err(failure(budget, offset, Kind::Syntax, unsupported)),
            };
            if !f.is_finite() {
                val = v.to_string();
            }
            if plus && !f.is_sign_negative() {
                val.insert(0, '+')
            }
            val.into()
        }
        Text(s) if code == Default => {
            // Keep even an oversized literal borrowed until the byte check.
            let end = match precision {
                Some(n) if n < s.char_len() => s.char_indices().nth(n).unwrap().0,
                _ => s.len(),
            };
            Cow::Borrowed(&s[..end])
        }
        Bool(b) if code == Default => b.to_string().into(),
        Null if code == Default => Cow::Borrowed(""),
        _ => {
            let problem = match v {
                Text(_) | Bool(_) | Null => unsupported,
                _ => FormatError::ArgumentType(v.type_name()),
            };
            return Err(failure(budget, offset, Kind::Type, problem));
        }
    };
    let chars = match v {
        Text(s) => s.char_len().min(precision.unwrap_or(usize::MAX)),
        _ => out.len(), // All other fields contain ASCII only.
    };
    let pad = width.saturating_sub(chars);
    if out.len() + pad * fill.len_utf8() > budget.remaining {
        return Err(budget.limit(LimitReason::Work));
    }
    if pad == 0 {
        return Ok(out);
    }
    if zero && v.is_numeric() {
        let sign = usize::from(out.starts_with(['+', '-']));
        let prefix = if alt && matches!(code, Binary | Octal | LowerHex | UpperHex) {
            2
        } else {
            0
        };
        out.to_mut().insert_str(sign + prefix, &"0".repeat(pad));
        return Ok(out);
    }
    let left = match align {
        None if v.is_numeric() => pad,
        Some('>') => pad,
        Some('^') => pad / 2,
        _ => 0,
    };
    out.to_mut().insert_str(0, &fill.to_string().repeat(left));
    out.to_mut().extend(std::iter::repeat_n(fill, pad - left));
    Ok(out)
}

// Stop before extending an oversized output. A formatter may also reject
// its own input (for example, an invalid strftime directive).
pub(super) struct Output<'a> {
    text: String,
    budget: &'a mut EvalState,
    error: Kind,
}

impl std::fmt::Write for Output<'_> {
    fn write_str(&mut self, part: &str) -> std::fmt::Result {
        self.budget
            .append_text(&mut self.text, part)
            .map_err(|kind| {
                self.error = kind;
                std::fmt::Error
            })
    }
}

pub(super) fn bounded(
    budget: &mut EvalState,
    render: impl FnOnce(&mut Output<'_>) -> std::fmt::Result,
) -> Result<String, Kind> {
    let mut out = Output {
        text: String::new(),
        budget,
        error: Kind::Domain,
    };
    render(&mut out).map_err(|_| out.error)?;
    Ok(out.text)
}

pub(super) fn structured(v: &Value, budget: &mut EvalState) -> Result<String, Kind> {
    bounded(budget, |out| out.value(v))
}

impl Output<'_> {
    fn plain_segment(&mut self, text: &str) -> std::fmt::Result {
        use std::fmt::Write;
        if text.is_empty() {
            return Ok(());
        }
        if text.len() <= self.budget.remaining {
            return self.write_str(text);
        }
        // Keep the exact work charged before the first scalar that cannot fit.
        for ch in text.chars() {
            self.write_char(ch)?;
        }
        Ok(())
    }

    fn quoted(&mut self, s: &str) -> std::fmt::Result {
        use std::fmt::Write;
        self.write_char('"')?;
        if s.len() > 64 && s.len() <= self.budget.remaining {
            // Leave room for the closing quote and any enclosing brackets.
            self.text.reserve(s.len() + crate::MAX_DEPTH + 1);
        }
        let mut start = 0;
        for (i, ch) in s.char_indices() {
            if !ch.is_control() && !matches!(ch, '"' | '\\') {
                continue;
            }
            self.plain_segment(&s[start..i])?;
            match ch {
                '"' | '\\' => {
                    let escape = if ch == '"' { "\\\"" } else { "\\\\" };
                    if self.budget.remaining >= 2 {
                        self.write_str(escape)?;
                    } else {
                        // At one remaining byte retain the leading backslash.
                        self.write_char('\\')?;
                        self.write_char(ch)?;
                    }
                }
                '\n' => self.write_str("\\n")?,
                '\r' => self.write_str("\\r")?,
                '\t' => self.write_str("\\t")?,
                c => write!(self, "\\u{:04x}", c as u32)?,
            }
            start = i + ch.len_utf8();
        }
        self.plain_segment(&s[start..])?;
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

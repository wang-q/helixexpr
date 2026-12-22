//! Dates, text encodings, digests and regular expressions.
use crate::{
    Kind, LimitReason, SharedText, Value, Value::*, diagnostic::EvalState,
    value::exact_index,
};
use base64::{Engine, engine::general_purpose::STANDARD};
use chrono::{
    Utc,
    format::{Fixed, Item, Numeric, Parsed, StrftimeItems, parse_and_remainder},
};
use sha2::{Digest, Sha256};

fn text(input: &Value) -> Result<&str, Kind> {
    match input {
        Text(s) => Ok(s),
        _ => Err(Kind::Type),
    }
}

fn scan<'a>(input: &'a Value, budget: &mut EvalState) -> Result<&'a str, Kind> {
    let s = text(input)?;
    budget.spend(s.len())?;
    Ok(s)
}

pub(super) fn md5(input: &Value, budget: &mut EvalState) -> Result<Value, Kind> {
    let s = scan(input, budget)?;
    budget.output(format!("{:x}", md5::compute(s)))
}

pub(super) fn sha256(input: &Value, budget: &mut EvalState) -> Result<Value, Kind> {
    let s = scan(input, budget)?;
    budget.output(format!("{:x}", Sha256::digest(s)))
}

pub(super) fn base64(input: &Value, budget: &mut EvalState) -> Result<Value, Kind> {
    let s = scan(input, budget)?;
    budget.output(STANDARD.encode(s))
}

pub(super) fn unbase64(input: &Value, budget: &mut EvalState) -> Result<Value, Kind> {
    let bytes = STANDARD
        .decode(scan(input, budget)?)
        .map_err(|_| Kind::Domain)?;
    budget.output(String::from_utf8(bytes).map_err(|_| Kind::Domain)?)
}

/// A problem detectable from a date format alone, before reading any data.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum DateFormatError {
    /// An unknown or incomplete format specifier.
    InvalidSpecifier,
    /// `strptime` cannot resolve a time zone name (`%Z`).
    TimezoneName,
}

fn date_item_error(item: &Item<'_>, parsing: bool) -> Option<DateFormatError> {
    match item {
        Item::Error => Some(DateFormatError::InvalidSpecifier),
        // Chrono consumes %Z without resolving the zone name.
        Item::Fixed(Fixed::TimezoneName) if parsing => {
            Some(DateFormatError::TimezoneName)
        }
        _ => None,
    }
}

pub(super) fn date_format_error(fmt: &str, parsing: bool) -> Option<DateFormatError> {
    StrftimeItems::new(fmt).find_map(|item| date_item_error(&item, parsing))
}

pub(super) fn strptime(args: &[Value], budget: &mut EvalState) -> Result<Value, Kind> {
    let [Text(s), Text(fmt)] = args else {
        return Err(Kind::Type);
    };
    budget.spend(s.len() + fmt.len())?;
    let mut parsed = Parsed::new();
    let mut rest: &str = s;
    for item in StrftimeItems::new(fmt) {
        if date_item_error(&item, true).is_some() {
            return Err(Kind::Domain);
        }
        // Chrono formats negative %s but only parses nonnegative values.
        if matches!(item, Item::Numeric(Numeric::Timestamp, _)) {
            let field = rest.trim_start();
            if let Some(digits) = field.strip_prefix('-') {
                let end = 1 + digits.bytes().take_while(u8::is_ascii_digit).count();
                let timestamp = field[..end].parse().map_err(|_| Kind::Domain)?;
                parsed.set_timestamp(timestamp).map_err(|_| Kind::Domain)?;
                rest = &field[end..];
                continue;
            }
        }
        rest = parse_and_remainder(&mut parsed, rest, std::iter::once(item))
            .map_err(|_| Kind::Domain)?;
    }
    if !rest.is_empty() {
        return Err(Kind::Domain);
    }
    // Default only missing offsets. Never retry an invalid offset as UTC.
    if parsed.offset().is_none() {
        parsed.set_offset(0).map_err(|_| Kind::Domain)?;
    }
    // Chrono may subtract a second when resolving a timestamp with %S = 60.
    // The leap second before the first representable local second is out of range.
    if parsed.second() == Some(60)
        && parsed.timestamp().and_then(|timestamp| {
            timestamp.checked_add(i64::from(parsed.offset().unwrap_or_default()))
        }) == Some(chrono::DateTime::<Utc>::MIN_UTC.timestamp())
    {
        return Err(Kind::Domain);
    }
    let date = parsed
        .to_datetime()
        .map_err(|_| Kind::Domain)?
        .with_timezone(&Utc);
    Ok(DateTime(date))
}

pub(super) fn strftime(args: &[Value], budget: &mut EvalState) -> Result<Value, Kind> {
    let [v, Text(fmt)] = args else {
        return Err(Kind::Type);
    };
    let dt = match v {
        DateTime(dt) => *dt,
        Text(s) => {
            budget.spend(s.len())?;
            chrono::DateTime::parse_from_rfc3339(s)
                .map_err(|_| Kind::Domain)?
                .with_timezone(&Utc)
        }
        _ => return Err(Kind::Type),
    };
    budget.spend(fmt.len())?;
    let text = crate::format::bounded(budget, |out| dt.format(fmt).write_to(out))?;
    Ok(Text(text.into()))
}

pub(super) type Pattern = std::sync::OnceLock<Result<regex::Regex, Kind>>;

pub(super) enum PatternSource {
    Literal(Box<Pattern>),
    Input,
    Dynamic,
}

pub(super) enum LoopPattern {
    Inactive,
    Active(Option<std::rc::Rc<(SharedText, Pattern)>>),
}

impl EvalState {
    // Nested callbacks share the outermost multi-item traversal. Discard
    // the last input pattern on every exit, including errors and short cuts.
    pub fn traverse<T>(&mut self, len: usize, run: impl FnOnce(&mut Self) -> T) -> T {
        if len < 2 || matches!(self.loop_pattern, LoopPattern::Active(_)) {
            return run(self);
        }
        self.loop_pattern = LoopPattern::Active(None);
        let result = run(self);
        self.loop_pattern = LoopPattern::Inactive;
        result
    }
}

#[cfg(test)]
mod patterns;

pub(super) fn compile_pattern(pattern: &str) -> Result<regex::Regex, Kind> {
    #[cfg(test)]
    patterns::COMPILES.set(patterns::COMPILES.get() + 1);
    regex::Regex::new(pattern).map_err(|e| match e {
        regex::Error::CompiledTooBig(_) => Kind::Limit,
        _ => Kind::Domain,
    })
}

pub(super) enum RegexOp {
    Match,
    Extract,
    Replace,
}

pub(super) fn pattern(
    op: RegexOp,
    args: &[Value],
    budget: &mut EvalState,
    source: &PatternSource,
) -> Result<Value, Kind> {
    let [Text(s), Text(pattern), rest @ ..] = args else {
        return Err(Kind::Type);
    };
    budget.spend(pattern.len())?;
    let temporary = Pattern::new();
    let active;
    let cache = match source {
        PatternSource::Literal(cache) => cache.as_ref(),
        PatternSource::Input
            if let LoopPattern::Active(last) = &mut budget.loop_pattern =>
        {
            // A saved function may read the same slot in a different row.
            // Keep a local handle while the match charges the evaluation.
            if last.as_ref().is_none_or(|entry| entry.0 != *pattern) {
                *last = Some(std::rc::Rc::new((pattern.clone(), Pattern::new())));
            }
            active = last.as_ref().unwrap().clone();
            &active.1
        }
        _ => &temporary,
    };
    let re = cache
        .get_or_init(|| compile_pattern(pattern))
        .as_ref()
        .map_err(|kind| match kind {
            Kind::Limit => budget.limit(LimitReason::RegexSize),
            _ => *kind,
        })?;
    // Compile first. Validate the group or template before scanning the subject.
    match op {
        RegexOp::Match => {
            budget.spend(s.len())?;
            Ok(Bool(re.is_match(s)))
        }
        RegexOp::Extract => {
            let group = rest.first().map(exact_index).transpose()?.unwrap_or(0);
            if group < 0 {
                return Err(Kind::Bounds);
            }
            let index = usize::try_from(group).unwrap_or(usize::MAX);
            budget.spend(s.len())?;
            let found = if index == 0 {
                re.find(s)
            } else if index >= re.captures_len() {
                None
            } else {
                re.captures(s).and_then(|caps| caps.get(index))
            };
            let Some(m) = found else {
                return Ok(Null);
            };
            budget.spend(m.len())?;
            Ok(Text(m.as_str().into()))
        }
        RegexOp::Replace => {
            let [Text(template)] = rest else {
                return Err(Kind::Type);
            };
            budget.spend(s.len())?;
            replace_all(re, s, template, budget)
        }
    }
}

fn replace_all(
    re: &regex::Regex,
    s: &str,
    template: &str,
    budget: &mut EvalState,
) -> Result<Value, Kind> {
    let mut result = String::new();
    let mut end = 0;
    budget.spend(template.len())?;
    let references = template.matches('$').count();
    let mut append = |m: regex::Match<'_>, caps: Option<&regex::Captures<'_>>| {
        budget.spend(template.len())?;
        // Each capture expands to at most the length of the full match.
        let bound = template
            .len()
            .saturating_add(m.len().saturating_mul(references));
        if bound > budget.remaining {
            return Err(budget.limit(LimitReason::Work));
        }
        let before = result.len();
        result.push_str(&s[end..m.start()]);
        if let Some(caps) = caps {
            caps.expand(template, &mut result);
        } else {
            result.push_str(template);
        }
        budget.spend(result.len() - before)?;
        end = m.end();
        Ok(())
    };
    if references == 0 {
        for m in re.find_iter(s) {
            append(m, None)?;
        }
    } else {
        for caps in re.captures_iter(s) {
            append(caps.get(0).unwrap(), Some(&caps))?;
        }
    }
    budget.spend(s.len() - end)?;
    result.push_str(&s[end..]);
    Ok(Text(result.into()))
}

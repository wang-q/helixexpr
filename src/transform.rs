//! Dates, text encodings, digests and regular expressions.
use crate::{
    Kind, LimitReason, Value, Value::*, diagnostic::EvalState, value::exact_index,
};
use base64::{Engine, engine::general_purpose::STANDARD};
use chrono::{
    Utc,
    format::{Fixed, Item, Parsed, StrftimeItems, parse},
};
use sha2::{Digest, Sha256};
use std::fmt::Write;

fn text(input: &Value) -> Result<&str, Kind> {
    match input {
        Text(s) => Ok(s),
        _ => Err(Kind::Type),
    }
}

fn output(s: String, budget: &mut EvalState) -> Result<Value, Kind> {
    budget.spend(s.len())?;
    Ok(Text(s))
}

pub(super) fn md5(input: &Value, budget: &mut EvalState) -> Result<Value, Kind> {
    output(format!("{:x}", md5::compute(text(input)?)), budget)
}

pub(super) fn sha256(input: &Value, budget: &mut EvalState) -> Result<Value, Kind> {
    output(format!("{:x}", Sha256::digest(text(input)?)), budget)
}

pub(super) fn base64(input: &Value, budget: &mut EvalState) -> Result<Value, Kind> {
    output(STANDARD.encode(text(input)?), budget)
}

pub(super) fn unbase64(input: &Value, budget: &mut EvalState) -> Result<Value, Kind> {
    let bytes = STANDARD.decode(text(input)?).map_err(|_| Kind::Domain)?;
    output(String::from_utf8(bytes).map_err(|_| Kind::Domain)?, budget)
}

pub(super) fn strptime(args: &[Value]) -> Result<Value, Kind> {
    let [Text(s), Text(fmt)] = args else {
        return Err(Kind::Type);
    };
    // Chrono consumes %Z without resolving the zone name.
    let fields = StrftimeItems::new(fmt).map(|item| match item {
        Item::Fixed(Fixed::TimezoneName) => Item::Error,
        item => item,
    });
    let mut parsed = Parsed::new();
    parse(&mut parsed, s, fields).map_err(|_| Kind::Domain)?;
    // Default only missing offsets. Never retry an invalid offset as UTC.
    if parsed.offset().is_none() {
        parsed.set_offset(0).map_err(|_| Kind::Domain)?;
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
        Text(s) => chrono::DateTime::parse_from_rfc3339(s)
            .map_err(|_| Kind::Domain)?
            .with_timezone(&Utc),
        _ => return Err(Kind::Type),
    };
    let mut out = String::new();
    write!(out, "{}", dt.format(fmt)).map_err(|_| Kind::Domain)?;
    output(out, budget)
}

pub(super) type Pattern = std::sync::OnceLock<Result<regex::Regex, Kind>>;

pub(super) fn compile_pattern(pattern: &str) -> Result<regex::Regex, Kind> {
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
    cache: Option<&Pattern>,
) -> Result<Value, Kind> {
    let [Text(s), Text(pattern), rest @ ..] = args else {
        return Err(Kind::Type);
    };
    let temporary = Pattern::new();
    let re = cache
        .unwrap_or(&temporary)
        .get_or_init(|| compile_pattern(pattern))
        .as_ref()
        .map_err(|kind| match kind {
            Kind::Limit => budget.limit(LimitReason::RegexSize),
            _ => *kind,
        })?;
    // Compile before checking the optional group or replacement template.
    match op {
        RegexOp::Match => Ok(Bool(re.is_match(s))),
        RegexOp::Extract => {
            let group = rest.first().map(exact_index).transpose()?.unwrap_or(0);
            if group < 0 {
                return Err(Kind::Bounds);
            }
            let index = usize::try_from(group).unwrap_or(usize::MAX);
            Ok(re
                .captures(s)
                .and_then(|caps| caps.get(index))
                .map_or(Null, |m| Text(m.as_str().to_owned())))
        }
        RegexOp::Replace => {
            let [Text(template)] = rest else {
                return Err(Kind::Type);
            };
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
    let references = template.matches('$').count();
    for caps in re.captures_iter(s) {
        let m = caps.get(0).unwrap();
        // Each capture expands to at most the length of the full match.
        let bound = template
            .len()
            .saturating_add(m.len().saturating_mul(references));
        if bound > budget.remaining {
            return Err(budget.limit(LimitReason::Work));
        }
        let before = result.len();
        result.push_str(&s[end..m.start()]);
        caps.expand(template, &mut result);
        budget.spend(result.len() - before)?;
        end = m.end();
    }
    budget.spend(s.len() - end)?;
    result.push_str(&s[end..]);
    Ok(Text(result))
}

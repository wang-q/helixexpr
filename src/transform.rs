use crate::{
    Kind, LimitReason, Value, Value::*, builtin::Builtin, diagnostic::EvalState,
};
use base64::{Engine, engine::general_purpose::STANDARD};
use chrono::{
    Utc,
    format::{Fixed, Item, Parsed, StrftimeItems, parse},
};
use sha2::{Digest, Sha256};
use std::fmt::Write;

pub(super) fn apply(
    op: Builtin,
    args: &[Value],
    budget: &mut EvalState,
) -> Result<Value, Kind> {
    let output = match (op, args) {
        (Builtin::Md5, [Text(s)]) => format!("{:x}", md5::compute(s)),
        (Builtin::Sha256, [Text(s)]) => format!("{:x}", Sha256::digest(s)),
        (Builtin::Base64, [Text(s)]) => STANDARD.encode(s),
        (Builtin::Unbase64, [Text(s)]) => {
            let bytes = STANDARD.decode(s).map_err(|_| Kind::Domain)?;
            String::from_utf8(bytes).map_err(|_| Kind::Domain)?
        }
        (Builtin::Strptime, [Text(s), Text(fmt)]) => {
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
            return Ok(DateTime(date));
        }
        (Builtin::Strftime, [v, Text(fmt)]) => {
            let dt = match v {
                DateTime(dt) => *dt,
                Text(s) => chrono::DateTime::parse_from_rfc3339(s)
                    .map_err(|_| Kind::Domain)?
                    .with_timezone(&Utc),
                _ => return Err(Kind::Type),
            };
            let mut out = String::new();
            write!(out, "{}", dt.format(fmt)).map_err(|_| Kind::Domain)?;
            out
        }
        _ => return Err(Kind::Type),
    };
    budget.spend(output.len())?;
    Ok(Text(output))
}

pub(super) type Pattern = std::sync::OnceLock<Result<regex::Regex, Kind>>;

pub(super) fn compile_pattern(pattern: &str) -> Result<regex::Regex, Kind> {
    regex::Regex::new(pattern).map_err(|e| match e {
        regex::Error::CompiledTooBig(_) => Kind::Limit,
        _ => Kind::Domain,
    })
}

pub(super) fn pattern(
    op: Builtin,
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
    match (op, rest) {
        (Builtin::RegexMatch, []) => Ok(Bool(re.is_match(s))),
        (Builtin::RegexExtract, group) => {
            let i = match group {
                [] => 0,
                [v] => {
                    let i = super::value::exact_index(v)?;
                    if i < 0 {
                        return Err(Kind::Bounds);
                    }
                    usize::try_from(i).unwrap_or(usize::MAX)
                }
                _ => return Err(Kind::Type),
            };
            Ok(re
                .captures(s)
                .and_then(|caps| caps.get(i))
                .map_or(Null, |m| Text(m.as_str().to_owned())))
        }
        (Builtin::RegexReplace, [Text(template)]) => {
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
        _ => Err(Kind::Type),
    }
}

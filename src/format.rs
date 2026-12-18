use super::{Kind, Value, Value::*};
use std::iter::Peekable;
use std::str::Chars;

fn digits(chars: &mut Peekable<Chars<'_>>, limit: usize) -> Result<usize, Kind> {
    let mut n = 0usize;
    while let Some(c) = chars.next_if(char::is_ascii_digit) {
        n = n * 10 + c as usize - '0' as usize;
        if n > limit {
            return Err(Kind::Limit);
        }
    }
    Ok(n)
}

pub(super) fn field(v: &Value, spec: &str, limit: usize) -> Result<String, Kind> {
    let mut chars = spec.chars().peekable();
    let mut fill = ' ';
    if matches!(chars.clone().nth(1), Some('<' | '>' | '^')) {
        fill = chars.next().unwrap();
    }
    let align = chars.next_if(|c| matches!(c, '<' | '>' | '^'));
    let plus = chars.next_if(|c| matches!(c, '+' | '-')) == Some('+');
    let alt = chars.next_if_eq(&'#').is_some();
    let width = digits(&mut chars, limit)?;
    let precision = if chars.next_if_eq(&'.').is_some() {
        if !chars.peek().is_some_and(char::is_ascii_digit) {
            return Err(Kind::Syntax);
        }
        Some(digits(&mut chars, limit)?)
    } else {
        None
    };
    let ty = chars.next();
    if chars.next().is_some() {
        return Err(Kind::Syntax);
    }
    let mut out = match v {
        Int(n) => {
            let (prefix, mut val) = match ty {
                Some('b') => ("0b", format!("{n:b}")),
                Some('o') => ("0o", format!("{n:o}")),
                Some('x') => ("0x", format!("{n:x}")),
                Some('X') => ("0X", format!("{n:X}")),
                Some('e') => ("", format!("{n:e}")),
                Some('E') => ("", format!("{n:E}")),
                None | Some('d' | 'i' | '?') => ("", n.to_string()),
                _ => return Err(Kind::Syntax),
            };
            if alt {
                val.insert_str(0, prefix)
            }
            if plus && *n >= 0 {
                val.insert(0, '+')
            }
            let sign = usize::from(val.starts_with(['+', '-']));
            let zeros = precision.unwrap_or(0).saturating_sub(val.len() - sign).max(
                if align.is_none() {
                    width.saturating_sub(val.len())
                } else {
                    0
                },
            );
            val.insert_str(sign, &"0".repeat(zeros));
            val
        }
        Float(f) => {
            let p = precision.unwrap_or(6);
            // Rust formatting stores the precision in a u16.
            if p > u16::MAX as usize {
                return Err(Kind::Limit);
            }
            let mut val = match ty {
                Some('e') => format!("{f:.p$e}"),
                Some('E') => format!("{f:.p$E}"),
                Some('?') => format!("{f:?}"),
                None | Some('f' | 'g' | 'G') => format!("{f:.p$}"),
                _ => return Err(Kind::Syntax),
            };
            if !f.is_finite() {
                val = v.to_string();
            }
            if plus && !f.is_sign_negative() {
                val.insert(0, '+')
            }
            val
        }
        Text(s) if ty.is_none() => {
            s.chars().take(precision.unwrap_or(usize::MAX)).collect()
        }
        Bool(b) if ty.is_none() => b.to_string(),
        Null if ty.is_none() => "null".into(),
        _ => return Err(Kind::Type),
    };
    let pad = width.saturating_sub(out.chars().count());
    if out.len() + pad * fill.len_utf8() > limit {
        return Err(Kind::Limit);
    }
    let left = match align {
        Some('>') => pad,
        Some('^') => pad / 2,
        _ => 0,
    };
    out.insert_str(0, &fill.to_string().repeat(left));
    out.extend(std::iter::repeat_n(fill, pad - left));
    Ok(out)
}

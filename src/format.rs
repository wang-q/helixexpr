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
    let zero = chars.peek() == Some(&'0') && align.is_none() && v.is_numeric();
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
        Null if ty.is_none() => String::new(),
        _ => return Err(Kind::Type),
    };
    let pad = width.saturating_sub(out.chars().count());
    if out.len() + pad * fill.len_utf8() > limit {
        return Err(Kind::Limit);
    }
    if zero {
        let sign = usize::from(out.starts_with(['+', '-']));
        let prefix = if alt && matches!(ty, Some('b' | 'o' | 'x' | 'X')) {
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
    budget: &'a mut usize,
}

impl std::fmt::Write for Output<'_> {
    fn write_str(&mut self, part: &str) -> std::fmt::Result {
        *self.budget = self.budget.checked_sub(part.len()).ok_or(std::fmt::Error)?;
        self.text.push_str(part);
        Ok(())
    }
}

pub(super) fn structured(v: &Value, budget: &mut usize) -> Result<String, Kind> {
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
            Record(fields) => {
                self.write_char('{')?;
                for (i, (key, item)) in fields.iter().enumerate() {
                    if i > 0 {
                        self.write_char(',')?;
                    }
                    self.quoted(key)?;
                    self.write_char(':')?;
                    self.value(item)?;
                }
                self.write_char('}')
            }
            Text(s) => self.quoted(s),
            DateTime(d) => self.quoted(&d.to_rfc3339()),
            Float(n) if n.is_finite() => write!(self, "{n:?}"),
            _ => write!(self, "{v}"),
        }
    }
}

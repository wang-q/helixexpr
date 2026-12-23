//! Format TSV fields and validate a complete row before the first write.
use crate::output::Output;
use helixexpr::Value;
use std::{borrow::Cow, fmt, io::Write};

// A shared value may occur in many columns. Keep only a small amount of
// formatted data and validate the entire record before opening the output.
const BUFFER_BYTES: usize = 64 * 1024;

pub(super) enum Field<'a> {
    Bytes(&'a [u8]),
    Cached(String),
    Checked(&'a Value),
}

impl<'a> From<Cow<'a, str>> for Field<'a> {
    fn from(text: Cow<'a, str>) -> Self {
        match text {
            Cow::Borrowed(s) => Self::Bytes(s.as_bytes()),
            Cow::Owned(s) => Self::Cached(s),
        }
    }
}

fn columns(value: &Value) -> &[Value] {
    match value {
        Value::List(items) if !items.is_empty() => items.as_slice(),
        v => std::slice::from_ref(v),
    }
}

fn text_bytes(text: &str) -> Result<&[u8], String> {
    if text.len() > Value::EXPRESSION_TEXT_LIMIT {
        return Err("Limit".into());
    }
    Ok(text.as_bytes())
}

pub(super) fn render(value: &Value) -> Result<Vec<Field<'_>>, String> {
    let values = columns(value);
    let mut remaining = BUFFER_BYTES;
    let mut fields = Vec::with_capacity(values.len());
    for value in values {
        if let Value::Text(text) = value {
            // TSV emits unquoted text unchanged, so no allocation is needed.
            fields.push(Field::Bytes(text_bytes(text)?));
            continue;
        }
        let text = field_text(value)?;
        if text.len() <= remaining {
            remaining -= text.len();
            fields.push(Field::Cached(text));
        } else {
            fields.push(Field::Checked(value));
        }
    }
    Ok(fields)
}

pub(super) fn write_line<'a>(
    bytes: &mut Vec<u8>,
    out: &mut Output,
    fields: impl IntoIterator<Item = Field<'a>>,
) -> Result<(), String> {
    bytes.clear();
    for (i, field) in fields.into_iter().enumerate() {
        if i != 0 {
            bytes.push(b'\t');
        }
        let rendered;
        let chunk = match field {
            Field::Bytes(raw) => raw,
            Field::Cached(ref s) => s.as_bytes(),
            Field::Checked(value) => {
                // Formatting is deterministic and has no host effects.
                rendered = field_text(value)?;
                rendered.as_bytes()
            }
        };
        append_field(bytes, out, bytes.len(), chunk, || Ok(()))?;
    }
    bytes.push(b'\n');
    out.line(bytes)
}

// A field is either already formatted in the buffer after `start` or
// supplied as a separate slice. Keep a field intact across part writes.
fn append_field(
    bytes: &mut Vec<u8>,
    out: &mut Output,
    start: usize,
    chunk: &[u8],
    before_write: impl FnOnce() -> Result<(), String>,
) -> Result<(), String> {
    if bytes.len() + chunk.len() > BUFFER_BYTES || chunk.len() >= BUFFER_BYTES {
        before_write()?;
        if start > 0 {
            out.part(&bytes[..start])?;
            bytes.drain(..start);
        }
        if chunk.len() >= BUFFER_BYTES {
            return out.part(chunk);
        }
    }
    bytes.extend_from_slice(chunk);
    Ok(())
}

fn validate(values: &[Value]) -> Result<(), String> {
    for value in values {
        match value {
            Value::Int(_) | Value::Float(_) | Value::Bool(_) | Value::Null => {}
            Value::Text(text) => {
                text_bytes(text)?;
            }
            _ => {
                field_text(value)?;
            }
        }
    }
    Ok(())
}

// Most results fit in the private line buffer. Before the first external
// write of a wider row, validate all remaining fields, including nested ones.
pub(super) fn write_values(
    bytes: &mut Vec<u8>,
    out: &mut Output,
    value: &Value,
) -> Result<(), String> {
    let values = columns(value);
    bytes.clear();
    let mut checked = false;
    for (i, v) in values.iter().enumerate() {
        if i != 0 {
            bytes.push(b'\t');
        }
        let start = bytes.len();
        let rendered;
        let chunk: &[u8] = match v {
            Value::Null => b"",
            Value::Text(text) => text_bytes(text)?,
            Value::Bool(true) => b"true",
            Value::Bool(false) => b"false",
            Value::Int(n) => {
                write!(bytes, "{n}").unwrap();
                b""
            }
            Value::Float(n) => {
                write!(bytes, "{}", FloatField(*n)).unwrap();
                b""
            }
            _ => {
                rendered = field_text(v)?;
                rendered.as_bytes()
            }
        };
        append_field(bytes, out, start, chunk, || {
            if !checked {
                validate(&values[i + 1..])?;
                checked = true;
            }
            Ok(())
        })?;
    }
    bytes.push(b'\n');
    out.line(bytes)
}

struct FloatField(f64);

impl fmt::Display for FloatField {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Integer-looking fields are read back as i64. Above 2^53 the shortest
        // decimal for a float can denote a different integer, or overflow i64.
        const MAX_CONSECUTIVE_INT: f64 = (1_u64 << f64::MANTISSA_DIGITS) as f64;
        let n = self.0;
        if n == 0.0 && n.is_sign_negative() {
            f.write_str("-0.0")
        } else if n.is_finite() && n.abs() > MAX_CONSECUTIVE_INT {
            write!(f, "{n:e}")
        } else {
            Value::Float(n).fmt(f)
        }
    }
}

fn field_text(value: &Value) -> Result<String, String> {
    match value {
        Value::Float(n) => Ok(FloatField(*n).to_string()),
        _ => value.expression_text().map_err(|e| format!("{e:?}")),
    }
}

//! Choose result fields independently of the output file and its buffering.
use crate::{output::Output, record::Record};
use helixexpr::{Expression, TextRow, Value, ast};
use std::borrow::Cow;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Eval,
    Filter,
    Extend,
    Mutate,
    SkipNull,
}

impl Mode {
    pub fn check_result(self, expr: &Expression<'_>) -> Result<(), String> {
        if expr.returns_value() {
            return Ok(());
        }
        let name = match self {
            Self::Eval | Self::SkipNull => return Ok(()),
            Self::Filter => "filter",
            Self::Extend => "extend",
            Self::Mutate => "mutate",
        };
        Err(format!(
            "{name} requires a result. Remove the trailing semicolon"
        ))
    }

    pub fn keeps_input(self) -> bool {
        matches!(self, Self::Filter | Self::Extend | Self::Mutate)
    }

    fn appends_result(self) -> bool {
        matches!(self, Self::Eval | Self::SkipNull | Self::Extend)
    }

    pub fn write_header(
        self,
        names: &[String],
        tree: &ast::Expr,
        buffer: &mut Vec<u8>,
        dest: &mut Output,
    ) -> Result<(), String> {
        let mut labels = if self.keeps_input() {
            names.to_vec()
        } else {
            Vec::new()
        };
        if self.appends_result() {
            labels.extend(tree.header_names(names));
        }
        write_line(
            buffer,
            dest,
            labels.iter().map(|s| Field::Bytes(s.as_bytes())),
        )
    }

    pub fn write_result(
        self,
        value: Option<&Value>,
        record: Option<Record<'_, '_>>,
        buffer: &mut Vec<u8>,
        dest: &mut Output,
    ) -> Result<(), String> {
        let Some(value) = value else {
            return Ok(());
        };
        let mut rendered = match self {
            Self::SkipNull if value.is_null() => return Ok(()),
            Self::Filter if !value.as_bool() => return Ok(()),
            Self::Filter => Vec::new(),
            Self::Eval | Self::SkipNull | Self::Extend | Self::Mutate => render(value)?,
        };

        // Without a record even mutate writes the value directly. A true
        // filter has no value fields, so the same path writes a blank line.
        let Some(row) = record.filter(|_| self.keeps_input()) else {
            return write_line(buffer, dest, rendered);
        };
        // Only a retained row must match its reordered header. Effects and
        // rendering errors precede this check, even for a short record.
        let width = row.fields.width();
        let indices = row.layout.output_indices(width)?;
        if row.layout.preserves_fields()
            && let Some(line) = row.fields.as_tsv()
        {
            // Empty records and trailing tabs are part of the retained text.
            let original = std::iter::once(Field::Bytes(line.as_bytes()));
            return write_line(buffer, dest, original.chain(rendered));
        }
        let valid = row.fields.valid_line();
        let mut fields = Vec::with_capacity(width + rendered.len());
        for i in indices {
            if row.layout.target == Some(i) {
                fields.append(&mut rendered);
            } else {
                let bytes = row.fields.bytes(i + 1).expect("bound output column");
                fields.push(if valid {
                    Field::Bytes(bytes)
                } else {
                    match String::from_utf8_lossy(bytes) {
                        Cow::Borrowed(_) => Field::Bytes(bytes),
                        Cow::Owned(text) => Field::Cached(text),
                    }
                });
            }
        }
        if self.appends_result() {
            fields.append(&mut rendered);
        }
        write_line(buffer, dest, fields)
    }
}

// A shared value may occur in many columns. Keep only a small amount of
// formatted data and validate the entire record before opening the output.
const BUFFER_BYTES: usize = 64 * 1024;

enum Field<'a> {
    Bytes(&'a [u8]),
    Cached(String),
    Checked(&'a Value),
}

fn render(value: &Value) -> Result<Vec<Field<'_>>, String> {
    let values = match value {
        Value::List(items) if !items.is_empty() => items.as_slice(),
        v => std::slice::from_ref(v),
    };
    let mut remaining = BUFFER_BYTES;
    let mut fields = Vec::with_capacity(values.len());
    for value in values {
        if let Value::Text(text) = value {
            // TSV emits unquoted text unchanged, so no allocation is needed.
            if text.len() > Value::EXPRESSION_TEXT_LIMIT {
                return Err("Limit".into());
            }
            fields.push(Field::Bytes(text.as_bytes()));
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

fn write_line<'a>(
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
        if !bytes.is_empty() && bytes.len() + chunk.len() > BUFFER_BYTES {
            out.part(bytes)?;
            bytes.clear();
        }
        if chunk.len() >= BUFFER_BYTES {
            out.part(chunk)?;
        } else {
            bytes.extend_from_slice(chunk);
        }
    }
    bytes.push(b'\n');
    out.line(bytes)
}

fn field_text(value: &Value) -> Result<String, String> {
    // Integer-looking fields are read back as i64. Above 2^53 the shortest
    // decimal for a float can denote a different integer, or overflow i64.
    const MAX_CONSECUTIVE_INT: f64 = (1_u64 << f64::MANTISSA_DIGITS) as f64;
    match value {
        Value::Float(n) if *n == 0.0 && n.is_sign_negative() => Ok("-0.0".into()),
        Value::Float(n) if n.is_finite() && n.abs() > MAX_CONSECUTIVE_INT => {
            Ok(format!("{n:e}"))
        }
        _ => value.expression_text().map_err(|e| format!("{e:?}")),
    }
}

//! Choose result fields independently of the output file and its buffering.
use crate::{layout::Layout, output::Output};
use helixexpr::{Expression, Value, ast};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Eval,
    Filter,
    Extend,
    Mutate,
    SkipNull,
}

pub struct Record<'a> {
    pub fields: &'a [&'a [u8]],
    pub layout: &'a Layout,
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
        write_line(buffer, dest, labels.iter().map(String::as_bytes))
    }

    pub fn write_result(
        self,
        value: Option<&Value>,
        record: Option<Record<'_>>,
        buffer: &mut Vec<u8>,
        dest: &mut Output,
    ) -> Result<(), String> {
        let Some(value) = value else {
            return Ok(());
        };
        let rendered = match self {
            Self::SkipNull if value.is_null() => return Ok(()),
            Self::Filter if !value.as_bool() => return Ok(()),
            Self::Filter => Vec::new(),
            Self::Eval | Self::SkipNull | Self::Extend | Self::Mutate => render(value)?,
        };

        // Only a retained row must match its reordered header. Effects and
        // rendering errors precede this check, even for a short record.
        let mut fields = Vec::new();
        if self.keeps_input()
            && let Some(row) = &record
        {
            for i in row.layout.output_indices(row.fields.len())? {
                if row.layout.target == Some(i) {
                    fields.extend(rendered.iter().map(String::as_bytes));
                } else {
                    fields.push(row.fields[i]);
                }
            }
        }
        // Without a record even mutate writes the value directly. A true
        // filter has no value fields, so the same path writes a blank line.
        if record.is_none() || self.appends_result() {
            fields.extend(rendered.iter().map(String::as_bytes));
        }
        write_line(buffer, dest, fields)
    }
}

fn write_line<'a>(
    bytes: &mut Vec<u8>,
    out: &mut Output,
    fields: impl IntoIterator<Item = &'a [u8]>,
) -> Result<(), String> {
    bytes.clear();
    for (i, field) in fields.into_iter().enumerate() {
        if i != 0 {
            bytes.push(b'\t');
        }
        bytes.extend_from_slice(field);
    }
    bytes.push(b'\n');
    out.line(bytes)
}

fn render(value: &Value) -> Result<Vec<String>, String> {
    let values = match value {
        Value::List(items) if !items.is_empty() => items.as_slice(),
        v => std::slice::from_ref(v),
    };
    values.iter().map(field_text).collect()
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

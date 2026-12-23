//! Choose result fields independently of the output file and its buffering.
mod fields;

use crate::{output::Output, record::Record};
use fields::{Field, render, write_line, write_values};
use helixexpr::{Expression, TextRow, Value, ast};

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
        let labels = if self.appends_result() {
            tree.header_names(names)
        } else {
            Vec::new()
        };
        let retained = if self.keeps_input() { names } else { &[] };
        let width = retained.len() + labels.len();
        let fields = retained
            .iter()
            .enumerate()
            .map(|(i, name)| Field::from(ast::input_header_name(name, i + 1 == width)));
        write_line(
            buffer,
            dest,
            fields.chain(labels.into_iter().map(Field::Cached)),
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
            Self::Eval | Self::SkipNull => return write_values(buffer, dest, value),
            Self::Extend | Self::Mutate => render(value)?,
        };

        // Without a record even mutate writes the value directly. A true
        // filter has no value fields, so the same path writes a blank line.
        let Some(row) = record else {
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
                    Field::from(String::from_utf8_lossy(bytes))
                });
            }
        }
        if self.appends_result() {
            fields.append(&mut rendered);
        }
        write_line(buffer, dest, fields)
    }
}

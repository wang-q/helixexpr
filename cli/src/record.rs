//! One record, borrowed until evaluation and any retained output finish.
use crate::layout::Layout;
use helixexpr::TextRow;
use helixtsv::{Row, TsvRow};
use std::{borrow::Cow, cell::OnceCell};

pub struct Record<'a, 'r> {
    pub fields: &'a Fields<'r>,
    pub layout: &'a Layout,
}

pub enum Fields<'a> {
    Split(&'a [&'a [u8]]),
    Table {
        row: &'a TsvRow<'a, 'a>,
        delimiter: u8,
        decoded: OnceCell<Cow<'a, str>>,
    },
}

impl<'a> Fields<'a> {
    pub fn table(row: &'a TsvRow<'a, 'a>, delimiter: u8) -> Self {
        Self::Table {
            row,
            delimiter,
            decoded: OnceCell::new(),
        }
    }

    pub fn bytes(&self, column: usize) -> Option<&[u8]> {
        match self {
            Self::Split(fields) => fields.get(column.checked_sub(1)?).copied(),
            Self::Table { row, .. } => row.get_bytes(column),
        }
    }

    // A valid line split on an ASCII delimiter has valid individual fields.
    pub fn valid_line(&self) -> bool {
        matches!(self, Self::Table { row, .. } if std::str::from_utf8(row.as_line()).is_ok())
    }
}

impl TextRow for Fields<'_> {
    fn width(&self) -> usize {
        match self {
            Self::Split(fields) => fields.len(),
            Self::Table { row, .. } => row.field_count(),
        }
    }

    fn field(&self, column: usize) -> Option<Cow<'_, str>> {
        self.bytes(column).map(String::from_utf8_lossy)
    }

    fn as_tsv(&self) -> Option<&str> {
        let Self::Table {
            row,
            delimiter: b'\t',
            decoded,
        } = self
        else {
            return None;
        };
        // A tab cannot continue a UTF-8 sequence. Decoding the whole line
        // gives exactly the same replacements as decoding fields separately.
        // Both @0 and retained output may request this text on the same row.
        Some(decoded.get_or_init(|| {
            let bytes = row.as_line();
            match std::str::from_utf8(bytes) {
                Ok(s) => Cow::Borrowed(s),
                Err(_) => String::from_utf8_lossy(bytes),
            }
        }))
    }
}

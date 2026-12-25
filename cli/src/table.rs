//! Execute a script over inline rows or a sequence of table files.
use crate::{
    Script, VERSION,
    args::{Rows, Table, inline_names},
    diagnostic::evaluation,
    layout::Layout,
    output::Output,
    record::{Fields, Record},
};
use helixexpr::{Session, TextRow, ast::ColumnRef, standard::Environment};
use helixtsv::TsvReader;
use std::{
    io::{self, Read},
    path::Path,
};

// These values survive a change of file. Each input gets its own Layout.
struct Stream<'s> {
    script: Script<'s>,
    session: Option<Session<'s>>,
    index: i64,
    first_header: Option<Vec<String>>,
    metadata_written: bool,
    buffer: Vec<u8>,
}

pub fn execute(
    input: &Table,
    script: Script<'_>,
    dest: &mut Output,
) -> Result<(), String> {
    let mut stream = Stream {
        script,
        session: None,
        index: 0,
        first_header: None,
        metadata_written: false,
        buffer: Vec::new(),
    };
    let selectors = &input.text_columns;
    let (files, header, delimiter) = match &input.rows {
        Rows::Inline { rows, names } => {
            return stream.inline(rows, names.as_deref(), selectors, dest);
        }
        Rows::Files {
            files,
            header,
            delimiter,
        } => (files, *header, *delimiter),
    };

    let named = input.named_header();
    if stream.script.mutation.is_some() && header.is_some() && !named {
        return Err("Expected named input".into());
    }
    // Open all sources before the first header, result or print.
    let sources = files
        .iter()
        .map(|file| {
            raw_reader(file)
                .map(|raw| (file, raw))
                .map_err(|e| format!("{file}: {e}"))
        })
        .collect::<Result<Vec<_>, _>>()?;

    for (file, raw) in sources {
        let mut reader = TsvReader::new(raw);
        let info = match header {
            Some(mode) => reader
                .read_header_mode(mode)
                .map_err(|e| format!("{file}: {e}"))?,
            None => None,
        };
        let layout = if named {
            // An empty file has no names. A blank names line has one empty name.
            let Some(info) = info else { continue };
            let Some(bytes) = info.column_names_line() else {
                continue;
            };
            stream
                .named_layout(bytes, delimiter, selectors, dest)
                .map_err(|e| format!("{file}:{}: {e}", reader.position().1))?
        } else {
            if let Some(info) = info {
                stream.write_metadata(info.lines(), dest)?;
            }
            Layout::new(Vec::new(), selectors, None)
                .map_err(|e| format!("{file}: {e}"))?
        };
        stream.records(file, reader, delimiter, layout, dest)?;
    }
    if stream.script.mutation.is_some() && stream.first_header.is_none() {
        return Err("Missing header for mutation target".into());
    }
    Ok(())
}

impl Stream<'_> {
    fn inline(
        &mut self,
        rows: &[String],
        names: Option<&str>,
        selectors: &[ColumnRef],
        dest: &mut Output,
    ) -> Result<(), String> {
        const FILE: &str = "<inline>";
        let labels: Vec<String> = names
            .map(|s| inline_names(s).map(str::to_owned).collect())
            .unwrap_or_default();
        self.check_aliases(&labels)?;
        let mut layout =
            Layout::new(labels, selectors, None).map_err(|e| format!("{FILE}: {e}"))?;
        for (i, text) in rows.iter().enumerate() {
            let fields: Vec<_> = text.split(',').map(|s| s.trim().as_bytes()).collect();
            self.record(FILE, &mut layout, Fields::Split(&fields), dest)
                .map_err(|e| format!("{FILE}:{}: {e}", i + 1))?;
        }
        Ok(())
    }

    fn check_aliases(&self, names: &[String]) -> Result<(), String> {
        if let Some(plan) = &self.script.imports {
            let headers = names.iter().map(String::as_str).collect::<Vec<_>>();
            plan.graph()
                .check_inputs(&headers)
                .map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    fn named_layout(
        &mut self,
        bytes: &[u8],
        delimiter: u8,
        selectors: &[ColumnRef],
        dest: &mut Output,
    ) -> Result<Layout, String> {
        let names: Vec<String> = bytes
            .split(|b| *b == delimiter)
            .map(|field| String::from_utf8_lossy(field).into_owned())
            .collect();
        self.check_aliases(&names)?;
        let mode = self.script.mode;
        let order = self.first_header.as_deref().filter(|_| mode.keeps_input());
        let mut layout = Layout::new(names, selectors, order)?;
        if let Some(name) = &self.script.mutation {
            layout.resolve_target(name)?;
        }
        if self.first_header.is_none()
            && let Some(tree) = &self.script.tree
        {
            mode.write_header(&layout.names, tree, &mut self.buffer, dest)?;
            self.first_header = Some(layout.names.clone());
        }
        Ok(layout)
    }

    fn write_metadata(
        &mut self,
        lines: &[Vec<u8>],
        dest: &mut Output,
    ) -> Result<(), String> {
        if !self.script.expr.returns_value() || self.metadata_written || lines.is_empty()
        {
            return Ok(());
        }
        for bytes in lines {
            self.buffer.clear();
            self.buffer.extend_from_slice(bytes);
            self.buffer.push(b'\n');
            dest.line(&self.buffer)?;
        }
        self.metadata_written = true;
        Ok(())
    }

    fn records(
        &mut self,
        file: &str,
        mut reader: TsvReader<impl Read>,
        delimiter: u8,
        mut layout: Layout,
        dest: &mut Output,
    ) -> Result<(), String> {
        let mut line = reader.position().1;
        let mut raw = Vec::new();
        loop {
            line += 1;
            let result = if matches!(delimiter, b'\r' | b'\n') {
                let Some(bytes) = read_raw_record(&mut reader, delimiter, &mut raw)
                    .map_err(|e| format!("{file}:{line}: {e}"))?
                else {
                    break;
                };
                let fields: Vec<_> = bytes.split(|b| *b == delimiter).collect();
                self.record(file, &mut layout, Fields::Split(&fields), dest)
            } else {
                let Some(row) = reader
                    .next_row(delimiter)
                    .map_err(|e| format!("{file}:{line}: {e}"))?
                else {
                    break;
                };
                self.record(file, &mut layout, Fields::table(&row, delimiter), dest)
            };
            result.map_err(|e| format!("{file}:{line}: {e}"))?;
        }
        Ok(())
    }

    fn record(
        &mut self,
        file: &str,
        layout: &mut Layout,
        fields: Fields<'_>,
        dest: &mut Output,
    ) -> Result<(), String> {
        // Inline rows and headerless files have no earlier target check.
        if let Some(name) = &self.script.mutation
            && layout.target.is_none()
        {
            layout.resolve_target(name)?;
        }
        let session = layout.bind(fields.width(), &self.script, &mut self.session)?;
        self.index += 1;

        let mut env = Environment::native(VERSION);
        let value = if self.script.imports.is_some() {
            session
                .eval_text_detailed(
                    &fields,
                    self.index,
                    file,
                    |i, field| layout.parse_field(i, field),
                    &mut |name, args| env.call_with_options(name, args),
                )
                .map_err(|e| crate::diagnostic::session(*e))?
        } else {
            session
                .eval_text_with_reason(
                    &fields,
                    self.index,
                    file,
                    |i, field| layout.parse_field(i, field),
                    &mut |name, args| env.call_with_options(name, args),
                )
                .map_err(evaluation)?
        };
        let row = Record {
            fields: &fields,
            layout,
        };
        self.script
            .mode
            .write_result(value.as_ref(), Some(row), &mut self.buffer, dest)
    }
}

fn raw_reader(file: &str) -> io::Result<Box<dyn Read>> {
    if file == "stdin" {
        return Ok(Box::new(io::stdin()));
    }
    let reader = std::fs::File::open(file)?;
    if Path::new(file).extension().is_some_and(|ext| ext == "gz") {
        Ok(Box::new(flate2::read::MultiGzDecoder::new(reader)))
    } else {
        Ok(Box::new(reader))
    }
}

// TVA gives a CR or LF field delimiter priority over the record terminator.
fn read_raw_record<'a>(
    reader: &mut TsvReader<impl Read>,
    delimiter: u8,
    raw: &'a mut Vec<u8>,
) -> io::Result<Option<&'a [u8]>> {
    raw.clear();
    let terminator = if delimiter == b'\n' {
        reader.append_remainder_to(raw)?;
        b'\r'
    } else {
        reader.read_chunk(raw, 1)?;
        b'\n'
    };
    if raw.is_empty() {
        return Ok(None);
    }
    Ok(Some(raw.strip_suffix(&[terminator]).unwrap_or(raw)))
}

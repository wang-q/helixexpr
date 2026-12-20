use crate::{
    Script, VERSION,
    args::{Rows, Table, inline_names},
    diagnostic::evaluation,
    layout::Layout,
    mode::Record,
    output::Output,
};
use helixexpr::{Session, standard::Environment};
use helixtsv::TsvReader;
use std::{
    io::{self, Read},
    path::Path,
};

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

pub fn execute(
    input: &Table,
    script: Script<'_>,
    dest: &mut Output,
) -> Result<(), String> {
    let named_header = input.named_header();
    let (header_mode, delimiter) = match &input.rows {
        Rows::Files {
            header, delimiter, ..
        } => (*header, *delimiter),
        Rows::Inline { .. } => (None, b'\t'),
    };
    let Script {
        expr,
        tree,
        mutation,
        mode,
    } = script;
    if mutation.is_some() && !named_header && header_mode.is_some() {
        return Err("Expected named input".into());
    }
    let mut metadata_written = false;
    let mut session: Option<Session> = None;

    let mut index = 0;
    let mut first: Option<Vec<String>> = None;

    let mut buffer = Vec::new();
    // Open all sources before the first expression can write or call print.
    let (sources, inline, inline_labels) = match &input.rows {
        Rows::Inline { rows, names } => {
            (vec![("<inline>", None)], rows.as_slice(), names.as_deref())
        }
        Rows::Files { files, .. } => {
            let sources = files
                .iter()
                .map(|file| {
                    let reader = raw_reader(file).map_err(|e| format!("{file}: {e}"))?;
                    Ok::<_, String>((file.as_str(), Some(reader)))
                })
                .collect::<Result<Vec<_>, _>>()?;
            (sources, &[][..], None)
        }
    };
    for (file, raw) in sources {
        let mut reader = raw.map(TsvReader::new);
        let mut line = 0;
        let mut header = None;
        if let (Some(mode), Some(r)) = (header_mode, reader.as_mut()) {
            let info = r
                .read_header_mode(mode)
                .map_err(|e| format!("{file}: {e}"))?;
            line = r.position().1 as usize;
            if named_header {
                let Some(names) = info.as_ref().and_then(|h| h.column_names_line())
                else {
                    continue;
                };
                line -= 1;
                header = Some(names.to_vec());
            } else if !metadata_written && let Some(info) = info {
                for bytes in info.lines() {
                    buffer.clear();
                    buffer.extend_from_slice(bytes);
                    buffer.push(b'\n');
                    dest.line(&buffer)?;
                }
                metadata_written = !info.lines().is_empty();
            }
        }
        let mut layout = if named_header {
            None
        } else {
            let names = inline_labels
                .into_iter()
                .flat_map(inline_names)
                .map(str::to_owned)
                .collect();
            Some(
                Layout::new(names, &input.text_columns, None)
                    .map_err(|e| format!("{file}: {e}"))?,
            )
        };
        let mut raw_record = Vec::new();
        loop {
            line += 1;
            let row;
            let names_line = header.take();
            let fields: Vec<&[u8]> = if let Some(names) = &names_line {
                names.split(|b| *b == delimiter).collect()
            } else if !inline.is_empty() {
                let Some(text) = inline.get(line - 1) else {
                    break;
                };
                text.split(',').map(|s| s.trim().as_bytes()).collect()
            } else if matches!(delimiter, b'\r' | b'\n') {
                // TVA gives the delimiter priority over the record terminator.
                let r = reader.as_mut().unwrap();
                raw_record.clear();
                if delimiter == b'\n' {
                    r.append_remainder_to(&mut raw_record)
                        .map_err(|e| format!("{file}:{line}: {e}"))?;
                } else {
                    r.read_chunk(&mut raw_record, 1)
                        .map_err(|e| format!("{file}:{line}: {e}"))?;
                }
                if raw_record.is_empty() {
                    break;
                }
                let terminator = if delimiter == b'\n' { b'\r' } else { b'\n' };
                if raw_record.last() == Some(&terminator) {
                    raw_record.pop();
                }
                raw_record.split(|b| *b == delimiter).collect()
            } else {
                row = reader
                    .as_mut()
                    .unwrap()
                    .next_row(delimiter)
                    .map_err(|e| format!("{file}:{line}: {e}"))?;
                let Some(ref r) = row else { break };
                r.iter().collect()
            };
            let mut process = || -> Result<(), String> {
                if names_line.is_some() {
                    let names = fields
                        .iter()
                        .map(|f| String::from_utf8_lossy(f).into_owned())
                        .collect();
                    let order = first.as_deref().filter(|_| mode.keeps_input());
                    layout = Some(Layout::new(names, &input.text_columns, order)?);
                }
                let layout = layout.as_mut().expect("input layout");
                if let Some(name) = &mutation
                    && layout.target.is_none()
                {
                    layout.resolve_target(name)?;
                }
                if names_line.is_some() {
                    if first.is_none() {
                        mode.write_header(
                            &layout.names,
                            tree.as_ref().expect("named header"),
                            &mut buffer,
                            dest,
                        )?;
                        first = Some(layout.names.clone());
                    }
                    return Ok(());
                }
                let bound = layout.bind(fields.len(), &expr, &mut session)?;
                index += 1;

                // TVA expr decodes once for both evaluation and retained columns.
                let decoded: Vec<_> =
                    fields.iter().map(|f| String::from_utf8_lossy(f)).collect();
                let fields: Vec<_> = decoded.iter().map(|s| s.as_bytes()).collect();
                let value = {
                    let mut env = Environment::native(VERSION);
                    bound
                        .eval_fields_with_reason(
                            &fields,
                            index,
                            file,
                            |i, field| layout.parse_field(i, field),
                            &mut |name, args| env.call(name, args),
                        )
                        .map_err(evaluation)?
                };
                let row = Record {
                    fields: &fields,
                    layout,
                };
                mode.write_result(&value, Some(row), &mut buffer, dest)
            };
            process().map_err(|e| format!("{file}:{line}: {e}"))?;
        }
    }
    if mutation.is_some() && first.is_none() && inline.is_empty() {
        return Err("Missing header for mutation target".into());
    }
    Ok(())
}

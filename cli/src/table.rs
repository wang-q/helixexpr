use super::*;
use helixexpr::Session;
use helixtsv::TsvReader;
use std::{
    collections::{BTreeSet, HashMap},
    io::Read,
};

#[derive(Default)]
pub struct Input {
    pub files: Vec<String>,
    pub rows: Vec<String>,
    pub names: Option<String>,
    pub text_columns: Vec<ast::ColumnRef>,
    pub header: Option<helixtsv::HeaderMode>,
    pub delim: Option<u8>,
}

// Reuse expression syntax, but require a single column token, with no
// parentheses, comments or other parts of an expression.
pub fn text_column(source: &str) -> Result<ast::ColumnRef, String> {
    use ast::ColumnRef::{Index, Name};
    if let Some(token) = source.strip_prefix('@')
        && let Ok(ast::Expr::ColumnRef(column)) = ast::parse(source)
    {
        match &column {
            Index(_) if token.bytes().all(|b| b.is_ascii_digit()) => return Ok(column),
            Name(name)
                if token == name
                    || (token.starts_with(['\'', '"'])
                        && token.len() == name.len() + 2) =>
            {
                return Ok(column);
            }
            _ => {}
        }
    }
    Err(format!(
        "Expected a column such as @id or @2, got {source:?}"
    ))
}

pub fn inline_names(names: &str) -> impl Iterator<Item = &str> {
    names.split(',').map(str::trim)
}

impl Input {
    pub fn named_header(&self) -> bool {
        matches!(
            self.header,
            Some(helixtsv::HeaderMode::FirstLine | helixtsv::HeaderMode::HashLines1)
        )
    }

    // Resolve names before any header is written. Only a data record can
    // establish the actual width, including unnamed trailing columns.
    fn text_positions(&self, names: &[String]) -> Result<BTreeSet<usize>, String> {
        self.text_columns
            .iter()
            .map(|selector| match selector {
                ast::ColumnRef::Index(i) => Ok(*i),
                ast::ColumnRef::Name(name) => names
                    .iter()
                    .position(|n| n == name)
                    .map(|pos| pos + 1)
                    .ok_or_else(|| format!("Unknown text column {name:?}")),
                ast::ColumnRef::WholeRow => unreachable!("validated column selector"),
            })
            .collect()
    }
}

fn write_line(
    bytes: &mut Vec<u8>,
    out: &mut Output,
    fields: &[&[u8]],
) -> Result<(), String> {
    bytes.clear();
    for (i, f) in fields.iter().enumerate() {
        if i > 0 {
            bytes.push(b'\t')
        }
        bytes.extend_from_slice(f)
    }
    bytes.push(b'\n');
    out.line(bytes)
}

// Match each occurrence once, including duplicate labels (TVA expr).
fn reorder(first: &[String], names: &[String]) -> Result<Vec<usize>, String> {
    let mut positions = HashMap::new();
    for (i, key) in names.iter().enumerate().rev() {
        positions.entry(key).or_insert_with(Vec::new).push(i);
    }
    first
        .iter()
        .map(|key| positions.get_mut(key)?.pop())
        .collect::<Option<Vec<_>>>()
        .filter(|v| v.len() == names.len())
        .ok_or_else(|| "Incompatible header".into())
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

pub fn execute(
    input: &Input,
    source: &str,
    mode: &str,
    dest: &mut Output,
) -> Result<(), String> {
    let named_header = input.named_header();
    let Script {
        expr,
        tree,
        mutation,
    } = Script::parse(source, mode, named_header)?;
    if mutation.is_some() && !named_header && input.header.is_some() {
        return Err("Expected named input".into());
    }
    let mut metadata_written = false;
    let mut session: Option<Session> = None;

    let mut index = 0;
    let mut first: Vec<String> = vec![];

    let mut buffer = Vec::new();
    let delimiter = input.delim.unwrap_or(b'\t');
    let inline = !input.rows.is_empty();
    // Open all sources before the first expression can write or call print.
    let sources = if inline {
        vec![("<inline>", None)]
    } else {
        input
            .files
            .iter()
            .map(|file| {
                let reader = raw_reader(file).map_err(|e| format!("{file}: {e}"))?;
                Ok::<_, String>((file.as_str(), Some(reader)))
            })
            .collect::<Result<Vec<_>, _>>()?
    };
    for (file, raw) in sources {
        let mut reader = raw.map(TsvReader::new);
        let mut line = 0;
        let mut header = None;
        if let (Some(mode), Some(r)) = (input.header, reader.as_mut()) {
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
        let mut width = None;
        let mut order = None;
        let mut names: Vec<String> = input
            .names
            .as_deref()
            .map(|s| inline_names(s).map(str::to_owned).collect())
            .unwrap_or_default();
        let mut text = if named_header {
            BTreeSet::new()
        } else {
            input
                .text_positions(&names)
                .map_err(|e| format!("{file}: {e}"))?
        };
        let mut target = mutation
            .as_ref()
            .and_then(|name| names.iter().position(|v| v == name));
        let mut raw_record = Vec::new();
        loop {
            line += 1;
            let row;
            let names_line = header.take();
            let fields: Vec<&[u8]> = if let Some(names) = &names_line {
                names.split(|b| *b == delimiter).collect()
            } else if inline {
                let Some(text) = input.rows.get(line - 1) else {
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
                    names = fields
                        .iter()
                        .map(|f| String::from_utf8_lossy(f).into_owned())
                        .collect();
                    text = input.text_positions(&names)?;
                    let keep = matches!(mode, "extend" | "filter" | "mutate");
                    if let Some(name) = &mutation {
                        target = names.iter().position(|v| v == name);
                        // Defer the error until evaluation, without truncating the file.
                        if first.is_empty() && target.is_none() && dest.is_file() {
                            return Ok(());
                        }
                    }
                    if first.is_empty() {
                        let mut labels = if keep { names.clone() } else { vec![] };
                        if !matches!(mode, "filter" | "mutate") {
                            labels.extend(
                                tree.as_ref()
                                    .expect("named header")
                                    .header_names(&names),
                            );
                        }
                        write_line(
                            &mut buffer,
                            dest,
                            &labels.iter().map(String::as_bytes).collect::<Vec<_>>(),
                        )?;
                        first = names.clone();
                    } else if keep && first != names {
                        order = Some(reorder(&first, &names)?);
                    }
                    return Ok(());
                }
                if width != Some(fields.len()) {
                    let refs: Vec<_> = names
                        .iter()
                        .take(fields.len())
                        .map(String::as_str)
                        .collect();
                    if let Some(s) = &mut session {
                        s.rebind_with_width(&refs, fields.len())
                            .map_err(diagnostic)?;
                    } else {
                        session = Some(
                            Session::new_with_width(&expr, &refs, fields.len(), &[])
                                .map_err(diagnostic)?,
                        );
                    }
                    if let Some(&i) = text.last()
                        && i > fields.len()
                    {
                        return Err(format!("Missing text column @{i}"));
                    }
                    width = Some(fields.len());
                }
                index += 1;

                // TVA expr decodes once for both evaluation and retained columns.
                let decoded: Vec<_> =
                    fields.iter().map(|f| String::from_utf8_lossy(f)).collect();
                let fields: Vec<_> = decoded.iter().map(|s| s.as_bytes()).collect();
                let value = {
                    let mut env = Environment::native(VERSION);
                    session
                        .as_mut()
                        .unwrap()
                        .eval_fields_with_parser(
                            &fields,
                            index,
                            file,
                            |i, field| {
                                if !field.is_empty() && text.contains(&i) {
                                    Ok(Value::Text(field.into()))
                                } else {
                                    Value::parse_field(field)
                                }
                            },
                            &mut |name, args| env.call(name, args),
                        )
                        .map_err(diagnostic)?
                };
                if mode == "skip-null" && value.is_null()
                    || mode == "filter" && !value.as_bool()
                {
                    return Ok(());
                }
                let mut output = vec![];
                let rendered = if mode == "filter" {
                    vec![]
                } else {
                    render(&value)?
                };
                if matches!(mode, "filter" | "mutate" | "extend") {
                    if mutation.is_some() && target.is_none() {
                        return Err("Unknown mutation target".into());
                    }
                    if !inline && target.is_some_and(|i| i >= fields.len()) {
                        return Err("Missing mutation field".into());
                    }
                    if order.as_ref().is_some_and(|o| o.len() != fields.len()) {
                        return Err("Row width differs from reordered header".into());
                    }
                    for j in 0..fields.len() {
                        let i = order.as_ref().map_or(j, |o| o[j]);
                        if target == Some(i) {
                            output.extend(rendered.iter().map(String::as_bytes));
                        } else {
                            output.push(fields[i]);
                        }
                    }
                }
                if !matches!(mode, "filter" | "mutate")
                    && !(mode == "extend"
                        && rendered.len() == 1
                        && rendered[0].is_empty())
                {
                    output.extend(rendered.iter().map(String::as_bytes));
                }
                write_line(&mut buffer, dest, &output)
            };
            process().map_err(|e| format!("{file}:{line}: {e}"))?;
        }
        if named_header && mutation.is_some() && target.is_none() && dest.is_file() {
            return Err(format!("{file}: Unknown mutation target"));
        }
    }
    if mutation.is_some() && dest.is_file() && first.is_empty() && !inline {
        return Err("Missing header for mutation target".into());
    }
    dest.open()?.flush().map_err(|e| e.to_string())
}

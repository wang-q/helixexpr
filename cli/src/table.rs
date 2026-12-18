use super::*;
use helix_expr::{Session, ast};
use helixtsv::TsvReader;
use std::{collections::HashMap, io::Read};

#[derive(Default)]
pub struct Input {
    pub files: Vec<String>,
    pub rows: Vec<String>,
    pub names: Option<String>,
    pub header: Option<helixtsv::HeaderMode>,
    pub delim: Option<u8>,
}

fn write_line(
    bytes: &mut Vec<u8>,
    out: &mut Output,
    fields: &[&[u8]],
) -> Result<(), String> {
    if fields
        .iter()
        .any(|f| f.iter().any(|b| matches!(b, b'\r' | b'\n' | b'\t')))
    {
        return Err("Invalid output field".into());
    }
    bytes.clear();
    for (i, f) in fields.iter().enumerate() {
        if i > 0 {
            bytes.push(b'\t')
        }
        bytes.extend_from_slice(f)
    }
    bytes.push(b'\n');
    out.open()?.write_all(bytes).map_err(|e| e.to_string())
}

fn columns(names: &[String]) -> Result<HashMap<&str, usize>, String> {
    let mut map = HashMap::with_capacity(names.len());
    for (i, name) in names.iter().enumerate() {
        if map.insert(name.as_str(), i).is_some() {
            return Err("Duplicate column name".into());
        }
    }
    Ok(map)
}

fn raw_reader(file: &str) -> io::Result<Box<dyn Read>> {
    if file == "stdin" {
        return Ok(Box::new(io::stdin()));
    }
    let reader = std::fs::File::open(file)?;
    if file.ends_with(".gz") {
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
    let expr = parse_with_registry(source, standard::arity).map_err(diagnostic)?;
    let named_header = matches!(
        input.header,
        Some(helixtsv::HeaderMode::FirstLine | helixtsv::HeaderMode::HashLines1)
    );
    let mut metadata_written = false;
    let tree = (named_header || mode == "mutate")
        .then(|| ast::parse(source))
        .transpose()
        .map_err(diagnostic)?;
    let mutation = if mode == "mutate" {
        let name = tree
            .as_ref()
            .and_then(ast::Expr::get_mutate_target)
            .ok_or("Expected final as @column binding")?;
        if !named_header && input.names.is_none() {
            return Err("Expected named input".into());
        }
        Some(name)
    } else {
        None
    };
    let mut session: Option<Session> = None;

    let mut index = 0;
    let mut first: Vec<String> = vec![];
    let mut expected = None;
    let mut buffer = Vec::new();
    let delimiter = input.delim.unwrap_or(b'\t');
    let inline = !input.rows.is_empty();
    let files = input
        .files
        .iter()
        .map(String::as_str)
        .chain(inline.then_some("<inline>"));
    for file in files {
        let mut reader = if inline {
            None
        } else {
            Some(TsvReader::new(
                raw_reader(file).map_err(|e| format!("{file}: {e}"))?,
            ))
        };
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
                    let writer = dest.open()?;
                    writer
                        .write_all(bytes)
                        .and_then(|_| writer.write_all(b"\n"))
                        .map_err(|e| e.to_string())?;
                }
                metadata_written = !info.lines().is_empty();
            }
        }
        let mut width = None;
        let mut order = vec![];
        let mut target = None;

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
                if width.is_none() {
                    let named = named_header || input.names.is_some();
                    let names: Vec<String> = if named_header {
                        fields
                            .iter()
                            .map(|f| {
                                std::str::from_utf8(f)
                                    .map(String::from)
                                    .map_err(|_| "Invalid UTF-8 header".to_string())
                            })
                            .collect::<Result<_, _>>()?
                    } else if let Some(ref s) = input.names {
                        s.split(',').map(|v| v.trim().to_owned()).collect()
                    } else {
                        vec![String::new(); fields.len()]
                    };
                    let positions = if named {
                        columns(&names)?
                    } else {
                        HashMap::new()
                    };
                    width = Some(names.len());
                    if let Some(name) = &mutation {
                        target = Some(
                            positions
                                .get(name.as_str())
                                .copied()
                                .ok_or("Unknown mutation target")?,
                        );
                    }
                    let refs = names.iter().map(String::as_str).collect::<Vec<_>>();
                    if let Some(s) = &mut session {
                        s.rebind(&refs).map_err(diagnostic)?
                    } else {
                        session =
                            Some(Session::new(&expr, &refs, &[]).map_err(diagnostic)?)
                    }
                    order = (0..names.len()).collect();
                    if named_header {
                        let keep = matches!(mode, "extend" | "filter" | "mutate");
                        if first.is_empty() {
                            first = names.clone();
                            let mut labels = if keep { names.clone() } else { vec![] };
                            if !matches!(mode, "filter" | "mutate") {
                                let tree = tree.as_ref().expect("header expression");
                                let mut added = tree.header_names(&names);
                                if added.is_empty() {
                                    added.push(tree.header_name(&names))
                                }
                                expected = Some(added.len());
                                labels.extend(added);
                            }
                            columns(&labels)?;
                            write_line(
                                &mut buffer,
                                dest,
                                &labels.iter().map(String::as_bytes).collect::<Vec<_>>(),
                            )?;
                        } else if keep {
                            if names.len() != first.len() {
                                return Err("Incompatible header".into());
                            }
                            for (slot, name) in order.iter_mut().zip(&first) {
                                *slot = positions
                                    .get(name.as_str())
                                    .copied()
                                    .ok_or("Incompatible header")?
                            }
                        }
                        return Ok(());
                    }
                }
                if width != Some(fields.len()) {
                    return Err("Unexpected field count".into());
                }
                index += 1;

                let value = {
                    let mut env = Environment::new(VERSION, |ch, msg| match ch {
                        Channel::Stdout => dest
                            .open()
                            .map_err(io::Error::other)?
                            .write_all(msg.as_bytes()),
                        Channel::Stderr => io::stderr().lock().write_all(msg.as_bytes()),
                    });
                    session
                        .as_mut()
                        .unwrap()
                        .eval_fields_with(&fields, index, file, &mut |name, args| {
                            env.call(name, args)
                        })
                        .map_err(diagnostic)?
                };
                if mode == "skip-null" && value.is_null()
                    || mode == "filter" && !value.as_bool()
                {
                    return Ok(());
                }
                let mut output = vec![];
                let replacement = if target.is_some() {
                    field_text(&value)?
                } else {
                    String::new()
                };
                if matches!(mode, "filter" | "mutate" | "extend") {
                    for &i in &order {
                        output.push(if target == Some(i) {
                            replacement.as_bytes()
                        } else {
                            fields[i]
                        })
                    }
                }
                let rendered;
                if !matches!(mode, "filter" | "mutate") {
                    rendered = render(&value)?;
                    if expected.is_some_and(|n| n != rendered.len()) {
                        return Err("Unexpected output width".into());
                    }
                    output.extend(rendered.iter().map(String::as_bytes));
                }
                write_line(&mut buffer, dest, &output)
            };
            process().map_err(|e| format!("{file}:{line}: {e}"))?;
        }
    }
    if mutation.is_some() && session.is_none() {
        return Err("Missing header for mutation target".into());
    }
    dest.open()?.flush().map_err(|e| e.to_string())
}

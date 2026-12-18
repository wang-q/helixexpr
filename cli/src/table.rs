use super::*;
use helix_expr::{Session, ast};
use helixtsv::TsvReader;
use std::{collections::HashSet, io::Read};

#[derive(Default)]
pub struct Input {
    pub files: Vec<String>,
    pub rows: Vec<String>,
    pub names: Option<String>,
    pub header: bool,
    pub delim: Option<u8>,
}

fn write_line(out: &mut Output, fields: &[&[u8]]) -> Result<(), String> {
    if fields
        .iter()
        .any(|f| f.iter().any(|b| matches!(b, b'\r' | b'\n' | b'\t')))
    {
        return Err("Invalid output field".into());
    }
    let mut bytes = fields.join(&b'\t');
    bytes.push(b'\n');
    out.open()?.write_all(&bytes).map_err(|e| e.to_string())
}

fn unique(names: &[String]) -> Result<(), String> {
    if names.iter().collect::<HashSet<_>>().len() != names.len() {
        return Err("Duplicate column name".into());
    }
    Ok(())
}

pub fn execute(
    input: &Input,
    source: &str,
    mode: &str,
    dest: &mut Output,
) -> Result<(), String> {
    let expr = parse_with_registry(source, standard::arity).map_err(diagnostic)?;
    let tree = (input.header || mode == "mutate")
        .then(|| ast::parse(source))
        .transpose()
        .map_err(diagnostic)?;
    let mutation = if mode == "mutate" {
        let name = tree
            .as_ref()
            .and_then(ast::Expr::get_mutate_target)
            .ok_or("Expected final as @column binding")?;
        if !input.header && input.names.is_none() {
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
    let inline = !input.rows.is_empty();
    let files = if inline {
        vec!["<inline>".to_string()]
    } else {
        input.files.clone()
    };
    for file in files {
        let stream: Box<dyn Read> = if inline {
            Box::new(io::empty())
        } else if file == "stdin" {
            Box::new(io::stdin())
        } else {
            let reader =
                std::fs::File::open(&file).map_err(|e| format!("{file}: {e}"))?;
            if file.ends_with(".gz") {
                Box::new(flate2::read::MultiGzDecoder::new(reader))
            } else {
                Box::new(reader)
            }
        };
        let mut reader = TsvReader::new(stream);
        let mut width = None;
        let mut order = vec![];
        let mut target = None;
        let mut line = 0;
        loop {
            line += 1;
            let row;
            let fields: Vec<&[u8]> = if inline {
                let Some(text) = input.rows.get(line - 1) else {
                    break;
                };
                text.split(',').map(|s| s.trim().as_bytes()).collect()
            } else {
                row = reader
                    .next_row(input.delim.unwrap_or(b'\t'))
                    .map_err(|e| format!("{file}:{line}: {e}"))?;
                let Some(ref r) = row else { break };
                r.iter().collect()
            };
            let mut process = || -> Result<(), String> {
                if width.is_none() {
                    let named = input.header || input.names.is_some();
                    let names: Vec<String> = if input.header {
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
                    if named {
                        unique(&names)?
                    }
                    width = Some(names.len());
                    if let Some(name) = &mutation {
                        target = Some(
                            names
                                .iter()
                                .position(|v| v == name)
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
                    if input.header {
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
                            unique(&labels)?;
                            write_line(
                                dest,
                                &labels.iter().map(String::as_bytes).collect::<Vec<_>>(),
                            )?;
                        } else if keep {
                            if names.len() != first.len() {
                                return Err("Incompatible header".into());
                            }
                            for (slot, name) in order.iter_mut().zip(&first) {
                                *slot = names
                                    .iter()
                                    .position(|v| v == name)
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
                        .eval_fields_with(&fields, index, &file, &mut |name, args| {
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
                write_line(dest, &output)
            };
            process().map_err(|e| format!("{file}:{line}: {e}"))?;
        }
    }
    if mutation.is_some() && session.is_none() {
        return Err("Missing header for mutation target".into());
    }
    dest.open()?.flush().map_err(|e| e.to_string())
}

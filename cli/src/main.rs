#![forbid(unsafe_code)]
mod output;
mod table;
use helix_expr::{
    Error, Value, parse_with_registry,
    standard::{self, Channel, Environment},
};
use output::Output;
use std::path::{Path, PathBuf};
use std::{
    io::{self, Write},
    process::ExitCode,
};

const VERSION: &str = env!("CARGO_PKG_VERSION");
const HELP: &str = "Usage: hxe (-E EXPR | -F FILE) [--mode eval|skip-null|filter|extend|mutate] [FILE ...]
  -o, --outfile    Write results and print output to FILE
  -H, --header     Read column names from each file
  -d, --delimiter  File or stdin separator (default TAB). Incompatible with --row
  --row ROW        Inline comma-separated row (repeatable)
  --colnames LIST  Inline column names. Use - for standard input instead of FILE
  -E, --expr       Evaluate an expression
  -F, --expr-file  Read a UTF-8 script
  --help-expr      Show expression syntax
  --help           Show this help
  --version        Show version
Only run trusted scripts. Expressions can read environment variables.";

fn diagnostic(error: Error) -> String {
    format!(
        "{:?} at bytes {}..{}",
        error.kind, error.span.start, error.span.end
    )
}

fn evaluate(source: &str, skip: bool, output: &mut Output<'_>) -> Result<(), String> {
    let program = parse_with_registry(source, standard::arity)
        .and_then(|expr| expr.bind(&[]))
        .map_err(diagnostic)?;

    let result = {
        let mut env = Environment::new(VERSION, |channel, line| match channel {
            Channel::Stdout => output
                .open()
                .map_err(io::Error::other)?
                .write_all(line.as_bytes()),
            Channel::Stderr => io::stderr().lock().write_all(line.as_bytes()),
        });
        program
            .eval_with(&[], &mut |name, args| env.call(name, args))
            .map_err(diagnostic)?
    };
    if !skip || !result.is_null() {
        let row = render(&result)?.join("\t");
        writeln!(output.open()?, "{row}").map_err(|e| e.to_string())?;
    }
    output.open()?.flush().map_err(|e| e.to_string())
}

fn render(value: &Value) -> Result<Vec<String>, String> {
    let values = match value {
        Value::List(items) if !items.is_empty() => items.as_slice(),
        v => std::slice::from_ref(v),
    };
    values.iter().map(field_text).collect()
}

fn field_text(value: &Value) -> Result<String, String> {
    if value.is_null() {
        return Ok("null".into());
    }
    let text = value.expression_text().map_err(|e| format!("{e:?}"))?;
    if text.contains(['\n', '\r', '\t']) {
        return Err("Invalid output field".into());
    }
    Ok(text)
}

fn run() -> Result<(), (u8, String)> {
    let mut args = std::env::args_os().skip(1);
    let count = args.len();
    let mut source = None;
    let mut dest = None;
    let mut input = table::Input::default();
    let mut mode = None;
    let mut positional = false;
    let usage = || (2, HELP.to_string());
    while let Some(flag) = args.next() {
        let flag = flag.to_str().ok_or_else(usage)?;
        if positional {
            input.files.push(flag.into());
            continue;
        }
        match flag {
            "--help" | "--version" | "--help-expr" if count == 1 => {
                let text = match flag {
                    "--version" => concat!("hxe ", env!("CARGO_PKG_VERSION")),
                    "--help-expr" => {
                        r#"HelixExpr syntax
Values: null, true, false, 42, 3.14, "text", [1,2], {x:1}
Operators: + - * / % **   == != < <= > >=   and or not
Columns: @0 (whole row), @1 (first field), @price (named field)
Stream: @__index (one-based), @__file (source), @__sum (bound state)
Bind and reuse: 2 as @x; @x * 3
Functions: if(@1 > 0, @1, 0), map([1,2], x => @x * 2)
Pipeline: @1 | upper()
Environment: version(), platform(), now(), cwd(), env("HOME")
Output: print(@1), eprint(@1)
Only run trusted scripts. See docs/LANGUAGE.md for the full language."#
                    }
                    _ => HELP,
                };
                return writeln!(io::stdout().lock(), "{text}")
                    .map_err(|e| (1, e.to_string()));
            }
            "-o" | "--outfile" if dest.is_none() => {
                dest = Some(PathBuf::from(args.next().ok_or_else(usage)?))
            }
            "-E" | "--expr" | "-F" | "--expr-file" if source.is_none() => {
                source = Some((
                    matches!(flag, "-F" | "--expr-file"),
                    args.next().ok_or_else(usage)?,
                ));
            }
            "--" => positional = true,
            "-H" | "--header" if !input.header => input.header = true,
            "--row" | "--colnames" | "-d" | "--delimiter" | "--mode" => {
                let arg = args
                    .next()
                    .and_then(|v| v.into_string().ok())
                    .ok_or_else(usage)?;
                match flag {
                    "--row" => input.rows.push(arg),
                    "--colnames" if input.names.is_none() => input.names = Some(arg),
                    "--mode"
                        if mode.is_none()
                            && matches!(
                                arg.as_str(),
                                "eval" | "skip-null" | "filter" | "extend" | "mutate"
                            ) =>
                    {
                        mode = Some(arg)
                    }
                    "-d" | "--delimiter"
                        if input.delim.is_none()
                            && arg.len() == 1
                            && arg != "\r"
                            && arg != "\n" =>
                    {
                        input.delim = Some(arg.as_bytes()[0])
                    }
                    _ => return Err(usage()),
                }
            }
            "-" => input.files.push(flag.into()),
            _ if !flag.starts_with('-') => input.files.push(flag.into()),
            _ => return Err(usage()),
        }
    }
    let mode = mode.as_deref().unwrap_or("eval");
    let single = input.files.is_empty() && input.rows.is_empty();
    if input.files.iter().filter(|v| *v == "-").count() > 1
        || input.names.is_some() && input.rows.is_empty()
        || !input.rows.is_empty()
            && (!input.files.is_empty() || input.header || input.delim.is_some())
        || single
            && (input.delim.is_some()
                || input.header
                || !matches!(mode, "eval" | "skip-null"))
    {
        return Err(usage());
    }
    let (file, arg) = source.ok_or_else(usage)?;
    let script = file.then(|| PathBuf::from(&arg));
    let text = if file {
        std::fs::read_to_string(&arg)
            .map_err(|e| (1, format!("{}: {e}", arg.to_string_lossy())))?
    } else {
        arg.into_string()
            .map_err(|_| (2, "Expected UTF-8 expression".into()))?
    };
    let sources = input
        .files
        .iter()
        .filter(|s| *s != "-")
        .map(Path::new)
        .chain(script.as_deref())
        .collect();
    let mut output = Output::new(dest.as_deref(), sources);
    output
        .check_sources()
        .map_err(|e| (if output.conflict { 2 } else { 1 }, e.to_string()))?;
    let result = if single {
        evaluate(&text, mode == "skip-null", &mut output)
    } else {
        table::execute(&input, &text, mode, &mut output)
    };
    result.map_err(|e| (if output.conflict { 2 } else { 1 }, e))
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err((code, message)) => {
            let _ = writeln!(io::stderr().lock(), "hxe: {message}");
            ExitCode::from(code)
        }
    }
}

#![forbid(unsafe_code)]
use helix_expr::{
    Error, Value, parse_with_registry,
    standard::{self, Channel, Environment},
};
use std::{
    io::{self, Write},
    process::ExitCode,
};

const VERSION: &str = env!("CARGO_PKG_VERSION");
const HELP: &str = "Usage: hxe (-E EXPR | -F FILE) [--mode eval|skip-null]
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

fn evaluate(source: &str, skip: bool) -> Result<(), String> {
    let program = parse_with_registry(source, standard::arity)
        .and_then(|expr| expr.bind(&[]))
        .map_err(diagnostic)?;
    let mut out = io::stdout().lock();
    let result = {
        let mut env = Environment::new(VERSION, |channel, line| match channel {
            Channel::Stdout => out.write_all(line.as_bytes()),
            Channel::Stderr => io::stderr().lock().write_all(line.as_bytes()),
        });
        program
            .eval_with(&[], &mut |name, args| env.call(name, args))
            .map_err(diagnostic)?
    };
    if !skip || !result.is_null() {
        let values = match &result {
            Value::List(items) if !items.is_empty() => items.as_slice(),
            value => std::slice::from_ref(value),
        };
        let mut row = String::new();
        for (i, value) in values.iter().enumerate() {
            let field = value
                .expression_text()
                .map_err(|kind| format!("{kind:?}"))?;
            if field.contains(['\n', '\r', '\t']) {
                return Err("Invalid output field".into());
            }
            if i > 0 {
                row.push('\t');
            }
            row.push_str(&field);
        }
        writeln!(out, "{row}").map_err(|e| e.to_string())?;
    }
    out.flush().map_err(|e| e.to_string())
}

fn run() -> Result<(), (u8, String)> {
    let mut args = std::env::args_os().skip(1);
    let mut source = None;
    let mut skip = None;
    let usage = || (2, HELP.to_string());
    while let Some(flag) = args.next() {
        let flag = flag.to_str().ok_or_else(usage)?;
        match flag {
            "--help" | "--version" | "--help-expr"
                if source.is_none() && skip.is_none() && args.len() == 0 =>
            {
                let text = match flag {
                    "--version" => concat!("hxe ", env!("CARGO_PKG_VERSION")),
                    "--help-expr" => {
                        "Bind with as @name, separate expressions with ; and use @name to read a value.\nExample: 2 as @x; @x * 3"
                    }
                    _ => HELP,
                };
                return writeln!(io::stdout().lock(), "{text}")
                    .map_err(|e| (1, e.to_string()));
            }
            "-E" | "--expr" | "-F" | "--expr-file" if source.is_none() => {
                source = Some((
                    matches!(flag, "-F" | "--expr-file"),
                    args.next().ok_or_else(usage)?,
                ));
            }
            "--mode" if skip.is_none() => {
                skip = Some(match args.next().as_deref().and_then(|a| a.to_str()) {
                    Some("eval") => false,
                    Some("skip-null") => true,
                    _ => return Err(usage()),
                })
            }
            _ => return Err(usage()),
        }
    }
    let (file, arg) = source.ok_or_else(usage)?;
    let text = if file {
        std::fs::read_to_string(&arg)
            .map_err(|e| (1, format!("{}: {e}", arg.to_string_lossy())))?
    } else {
        arg.into_string()
            .map_err(|_| (2, "Expected UTF-8 expression".into()))?
    };
    evaluate(&text, skip.unwrap_or(false)).map_err(|e| (1, e))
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

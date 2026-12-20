#![forbid(unsafe_code)]
mod args;
mod diagnostic;
mod mode;
mod output;
mod table;
use args::{Action, Source};
use diagnostic::{evaluation, plain as diagnostic};
use helixexpr::{
    Expression, Value, ast, parse_with_registry,
    standard::{self, Environment},
};
use mode::Mode;
use output::Output;
use std::{
    io::{self, Write},
    process::ExitCode,
};

const VERSION: &str = env!("CARGO_PKG_VERSION");

struct Script<'s> {
    expr: Expression<'s>,
    tree: Option<ast::Expr>,
    mutation: Option<String>,
}

impl<'s> Script<'s> {
    fn parse(source: &'s str, mode: Mode, named_header: bool) -> Result<Self, String> {
        // Check calls before inspecting the final expression for output labels.
        let expr = parse_with_registry(source, standard::arity).map_err(diagnostic)?;
        let tree = (named_header || mode == Mode::Mutate)
            .then(|| ast::parse(source))
            .transpose()
            .map_err(diagnostic)?;
        let mutation = if mode == Mode::Mutate {
            Some(
                tree.as_ref()
                    .and_then(ast::Expr::get_mutate_target)
                    .ok_or("Expected final as @column binding")?,
            )
        } else {
            None
        };
        Ok(Self {
            expr,
            tree,
            mutation,
        })
    }
}

fn evaluate(source: &str, mode: Mode, output: &mut Output<'_>) -> Result<(), String> {
    let expr = Script::parse(source, mode, false)?.expr;
    let mut env = Environment::native(VERSION);
    let result = helixexpr::Session::eval_once_with_reason(&expr, &mut |name, args| {
        env.call(name, args)
    })
    .map_err(evaluation)?;
    if mode == Mode::Filter {
        if result.as_bool() {
            output.line(b"\n")?;
        }
    } else if mode != Mode::SkipNull || !result.is_null() {
        let row = render(&result)?.join("\t");
        output.line(format!("{row}\n").as_bytes())?;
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

fn inspect(expr: &Expression<'_>, names: Option<&str>) -> Result<(), String> {
    use helixexpr::ReferenceKind::*;
    if let Some(names) = names {
        let headers = args::inline_names(names).collect::<Vec<_>>();
        helixexpr::Session::new(expr, &headers, &[]).map_err(diagnostic)?;
    }
    let mut out = io::BufWriter::new(io::stdout().lock());
    for r in expr.references() {
        let label = match r.kind {
            Row => "row",
            Name(name) if name.starts_with("__") => "session read",
            Column(_) | Name(_) | QuotedColumn(_) => "column",
            HostCall(_) => "host",
            SessionTarget(_) => "session write",
        };
        // Quoted names may contain line breaks. Keep each occurrence on one line.
        let mut spelling = String::new();
        for ch in r.spelling.chars() {
            if ch.is_control() || ch == '\\' {
                spelling.extend(ch.escape_debug());
            } else {
                spelling.push(ch);
            }
        }
        writeln!(out, "{label} {spelling} at bytes {:?}", r.span)
            .map_err(|e| e.to_string())?;
    }
    let mut warnings = expr
        .regex_warnings()
        .into_iter()
        .map(|w| (w.span.start, "regex", diagnostic(w)))
        .chain(
            expr.format_warnings()
                .into_iter()
                .map(|w| (w.error.span.start, "fmt", diagnostic::format_warning(w))),
        )
        .collect::<Vec<_>>();
    warnings.sort_by_key(|w| w.0);
    for (_, label, message) in warnings {
        writeln!(out, "warning {label} literal: {message}")
            .map_err(|e| e.to_string())?;
    }
    out.flush().map_err(|e| e.to_string())
}

fn run() -> Result<(), (u8, String)> {
    let Some(opts) = args::parse()? else {
        return Ok(());
    };
    let file_text;
    let text = match &opts.source {
        Source::Expression(text) => text,
        Source::File(path) => {
            file_text = std::fs::read_to_string(path)
                .map_err(|e| (1, format!("{}: {e}", path.display())))?;
            &file_text
        }
    };

    let table = match &opts.action {
        Action::Check => {
            return Script::parse(text, opts.mode, false)
                .map(|_| ())
                .map_err(|e| (1, e));
        }
        Action::Inspect(names) => {
            let script = Script::parse(text, opts.mode, false).map_err(|e| (1, e))?;
            return inspect(&script.expr, names.as_deref()).map_err(|e| (1, e));
        }
        Action::Once => None,
        Action::Table(table) => Some(table),
    };
    let mut output = opts.output().map_err(|e| (1, e.to_string()))?;
    output
        .check_sources()
        .map_err(|e| (if output.conflict { 2 } else { 1 }, e.to_string()))?;
    let result = match table {
        None => evaluate(text, opts.mode, &mut output),
        Some(input) => table::execute(input, text, opts.mode, &mut output),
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

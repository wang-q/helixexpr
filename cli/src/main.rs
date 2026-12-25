#![forbid(unsafe_code)]
mod args;
mod diagnostic;
mod imports;
mod layout;
mod mode;
mod output;
mod record;
mod table;
use args::{Action, Source};
use diagnostic::{evaluation, plain as diagnostic};
use helixexpr::{
    Expression, Session, ast,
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
    imports: Option<helixexpr::imports::Plan<'s>>,
    expr: Expression<'s>,
    tree: Option<ast::Expr>,
    mutation: Option<String>,
    mode: Mode,
}

impl<'s> Script<'s> {
    fn parse(
        graph: Option<&'s helixexpr::imports::Graph>,
        source: &'s str,
        mode: Mode,
        named_header: bool,
    ) -> Result<Self, String> {
        let imports = graph
            .map(|g| g.check(standard::arity, standard::named_arguments))
            .transpose()
            .map_err(|e| e.to_string())?;
        let (expr, tree) = if let Some(g) = graph {
            let (expr, tree) = g
                .entry_program(standard::arity, standard::named_arguments)
                .map_err(|e| e.to_string())?;
            (
                expr,
                if named_header || mode == Mode::Mutate {
                    tree
                } else {
                    None
                },
            )
        } else {
            let doc = standard::source(source).map_err(diagnostic)?;
            if named_header || mode == Mode::Mutate {
                doc.program_with_result_ast(standard::arity)
                    .map_err(diagnostic)?
            } else {
                (
                    doc.program_with_registry(standard::arity)
                        .map_err(diagnostic)?,
                    None,
                )
            }
        };
        mode.check_result(&expr)?;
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
            imports,
            expr,
            tree,
            mutation,
            mode,
        })
    }
}

fn execute<'a>(
    graph: Option<&'a helixexpr::imports::Graph>,
    source: &str,
    mode: Mode,
    table: Option<&args::Table>,
    output: &mut Output<'a>,
) -> Result<(), String> {
    if let Some(g) = graph {
        for id in g.order().take_while(|id| *id != g.entry_id()) {
            output.protect(std::path::Path::new(id));
        }
    }
    output.check_sources().map_err(|e| e.to_string())?;
    let script = Script::parse(
        graph,
        source,
        mode,
        table.is_some_and(args::Table::named_header),
    )?;
    if let Some(input) = table {
        table::execute(input, script, output)?;
    } else {
        let mut env = Environment::native(VERSION);
        let value = if let Some(plan) = &script.imports {
            let mut work = helixexpr::WorkBudget::default();
            let mut host = |name: &str, args: &[helixexpr::Value]| {
                env.call_with_options(name, args)
            };
            let session = plan
                .session(&script.expr, &[], 0, &mut host, &mut work)
                .map_err(|e| e.to_string())?;
            session
                .eval_once_with_budget(&mut host, &mut work)
                .map_err(|e| diagnostic::session(*e))?
        } else {
            Session::eval_once_with_reason(&script.expr, &mut |name, args| {
                env.call_with_options(name, args)
            })
            .map_err(evaluation)?
        };
        mode.write_result(value.as_ref(), None, &mut Vec::new(), output)?;
    }
    output.finish()
}

fn inspect(script: &Script<'_>, names: Option<&str>) -> Result<(), String> {
    use helixexpr::ReferenceKind::*;
    let expr = &script.expr;
    if let Some(names) = names {
        let headers = args::inline_names(names).collect::<Vec<_>>();
        if let Some(plan) = &script.imports {
            plan.check_session(expr, &headers, headers.len())
                .map_err(|e| e.to_string())?;
        } else {
            Session::new(expr, &headers, &[]).map_err(diagnostic)?;
        }
    }
    let mut out = io::BufWriter::new(io::stdout().lock());
    let aliases = script
        .imports
        .as_ref()
        .map(|p| p.graph().aliases())
        .unwrap_or_default();
    for r in expr.references() {
        let label = match r.kind {
            Name(name) if aliases.contains(&name) => "import",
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
        .chain(
            expr.date_warnings()
                .into_iter()
                .map(|w| (w.error.span.start, "date", diagnostic::date_warning(w))),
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
    let graph = opts
        .imports
        .as_deref()
        .map(|root| imports::load(root, &opts.source))
        .transpose()
        .map_err(|e| (1, e))?;
    let file_text;
    let text = if let Some(g) = &graph {
        g.entry_text()
    } else {
        match &opts.source {
            Source::Expression(text) => text,
            Source::File(path) => {
                file_text = std::fs::read_to_string(path)
                    .map_err(|e| (1, format!("{}: {e}", path.display())))?;
                &file_text
            }
        }
    };

    let table = match &opts.action {
        Action::Check => {
            return Script::parse(graph.as_ref(), text, opts.mode, false)
                .map(|_| ())
                .map_err(|e| (1, e));
        }
        Action::Inspect(names) => {
            let script = Script::parse(graph.as_ref(), text, opts.mode, false)
                .map_err(|e| (1, e))?;
            return inspect(&script, names.as_deref()).map_err(|e| (1, e));
        }
        Action::Once => None,
        Action::Table(table) => Some(table),
    };
    let mut output = opts.output().map_err(|e| (1, e.to_string()))?;
    execute(graph.as_ref(), text, opts.mode, table, &mut output)
        .map_err(|e| (if output.conflict { 2 } else { 1 }, e))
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

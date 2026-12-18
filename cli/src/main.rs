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
const SYNTAX: &str = r#"HelixExpr syntax
Values: null, true, false, 42, 3.14, "text", [1,2], {x:1}
Operators: + - * / % **   == != < <= > >=   and or not
Columns: @0 (whole row), @1 (first field), @price (named field)
Stream: @__index (one-based), @__file (source), @__sum (bound state)
Bind and reuse: 2 as @x; @x * 3
Functions: if(@1 > 0, @1, 0), map([1,2], x => @x * 2)
Pipeline: @1 | upper()
Environment: version(), platform(), now(), cwd(), env("HOME")
Output: print(@1), eprint(@1)
Only run trusted scripts. See docs/LANGUAGE.md for the full language."#;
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
    use clap::{Arg, ArgAction, ArgGroup, Command};
    let mut cmd=Command::new("hxe").version(VERSION)
 .about("Evaluate a trusted expression once or per record. Use stdin for standard input.")
 .after_long_help("Examples:\n  hxe -E '2 + 3'\n  hxe -HaE '@price * @qty as @total' sales.tsv")
 .arg(Arg::new("expr").short('E').long("expr").allow_hyphen_values(true).help("Evaluate an expression"))
 .arg(Arg::new("script").short('F').long("expr-file").value_parser(clap::value_parser!(PathBuf)).help("Read a UTF-8 script"))
 .arg(Arg::new("syntax").long("help-expr").action(ArgAction::SetTrue).exclusive(true).help("Show expression syntax"))
 .group(ArgGroup::new("source").args(["expr","script","syntax"]).multiple(false))
 .arg(Arg::new("check").short('c').long("check").action(ArgAction::SetTrue).conflicts_with_all(["row","names","headers","delimiter","dest","output-mode"]).help("Check syntax and function arity without running"))
 .arg(Arg::new("files").num_args(0..).help("Script when -E/-F is absent, then data files (.gz supported) or stdin"))
 .group(ArgGroup::new("headers").args(["header","hash1","hash","lines"]).multiple(false))
 .arg(Arg::new("hash").long("header-hash").action(ArgAction::SetTrue).requires("files").help("Treat leading # lines as metadata"))
 .arg(Arg::new("lines").long("header-lines").value_name("N").requires("files").value_parser(clap::value_parser!(usize)).help("Treat the first N lines as metadata"))
 .arg(Arg::new("hash1").long("header-hash1").action(ArgAction::SetTrue).requires("files").help("Skip leading # comments and use the next line as column names"))
 .arg(Arg::new("header").short('H').long("header").action(ArgAction::SetTrue).requires("files").help("Read column names from each file"))
 .arg(Arg::new("delimiter").short('d').long("delimiter").requires("files").help("ASCII field separator (default TAB, also accepts \\t)"))
 .arg(Arg::new("row").short('r').long("row").action(ArgAction::Append).allow_hyphen_values(true).conflicts_with_all(["headers","delimiter"]).help("Comma-separated inline row (repeatable)"))
 .arg(Arg::new("names").short('n').long("colnames").requires("row").help("Comma-separated inline column names"))
 .arg(Arg::new("dest").short('o').long("outfile").value_parser(clap::value_parser!(PathBuf)).help("Write results and print output here (default stdout)"))
 .arg(Arg::new("mode").short('m').long("mode").value_parser(["eval","filter","extend","mutate","skip-null"]).help("Output mode (default eval)"))
 .group(ArgGroup::new("output-mode").args(["mode","filter","extend","mutate","skip-null"]).multiple(false));
    let switches = [
        ("filter", 'f', "Keep matching rows"),
        ("extend", 'a', "Append result columns"),
        ("mutate", 'u', "Update a named column"),
        ("skip-null", 's', "Skip null results"),
    ];
    for (name, short, desc) in switches {
        cmd = cmd.arg(
            Arg::new(name)
                .short(short)
                .action(ArgAction::SetTrue)
                .help(desc),
        );
    }
    let mut m = cmd.get_matches();
    if m.get_flag("syntax") {
        return writeln!(io::stdout().lock(), "{SYNTAX}")
            .map_err(|e| (1, e.to_string()));
    }
    let mode = m
        .get_one::<String>("mode")
        .map(String::as_str)
        .or_else(|| {
            switches
                .iter()
                .find(|(name, _, _)| m.get_flag(name))
                .map(|s| s.0)
        })
        .unwrap_or("eval")
        .to_owned();
    let delim = match m.get_one::<String>("delimiter") {
        None => None,
        Some(d) if d == r"\t" => Some(b'\t'),
        Some(d) if d.len() == 1 && d != "\r" && d != "\n" => Some(d.as_bytes()[0]),
        _ => return Err((2, "Expected one ASCII delimiter other than CR or LF".into())),
    };
    let mut input = table::Input {
        files: m.remove_many("files").into_iter().flatten().collect(),
        rows: m.remove_many("row").into_iter().flatten().collect(),
        names: m.remove_one("names"),
        header: if let Some(&n) = m.get_one::<usize>("lines") {
            if n == 0 {
                return Err((2, "--header-lines must be positive".into()));
            }
            Some(helixtsv::HeaderMode::LinesN(n))
        } else if m.get_flag("hash") {
            Some(helixtsv::HeaderMode::HashLines)
        } else if m.get_flag("header") {
            Some(helixtsv::HeaderMode::FirstLine)
        } else if m.get_flag("hash1") {
            Some(helixtsv::HeaderMode::HashLines1)
        } else {
            None
        },
        delim,
    };
    let mut script = m.remove_one::<PathBuf>("script");
    if script.is_none() && !m.contains_id("expr") {
        if input.files.is_empty() {
            return Err((2, "Expected an expression or script".into()));
        }
        script = Some(input.files.remove(0).into());
    }
    if script
        .as_ref()
        .is_some_and(|p| p.as_os_str() == "-" || p.as_os_str() == "stdin")
    {
        return Err((2, "Expected a script file, not stdin".into()));
    }
    if !input.files.is_empty() && (!input.rows.is_empty() || m.get_flag("check")) {
        return Err((2, "Unexpected data files with --row or --check".into()));
    }
    if input.files.iter().any(|file| file == "-") {
        return Err((2, "Use stdin for standard input".into()));
    }
    let single = input.files.is_empty() && input.rows.is_empty();
    if single
        && (input.header.is_some()
            || input.delim.is_some()
            || !matches!(mode.as_str(), "eval" | "skip-null"))
    {
        return Err((2, format!("{mode} requires input")));
    }
    if input.files.iter().filter(|s| *s == "stdin").count() > 1 {
        return Err((2, "Repeated stdin".into()));
    }

    let dest = m.remove_one::<PathBuf>("dest");
    if dest.as_ref().is_some_and(|p| p.as_os_str() == "-") {
        return Err((2, "Use stdout for standard output".into()));
    }
    let dest = dest.filter(|p| p.as_os_str() != "stdout");
    let text = if let Some(path) = &script {
        std::fs::read_to_string(path)
            .map_err(|e| (1, format!("{}: {e}", path.display())))?
    } else {
        m.remove_one::<String>("expr").unwrap()
    };
    if m.get_flag("check") {
        return parse_with_registry(&text, standard::arity)
            .map(|_| ())
            .map_err(|e| (1, diagnostic(e)));
    }
    let sources = input
        .files
        .iter()
        .filter(|s| *s != "stdin")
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
        table::execute(&input, &text, &mode, &mut output)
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

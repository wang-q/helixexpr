#![forbid(unsafe_code)]
mod diagnostic;
mod output;
mod table;
use diagnostic::{evaluation, plain as diagnostic};
use helixexpr::{
    Expression, Value, ast, parse_with_registry,
    standard::{self, Environment},
};
use output::Output;
use std::path::{Path, PathBuf};
use std::{
    io::{self, Write},
    process::ExitCode,
};

const VERSION: &str = env!("CARGO_PKG_VERSION");
const HEADERS: &str = r#"Choose one header mode per command:
  -H, --header      Use the first line as column names, even if empty.
  --header-hash1    Skip leading empty lines, then consecutive # comments.
                    Use the next line as names, even if empty.
  --header-hash     Keep leading # comments as metadata. Skip empty lines
                    before, after and between comments until data starts.
  --header-lines N  Keep up to N lines as metadata, including empty lines.
                    N must be positive.

Both hash modes recognize # only at the start of a line. After the header,
all lines are data. Metadata provides no names and cannot be used with mutate.
Read headers per file and output once. Duplicate names resolve to the first
occurrence. Filter, extend and mutate restore the order of the first header.
Use --text-column @id or --text-column @2 to keep nonempty fields as text.
Names follow each file's header. Positions follow the current input order."#;
const SYNTAX: &str = r#"HelixExpr syntax
Values: null, true, false, 42, 3.14, "text", [1,2]
Association lists: [["x",1]] as @r; [@r:x, lookup(@r,"x"), assoc(@r,"x")]
Operators: + - * / % **   == != < <= > >=   and or not
Text comparisons: eq ne lt le gt ge
Columns: @0 (whole row), @1 (first field), @price (named field)
Stream: @__index (one-based), @__file (source), @__sum (bound state)
Bind and reuse: 2 as @x; @x * 3
Functions: if(@1 > 0, @1, 0), map([1,2], x => @x * 2)
Pipeline: @1 | upper()
Environment: version(), platform(), now(), cwd(), env("HOME")
Output: print(@1), eprint(@1)
Only run trusted scripts. See docs/spec/README.md for the language rules and examples."#;
struct Script<'s> {
    expr: Expression<'s>,
    tree: Option<ast::Expr>,
    mutation: Option<String>,
}

impl<'s> Script<'s> {
    fn parse(source: &'s str, mode: &str, named_header: bool) -> Result<Self, String> {
        // Check calls before inspecting the final expression for output labels.
        let expr = parse_with_registry(source, standard::arity).map_err(diagnostic)?;
        let tree = (named_header || mode == "mutate")
            .then(|| ast::parse(source))
            .transpose()
            .map_err(diagnostic)?;
        let mutation = if mode == "mutate" {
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

fn evaluate(source: &str, mode: &str, output: &mut Output<'_>) -> Result<(), String> {
    let expr = Script::parse(source, mode, false)?.expr;
    let mut env = Environment::native(VERSION);
    let result = helixexpr::Session::eval_once_with_reason(&expr, &mut |name, args| {
        env.call(name, args)
    })
    .map_err(evaluation)?;
    if mode == "filter" {
        if result.as_bool() {
            output.line(b"\n")?;
        }
    } else if mode != "skip-null" || !result.is_null() {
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
        let headers = table::inline_names(names).collect::<Vec<_>>();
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
    use clap::{Arg, ArgAction, ArgGroup, Command};
    let mut cmd = Command::new("hxe").version(VERSION)
 .disable_help_flag(true).disable_version_flag(true)
 .arg(Arg::new("brief").short('h').action(ArgAction::SetTrue).conflicts_with("check").help("Print short help"))
 .arg(Arg::new("help").long("help").action(ArgAction::SetTrue).conflicts_with("check").help("Print help"))
 .arg(Arg::new("version").long("version").short('V').action(ArgAction::SetTrue).conflicts_with("check").help("Print version"))
 .about("Evaluate a trusted expression once or per record. Use stdin for standard input.")
 .after_long_help(r#"Input:
  With no data source, evaluate once. To read a pipe, specify stdin.
  -E takes precedence over -F. Otherwise the first positional file is the script.
  Inline rows (-r) override files. Use -n for their names. Both use commas.
  For files, -d sets the delimiter and -H reads column names per file.

Output:
  e eval       Write the result. Lists expand one level.
  f filter     Write input rows with a truthy result.
  a extend     Append result fields, including empty text.
  u mutate     Replace the first matching column using the final as @name.
               With input, the column must exist in the names and each row.
  s skip-null  Skip null results only.
  Null result fields are written as empty TSV fields.
  Tabs and newlines in text are written literally. Results are buffered.
  print writes directly to stdout, even with -o. Use --line-buffered for order.

Examples:
  hxe -E '2 + 3'
  hxe --text-column @id -H -E '[@id,@qty*2]' orders.tsv
  hxe -HaE '@price * @qty as @total' sales.tsv.gz
  hxe -fE '@2 > 5' stdin
  hxe -m e -E '@0' -r a,b
  hxe -HuE 'upper(@name) as @name' names.tsv
  hxe -c script.hxe
  hxe --inspect -n price,qty -E '@price * @qty'
  hxe script.hxe stdin

See --help-headers and --help-expr."#)
 .arg(Arg::new("expr").short('E').long("expr").allow_hyphen_values(true).help("Evaluate an expression"))
 .arg(Arg::new("script").short('F').long("expr-file").value_parser(clap::value_parser!(PathBuf)).help("Read a UTF-8 script"))
 .arg(Arg::new("syntax").long("help-expr").action(ArgAction::SetTrue).exclusive(true).help("Show expression syntax (use alone)"))
 .arg(Arg::new("help-headers").long("help-headers").exclusive(true).action(ArgAction::SetTrue).help("Explain header handling (use alone)"))
 .arg(Arg::new("line-buffered").long("line-buffered").action(ArgAction::SetTrue).conflicts_with("check").help("Flush after each output line"))
 .arg(Arg::new("check").short('c').long("check").action(ArgAction::SetTrue).conflicts_with_all(["row","names","headers","delimiter","dest","output-mode"]).help("Check syntax and static calls without binding inputs or running"))
 .arg(Arg::new("inspect").long("inspect").action(ArgAction::SetTrue)
    .conflicts_with_all(["check","brief","help","version","row","headers","delimiter","text-column","dest","line-buffered","output-mode"])
    .help("List references and warnings for literal regex patterns and fmt templates without running. Use -n to check the layout"))
 .arg(Arg::new("files").num_args(0..).help("Script when -E/-F is absent, then data files (.gz supported) or stdin"))
 .group(ArgGroup::new("headers").args(["header","hash1","hash","lines"]).multiple(false))
 .arg(Arg::new("hash").long("header-hash").action(ArgAction::SetTrue).help("Keep leading # comments as metadata, skipping empty lines"))
 .arg(Arg::new("lines").long("header-lines").value_name("N").value_parser(clap::value_parser!(usize)).help("Keep up to N lines as metadata (N must be positive)"))
 .arg(Arg::new("hash1").long("header-hash1").action(ArgAction::SetTrue).help("Skip initial empty lines, then # comments, then read column names"))
 .arg(Arg::new("header").short('H').long("header").action(ArgAction::SetTrue).help("Read column names from each file"))
 .arg(Arg::new("delimiter").short('d').long("delimiter").help("ASCII field separator (default TAB, also accepts \\t)"))
 .arg(Arg::new("text-column").long("text-column").value_name("COLUMN").action(ArgAction::Append).value_parser(table::text_column).conflicts_with("check").help("Keep nonempty values of @name or @2 as text (repeatable)"))
 .arg(Arg::new("row").short('r').long("row").action(ArgAction::Append).allow_hyphen_values(true).help("Comma-separated inline row (repeatable)"))
 .arg(Arg::new("names").short('n').long("colnames").help("Comma-separated names for inline rows or --inspect"))
 .arg(Arg::new("dest").short('o').long("outfile").value_parser(clap::value_parser!(PathBuf)).help("Write results here (print stays on stdout) (default stdout)"))
 .arg(Arg::new("mode").short('m').long("mode").value_parser(["eval","filter","extend","mutate","skip-null","e","f","a","u","s"]).help("Output mode (default eval)"))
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
    let mut m = cmd.get_matches_mut();
    if m.get_flag("brief") {
        return cmd.print_help().map_err(|e| (1, e.to_string()));
    }
    if m.get_flag("help") {
        return cmd.print_long_help().map_err(|e| (1, e.to_string()));
    }
    if m.get_flag("version") {
        return write!(io::stdout().lock(), "{}", cmd.render_version())
            .map_err(|e| (1, e.to_string()));
    }
    if m.get_flag("help-headers") {
        return writeln!(io::stdout().lock(), "{HEADERS}")
            .map_err(|e| (1, e.to_string()));
    }
    if m.get_flag("syntax") {
        return writeln!(io::stdout().lock(), "{SYNTAX}")
            .map_err(|e| (1, e.to_string()));
    }
    let mode = match m
        .remove_one::<String>("mode")
        .as_deref()
        .or_else(|| {
            switches
                .iter()
                .find(|(name, _, _)| m.get_flag(name))
                .map(|s| s.0)
        })
        .unwrap_or("eval")
    {
        "e" | "eval" => "eval",
        "a" | "extend" => "extend",
        "f" | "filter" => "filter",
        "s" | "skip-null" => "skip-null",
        "u" | "mutate" => "mutate",
        _ => unreachable!(),
    };
    let mut input = table::Input {
        files: m.remove_many("files").into_iter().flatten().collect(),
        rows: m.remove_many("row").into_iter().flatten().collect(),
        names: m.remove_one("names"),
        text_columns: m.remove_many("text-column").into_iter().flatten().collect(),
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
        delim: None,
    };
    let explicit_script = m.remove_one::<PathBuf>("script");
    let mut script = explicit_script.clone();
    if m.contains_id("expr") {
        script = None;
    } else if script.is_none() {
        if input.files.is_empty() {
            return Err((2, "Expected an expression or script".into()));
        }
        script = Some(input.files.remove(0).into());
    }
    if script
        .as_ref()
        .or(explicit_script.as_ref())
        .is_some_and(|p| p.as_os_str() == "-" || p.as_os_str() == "stdin")
    {
        return Err((2, "Expected a script file, not stdin".into()));
    }
    for flag in ["check", "inspect"] {
        if !input.files.is_empty() && m.get_flag(flag) {
            return Err((2, format!("Unexpected data files with --{flag}")));
        }
    }
    if input.files.iter().any(|file| file == "-") {
        return Err((2, "Use stdin for standard input".into()));
    }
    if !input.rows.is_empty() {
        input.header = None;
    } else if !m.get_flag("inspect") {
        input.names = None;
    }
    let single = input.files.is_empty() && input.rows.is_empty();
    if !input.text_columns.is_empty() {
        if single {
            return Err((
                2,
                "--text-column requires input rows or a data source".into(),
            ));
        }
        if input.names.is_none()
            && !input.named_header()
            && input
                .text_columns
                .iter()
                .any(|c| matches!(c, ast::ColumnRef::Name(_)))
        {
            return Err((
                2,
                "Named --text-column requires -n with -r, -H or --header-hash1".into(),
            ));
        }
    }
    if !single
        && input.rows.is_empty()
        && let Some(d) = m.get_one::<String>("delimiter")
    {
        input.delim = Some(match d.as_bytes() {
            b"\\t" => b'\t',
            [byte] => *byte,
            _ => {
                return Err((1, format!("Expected a single-byte delimiter, got {d:?}")));
            }
        });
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
    if m.get_flag("check") || m.get_flag("inspect") {
        let script = Script::parse(&text, mode, false).map_err(|e| (1, e))?;
        if m.get_flag("inspect") {
            inspect(&script.expr, input.names.as_deref()).map_err(|e| (1, e))?;
        }
        return Ok(());
    }
    // Ignored alternatives need no read access. Still protect existing aliases.
    let mut sources = Vec::new();
    if dest.is_some() {
        for file in input.files.iter().filter(|s| *s != "stdin") {
            let path = Path::new(file);
            if input.rows.is_empty()
                || path.try_exists().map_err(|e| (1, e.to_string()))?
            {
                sources.push(path);
            }
        }
        if let Some(path) = script.as_deref().or(explicit_script.as_deref())
            && (script.is_some() || path.try_exists().map_err(|e| (1, e.to_string()))?)
        {
            sources.push(path);
        }
    }
    let reads_stdin = input.rows.is_empty() && input.files.iter().any(|f| f == "stdin");
    let mut output = Output::new(
        dest.as_deref(),
        sources,
        reads_stdin,
        m.get_flag("line-buffered"),
    );
    output
        .check_sources()
        .map_err(|e| (if output.conflict { 2 } else { 1 }, e.to_string()))?;
    let result = if single {
        evaluate(&text, mode, &mut output)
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

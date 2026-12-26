//! Resolve command-line choices before reading a script or opening a table.
use crate::{VERSION, mode::Mode, output::Output};
use clap::{Arg, ArgAction, ArgGroup, ArgMatches, Command};
use helixexpr::ast;
use helixtsv::HeaderMode;
use std::{
    io::{self, Write},
    path::{Path, PathBuf},
};

pub enum Source {
    Expression(String),
    File(PathBuf),
}

pub enum Action {
    Check,
    Inspect(Option<String>),
    Once,
    Table(Table),
}

pub struct Options {
    pub source: Source,
    pub imports: Option<PathBuf>,
    pub action: Action,
    pub mode: Mode,
    dest: Option<PathBuf>,
    line_buffered: bool,
    // An -E expression can supersede -F, and -r rows can supersede files.
    // Existing paths still have to be protected from -o.
    ignored: Vec<PathBuf>,
}

pub struct Table {
    pub rows: Rows,
    pub text_columns: Vec<ast::ColumnRef>,
}

pub enum Rows {
    Inline {
        rows: Vec<String>,
        names: Option<String>,
    },
    Files {
        files: Vec<String>,
        header: Option<HeaderMode>,
        delimiter: u8,
    },
}

impl Options {
    // Do this after reading the script, but before parsing or calling the host.
    pub fn output(&self) -> io::Result<Output<'_>> {
        let mut paths = Vec::new();
        let mut reads_stdin = false;
        if self.dest.is_some() {
            if let Action::Table(Table {
                rows: Rows::Files { files, .. },
                ..
            }) = &self.action
            {
                for name in files {
                    if name == "stdin" {
                        reads_stdin = true;
                    } else {
                        paths.push(Path::new(name));
                    }
                }
            }
            for path in &self.ignored {
                if path.try_exists()? {
                    paths.push(path);
                }
            }
            if let Source::File(path) = &self.source {
                paths.push(path);
            }
        }
        Ok(Output::new(
            self.dest.as_deref(),
            paths,
            reads_stdin,
            self.line_buffered,
        ))
    }
}

// Reuse expression syntax, but require a single column token, with no
// parentheses, comments or other parts of an expression.
fn text_column(source: &str) -> Result<ast::ColumnRef, String> {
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

fn named_header(header: Option<HeaderMode>) -> bool {
    matches!(header, Some(HeaderMode::FirstLine | HeaderMode::HashLines1))
}

impl Table {
    pub fn named_header(&self) -> bool {
        match &self.rows {
            Rows::Files { header, .. } => named_header(*header),
            Rows::Inline { .. } => false,
        }
    }
}

fn header_mode(m: &ArgMatches) -> Result<Option<HeaderMode>, (u8, String)> {
    Ok(if let Some(&n) = m.get_one::<usize>("lines") {
        if n == 0 {
            return Err((2, "--header-lines must be positive".into()));
        }
        Some(HeaderMode::LinesN(n))
    } else if m.get_flag("hash") {
        Some(HeaderMode::HashLines)
    } else if m.get_flag("header") {
        Some(HeaderMode::FirstLine)
    } else if m.get_flag("hash1") {
        Some(HeaderMode::HashLines1)
    } else {
        None
    })
}

fn delimiter(m: &ArgMatches) -> Result<u8, (u8, String)> {
    let Some(d) = m.get_one::<String>("delimiter") else {
        return Ok(b'\t');
    };
    match d.as_bytes() {
        b"\\t" => Ok(b'\t'),
        [byte] => Ok(*byte),
        _ => Err((1, format!("Expected a single-byte delimiter, got {d:?}"))),
    }
}

// Keep the help order: full names first, then the corresponding aliases.
const MODES: [(&str, &str, Mode); 5] = [
    ("eval", "e", Mode::Eval),
    ("filter", "f", Mode::Filter),
    ("extend", "a", Mode::Extend),
    ("mutate", "u", Mode::Mutate),
    ("skip-null", "s", Mode::SkipNull),
];

fn output_mode(m: &ArgMatches) -> Mode {
    let selected = m
        .get_one::<String>("mode")
        .map(String::as_str)
        .or_else(|| m.get_one::<clap::Id>("output-mode").map(clap::Id::as_str));
    let Some(value) = selected else {
        return Mode::Eval;
    };
    MODES
        .into_iter()
        .find_map(|(name, alias, mode)| {
            (value == name || value == alias).then_some(mode)
        })
        .expect("validated output mode")
}

fn action(
    m: &mut ArgMatches,
    files: Vec<String>,
    header: Option<HeaderMode>,
    ignored: &mut Vec<PathBuf>,
) -> Result<Action, (u8, String)> {
    let names = m.remove_one("names");
    for flag in ["check", "inspect"] {
        if m.get_flag(flag) && !files.is_empty() {
            return Err((2, format!("Unexpected data files with --{flag}")));
        }
    }
    if m.get_flag("check") {
        return Ok(Action::Check);
    }
    if m.get_flag("inspect") {
        return Ok(Action::Inspect(names));
    }
    if files.iter().any(|file| file == "-") {
        return Err((2, "Use stdin for standard input".into()));
    }

    let inline = m.remove_many::<String>("row");
    let text_columns: Vec<_> =
        m.remove_many("text-column").into_iter().flatten().collect();
    if inline.is_none() && files.is_empty() {
        if !text_columns.is_empty() {
            return Err((
                2,
                "--text-column requires input rows or a data source".into(),
            ));
        }
        return Ok(Action::Once);
    }
    let named = if inline.is_some() {
        names.is_some()
    } else {
        named_header(header)
    };
    if !named
        && text_columns
            .iter()
            .any(|c| matches!(c, ast::ColumnRef::Name(_)))
    {
        return Err((
            2,
            "Named --text-column requires -n with -r, -H or --header-hash1".into(),
        ));
    }

    let rows = if let Some(rows) = inline {
        ignored.extend(
            files
                .into_iter()
                .filter(|f| f != "stdin")
                .map(PathBuf::from),
        );
        Rows::Inline {
            rows: rows.collect(),
            names,
        }
    } else {
        Rows::Files {
            files,
            header,
            delimiter: delimiter(m)?,
        }
    };
    Ok(Action::Table(Table { rows, text_columns }))
}

pub fn parse() -> Result<Option<Options>, (u8, String)> {
    let mut command = command();
    let mut m = command.get_matches_mut();
    if show_info(&mut command, &m).map_err(|e| (1, e.to_string()))? {
        return Ok(None);
    }
    let header = header_mode(&m)?;
    let mut files = m.remove_many::<String>("files").into_iter().flatten();
    let expr = m.remove_one("expr");
    let mut path = m.remove_one::<PathBuf>("script");
    if expr.is_none() && path.is_none() {
        path = files.next().map(PathBuf::from);
    }
    if path
        .as_ref()
        .is_some_and(|p| p.as_os_str() == "-" || p.as_os_str() == "stdin")
    {
        return Err((2, "Expected a script file, not stdin".into()));
    }
    let (source, unused_script) = match (expr, path) {
        (Some(expr), path) => (Source::Expression(expr), path),
        (None, Some(path)) => (Source::File(path), None),
        (None, None) => return Err((2, "Expected an expression or script".into())),
    };
    let mut ignored = Vec::new();
    let action = action(&mut m, files.collect(), header, &mut ignored)?;
    ignored.extend(unused_script);
    let dest = m.remove_one::<PathBuf>("dest");
    if dest.as_ref().is_some_and(|p| p.as_os_str() == "-") {
        return Err((2, "Use stdout for standard output".into()));
    }
    Ok(Some(Options {
        imports: m.remove_one("imports"),
        source,
        action,
        mode: output_mode(&m),
        dest: dest.filter(|p| p.as_os_str() != "stdout"),
        line_buffered: m.get_flag("line-buffered"),
        ignored,
    }))
}

fn show_info(cmd: &mut Command, m: &ArgMatches) -> io::Result<bool> {
    if m.get_flag("brief") {
        cmd.print_help()?;
    } else if m.get_flag("help") {
        cmd.print_long_help()?;
    } else if m.get_flag("version") {
        write!(io::stdout().lock(), "{}", cmd.render_version())?;
    } else if m.get_flag("help-headers") {
        writeln!(io::stdout().lock(), "{HEADERS}")?;
    } else if m.get_flag("syntax") {
        writeln!(io::stdout().lock(), "{SYNTAX}")?;
    } else {
        return Ok(false);
    }
    Ok(true)
}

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
Read headers per file. Write them once for scripts that return a result.
Duplicate names resolve to the first occurrence. Filter, extend and mutate
restore the order of the first header.
Use --text-column @id or --text-column @2 to keep nonempty fields as text.
Names follow each file's header. Positions follow the current input order."#;
const SYNTAX: &str = r#"HelixExpr syntax
Values: null, true, false, 42, 3.14, "text", [1,2]
Association lists: [["x",1]] as @r; [@r:x, lookup(@r,"x"), assoc(@r,"x")]
Operators: + - * / % **   == != < <= > >=   and or not
Compare two strings with str:eq, str:ne, str:lt, str:le, str:gt or str:ge.
For example, str:lt("10","2") is true.
Columns: @0 (whole row), @1 (first field), @price (named field)
Stream: @__index (one-based), @__file (source), @__sum (bound state)
Bind and reuse: 2 as @x; @x * 3
Unpack lists: [2,5] as [@x,@y]; @x * @y
List parameter: map([[2,5],[3,7]], [x,y] => @x * @y)
Each semicolon ends a statement and discards its value.
A final top-level expression without a semicolon supplies the result.
Print without a result: print(@1);
Functions: if(@1 > 0, @1, 0), map([1,2], x => @x * 2)
Pipeline: @1 | str:upper()
Environment: version(), platform(), date:now(), cwd(), env("HOME")
Output: print(@1), eprint(@1)
Only run trusted scripts. See docs/spec/README.md for the language rules and examples."#;

const DETAILS: &str = r#"Input:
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
  A script of statements alone writes no result rows or headers.
  Filter, extend and mutate require a result.
  Null result fields are written as empty TSV fields.
  Tabs and newlines in text are written literally. Results are buffered.
  print writes directly to stdout, even with -o. Use --line-buffered for order.

Examples:
  hxe -E '2 + 3'
  hxe --text-column @id -H -E '[@id,@qty*2]' orders.tsv
  hxe -HaE '@price * @qty as @total' sales.tsv.gz
  hxe -fE '@2 > 5' stdin
  hxe -m e -E '@0' -r a,b
  hxe -HuE 'str:upper(@name) as @name' names.tsv
  hxe -c script.hxe
  hxe --inspect -n price,qty -E '@price * @qty'
  hxe script.hxe stdin

See --help-headers and --help-expr."#;

fn flag(name: &'static str) -> Arg {
    Arg::new(name).action(ArgAction::SetTrue)
}

fn command() -> Command {
    let values = MODES.iter().map(|m| m.0).chain(MODES.iter().map(|m| m.1));
    Command::new("hxe")
        .version(VERSION)
        .disable_help_flag(true)
        .disable_version_flag(true)
        .about("Evaluate a trusted expression once or per record. Use stdin for standard input.")
        .after_long_help(DETAILS)
        .args([
            flag("brief").short('h').conflicts_with("check").help("Print short help"),
            flag("help").long("help").conflicts_with("check").help("Print help"),
            flag("version").long("version").short('V').conflicts_with("check").help("Print version"),
            Arg::new("expr").short('E').long("expr").allow_hyphen_values(true)
                .help("Evaluate an expression"),
            Arg::new("imports").long("imports").value_name("DIR").value_parser(clap::value_parser!(PathBuf))
                .help("Enable static imports under DIR (also the base for -E)"),
            Arg::new("script").short('F').long("expr-file")
                .value_parser(clap::value_parser!(PathBuf)).help("Read a UTF-8 script"),
            flag("syntax").long("help-expr").exclusive(true)
                .help("Show expression syntax (use alone)"),
            flag("help-headers").long("help-headers").exclusive(true)
                .help("Explain header handling (use alone)"),
            flag("line-buffered").long("line-buffered").conflicts_with("check")
                .help("Flush after each output line"),
            flag("check").short('c').long("check")
                .conflicts_with_all([
                    "row", "names", "headers", "delimiter", "dest", "output-mode",
                ])
                .help("Check syntax and static calls without binding inputs or running"),
            flag("inspect").long("inspect")
                .conflicts_with_all([
                    "check", "brief", "help", "version", "row", "headers", "delimiter",
                    "text-column", "dest", "line-buffered", "output-mode",
                ])
                .help("List references and warnings for literal regex patterns, fmt \
                       templates and date formats without running. Use -n to check the layout"),
            Arg::new("files").num_args(0..)
                .help("Script when -E/-F is absent, then data files (.gz supported) or stdin"),
        ])
        .group(ArgGroup::new("headers").args(["header", "hash1", "hash", "lines"]))
        .args([
            flag("hash").long("header-hash")
                .help("Keep leading # comments as metadata, skipping empty lines"),
            Arg::new("lines").long("header-lines").value_name("N")
                .value_parser(clap::value_parser!(usize))
                .help("Keep up to N lines as metadata (N must be positive)"),
            flag("hash1").long("header-hash1")
                .help("Skip initial empty lines, then # comments, then read column names"),
            flag("header").short('H').long("header")
                .help("Read column names from each file"),
            Arg::new("delimiter").short('d').long("delimiter")
                .help("ASCII field separator (default TAB, also accepts \\t)"),
            Arg::new("text-column").long("text-column").value_name("COLUMN")
                .action(ArgAction::Append).value_parser(text_column).conflicts_with("check")
                .help("Keep nonempty values of @name or @2 as text (repeatable)"),
            Arg::new("row").short('r').long("row")
                .action(ArgAction::Append).allow_hyphen_values(true)
                .help("Comma-separated inline row (repeatable)"),
            Arg::new("names").short('n').long("colnames")
                .help("Comma-separated names for inline rows or --inspect"),
            Arg::new("dest").short('o').long("outfile")
                .value_parser(clap::value_parser!(PathBuf))
                .help("Write results here (print stays on stdout) (default stdout)"),
            Arg::new("mode").short('m').long("mode")
                .value_parser(clap::builder::PossibleValuesParser::new(values))
                .help("Output mode (default eval)"),
        ])
        .group(ArgGroup::new("output-mode")
            .args(["mode", "filter", "extend", "mutate", "skip-null"]))
        .args([
            flag("filter").short('f').help("Keep matching rows"),
            flag("extend").short('a').help("Append result columns"),
            flag("mutate").short('u').help("Update a named column"),
            flag("skip-null").short('s').help("Skip null results"),
        ])
}

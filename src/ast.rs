//! Owned syntax trees for expression inspection and display, adapted from tva 5cd509f.
//! Function lookup and signature checks are deferred to the executable parser.
mod builder;
mod display;
pub(super) use builder::Builder;

use crate::{Error, Value, diagnostic::MAX_DEPTH};
use std::borrow::Cow;

/// Inspect the source before lowering bindings and pipes to slots and calls.
///
/// Every call preserves [Expr::NamedArgument] in source order. The parser
/// checks argument syntax, including duplicate names and positional arguments
/// after options. Use [crate::parse] to check known signatures, or
/// [crate::embed::Source::program_with_result_ast] for a host registry.
///
/// ```
/// use helixexpr::{ast, parse, Kind};
/// let source = "abs(-2,x=1)";
/// assert_eq!(ast::parse(source).unwrap().format(), "abs(-2, x=1)");
/// let error = parse(source).unwrap_err();
/// assert_eq!(error.kind, Kind::UnknownName);
/// assert_eq!(&source[error.span], "x");
/// ```
///
/// This parser uses the built-in branch scopes. To find external inputs when a
/// host overrides `if` or `default`, use [crate::Expression::references] on the expression
/// parsed with that registry.
pub fn parse(source: &str) -> Result<Expr, Error> {
    crate::parser::read_syntax(source)
}

/// Format an existing column name as one TSV header field, as in a direct
/// projection with [Expr::header_names]. Set `last` for the final output
/// field, where a trailing CR would become part of the CRLF line ending.
pub fn input_header_name(name: &str, last: bool) -> Cow<'_, str> {
    escape_label(name, |i, ch| {
        matches!(ch, '\t' | '\n') || (last && ch == '\r' && i + 1 == name.len())
    })
}

fn escape_label(label: &str, escape: impl Fn(usize, char) -> bool) -> Cow<'_, str> {
    let mut escaped = String::new();
    let mut start = 0;
    for (i, ch) in label.char_indices() {
        if escape(i, ch) {
            escaped.push_str(&label[start..i]);
            escaped.extend(ch.escape_debug());
            start = i + ch.len_utf8();
        }
    }
    if start == 0 {
        return Cow::Borrowed(label);
    }
    escaped.push_str(&label[start..]);
    Cow::Owned(escaped)
}

/// One binding target or one lambda parameter. Names omit the `@` prefix.
///
/// ```
/// use helixexpr::ast::{parse, Expr, Pattern};
/// let Expr::Lambda { params, .. } = parse("[x,y] => @x * @y").unwrap() else {
///     panic!("expected a lambda");
/// };
/// assert_eq!(params, [Pattern::List(vec!["x".into(), "y".into()])]);
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pattern {
    /// Bind the entire value, of any type.
    Name(String),
    /// Bind each item of a list of exactly this length. Parsed patterns
    /// contain at least one name and never nest.
    List(Vec<String>),
}

impl Pattern {
    /// Names introduced by this pattern in source order.
    pub fn names(&self) -> &[String] {
        match self {
            Self::Name(name) => std::slice::from_ref(name),
            Self::List(names) => names,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    /// Column reference: @1, @name
    ColumnRef(ColumnRef),
    /// Variable reference: @var_name (bound by 'as')
    Variable(String),
    /// Lambda parameter reference (resolved during lambda evaluation)
    LambdaParam(String),
    /// Global variable reference: @__index, @__file, @__xxx
    GlobalVar(String),
    /// Underscore placeholder for pipe: _
    Underscore,
    /// Integer literal: 123
    Int(i64),
    /// Float literal: 3.14
    Float(f64),
    /// String literal: "hello"
    String(String),
    /// Boolean literal: true, false
    Bool(bool),
    /// Null literal
    Null,
    /// List literal: [1, 2, 3]
    List(Vec<Expr>),
    /// Fixed text key in an association list: @row:name
    Field(Box<Expr>, String),
    /// Unary operation: -x, not x
    Unary {
        op: UnaryOp,
        expr: Box<Expr>,
    },
    /// Binary operation: @1 + @2
    Binary {
        op: BinaryOp,
        left: Box<Expr>,
        right: Box<Expr>,
    },
    /// A trailing named argument in a call, such as `size=2`.
    NamedArgument {
        name: String,
        value: Box<Expr>,
    },
    /// A qualified registered function used as a value, e.g. `std:abs`.
    FunctionRef(String),
    /// A short or qualified call, e.g. `abs(-2)` or `std:abs(-2)`.
    Call {
        name: String,
        args: Vec<Expr>,
    },
    Apply {
        callee: Box<Expr>,
        args: Vec<Expr>,
    },
    /// A pipe passes the left value as the first argument when there is
    /// no `_`. Explicit placeholders can use that value in any position.
    Pipe {
        left: Box<Expr>,
        right: Box<PipeRight>,
    },
    /// Bind the result of `expr` with `as @name` or `as [@x,@y]`.
    Bind {
        expr: Box<Expr>,
        target: Pattern,
    },
    /// One pattern per positional argument, e.g. `(n,[x,y]) => @n + @x * @y` takes two.
    Lambda {
        params: Vec<Pattern>,
        /// Named-only parameters and their default expressions, in declaration order.
        options: Vec<(String, Expr)>,
        body: Box<Expr>,
    },
    /// A braced program with its own lexical scope. The body is a single
    /// expression, a [Self::Block] or [Self::Statements]. A body without a
    /// result yields [Value::Null] as the value of the compound expression.
    ///
    /// ```
    /// use helixexpr::ast::{parse, Expr};
    /// let Expr::Compound(body) = parse("{ 1; 2 }").unwrap() else {
    ///     panic!("expected a compound expression");
    /// };
    /// assert_eq!(body.statements(), &[Expr::Int(1)]);
    /// assert_eq!(body.result_expr(), Some(&Expr::Int(2)));
    /// ```
    Compound(Box<Expr>),
    /// Statements followed by a result expression, without enclosing braces.
    Block(Vec<Expr>),
    /// One or more semicolon-terminated expressions with no program result.
    Statements(Vec<Expr>),
}

/// Right-hand side of a pipe expression
#[derive(Debug, Clone, PartialEq)]
pub enum PipeRight {
    /// Function call with implicit first argument: func()
    Call { name: String, args: Vec<Expr> },
    /// Function call with placeholder: func(_, arg2)
    /// The placeholder _ is replaced with the pipe's left value
    CallWithPlaceholder { name: String, args: Vec<Expr> },
    /// Call a function stored in a field, as in `2 | @m:ops:add(1)`.
    /// The callee is a chain of [Expr::Field] nodes rooted at a reference.
    /// Only written arguments are stored. If `has_placeholder` is false,
    /// the pipe supplies an additional first argument.
    Apply {
        callee: Box<Expr>,
        args: Vec<Expr>,
        has_placeholder: bool,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub enum ColumnRef {
    /// Index-based: @1, @2
    Index(usize),
    /// Name-based: @col_name (explicit with @ prefix)
    Name(String),
    /// Whole row: @0
    WholeRow,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum UnaryOp {
    Pos,
    Neg, // -
    Not, // not
}

impl UnaryOp {
    // A prefix can start any operand, even the exponent of a power.
    pub(super) fn operand_min(self) -> Precedence {
        match self {
            Self::Pos | Self::Neg => Precedence::Power,
            Self::Not => Precedence::Comparison,
        }
    }

    pub(super) fn symbol(self) -> &'static str {
        match self {
            Self::Pos => "+",
            Self::Neg => "-",
            Self::Not => "not",
        }
    }

    pub(super) fn from_symbol(symbol: &str) -> Self {
        match symbol {
            "+" => Self::Pos,
            "-" => Self::Neg,
            "not" => Self::Not,
            _ => unreachable!(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BinaryOp {
    // Arithmetic
    Add, // +
    Sub, // -
    Mul, // *
    Div, // /
    Mod, // %
    Pow, // **
    // Comparison (numeric)
    Eq, // ==
    Ne, // !=
    Lt, // <
    Le, // <=
    Gt, // >
    Ge, // >=
    // Comparison (string)
    StrEq, // eq
    StrNe, // ne
    StrLt, // lt
    StrLe, // le
    StrGt, // gt
    StrGe, // ge
    // Logical
    And, // and
    Or,  // or
}

/// From a delimiter through the tightest operation following an operand.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Precedence {
    End,
    Pipeline,
    Or,
    And,
    Comparison,
    Sum,
    Product,
    Power,
    Postfix,
}

impl Precedence {
    // Restrictions beyond ordinary associativity, within one expression.
    pub(super) fn requires_group_before(self, next: Self) -> bool {
        (self == Self::Comparison && next == Self::Comparison)
            || (self == Self::Pipeline && next > Self::Pipeline)
    }
}

impl Expr {
    /// Build a left-associated operator chain from alternating operands and operators.
    pub fn fold_left(exprs: Vec<Self>, ops: Vec<BinaryOp>) -> Option<Self> {
        if exprs.len() != ops.len() + 1 || ops.len() > MAX_DEPTH {
            return None;
        }
        let mut items = exprs.into_iter();
        let first = items.next()?;
        Some(
            ops.into_iter()
                .zip(items)
                .fold(first, |left, (op, right)| Self::binary(op, left, right)),
        )
    }

    /// Create a column reference by index (1-based)
    pub fn col_idx(idx: usize) -> Self {
        if idx == 0 {
            Self::ColumnRef(ColumnRef::WholeRow)
        } else {
            Self::ColumnRef(ColumnRef::Index(idx))
        }
    }

    /// Create a column reference by name
    pub fn col_name(name: impl Into<String>) -> Self {
        Expr::ColumnRef(ColumnRef::Name(name.into()))
    }

    /// Create an integer literal
    pub fn int(n: i64) -> Self {
        Expr::Int(n)
    }

    /// Create a float literal
    pub fn float(n: f64) -> Self {
        Expr::Float(n)
    }

    /// Create a string literal
    pub fn string(s: impl Into<String>) -> Self {
        Expr::String(s.into())
    }

    /// Create a boolean literal
    pub fn bool(b: bool) -> Self {
        Expr::Bool(b)
    }

    /// Create a null literal
    pub fn null() -> Self {
        Expr::Null
    }

    /// Create a unary expression
    pub fn unary(op: UnaryOp, expr: Expr) -> Self {
        Expr::Unary {
            op,
            expr: Box::new(expr),
        }
    }

    /// Create a binary expression
    pub fn binary(op: BinaryOp, left: Expr, right: Expr) -> Self {
        Expr::Binary {
            op,
            left: Box::new(left),
            right: Box::new(right),
        }
    }

    /// Create a function call
    pub fn call(name: impl Into<String>, args: Vec<Expr>) -> Self {
        Expr::Call {
            name: name.into(),
            args,
        }
    }

    fn program_parts(&self) -> (&[Expr], Option<&Expr>) {
        match self {
            Expr::Statements(items) => (items, None),
            Expr::Block(items) => items
                .split_last()
                .map_or((&[], None), |(result, statements)| {
                    (statements, Some(result))
                }),
            _ => (&[], Some(self)),
        }
    }

    /// The expressions terminated by semicolons, in source order.
    /// Appending a [result expression](Self::result_expr) leaves this slice unchanged.
    pub fn statements(&self) -> &[Expr] {
        self.program_parts().0
    }

    /// The expression that supplies the program result, if any.
    pub fn result_expr(&self) -> Option<&Expr> {
        self.program_parts().1
    }

    /// The last expression in source order, including a terminated statement.
    pub fn last_expr(&self) -> &Expr {
        let (statements, result) = self.program_parts();
        result.or_else(|| statements.last()).unwrap_or(self)
    }

    /// Derive a label from the result expression, or an empty string if absent.
    /// A plain binding uses its target name. A list binding uses its
    /// formatted expression as a single label. A direct `@__file` keeps the `@`,
    /// while `@"__file"` uses the physical column name `__file`.
    /// Positive column numbers use the corresponding header when available.
    /// `@0`, unnamed positions and other expressions use [Self::format] with
    /// backslashes doubled in quoted names. Computed labels escape controls.
    /// Projecting a column preserves its name wherever TSV permits it.
    pub fn header_name(&self, headers: &[String]) -> String {
        self.result_label(headers, true)
    }

    fn result_label(&self, headers: &[String], last: bool) -> String {
        let Some(result) = self.result_expr() else {
            return String::new();
        };
        let label = match result {
            Expr::Bind {
                target: Pattern::Name(name),
                ..
            } => name.clone(),
            Expr::Variable(name) if name.starts_with("__") => format!("@{name}"),
            Expr::ColumnRef(ColumnRef::Name(name)) | Expr::Variable(name) => {
                name.clone()
            }
            Expr::ColumnRef(ColumnRef::Index(idx)) if *idx > 0 => headers
                .get(idx - 1)
                .cloned()
                .unwrap_or_else(|| result.format()),
            _ => result.format_header(),
        };
        if !label.contains(char::is_control) {
            return label;
        }
        let inherited = match result {
            Expr::ColumnRef(ColumnRef::Name(name)) => headers.contains(name),
            Expr::ColumnRef(ColumnRef::Index(_)) => true,
            _ => false,
        };
        if inherited {
            input_header_name(&label, last).into_owned()
        } else {
            escape_label(&label, |_, ch| ch.is_control()).into_owned()
        }
    }

    /// Use the names of an outer list pattern or one [Self::header_name]
    /// per item of a final list literal. Return no labels for `[]` or no
    /// result, and one for any other result, even a computed list.
    pub fn header_names(&self, headers: &[String]) -> Vec<String> {
        match self.result_expr() {
            None => Vec::new(),
            Some(Expr::Bind {
                target: Pattern::List(names),
                ..
            }) => names.clone(),
            Some(Expr::List(items)) => items
                .iter()
                .enumerate()
                .map(|(i, item)| item.result_label(headers, i + 1 == items.len()))
                .collect(),
            Some(result) => vec![result.header_name(headers)],
        }
    }

    /// Get the target column name for mutate mode.
    /// Only a returned `as @name` supplies a target, even for a one-item list.
    pub fn get_mutate_target(&self) -> Option<String> {
        match self.result_expr()? {
            Expr::Bind {
                target: Pattern::Name(name),
                ..
            } => Some(name.clone()),
            _ => None,
        }
    }
}

impl BinaryOp {
    // The operator's level and the minimum level consumed on its right.
    // Only power accepts its own level on the right. Comparisons cannot chain.
    pub(super) fn binding_power(self) -> (Precedence, Precedence) {
        use Precedence::*;
        match self {
            Self::Or => (Or, And),
            Self::And => (And, Comparison),
            Self::Eq
            | Self::Ne
            | Self::Le
            | Self::Lt
            | Self::Ge
            | Self::Gt
            | Self::StrEq
            | Self::StrNe
            | Self::StrLe
            | Self::StrLt
            | Self::StrGe
            | Self::StrGt => (Comparison, Sum),
            Self::Add | Self::Sub => (Sum, Product),
            Self::Mul | Self::Div | Self::Mod => (Product, Power),
            Self::Pow => (Power, Power),
        }
    }

    pub(super) fn symbol(self) -> &'static str {
        match self {
            Self::Add => "+",
            Self::Sub => "-",
            Self::Mul => "*",
            Self::Div => "/",
            Self::Mod => "%",
            Self::Pow => "**",
            Self::Eq => "==",
            Self::Ne => "!=",
            Self::Lt => "<",
            Self::Le => "<=",
            Self::Gt => ">",
            Self::Ge => ">=",
            Self::StrEq => "eq",
            Self::StrNe => "ne",
            Self::StrLt => "lt",
            Self::StrLe => "le",
            Self::StrGt => "gt",
            Self::StrGe => "ge",
            Self::And => "and",
            Self::Or => "or",
        }
    }

    pub(super) fn from_symbol(symbol: &str) -> Option<Self> {
        Some(match symbol {
            "+" => Self::Add,
            "-" => Self::Sub,
            "*" => Self::Mul,
            "/" => Self::Div,
            "%" => Self::Mod,
            "**" => Self::Pow,
            "==" => Self::Eq,
            "!=" => Self::Ne,
            "<" => Self::Lt,
            "<=" => Self::Le,
            ">" => Self::Gt,
            ">=" => Self::Ge,
            "eq" => Self::StrEq,
            "ne" => Self::StrNe,
            "lt" => Self::StrLt,
            "le" => Self::StrLe,
            "gt" => Self::StrGt,
            "ge" => Self::StrGe,
            "and" => Self::And,
            "or" => Self::Or,
            _ => return None,
        })
    }
}

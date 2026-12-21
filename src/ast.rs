//! Owned syntax trees for expression inspection and display, adapted from tva 5cd509f.
//! Function lookup and arity checking are deferred to the executable parser.
use crate::{
    Error, Value,
    diagnostic::MAX_DEPTH,
    program::{Call, Node},
};

/// Inspect the source before lowering bindings, methods and pipes to slots and calls.
pub fn parse(source: &str) -> Result<Expr, Error> {
    let mut tree = Builder::default();
    let expr = crate::parser::read_program(source, &|_| None, Some(&mut tree))?;
    let mut items: Vec<_> = expr.statements.into_iter().map(|i| tree.take(i)).collect();
    match expr.result {
        None => Ok(Expr::Statements(items)),
        Some(id) if items.is_empty() => Ok(tree.take(id)),
        Some(id) => {
            items.push(tree.take(id));
            Ok(Expr::Block(items))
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
    /// Function call: func(arg1, arg2)
    Call {
        name: String,
        args: Vec<Expr>,
    },
    Apply {
        callee: Box<Expr>,
        args: Vec<Expr>,
    },
    /// Method call: expr.method(arg1, arg2) - syntactic sugar for method(expr, arg1, arg2)
    MethodCall {
        object: Box<Expr>,
        name: String,
        args: Vec<Expr>,
    },
    /// A pipe passes the left value as the first argument when there is
    /// no `_`. Explicit placeholders can use that value in any position.
    Pipe {
        left: Box<Expr>,
        right: Box<PipeRight>,
    },
    /// Variable binding: expr as @name
    Bind {
        expr: Box<Expr>,
        name: String,
    },
    /// Lambda expression: x => @x + 1 or (x, y) => @x + @y
    Lambda {
        params: Vec<String>,
        body: Box<Expr>,
    },
    /// Statements followed by a result expression.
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
    /// A binding uses its target name. A direct `@__file` keeps the `@`,
    /// while `@"__file"` uses the physical column name `__file`.
    /// Positive column numbers use the corresponding header when available.
    /// `@0`, unnamed positions and other expressions use [Self::format].
    pub fn header_name(&self, headers: &[String]) -> String {
        let Some(result) = self.result_expr() else {
            return String::new();
        };
        match result {
            Expr::Bind { name, .. } => name.clone(),
            Expr::Variable(name) if name.starts_with("__") => format!("@{name}"),
            Expr::ColumnRef(ColumnRef::Name(name)) | Expr::Variable(name) => {
                name.clone()
            }
            Expr::ColumnRef(ColumnRef::Index(idx)) if *idx > 0 => headers
                .get(idx - 1)
                .cloned()
                .unwrap_or_else(|| self.format()),
            _ => self.format(),
        }
    }

    /// Return one [Self::header_name] per item of a final list literal
    /// (none for `[]` or no result), or one label for any other result.
    /// A computed list can therefore have more elements than labels.
    pub fn header_names(&self, headers: &[String]) -> Vec<String> {
        match self.result_expr() {
            None => Vec::new(),
            Some(Expr::List(items)) => {
                items.iter().map(|item| item.header_name(headers)).collect()
            }
            Some(result) => vec![result.header_name(headers)],
        }
    }

    /// Get the target column name for mutate mode.
    /// Only a returned binding supplies a mutation target.
    pub fn get_mutate_target(&self) -> Option<String> {
        match self.result_expr()? {
            Expr::Bind { name, .. } => Some(name.clone()),
            _ => None,
        }
    }

    /// Format a display label. This does not preserve grouping or literal spelling.
    pub fn format(&self) -> String {
        match self {
            Expr::ColumnRef(ColumnRef::Index(idx)) => format!("@{}", idx),
            Expr::ColumnRef(ColumnRef::Name(name))
                if !name.starts_with("__")
                    && name.starts_with(|c: char| c.is_alphabetic() || c == '_')
                    && name.chars().all(|c| c.is_alphanumeric() || c == '_') =>
            {
                format!("@{name}")
            }
            Expr::ColumnRef(ColumnRef::Name(name)) => format!("@\"{name}\""),
            Expr::ColumnRef(ColumnRef::WholeRow) => "@0".to_string(),
            Expr::Variable(name) => format!("@{}", name),
            Expr::GlobalVar(name) => format!("@{}", name),
            Expr::Underscore => "_".to_string(),
            Expr::LambdaParam(name) => format!("@{name}"),
            Expr::Int(n) => n.to_string(),
            Expr::Float(n) => Value::Float(*n).to_string(),
            Expr::String(s) => format!("\"{}\"", s),
            Expr::Bool(b) => b.to_string(),
            Expr::Null => "null".to_string(),
            Expr::List(items) => {
                let items_str: Vec<String> = items.iter().map(|e| e.format()).collect();
                format!("[{}]", items_str.join(", "))
            }
            Expr::Field(obj, key) => {
                let base = obj.format();
                if crate::parser::ident(key)
                    && key.chars().all(|c| c.is_alphanumeric() || c == '_')
                    && key != "q"
                {
                    format!("{base}:{key}")
                } else {
                    let quote = if key.contains('"') { '\'' } else { '"' };
                    format!("{base}:{quote}{key}{quote}")
                }
            }
            Expr::Unary { op, expr } => {
                let operand = expr.format();
                let symbol = op.symbol();
                let space = if *op == UnaryOp::Not || operand.starts_with(symbol) {
                    " "
                } else {
                    ""
                };
                format!("{symbol}{space}{operand}")
            }
            Expr::Binary { op, left, right } => {
                format!("{} {} {}", left.format(), op.symbol(), right.format())
            }
            Expr::Apply { callee, args } => {
                let target = match callee.as_ref() {
                    Expr::Call { .. }
                    | Expr::Apply { .. }
                    | Expr::MethodCall { .. }
                    | Expr::Field(..) => callee.format(),
                    _ => format!("({})", callee.format()),
                };
                format!(
                    "{target}({})",
                    args.iter().map(Expr::format).collect::<Vec<_>>().join(", ")
                )
            }
            Expr::Call { name, args } => {
                let args_str: Vec<String> = args.iter().map(|e| e.format()).collect();
                format!("{}({})", name, args_str.join(", "))
            }
            Expr::MethodCall { object, name, args } => {
                let args_str: Vec<String> = args.iter().map(|e| e.format()).collect();
                if args_str.is_empty() {
                    format!("{}.{}()", object.format(), name)
                } else {
                    format!("{}.{}({})", object.format(), name, args_str.join(", "))
                }
            }
            Expr::Pipe { left, right } => {
                let (PipeRight::Call { name, args }
                | PipeRight::CallWithPlaceholder { name, args }) = right.as_ref();
                let args = args.iter().map(Expr::format).collect::<Vec<_>>().join(", ");
                format!("{} | {name}({args})", left.format())
            }
            Expr::Bind { expr, name } => {
                format!("{} as @{}", expr.format(), name)
            }
            Expr::Lambda { params, body } => {
                if params.len() == 1 {
                    format!("{} => {}", params[0], body.format())
                } else {
                    format!("({}) => {}", params.join(", "), body.format())
                }
            }
            Expr::Block(items) => items.last().map(Expr::format).unwrap_or_default(),
            Expr::Statements(items) => items
                .last()
                .map(|expr| format!("{};", expr.format()))
                .unwrap_or_default(),
        }
    }
}

impl BinaryOp {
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

    pub(super) fn from_symbol(symbol: &str) -> Self {
        match symbol {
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
            _ => unreachable!(),
        }
    }
}

// The parser emits children before parents. Move each child into its parent
// once, without cloning subtrees or rediscovering the original grouping.
#[derive(Default)]
pub(super) struct Builder {
    nodes: Vec<Option<Expr>>,
    pub(super) parameters: std::collections::BTreeSet<usize>,
    pub(super) params: Vec<String>,
    pub(super) call: CallStyle,
}

#[derive(Default)]
pub(super) enum CallStyle {
    #[default]
    Ordinary,
    Method,
    Pipe(bool),
}

impl Builder {
    fn take(&mut self, id: usize) -> Expr {
        self.nodes[id].take().unwrap()
    }

    pub(super) fn add(&mut self, node: &Node, token: &str, last: &str) {
        let expr = match node {
            Node::Literal(v) => match v {
                Value::Int(x) => Expr::Int(*x),
                Value::Float(x) => Expr::Float(*x),
                Value::Bool(x) => Expr::Bool(*x),
                Value::Text(x) => Expr::String(x.clone()),
                Value::Null => Expr::Null,
                _ => unreachable!(),
            },
            Node::Name(name) if token.starts_with("@__") => {
                Expr::GlobalVar(name.clone())
            }
            Node::Name(name) | Node::QuotedColumn(name) => Expr::col_name(name),
            Node::Column(n) => Expr::col_idx(*n),
            Node::Slot(_) if token == "_" => Expr::Underscore,
            Node::Slot(i) => {
                let name = token[1..].trim_matches(['\'', '"']).to_owned();
                if self.parameters.contains(i) {
                    Expr::LambdaParam(name)
                } else {
                    Expr::Variable(name)
                }
            }
            Node::Bind(_, id) => Expr::Bind {
                expr: Box::new(self.take(*id)),
                name: last[1..].into(),
            },
            Node::Lambda(_, _, body) => Expr::Lambda {
                params: std::mem::take(&mut self.params),
                body: Box::new(self.take(*body)),
            },
            Node::Field(id, key) => Expr::Field(Box::new(self.take(*id)), key.clone()),
            Node::Call(Call::Apply, ids) => Expr::Apply {
                callee: Box::new(self.take(ids[0])),
                args: ids[1..].iter().map(|&id| self.take(id)).collect(),
            },
            Node::Call(Call::Unary(op), ids) => Expr::unary(*op, self.take(ids[0])),
            Node::Call(Call::Binary(op), ids) => {
                Expr::binary(*op, self.take(ids[0]), self.take(ids[1]))
            }
            Node::Call(..) | Node::ArrayCall(..) | Node::Format { .. } => {
                unreachable!("named calls and pipes are lowered after AST parsing")
            }
            Node::Host(name, ids) => {
                let style = std::mem::take(&mut self.call);
                let mut items = ids.iter().map(|&id| self.take(id));
                let name = (*name).to_string();
                match style {
                    CallStyle::Ordinary if name == "[" => Expr::List(items.collect()),
                    CallStyle::Ordinary => Expr::Call {
                        name,
                        args: items.collect(),
                    },
                    CallStyle::Method => Expr::MethodCall {
                        object: Box::new(items.next().unwrap()),
                        name,
                        args: items.collect(),
                    },
                    CallStyle::Pipe(explicit) => {
                        let left = Box::new(items.next().unwrap());
                        let args = items.collect();
                        let right = if explicit {
                            PipeRight::CallWithPlaceholder { name, args }
                        } else {
                            PipeRight::Call { name, args }
                        };
                        Expr::Pipe {
                            left,
                            right: Box::new(right),
                        }
                    }
                }
            }
        };
        self.nodes.push(Some(expr));
    }
}

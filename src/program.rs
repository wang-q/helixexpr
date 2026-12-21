//! Executable terms and bindings from input names to slots.
use crate::{
    Error, Kind, Value,
    ast::{BinaryOp, UnaryOp},
    builtin::{Builtin, Special},
    diagnostic::MAX_DEPTH,
    higher_order, transform,
};
use std::{fmt, ops::Range, sync::Arc};

pub(super) type Id = usize;

#[derive(Clone, Copy)]
pub(super) enum Call {
    Builtin(Builtin),
    If,
    Unary(UnaryOp),
    Binary(BinaryOp),
    List,
    Pipe,
    Apply,
    PipeApply,
}

impl fmt::Debug for Call {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = match self {
            Self::Builtin(op) => op.name(),
            Self::If => Special::If.name(),
            Self::Unary(op) => op.symbol(),
            Self::Binary(op) => op.symbol(),
            Self::List => "list",
            Self::Pipe => "pipe",
            Self::Apply => "apply",
            Self::PipeApply => "pipe_apply",
        };
        name.fmt(f)
    }
}

#[derive(Clone, Debug)]
pub(super) enum Node {
    Literal(Value),
    Name(String),
    QuotedColumn(String),
    Column(usize),
    Slot(usize),
    Bind(usize, Id),
    Field(Id, String),
    Call(Call, Vec<Id>),
    ArrayCall(higher_order::Operation, Vec<Id>),
    Host(String, Vec<Id>),
    // The first `explicit` terms supply the template and positional arguments.
    // All remaining terms are references captured from the caller's scope.
    Format { args: Vec<Id>, explicit: usize },
    Lambda(usize, usize, Id),
}

impl Node {
    // A call with no arguments still adds one level to the parsed tree.
    pub fn children(&self) -> Option<&[Id]> {
        match self {
            Self::Call(_, args)
            | Self::ArrayCall(_, args)
            | Self::Host(_, args)
            | Self::Format { args, .. } => Some(args),
            Self::Bind(_, child) | Self::Field(child, _) | Self::Lambda(_, _, child) => {
                Some(std::slice::from_ref(child))
            }
            Self::Literal(_)
            | Self::Name(_)
            | Self::QuotedColumn(_)
            | Self::Column(_)
            | Self::Slot(_) => None,
        }
    }
}

/// Shared by programs and escaping functions, including the definition label.
#[derive(Clone, Debug, Default)]
pub(super) struct Code {
    pub source_id: Option<Arc<str>>,
    nodes: Vec<Term>,
}

impl Code {
    pub fn record_fold(&mut self, id: Id, value: Value, cost: usize) {
        self.nodes[id].folded = Some((value, cost));
    }
}

impl std::ops::Deref for Code {
    type Target = [Term];

    fn deref(&self) -> &[Term] {
        &self.nodes
    }
}

#[derive(Clone, Debug)]
pub(super) struct Term {
    pub node: Node,
    pub span: Range<usize>,
    pub depth: usize,
    pub folded: Option<(Value, usize)>,
    pub pattern: Option<Box<transform::Pattern>>,
}
impl Term {
    pub fn error(&self, kind: Kind) -> Error {
        Error {
            kind,
            span: self.span.clone(),
        }
    }
}

/// A nonempty program of statements and an optional result expression.
/// Static calls have been checked. Bind it to an input layout with
/// [Self::bind] or [Self::bind_row], or start a [crate::Session] for ordered rows.
#[derive(Clone, Debug)]
pub struct Expression<'s> {
    pub(super) terms: Arc<Code>,
    pub(super) statements: Vec<Id>,
    pub(super) result: Option<Id>,
    pub(super) persistent: Vec<(Id, &'s str, Range<usize>)>,
    pub(super) locals: usize,
    pub(super) source: &'s str,
}

/// A reusable expression bound to a fixed input layout. Each evaluation
/// starts with fresh locals and a new work budget.
#[derive(Clone, Debug)]
pub struct Program<'s> {
    pub(super) expr: Expression<'s>,
    pub(super) arity: usize,
    used: Vec<usize>,
    pub(super) row_width: Option<usize>,
}

impl<'s> Expression<'s> {
    pub(super) fn new(source: &'s str) -> Self {
        Self {
            terms: Arc::default(),
            statements: Vec::new(),
            result: None,
            persistent: Vec::new(),
            locals: 0,
            source,
        }
    }

    pub(super) fn push(&mut self, node: Node, span: Range<usize>) -> Result<Id, Error> {
        let depth = node.children().map_or(0, |children| {
            children
                .iter()
                .map(|&id| self.terms[id].depth)
                .max()
                .unwrap_or(0)
                + 1
        });
        if depth > MAX_DEPTH {
            return Err(Error {
                kind: Kind::Limit,
                span,
            });
        }
        // Only evaluation or constant folding populates the literal pattern cache.
        let pattern = match &node {
            Node::Call(Call::Builtin(op), args)
                if op.is_regex()
                    && matches!(
                        self.terms[args[1]].node,
                        Node::Literal(Value::Text(_))
                    ) =>
            {
                Some(Box::default())
            }
            _ => None,
        };
        let id = self.terms.len();
        Arc::make_mut(&mut self.terms).nodes.push(Term {
            node,
            span,
            depth,
            folded: None,
            pattern,
        });
        Ok(id)
    }

    /// Label this source before binding. Escaping functions retain the label
    /// without keeping the source text alive. Labels need only be unique
    /// within the host's own source collection.
    pub fn with_source_id(mut self, id: impl Into<Arc<str>>) -> Self {
        Arc::make_mut(&mut self.terms).source_id = Some(id.into());
        self
    }

    pub(super) fn source_span(&self) -> Range<usize> {
        0..self.source.len()
    }

    /// Whether the program has a result expression. Its value can be [Value::Null].
    /// A program containing only statements still runs, but returns no value.
    pub fn returns_value(&self) -> bool {
        self.result.is_some()
    }

    pub(super) fn last_term(&self) -> &Term {
        let id = self
            .result
            .or_else(|| self.statements.last().copied())
            .expect("nonempty program");
        &self.terms[id]
    }

    pub(super) fn root_mask(&self) -> Vec<bool> {
        let mut roots = vec![false; self.terms.len()];
        for &id in self.statements.iter().chain(&self.result) {
            roots[id] = true;
        }
        roots
    }

    /// Resolve all input names, including references in unselected branches.
    pub fn bind(&self, names: &[&str]) -> Result<Program<'s>, Error> {
        self.resolve(None, 0, names, false)
    }

    /// Evaluate with the original row at slot zero, followed by the columns
    /// in header order and then extra host inputs such as the file name.
    pub fn bind_row(
        &self,
        headers: &[&str],
        extra: &[&str],
    ) -> Result<Program<'s>, Error> {
        self.resolve(Some(headers), headers.len(), extra, false)
    }

    pub(super) fn resolve(
        &self,
        headers: Option<&[&str]>,
        width: usize,
        extra: &[&str],
        session: bool,
    ) -> Result<Program<'s>, Error> {
        let offset = usize::from(headers.is_some());
        let columns = headers.unwrap_or_default();
        let columns = &columns[..columns.len().min(width)];
        let limit = || Error {
            kind: Kind::Limit,
            span: self.source_span(),
        };
        let arity = width.checked_add(offset + extra.len()).ok_or_else(limit)?;
        let mut expr = self.clone();
        let mut used = Vec::new();
        used.try_reserve_exact(arity).map_err(|_| limit())?;
        used.resize(arity, false);
        for term in &mut Arc::make_mut(&mut expr.terms).nodes {
            let slot = match term.node {
                Node::QuotedColumn(ref name) => {
                    offset
                        + headers
                            .map_or(extra, |_| columns)
                            .iter()
                            .position(|&n| n == name)
                            .ok_or_else(|| term.error(Kind::UnknownName))?
                }
                Node::Name(ref name) if session && name.starts_with("__") => {
                    offset
                        + width
                        + extra
                            .iter()
                            .position(|&n| n == name)
                            .ok_or_else(|| term.error(Kind::UnknownName))?
                }
                Node::Name(ref name) => {
                    offset
                        + columns
                            .iter()
                            .position(|&n| n == name)
                            .or_else(|| {
                                extra.iter().position(|&n| n == name).map(|i| width + i)
                            })
                            .ok_or_else(|| term.error(Kind::UnknownName))?
                }
                Node::Column(i) if headers.is_some() && i <= width => i,
                Node::Column(_) => return Err(term.error(Kind::Bounds)),
                _ => continue,
            };
            used[slot] = true;
            term.node = Node::Slot(expr.locals + slot);
        }
        Ok(Program {
            expr,
            arity,
            row_width: headers.filter(|_| extra.is_empty()).map(|_| width),
            used: used
                .iter()
                .enumerate()
                .filter_map(|(i, &yes)| yes.then_some(i))
                .collect(),
        })
    }
}

impl Program<'_> {
    /// See [Expression::returns_value]. Binding and optimization preserve this flag.
    pub fn returns_value(&self) -> bool {
        self.expr.returns_value()
    }

    /// Sorted, distinct input slots referenced by any branch of the program.
    /// Keep the full input length and pass Null for unused slots.
    pub fn input_indices(&self) -> &[usize] {
        &self.used
    }

    // Both row APIs blame the first recorded reference to the failing input.
    pub(super) fn input_error(&self, index: usize, kind: Kind) -> Error {
        let slot = self.expr.locals + index;
        self.expr
            .terms
            .iter()
            .find(|t| matches!(t.node, Node::Slot(i) if i == slot))
            .expect("referenced input")
            .error(kind)
    }
}

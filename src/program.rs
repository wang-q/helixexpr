//! Executable terms and bindings from input names to slots.
use crate::{
    Error, Kind, Value,
    ast::{BinaryOp, UnaryOp},
    builtin::Special,
    diagnostic::MAX_DEPTH,
    format,
    function::CapturePlan,
    higher_order,
    plan::{ArrayInput, BuiltinCall},
};
use std::{
    collections::BTreeMap,
    fmt,
    ops::Range,
    sync::{Arc, OnceLock},
};

mod columns;
use columns::{Columns, MIN_INDEXED_COLUMNS};

pub(super) type Id = usize;

#[derive(Clone, Copy, Debug)]
pub(super) enum Binding {
    Parameter(usize),
    Slot(usize),
    Lambda(Id, usize),
}

// Keep borrowed names out of Code: an escaping function can outlive the source.
pub(super) type Bindings<'s> = Option<Arc<BTreeMap<&'s str, Binding>>>;

#[derive(Clone, Copy)]
pub(super) enum Call {
    If,
    Default,
    Unary(UnaryOp),
    Binary(BinaryOp),
    List,
    Pipe { array_first: bool },
}

impl fmt::Debug for Call {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = match self {
            Self::If => Special::If.name(),
            Self::Default => Special::Default.name(),
            Self::Unary(op) => op.symbol(),
            Self::Binary(op) => op.symbol(),
            Self::List => "list",
            Self::Pipe { .. } => "pipe",
        };
        name.fmt(f)
    }
}

#[derive(Debug)]
pub(super) enum Input {
    Name(String),
    QuotedColumn(String),
    Column(usize),
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Lambda {
    /// First local slot. A single argument can fill several consecutive slots.
    pub slot: usize,
    pub arity: usize,
    pub body: Id,
    pub index: usize,
}

#[derive(Debug)]
pub(super) struct OptionParam {
    pub name: String,
    pub slot: usize,
    pub default: Id,
}

/// Registered references use the same call frames as scripted functions.
/// Only a script has default expressions. A registered call must distinguish
/// an omitted option from an explicit null, and hosts need the written order.
#[derive(Debug)]
pub(super) enum Parameters {
    Script {
        lists: Box<[ListParam]>,
        options: Box<[OptionParam]>,
        // Lookup by public name without reordering defaults or copying names.
        by_name: Box<[usize]>,
    },
    // Built-in signatures allow at most one option. The extra call uses it.
    Builtin(Option<(&'static str, Id)>),
    Host(Option<&'static [&'static str]>),
}

impl Parameters {
    pub fn new(lists: Vec<ListParam>, options: Vec<OptionParam>) -> Self {
        let mut by_name: Vec<_> = (0..options.len()).collect();
        by_name.sort_unstable_by_key(|&i| &options[i].name);
        Self::Script {
            lists: lists.into(),
            options: options.into(),
            by_name: by_name.into(),
        }
    }

    pub fn lists(&self) -> &[ListParam] {
        match self {
            Self::Script { lists, .. } => lists,
            _ => &[],
        }
    }

    pub fn defaults(&self) -> &[OptionParam] {
        match self {
            Self::Script { options, .. } => options,
            _ => &[],
        }
    }

    // Even with no supplied options, a host may expect a final empty list.
    pub fn needs_option_setup(&self) -> bool {
        match self {
            Self::Script { options, .. } => !options.is_empty(),
            Self::Host(names) => names.is_some(),
            Self::Builtin(_) => false,
        }
    }

    pub fn option_names(&self) -> impl ExactSizeIterator<Item = &str> {
        let len = match self {
            Self::Script { options, .. } => options.len(),
            Self::Builtin(option) => usize::from(option.is_some()),
            Self::Host(names) => names.unwrap_or_default().len(),
        };
        (0..len).map(move |i| match self {
            Self::Script { options, .. } => options[i].name.as_str(),
            Self::Builtin(Some((name, _))) => *name,
            Self::Host(Some(names)) => names[i],
            _ => unreachable!("no options"),
        })
    }

    pub fn option_index(&self, name: &str) -> Option<usize> {
        match self {
            Self::Script {
                options, by_name, ..
            } => by_name
                .binary_search_by_key(&name, |&i| options[i].name.as_str())
                .ok()
                .map(|i| by_name[i]),
            _ => self.option_names().position(|key| key == name),
        }
    }
}

#[derive(Debug)]
pub(super) struct ArgumentName {
    pub name: String,
    pub span: Range<usize>,
}

#[derive(Debug)]
pub(super) enum ApplyTarget {
    // Option indices follow the written order. No name lookup at run time.
    Local(Box<[usize]>),
    Dynamic {
        names: Box<[ArgumentName]>,
        implicit_pipe: bool,
    },
}

#[derive(Debug)]
pub(super) struct Application {
    // Target, positional arguments, then option values in source order.
    pub args: Vec<Id>,
    pub target: ApplyTarget,
}

/// Only list parameters need a runtime check. The names have already
/// been resolved to local slots by the time the function runs.
#[derive(Debug)]
pub(super) struct ListParam {
    pub argument: usize,
    pub width: usize,
    pub span: Range<usize>,
}

impl ListParam {
    // Both the syntax tree and local slots follow argument order. Only
    // parameters with square brackets have entries in the sparse list.
    pub fn by_argument(
        lists: &[Self],
        arity: usize,
    ) -> impl Iterator<Item = Option<&Self>> {
        let mut lists = lists.iter().peekable();
        (0..arity).map(move |i| lists.next_if(|p| p.argument == i))
    }
}

#[derive(Debug)]
pub(super) struct Persistent {
    pub root: Id,
    pub slot: usize,
    /// Includes the leading `@` for this individual target.
    pub span: Range<usize>,
}

#[derive(Debug)]
pub(super) enum HostArgs {
    // For a direct call, append an empty options list without an extra term.
    Call { ids: Vec<Id>, empty_options: bool },
    // A function value already has its arguments in consecutive local slots.
    Slots(Range<usize>),
}

#[derive(Debug)]
pub(super) enum Node {
    Literal(Value),
    // Occurrence in Code::inputs. A binding maps it to a compact slot.
    Input(usize),
    Slot(usize),
    Bind(usize, Id),
    Unpack(Range<usize>, Id),
    // Nonempty. Only the last item can supply the compound's value.
    Compound {
        items: Vec<Id>,
        has_result: bool,
    },
    Field(Id, String),
    Call(Call, Vec<Id>),
    Apply(Application),
    Builtin(BuiltinCall),
    ArrayCall(higher_order::Operation, ArrayInput, Vec<Id>),
    Host(String, HostArgs),
    // The first `explicit` terms supply the template and positional arguments.
    // All remaining terms are references captured from the caller's scope.
    Format {
        args: Vec<Id>,
        explicit: usize,
        cache: Option<Box<format::Cache>>,
    },
    Lambda(Lambda),
}

impl Node {
    // A call with no arguments still adds one level to the parsed tree.
    pub fn children<'a>(
        &'a self,
        code: &'a Code,
    ) -> Option<impl Iterator<Item = Id> + 'a> {
        let mut options: &[OptionParam] = &[];
        let children: &[Id] = match self {
            Self::Compound { items: args, .. }
            | Self::Apply(Application { args, .. })
            | Self::Call(_, args)
            | Self::Builtin(BuiltinCall { args, .. })
            | Self::ArrayCall(_, _, args)
            | Self::Host(_, HostArgs::Call { ids: args, .. })
            | Self::Format { args, .. } => args,
            Self::Bind(_, child) | Self::Unpack(_, child) | Self::Field(child, _) => {
                std::slice::from_ref(child)
            }
            Self::Lambda(lambda) => {
                let params = &code.parameters[lambda.index];
                // A qualified name is a leaf. Its forwarding call can only
                // read its own parameters, never the surrounding scope.
                if !matches!(params, Parameters::Script { .. }) {
                    return None;
                }
                options = params.defaults();
                std::slice::from_ref(&lambda.body)
            }
            Self::Literal(_)
            | Self::Input(_)
            | Self::Slot(_)
            | Self::Host(_, HostArgs::Slots(_)) => return None,
        };
        Some(
            children
                .iter()
                .copied()
                .chain(options.iter().map(|o| o.default)),
        )
    }
}

/// Shared by all bindings of a parsed expression. Only caches of immutable
/// script data can change after parsing.
#[derive(Debug, Default)]
pub(super) struct Code {
    pub folding: OnceLock<()>,
    nodes: Vec<Term>,
    pub inputs: Vec<(Id, Input)>,
    pub statements: Vec<Id>,
    pub result: Option<Id>,
    pub locals: usize,
    // Indexed by Lambda::index, like Layout::captures. Plain parameters
    // need no extra allocation for an individual lambda.
    pub parameters: Vec<Parameters>,
    pub member_slots: usize,
    pub persistent: Vec<Persistent>,
}

impl Code {
    // A built-in reference forwards to an already resolved operation. Never
    // infer the target of a scripted lambda from the shape of its body.
    pub fn builtin_reference(&self, id: Id) -> Option<&Node> {
        let Node::Lambda(lambda) = self[id].node else {
            return None;
        };
        matches!(self.parameters[lambda.index], Parameters::Builtin(_))
            .then(|| &self[lambda.body].node)
    }

    pub(super) fn last_term(&self) -> &Term {
        let id = self
            .result
            .or_else(|| self.statements.last().copied())
            .expect("nonempty program");
        &self.nodes[id]
    }

    pub(super) fn root_mask(&self) -> Vec<bool> {
        let mut roots = vec![false; self.len()];
        for &id in self.statements.iter().chain(&self.result) {
            roots[id] = true;
        }
        roots
    }

    #[cfg(test)]
    pub(super) fn materialize_map_outputs(&mut self) -> usize {
        use crate::plan::Plan;
        let mut count = 0;
        for term in &mut self.nodes {
            if let Node::Builtin(call) = &mut term.node
                && let Plan::MapAggregate(op) = call.plan
            {
                call.plan = Plan::Ordinary(op);
                count += 1;
            }
        }
        count
    }
}

impl std::ops::Deref for Code {
    type Target = [Term];

    fn deref(&self) -> &[Term] {
        &self.nodes
    }
}

/// A binding is shared by ordinary and optimized programs. Escaping functions
/// keep both their defining layout and the choice of whether to replay constants.
#[derive(Clone, Debug)]
pub(super) struct BoundCode {
    pub layout: Arc<Layout>,
    pub source_id: Option<Arc<str>>,
    pub optimized: bool,
}

#[derive(Debug)]
pub(super) struct Layout {
    pub terms: Arc<Code>,
    // Indexed by occurrence in the script. Aliases map to the same slot.
    pub input_slots: Vec<usize>,
    pub captures: Vec<OnceLock<CapturePlan>>,
    // Physical input positions, sorted in loading order.
    used: Vec<usize>,
    pub arity: usize,
}

impl BoundCode {
    pub fn slot_count(&self) -> usize {
        self.locals + self.layout.used.len()
    }
}

impl std::ops::Deref for BoundCode {
    type Target = Code;

    fn deref(&self) -> &Code {
        &self.layout.terms
    }
}

#[derive(Debug)]
pub(super) struct Cached {
    pub value: Value,
    pub cost: usize,
}

#[derive(Debug)]
pub(super) struct Term {
    pub node: Node,
    pub span: Range<usize>,
    pub depth: usize,
    // Ordinary programs never read this, even if another binding prepared it.
    pub folded: OnceLock<Box<Cached>>,
}
impl Term {
    pub fn error(&self, kind: Kind) -> Error {
        Error {
            kind,
            span: self.span.clone(),
        }
    }
}

/// End of a host-provided run of statements and the locals it changed.
#[derive(Clone, Debug)]
pub(super) struct Segment<'s> {
    pub end: usize,
    pub bindings: Bindings<'s>,
}

/// A nonempty program of statements and an optional result expression.
/// Static calls have been checked. Bind it to an input layout with
/// [Self::bind] or [Self::bind_row], or start a [crate::Session] for ordered rows.
#[derive(Clone, Debug)]
pub struct Expression<'s> {
    pub(super) terms: Arc<Code>,
    pub(super) bindings: Bindings<'s>,
    pub(super) segments: Arc<[Segment<'s>]>,
    pub(super) source_id: Option<Arc<str>>,
    pub(super) source: &'s str,
}

/// A reusable expression bound to a fixed input layout. Each evaluation
/// starts with fresh locals and a new work budget.
#[derive(Clone, Debug)]
pub struct Program<'s> {
    pub(super) code: BoundCode,
    pub(super) bindings: Bindings<'s>,
    pub(super) segments: Arc<[Segment<'s>]>,
    pub(super) source: &'s str,
    pub(super) row_width: Option<usize>,
}

impl Code {
    pub fn local(&mut self) -> usize {
        let slot = self.locals;
        self.locals += 1;
        slot
    }

    pub fn input(&mut self, input: Input, span: Range<usize>) -> Result<Id, Error> {
        let id = self.push(Node::Input(self.inputs.len()), span)?;
        self.inputs.push((id, input));
        Ok(id)
    }

    pub(super) fn push(&mut self, node: Node, span: Range<usize>) -> Result<Id, Error> {
        let depth = node.children(self).map_or(0, |children| {
            children.map(|id| self[id].depth).max().unwrap_or(0) + 1
        });
        if depth > MAX_DEPTH {
            return Err(Error {
                kind: Kind::Limit,
                span,
            });
        }
        let id = self.len();
        self.nodes.push(Term {
            node,
            span,
            depth,
            folded: OnceLock::new(),
        });
        Ok(id)
    }
}

impl<'s> Expression<'s> {
    pub(super) fn new(source: &'s str, code: Code, bindings: Bindings<'s>) -> Self {
        Self {
            source,
            bindings,
            segments: Arc::default(),
            terms: Arc::new(code),
            source_id: None,
        }
    }

    /// Label this source before binding. Escaping functions retain the label
    /// without keeping the source text alive. Labels need only be unique
    /// within the host's own source collection. To aggregate work for repeated
    /// parses of the same source in [crate::WorkBudget::sites], pass clones of
    /// one `Arc<str>`. Passing a string slice creates a fresh identity.
    pub fn with_source_id(mut self, id: impl Into<Arc<str>>) -> Self {
        self.source_id = Some(id.into());
        self
    }

    pub(super) fn source_span(&self) -> Range<usize> {
        0..self.source.len()
    }

    /// Whether the program has a result expression. Its value can be [Value::Null].
    /// A program containing only statements still runs, but returns no value.
    pub fn returns_value(&self) -> bool {
        self.terms.result.is_some()
    }

    pub(super) fn persistent(&self) -> impl Iterator<Item = (&Persistent, &'s str)> {
        self.terms
            .persistent
            .iter()
            .map(|target| (target, &self.source[target.span.start + 1..target.span.end]))
    }

    pub(super) fn root_mask(&self) -> Vec<bool> {
        if self.terms.persistent.is_empty() {
            return Vec::new();
        }
        self.terms.root_mask()
    }

    /// Resolve all input names, including references in unselected branches.
    pub fn bind(&self, names: &[&str]) -> Result<Program<'s>, Error> {
        self.bind_scoped(None, names, &[])
    }

    /// Evaluate with the original row at slot zero, followed by the columns
    /// in header order and then extra host inputs such as the file name.
    pub fn bind_row(
        &self,
        headers: &[&str],
        extra: &[&str],
    ) -> Result<Program<'s>, Error> {
        self.bind_scoped(Some(headers), extra, &[])
    }

    /// Bind an embedded expression in an enclosing lexical scope. If headers
    /// are present, supply the original row and its columns first, as for
    /// [Self::bind_row]. Append the extra inputs and then the locals.
    ///
    /// A local shadows a header or extra input. Numbered columns always use
    /// the row. A quoted stream name such as `@"__x"` reads the physical column
    /// or, without a row, the original named input. It never reads a local.
    pub fn bind_scoped(
        &self,
        headers: Option<&[&str]>,
        extra: &[&str],
        locals: &[&str],
    ) -> Result<Program<'s>, Error> {
        self.resolve(headers, headers.map_or(0, <[_]>::len), extra, locals, false)
    }

    pub(super) fn resolve(
        &self,
        headers: Option<&[&str]>,
        width: usize,
        extra: &[impl AsRef<str>],
        locals: &[&str],
        session: bool,
    ) -> Result<Program<'s>, Error> {
        let layout = self.terms.resolve(
            self.source_span(),
            headers,
            width,
            extra,
            locals,
            session,
        )?;
        Ok(Program {
            source: self.source,
            bindings: self.bindings.clone(),
            segments: self.segments.clone(),
            code: BoundCode {
                layout,
                source_id: self.source_id.clone(),
                optimized: false,
            },
            row_width: headers
                .filter(|_| extra.is_empty() && locals.is_empty())
                .map(|_| width),
        })
    }
}

impl Code {
    fn resolve(
        self: &Arc<Self>,
        span: Range<usize>,
        headers: Option<&[&str]>,
        width: usize,
        extra: &[impl AsRef<str>],
        locals: &[&str],
        session: bool,
    ) -> Result<Arc<Layout>, Error> {
        let offset = usize::from(headers.is_some());
        let columns = headers.unwrap_or_default();
        let columns = &columns[..columns.len().min(width)];
        let limit = || Error {
            kind: Kind::Limit,
            span: span.clone(),
        };
        // Keep the physical layout addressable as a slice, even though
        // binding no longer allocates one flag for every input.
        let arity = width
            .checked_add(offset + extra.len() + locals.len())
            .filter(|&count| count <= isize::MAX as usize)
            .ok_or_else(limit)?;
        self.locals.checked_add(arity).ok_or_else(limit)?;

        // Resolve in parse order so the first error is independent of the
        // physical layout. Do not allocate a bitmap as wide as the input.
        let mut input_slots =
            if columns.len() < MIN_INDEXED_COLUMNS || self.inputs.len() < 2 {
                self.physical_inputs(offset, width, extra, locals, session, |name| {
                    columns.iter().position(|&header| header == name)
                })?
            } else {
                let mut columns = Columns::new(columns);
                self.physical_inputs(offset, width, extra, locals, session, |name| {
                    columns.find(name, &self.inputs, session)
                })?
            };
        let mut used = input_slots.clone();
        used.sort_unstable();
        used.dedup();
        for i in &mut input_slots {
            *i = self.locals + used.binary_search(i).expect("resolved input");
        }
        Ok(Arc::new(Layout {
            terms: self.clone(),
            input_slots,
            captures: self.parameters.iter().map(|_| OnceLock::new()).collect(),
            used,
            arity,
        }))
    }

    fn physical_inputs<'a>(
        &'a self,
        offset: usize,
        width: usize,
        extra: &[impl AsRef<str>],
        locals: &[&str],
        session: bool,
        mut find_column: impl FnMut(&'a str) -> Option<usize>,
    ) -> Result<Vec<usize>, Error> {
        let find_extra = |name: &str| extra.iter().position(|n| n.as_ref() == name);
        let mut input_slots = Vec::with_capacity(self.inputs.len());
        for (id, input) in &self.inputs {
            let unknown = || self[*id].error(Kind::UnknownName);
            let physical = match input {
                Input::QuotedColumn(name) if offset != 0 => {
                    offset + find_column(name).ok_or_else(unknown)?
                }
                Input::QuotedColumn(name) => find_extra(name).ok_or_else(unknown)?,
                Input::Name(name) if session && name.starts_with("__") => {
                    offset + width + find_extra(name).ok_or_else(unknown)?
                }
                Input::Name(name) => {
                    if let Some(i) = locals.iter().position(|&local| local == name) {
                        offset + width + extra.len() + i
                    } else {
                        offset
                            + find_column(name)
                                .or_else(|| find_extra(name).map(|i| width + i))
                                .ok_or_else(unknown)?
                    }
                }
                Input::Column(i) if offset != 0 && *i <= width => *i,
                Input::Column(_) => return Err(self[*id].error(Kind::Bounds)),
            };
            input_slots.push(physical);
        }
        Ok(input_slots)
    }
}

impl Program<'_> {
    // A rebind changes only the layout. Keep the label and optimization choice.
    pub(super) fn rebind_session(
        &mut self,
        headers: &[&str],
        width: usize,
        names: &[String],
    ) -> Result<(), Error> {
        self.code.layout = self.code.layout.terms.resolve(
            0..self.source.len(),
            Some(headers),
            width,
            names,
            &[],
            true,
        )?;
        Ok(())
    }

    /// See [Expression::returns_value]. Binding and optimization preserve this flag.
    pub fn returns_value(&self) -> bool {
        self.code.result.is_some()
    }

    /// Sorted, distinct input slots referenced by any branch of the program.
    /// Keep the full input length and pass Null for unused slots.
    pub fn input_indices(&self) -> &[usize] {
        &self.code.layout.used
    }

    // Both row APIs blame the first recorded reference to the failing input.
    pub(super) fn input_error(&self, slot: usize, kind: Kind) -> Error {
        let occurrence = self
            .code
            .layout
            .input_slots
            .iter()
            .position(|&s| s == slot)
            .expect("referenced input");
        self.code[self.code.inputs[occurrence].0].error(kind)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Session, Value::*, parse, parse_with_functions};

    #[test]
    fn only_evaluated_literal_patterns_are_shared_across_bindings() {
        let expr = parse("if(@ok,str:regex_match(@s,'[0-9]+'),str:regex_match(@s,'('))")
            .unwrap();
        let mut patterns = expr
            .terms
            .iter()
            .filter_map(|t| t.node.literal_pattern().map(|(_, cache)| cache));
        let good = patterns.next().unwrap();
        let bad = patterns.next().unwrap();
        assert_eq!(expr.regex_warnings().len(), 1);
        assert!(good.get().is_none() && bad.get().is_none());
        let mut rows = Session::new(&expr, &["ok", "s"], &[]).unwrap();
        assert_eq!(
            rows.eval_fields(&[b"1", b"a42"], 1, ""),
            Ok(Some(Bool(true)))
        );
        let compiled = good.get().expect("first live use").as_ref().unwrap();
        for width in [3, 2, 4] {
            rows.rebind_with_width(&["s", "ok"], width).unwrap();
            let mut fields = vec![b"".as_slice(); width];
            fields[0] = b"x";
            fields[1] = b"1";
            assert_eq!(rows.eval_fields(&fields, 2, ""), Ok(Some(Bool(false))));
            assert!(std::ptr::eq(
                compiled,
                good.get().unwrap().as_ref().unwrap()
            ));
            assert!(bad.get().is_none());
        }
        for _ in 0..2 {
            let p = expr.bind(&["s", "ok"]).unwrap();
            assert!(Arc::ptr_eq(&p.code.layout.terms, &expr.terms));
            let err = p.eval(&[Text("a".into()), Bool(false)]).unwrap_err();
            assert_eq!(err.kind, Kind::Domain);
            assert_eq!(&expr.source[err.span], "str:regex_match");
            assert!(matches!(bad.get(), Some(Err(Kind::Domain))));
        }
    }

    #[test]
    fn only_executed_literal_formats_prepare_steps() {
        let expr = parse("if(@ok,fmt('中%% %(@v:03)',@v),fmt('%!',@v))").unwrap();
        let mut caches = expr.terms.iter().filter_map(|t| match &t.node {
            Node::Format { cache, .. } => cache.as_deref(),
            _ => None,
        });
        let valid = caches.next().unwrap();
        let invalid = caches.next().unwrap();
        assert_eq!(expr.format_warnings().len(), 1);
        let a = expr.bind(&["ok", "v"]).unwrap().optimized();
        assert!(valid.get().is_none() && invalid.get().is_none());
        assert_eq!(
            a.eval(&[Bool(true), Int(3)]),
            Ok(Some(Text("中% 003".into())))
        );
        assert_eq!(valid.get().unwrap().as_ref().unwrap().len(), 2);
        assert!(invalid.get().is_none());
        let b = expr.bind(&["v", "ok"]).unwrap();
        assert!(Arc::ptr_eq(&a.code.layout.terms, &b.code.layout.terms));
        assert_eq!(
            b.eval(&[Int(7), Bool(true)]),
            Ok(Some(Text("中% 007".into())))
        );
        let err = b.eval(&[Int(1), Bool(false)]).unwrap_err();
        assert_eq!(err.kind, Kind::Syntax);
        assert_eq!(&expr.source[err.span], "fmt");
        assert!(matches!(invalid.get(), Some(None)));
    }

    #[test]
    fn dynamic_and_shadowed_patterns_are_not_cached() {
        for expr in [
            parse("str:regex_match(@s,@pattern)").unwrap(),
            parse_with_functions("regex_match(@s,'(')", &[("regex_match", 2)]).unwrap(),
        ] {
            assert!(
                expr.terms
                    .iter()
                    .all(|t| t.node.literal_pattern().is_none())
            );
            assert!(expr.regex_warnings().is_empty());
        }
    }

    #[test]
    fn slots_hold_only_distinct_inputs_and_locals() {
        let expr = parse("@first as @saved; [@1,@saved,@1024,@first]").unwrap();
        let mut headers = vec![""; 1024];
        headers[0] = "first";
        let p = expr.bind_row(&headers, &[]).unwrap();
        assert_eq!(p.input_indices(), &[1, 1024]);
        let inputs = vec![Null; 1025];
        let slots = p
            .eval_statements(
                &inputs,
                &mut crate::eval::no_host,
                &mut crate::diagnostic::EvalState::new(crate::diagnostic::LIMIT),
            )
            .unwrap();
        assert_eq!(slots.len(), 3);
        assert_eq!(p.eval(&inputs[..2]).unwrap_err().kind, Kind::Arity);
    }
}

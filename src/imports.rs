//! Opt-in static imports. Hosts resolve stable identities and supply UTF-8
//! source. Discovery and binding never invoke a script function.
use crate::{
    DetailedError, Error, Expression, Host, Kind, Program, Value, WorkBudget, ast,
    diagnostic::{LIMIT, retain},
    embed::{NamedArguments, Source},
};
use std::{
    collections::BTreeMap,
    ops::{Range, RangeInclusive},
    sync::Arc,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Declaration {
    pub path: String,
    pub path_span: Range<usize>,
    /// Name without the leading at sign.
    pub alias: String,
    pub alias_span: Range<usize>,
}
#[derive(Debug)]
pub struct Header {
    pub declarations: Vec<Declaration>,
    pub body: Range<usize>,
}

/// The root counts as one file at depth zero. Bytes are counted once per identity.
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    pub files: usize,
    pub edges: usize,
    pub bytes: usize,
    pub depth: usize,
    /// Logical size of cached library results, excluding the entry.
    pub retained: usize,
}
impl Default for Limits {
    fn default() -> Self {
        Self {
            files: 256,
            edges: 4096,
            bytes: 16 * 1024 * 1024,
            depth: 96,
            retained: LIMIT,
        }
    }
}

#[derive(Debug)]
pub struct Failure {
    /// Source owning the error range, including the closing edge of a cycle.
    pub source: String,
    pub error: Error,
    pub chain: Vec<String>,
    pub message: String,
    pub detail: Option<Box<DetailedError>>,
}
impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{}: {:?} at bytes {:?} ({}; {})",
            self.source,
            self.error.kind,
            self.error.span,
            self.message,
            self.chain.join(" -> ")
        )?;
        if let Some(detail) = &self.detail {
            for frame in &detail.frames {
                write!(
                    f,
                    "\n  called from {} at bytes {:?}",
                    frame.source_id.as_deref().unwrap_or("<unknown>"),
                    frame.span
                )?;
            }
        }
        Ok(())
    }
}
impl std::error::Error for Failure {}

#[derive(Debug)]
struct File {
    id: Arc<str>,
    text: String,
    header: Header,
    // Targets are aligned with declarations, including repeated edges.
    targets: Vec<usize>,
    parent: Option<(usize, usize)>,
    // None until postorder completion.
    height: Option<usize>,
}
#[derive(Debug)]
pub struct Graph {
    files: Vec<File>,
    order: Vec<usize>,
    retained: usize,
}

impl Graph {
    /// Resolve each edge relative to the importing identity. Read a new
    /// identity only once. The host enforces access and per-read I/O limits.
    pub fn load(
        id: &str,
        text: &str,
        limits: Limits,
        mut resolve: impl FnMut(&str, &str) -> Result<String, String>,
        mut read: impl FnMut(&str) -> Result<String, String>,
    ) -> Result<Self, Failure> {
        let mut graph = Self {
            files: vec![],
            order: vec![],
            retained: limits.retained,
        };
        let mut bytes = limits.bytes;
        let mut edges = limits.edges;
        if limits.files == 0 || text.len() > limits.bytes {
            return Err(Failure {
                source: id.into(),
                chain: vec![id.into()],
                error: Error {
                    kind: Kind::Limit,
                    span: 0..0,
                },
                message: if limits.files == 0 {
                    "file limit"
                } else {
                    "source bytes"
                }
                .into(),
                detail: None,
            });
        }
        graph.add(id.into(), text.into(), None, &mut bytes, &mut edges)?;
        let mut ids = BTreeMap::from([(id.to_owned(), 0)]);
        let mut stack = vec![0usize];
        while let Some(&i) = stack.last() {
            let file = &graph.files[i];
            let n = file.targets.len();
            let Some(edge) = file.header.declarations.get(n) else {
                let height = file
                    .targets
                    .iter()
                    .map(|&j| graph.files[j].height.unwrap() + 1)
                    .max()
                    .unwrap_or(0);
                graph.files[i].height = Some(height);
                graph.order.push(i);
                stack.pop();
                continue;
            };
            let fail = |kind, msg: &str| {
                graph.failure(
                    i,
                    Error {
                        kind,
                        span: edge.path_span.clone(),
                    },
                    msg,
                )
            };
            let target =
                resolve(&file.id, &edge.path).map_err(|m| fail(Kind::Io, &m))?;
            let j = if let Some(&j) = ids.get(&target) {
                let Some(height) = graph.files[j].height else {
                    let mut err = fail(Kind::Syntax, "cyclic import");
                    err.chain.push(target);
                    return Err(err);
                };
                if stack.len() + height > limits.depth {
                    return Err(fail(Kind::Limit, "dependency depth"));
                }
                j
            } else {
                if stack.len() > limits.depth {
                    return Err(fail(Kind::Limit, "dependency depth"));
                }
                if ids.len() >= limits.files {
                    return Err(fail(Kind::Limit, "file limit"));
                }
                let source = read(&target).map_err(|m| fail(Kind::Io, &m))?;
                let j = graph.files.len();
                ids.insert(target.clone(), j);
                graph.add(target, source, Some((i, n)), &mut bytes, &mut edges)?;
                stack.push(j);
                j
            };
            graph.files[i].targets.push(j);
        }
        Ok(graph)
    }

    fn add(
        &mut self,
        id: String,
        text: String,
        parent: Option<(usize, usize)>,
        bytes: &mut usize,
        edges: &mut usize,
    ) -> Result<(), Failure> {
        let fail = |error, message: &str| {
            let mut chain = parent.map(|(i, _)| self.chain(i)).unwrap_or_default();
            chain.push(id.clone());
            Failure {
                source: id.clone(),
                error,
                chain,
                message: message.into(),
                detail: None,
            }
        };
        *bytes = bytes.checked_sub(text.len()).ok_or_else(|| {
            fail(
                Error {
                    kind: Kind::Limit,
                    span: 0..0,
                },
                "source bytes",
            )
        })?;
        let header = Source::new(&text)
            .imports()
            .map_err(|e| fail(e, "import declaration"))?;
        *edges = edges
            .checked_sub(header.declarations.len())
            .ok_or_else(|| {
                fail(
                    Error {
                        kind: Kind::Limit,
                        span: header.declarations[*edges].path_span.clone(),
                    },
                    "edge limit",
                )
            })?;
        self.files.push(File {
            id: id.into(),
            text,
            parent,
            header,
            targets: vec![],
            height: None,
        });
        Ok(())
    }
    fn chain(&self, mut i: usize) -> Vec<String> {
        let mut chain = vec![self.files[i].id.to_string()];
        while let Some((parent, _)) = self.files[i].parent {
            chain.push(self.files[parent].id.to_string());
            i = parent;
        }
        chain.reverse();
        chain
    }
    fn failure(&self, i: usize, error: Error, msg: &str) -> Failure {
        Failure {
            source: self.files[i].id.to_string(),
            error,
            chain: self.chain(i),
            message: match self.files[i].parent {
                Some((parent, n)) => {
                    let file = &self.files[parent];
                    format!(
                        "{msg}, imported from {} at bytes {:?}",
                        file.id, file.header.declarations[n].path_span
                    )
                }
                None => msg.into(),
            },
            detail: None,
        }
    }
    /// Dependency-first order including the entry last.
    pub fn order(&self) -> impl Iterator<Item = &str> {
        self.order.iter().map(|&i| self.files[i].id.as_ref())
    }
    fn file(&self, id: &str) -> Option<&File> {
        self.files.iter().find(|f| f.id.as_ref() == id)
    }
    pub fn source(&self, id: &str) -> Option<&str> {
        self.file(id).map(|f| f.text.as_str())
    }
    /// The source identity shared by all programs compiled for this file
    /// in this graph, including the entry. Compare with [Arc::ptr_eq] before
    /// using a diagnostic span from a potentially external function.
    pub fn source_id(&self, id: &str) -> Option<&Arc<str>> {
        self.file(id).map(|f| &f.id)
    }
    pub fn entry_text(&self) -> &str {
        &self.files[0].text
    }
    pub fn entry_id(&self) -> &str {
        &self.files[0].id
    }
    pub fn entry(&self) -> &Header {
        &self.files[0].header
    }
    pub fn aliases(&self) -> Vec<&str> {
        self.entry()
            .declarations
            .iter()
            .map(|d| d.alias.as_str())
            .collect()
    }
    /// All edges, even when two names refer to the same target.
    pub fn edges(&self) -> impl Iterator<Item = (&str, &Declaration, &str)> {
        self.files.iter().flat_map(|file| {
            file.header
                .declarations
                .iter()
                .zip(&file.targets)
                .map(|(d, &target)| {
                    (file.id.as_ref(), d, self.files[target].id.as_ref())
                })
        })
    }
    /// The declaration first used to reach this file.
    pub fn parent(&self, id: &str) -> Option<(&str, &Declaration)> {
        let (i, n) = self.file(id)?.parent?;
        let parent = &self.files[i];
        Some((&parent.id, &parent.header.declarations[n]))
    }
    /// Check all aliases, including those unused in the body.
    pub fn check_inputs(&self, names: &[&str]) -> Result<(), Failure> {
        let names = names
            .iter()
            .copied()
            .collect::<std::collections::BTreeSet<_>>();
        for d in &self.entry().declarations {
            if names.contains(d.alias.as_str()) {
                return Err(self.failure(
                    0,
                    Error {
                        kind: Kind::Duplicate,
                        span: d.alias_span.clone(),
                    },
                    &format!("input {}", d.alias),
                ));
            }
        }
        Ok(())
    }

    fn check_registry(
        &self,
        lookup: &impl Fn(&str) -> Option<RangeInclusive<usize>>,
    ) -> Result<(), Failure> {
        if lookup("import").is_some() {
            return Err(self.failure(
                0,
                Error {
                    kind: Kind::Duplicate,
                    span: 0..0,
                },
                "host registered import",
            ));
        }
        Ok(())
    }

    fn body(
        &self,
        i: usize,
        lookup: &impl Fn(&str) -> Option<RangeInclusive<usize>>,
        options: NamedArguments,
        tree: bool,
    ) -> Result<(Expression<'_>, Option<ast::Expr>), Failure> {
        let file = &self.files[i];
        let (expr, ast) = Source::new(&file.text)
            .with_named_arguments(options)
            .import_body(file.header.body.start, lookup, tree)
            .map_err(|e| self.failure(i, e, "program"))?;
        Ok((expr.with_source_id(Arc::clone(&file.id)), ast))
    }
    /// Check and bind libraries only. Check the host entry before initializing.
    pub fn check(
        &self,
        lookup: impl Fn(&str) -> Option<RangeInclusive<usize>>,
        options: NamedArguments,
    ) -> Result<Plan<'_>, Failure> {
        self.check_registry(&lookup)?;
        let mut programs = vec![];
        for &i in &self.order[..self.order.len() - 1] {
            let file = &self.files[i];
            let (expr, _) = self.body(i, &lookup, options, false)?;
            if !expr.returns_value() {
                let end = file.text.len();
                return Err(self.failure(
                    i,
                    Error {
                        kind: Kind::Syntax,
                        span: end..end,
                    },
                    "library has no result",
                ));
            }
            let names = file
                .header
                .declarations
                .iter()
                .map(|d| d.alias.as_str())
                .collect::<Vec<_>>();
            programs.push((
                i,
                expr.bind_scoped(None, &[], &names)
                    .map_err(|e| self.failure(i, e, "library binding"))?,
            ));
        }
        Ok(Plan {
            graph: self,
            programs,
        })
    }
    /// Parse an expression-language entry, preserving original result syntax.
    /// Hosts with their own statements can instead use [Self::entry].
    pub fn entry_program(
        &self,
        lookup: impl Fn(&str) -> Option<RangeInclusive<usize>>,
        options: NamedArguments,
    ) -> Result<(Expression<'_>, Option<ast::Expr>), Failure> {
        self.check_registry(&lookup)?;
        self.body(0, &lookup, options, true)
    }
}

#[derive(Debug)]
pub struct Plan<'a> {
    graph: &'a Graph,
    programs: Vec<(usize, Program<'a>)>,
}
impl Plan<'_> {
    pub fn graph(&self) -> &Graph {
        self.graph
    }

    /// Bind the entry before running any library. Rebinding this session preserves
    /// imports, but checks the new headers for alias collisions.
    pub fn session<'s>(
        &self,
        entry: &Expression<'s>,
        headers: &[&str],
        width: usize,
        host: &mut Host<'_>,
        work: &mut WorkBudget,
    ) -> Result<crate::Session<'s>, Failure> {
        self.graph.check_inputs(headers)?;
        let mut session = crate::Session::bind_imports(
            entry,
            headers,
            width,
            &[],
            &self.graph.entry().declarations,
        )
        .map_err(|e| self.graph.failure(0, e, "entry binding"))?;
        session.install_imports(self.initialize(host, work)?);
        Ok(session)
    }
    /// Validate an entry layout without executing any initialization.
    pub fn check_session(
        &self,
        entry: &Expression<'_>,
        headers: &[&str],
        width: usize,
    ) -> Result<(), Failure> {
        self.graph.check_inputs(headers)?;
        crate::Session::bind_imports(
            entry,
            headers,
            width,
            &[],
            &self.graph.entry().declarations,
        )
        .map(|_| ())
        .map_err(|e| self.graph.failure(0, e, "entry binding"))
    }

    /// Initialize once per operation. Returns entry inputs in [Graph::aliases] order.
    pub fn initialize(
        &self,
        host: &mut Host<'_>,
        work: &mut WorkBudget,
    ) -> Result<Vec<Value>, Failure> {
        let mut remaining = self.graph.retained;
        let mut cache = vec![Value::Null; self.graph.files.len()];
        let inputs = |i: usize, values: &[Value]| {
            self.graph.files[i]
                .targets
                .iter()
                .map(|&j| values[j].clone())
                .collect::<Vec<_>>()
        };
        for (i, program) in &self.programs {
            let value = program
                .eval_detailed_in(&inputs(*i, &cache), host, work)
                .map_err(|detail| {
                    let mut failure = self.graph.failure(
                        *i,
                        Error {
                            kind: detail.error.kind,
                            span: detail.error.span.clone(),
                        },
                        "library evaluation",
                    );
                    if let Some(id) = &detail.source_id {
                        failure.source = id.to_string();
                    }
                    failure.detail = Some(Box::new(detail));
                    failure
                })?
                .expect("checked library result");
            retain(&value, &mut remaining).map_err(|_| {
                self.graph.failure(
                    *i,
                    program.code.last_term().error(Kind::Limit),
                    "cached result size",
                )
            })?;
            cache[*i] = value;
        }
        Ok(inputs(0, &cache))
    }
}

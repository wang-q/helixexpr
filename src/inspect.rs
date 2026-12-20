//! Read-only queries over resolved names and statically known calls.
use crate::{
    Error, Expression, FormatError, Kind, Node, Value, format, transform, value,
};
use std::ops::Range;

/// How the parser classified an occurrence before any inputs were bound.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReferenceKind<'a> {
    /// The entire row (`@0`).
    Row,
    /// A one-based physical position.
    Column(usize),
    /// A free name. The binding API determines whether it reads a column,
    /// an extra input, or (in a [crate::Session]) a stream value.
    Name(&'a str),
    /// A quoted name starting with `__` bypasses stream lookup.
    QuotedColumn(&'a str),
    /// A direct call resolved through the host registry.
    HostCall(&'a str),
    /// A top-level binding that a [crate::Session] would persist.
    SessionTarget(&'a str),
}

/// One occurrence, including its original quotes and zero-based UTF-8 byte range.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Reference<'a> {
    pub kind: ReferenceKind<'a>,
    pub spelling: &'a str,
    pub span: Range<usize>,
}

/// The first static problem found in a literal built-in `fmt` template.
#[derive(Debug, Eq, PartialEq)]
#[non_exhaustive]
pub struct FormatWarning {
    /// The source span of the template literal, including its delimiters.
    pub error: Error,
    pub problem: FormatError,
    /// Zero-based byte offset of the offending percent in the decoded template.
    pub template_offset: usize,
}

impl Expression<'_> {
    /// List external references and potential session writes in source order.
    /// Includes repeated occurrences, literal format captures, and all branches.
    /// Excludes locals, parameters and calls hidden inside incoming functions.
    /// Use the binding API for actual lookup order and [crate::Program::input_indices]
    /// for the distinct input positions after binding.
    pub fn references(&self) -> Vec<Reference<'_>> {
        let mut refs = Vec::new();
        let mut add = |kind, span: &Range<usize>| {
            refs.push(Reference {
                kind,
                spelling: &self.source[span.clone()],
                span: span.clone(),
            })
        };
        for term in self.terms.iter() {
            let kind = match &term.node {
                Node::Column(0) => ReferenceKind::Row,
                Node::Column(i) => ReferenceKind::Column(*i),
                Node::Name(name) => ReferenceKind::Name(name),
                Node::QuotedColumn(name) => ReferenceKind::QuotedColumn(name),
                Node::Host(name, _) => ReferenceKind::HostCall(name),
                _ => continue,
            };
            add(kind, &term.span);
        }
        if !self.persistent.is_empty() {
            let roots = self.root_mask();
            for (id, name, span) in &self.persistent {
                if roots[*id] {
                    add(ReferenceKind::SessionTarget(name), span);
                }
            }
        }
        refs.sort_unstable_by_key(|r| r.span.start);
        refs
    }

    /// Check literal built-in regex patterns, even in unselected branches.
    /// Warnings point to the literal, in source order. No expression is
    /// evaluated and no compiled patterns are retained by this query.
    pub fn regex_warnings(&self) -> Vec<Error> {
        let mut warnings = Vec::new();
        for term in self.terms.iter() {
            if term.pattern.is_some()
                && let Node::Call(_, args) = &term.node
                && let Node::Literal(Value::Text(pattern)) = &self.terms[args[1]].node
                && let Err(kind) = transform::compile_pattern(pattern)
            {
                warnings.push(self.terms[args[1]].error(kind));
            }
        }
        warnings.sort_unstable_by_key(|e| e.span.start);
        warnings
    }

    /// Check literal built-in `fmt` templates for invalid placeholders,
    /// positional arguments and format specifiers, even in unselected branches.
    /// Returns the first problem per call, in source order. No values are
    /// evaluated and no argument types or evaluation limits are checked.
    pub fn format_warnings(&self) -> Vec<FormatWarning> {
        let mut warnings = Vec::new();
        for term in self.terms.iter() {
            let args = match &term.node {
                Node::Call(name, args) if name == "fmt" => args.as_slice(),
                Node::Format(args, explicit) => &args[..*explicit],
                _ => continue,
            };
            if let Some((&id, args)) = args.split_first()
                && let Node::Literal(Value::Text(template)) = &self.terms[id].node
                && let Err((kind, problem, template_offset)) =
                    check_template(template, args.len())
            {
                warnings.push(FormatWarning {
                    error: self.terms[id].error(kind),
                    problem,
                    template_offset,
                });
            }
        }
        warnings.sort_unstable_by_key(|warning| warning.error.span.start);
        warnings
    }
}

fn check_template(
    template: &str,
    count: usize,
) -> Result<(), (Kind, FormatError, usize)> {
    let mut rest = template;
    let mut next = 0;
    while let Some((_, tail)) = rest.split_once('%') {
        let offset = template.len() - tail.len() - 1;
        rest = tail;
        let Some(key) = value::placeholder(&mut rest)
            .map_err(|problem| (Kind::Syntax, problem, offset))?
        else {
            continue;
        };
        let (key, spec) = key
            .split_once(':')
            .map_or((key, None), |(k, s)| (k, Some(s)));
        if !key.starts_with('@') {
            value::format_index(key, &mut next, count)
                .map_err(|(kind, problem)| (kind, problem, offset))?;
        }
        if let Some(problem) = spec.and_then(format::specifier_problem) {
            return Err((Kind::Syntax, problem, offset));
        }
    }
    Ok(())
}

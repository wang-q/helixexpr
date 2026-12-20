//! Read-only queries over resolved names and statically known calls.
use crate::{Error, Expression, Node, Value, transform};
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
}

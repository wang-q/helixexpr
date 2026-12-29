//! Read-only queries over resolved names and statically known calls.
use crate::{
    DateFormatError, Error, Expression, FormatError, Kind, Value,
    builtin::Builtin,
    format,
    plan::Plan,
    program::{Id, Input, Node},
    transform,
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
    /// A direct call or qualified function reference resolved through the host registry.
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

/// The first static problem in a literal `date:parse` or `date:format` format.
#[derive(Debug, Eq, PartialEq)]
#[non_exhaustive]
pub struct DateWarning {
    /// A domain error at the whole literal, including its delimiters.
    pub error: Error,
    pub problem: DateFormatError,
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
                Node::Input(i) => match &self.terms.inputs[*i].1 {
                    Input::Column(0) => ReferenceKind::Row,
                    Input::Column(i) => ReferenceKind::Column(*i),
                    Input::Name(name) => ReferenceKind::Name(name),
                    Input::QuotedColumn(name) => ReferenceKind::QuotedColumn(name),
                },
                Node::Host(name, _) => ReferenceKind::HostCall(name),
                _ => continue,
            };
            add(kind, &term.span);
        }
        if !self.terms.persistent.is_empty() {
            let roots = self.root_mask();
            for (target, name) in self.persistent() {
                if roots[target.root] {
                    add(ReferenceKind::SessionTarget(name), &target.span);
                }
            }
        }
        refs.sort_unstable_by_key(|r| r.span.start);
        refs
    }

    // Inspect the arguments at each call site. The forwarding body of a
    // built-in reference has only parameter slots, never the caller's literals.
    fn builtin_calls(&self) -> impl Iterator<Item = (&Plan, &[Id])> {
        self.terms.iter().filter_map(|term| match &term.node {
            Node::Builtin(call) => Some((&call.plan, call.args.as_slice())),
            Node::Apply(app) => {
                let (&target, args) = app.args.split_first()?;
                let Node::Builtin(call) = self.terms.builtin_reference(target)? else {
                    return None;
                };
                Some((&call.plan, args))
            }
            _ => None,
        })
    }

    /// Check literal built-in regex patterns, even in unselected branches.
    /// Includes calls through known built-in references and local aliases.
    /// Warnings point to the literal, in source order. No expression is
    /// evaluated and no compiled patterns are retained by this query.
    pub fn regex_warnings(&self) -> Vec<Error> {
        let mut warnings = Vec::new();
        for (plan, args) in self.builtin_calls() {
            if let Plan::Regex(..) = plan
                && let Node::Literal(Value::Text(pattern)) = &self.terms[args[1]].node
                && let Err(kind) = transform::compile_pattern(pattern)
            {
                warnings.push(self.terms[args[1]].error(kind));
            }
        }
        warnings.sort_unstable_by_key(|e| e.span.start);
        warnings
    }

    /// Check literal formats of built-in `date:parse` and `date:format` calls,
    /// including known built-in references, local aliases and unselected
    /// branches. Returns at most one warning per call
    /// in source order. Does not evaluate arguments or validate date data.
    ///
    /// ```
    /// use helixexpr::{parse, DateFormatError};
    /// let expr = parse("if(false,date:parse('x','%Z'),1)").unwrap();
    /// let warnings = expr.date_warnings();
    /// assert_eq!(warnings[0].error.span, 24..28);
    /// assert_eq!(warnings[0].problem, DateFormatError::TimezoneName);
    /// ```
    pub fn date_warnings(&self) -> Vec<DateWarning> {
        let mut warnings = Vec::new();
        for (plan, args) in self.builtin_calls() {
            let parsing = match plan {
                Plan::Ordinary(Builtin::DateParse, _) => true,
                Plan::Ordinary(Builtin::DateFormat, _) => false,
                _ => continue,
            };
            let format = &self.terms[args[1]];
            if let Node::Literal(Value::Text(text)) = &format.node
                && let Some(problem) = transform::date_format_error(text, parsing)
            {
                warnings.push(DateWarning {
                    error: format.error(Kind::Domain),
                    problem,
                });
            }
        }
        warnings.sort_unstable_by_key(|warning| warning.error.span.start);
        warnings
    }

    /// Check literal built-in `fmt` templates for invalid placeholders,
    /// positional arguments and format specifiers, even in unselected branches.
    /// Returns the first problem per call, in source order. No values are
    /// evaluated and no argument types or evaluation limits are checked.
    pub fn format_warnings(&self) -> Vec<FormatWarning> {
        let mut warnings = Vec::new();
        for term in self.terms.iter() {
            if let Node::Format { args, explicit, .. } = &term.node
                && let Some((&id, args)) = args[..*explicit].split_first()
                && let Node::Literal(Value::Text(template)) = &self.terms[id].node
                && let Err((kind, problem, template_offset)) =
                    format::check_template(template, args.len())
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

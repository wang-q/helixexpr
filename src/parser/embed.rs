//! Parse expressions inside a larger host document using the program reader.
//! All offsets, including errors and free references, address the original UTF-8 text.

use super::{
    Error, Expression, Kind, Operator, Precedence, Reader, Token, ast::Pattern, tokenize,
};
use crate::{
    ast,
    program::{Binding, Segment},
};
use std::ops::{Range, RangeInclusive};

/// Whether a token joins two operands, including a pipe or an `as` target.
/// Calls and field selectors are postfix operators.
pub fn is_infix(word: &str) -> bool {
    matches!(
        Operator::from_symbol(word),
        Some(Operator::Binary(_) | Operator::Pipe | Operator::Bind)
    )
}

/// Read one token from [Source::tokens] as a fixed field key after `:`.
/// Quoted keys lose only their surrounding quotes. A host that also uses
/// `:` can reserve its own separators without duplicating the keyword list.
pub fn field_key(word: &str) -> Option<&str> {
    if super::ident(word) {
        Some(word)
    } else if let Some(rest) = word.strip_prefix('\'') {
        rest.strip_suffix('\'')
    } else {
        word.strip_prefix('"')?.strip_suffix('"')
    }
}

/// Return the exact names accepted by a registered host function, or `None`
/// for a positional-only call. See [Source::with_named_arguments].
pub type NamedArguments = fn(&str) -> Option<&'static [&'static str]>;

/// Tokenize a document once, then read expressions at arbitrary token boundaries.
/// Host punctuation is preserved. Malformed expressions fail when read.
///
///     use helixexpr::{embed::Source, Value::Int};
///     let doc = Source::new("pos(max(1,2),3)");
///     let (x, end) = doc.prefix(4).unwrap();
///     assert_eq!(end, 12);
///     assert_eq!(x.bind(&[]).unwrap().eval(&[]), Ok(Some(Int(2))));
///     let (y, end) = doc.prefix(end + 1).unwrap();
///     assert_eq!(end, 14);
///     assert_eq!(y.bind(&[]).unwrap().eval(&[]), Ok(Some(Int(3))));
pub struct Source<'s> {
    pub(super) source: &'s str,
    pub(super) tokens: Vec<Token<'s>>,
    pub(super) pairs: Vec<usize>,
    pub(super) named_arguments: NamedArguments,
}

impl<'s> Source<'s> {
    /// Recognize public tokens and preserve unrecognized host characters.
    /// Constructing a source does not check syntax or resolve function calls.
    pub fn new(text: &'s str) -> Self {
        tokenize(text, true).expect("host tokenization accepts every character")
    }

    /// Declare the names accepted by selected host functions. A declaration
    /// applies only when the registry supplies a positional arity for that
    /// host. An override replaces the entire built-in signature.
    /// Static checks cover unselected branches and verify the positional count
    /// before the case-sensitive option names.
    ///
    /// These hosts receive one additional argument, an ordered association
    /// list of `[key,value]` pairs, empty if no names were supplied. Built-ins,
    /// function values and other hosts keep their ordinary calling convention.
    ///
    /// ```
    /// use helixexpr::{embed::Source, Value::{Int, List, Text}};
    /// let doc = Source::new("10 | shift(offset=3)")
    ///     .with_named_arguments(|n| match n { "shift" => Some(&["offset"]), _ => None });
    /// let expr = doc.program_with_registry(|n| (n == "shift").then_some(1..=1)).unwrap();
    /// let p = expr.bind(&[]).unwrap();
    /// let result = p.eval_with(&[], &mut |_, args| {
    ///     assert_eq!(args[0], Int(10));
    ///     Ok(args[1].clone())
    /// });
    /// let pair = List([Text("offset".into()), Int(3)].into());
    /// assert_eq!(result, Ok(Some(List([pair].into()))));
    /// ```
    pub fn with_named_arguments(mut self, names: NamedArguments) -> Self {
        self.named_arguments = names;
        self
    }

    /// Original byte positions and spellings, excluding whitespace and comments.
    /// An unknown character occupies one token. An incomplete raw literal starts
    /// with the reserved opener `q(`.
    pub fn tokens(&self) -> impl ExactSizeIterator<Item = (usize, &'s str)> + '_ {
        self.tokens.iter().map(|t| (t.start, t.word))
    }

    /// Read the entire document as one program. A host can try this before
    /// interpreting its own statements. Unlike [crate::parse_with_registry],
    /// unknown host characters are rejected when reached by the reader.
    pub fn program_with_registry(
        &self,
        lookup: impl Fn(&str) -> Option<RangeInclusive<usize>>,
    ) -> Result<Expression<'s>, Error> {
        let (code, scope) = Reader::new(self, Some(&lookup), None).program()?;
        Ok(Expression::new(self.source, code, scope.finish()))
    }

    /// Like [Self::program_with_registry], also collecting the result syntax
    /// as in [crate::parse_with_result_ast]. Written [ast::Expr::NamedArgument]
    /// operands retain their order, even when the program uses a pipe.
    pub fn program_with_result_ast(
        &self,
        lookup: impl Fn(&str) -> Option<RangeInclusive<usize>>,
    ) -> Result<(Expression<'s>, Option<ast::Expr>), Error> {
        let mut tree = ast::Builder::result_only();
        let (code, scope) =
            Reader::new(self, Some(&lookup), Some(&mut tree)).program()?;
        let tree = code.result.map(|_| tree.finish(true)).transpose()?;
        Ok((Expression::new(self.source, code, scope.finish()), tree))
    }

    /// Read disjoint ranges as one lexical program, preserving byte offsets.
    /// All but the last range must end in a semicolon. No range may be empty
    /// or contain only whitespace and comments. Each range must contain
    /// complete expressions. Host text between them is never executed.
    ///
    /// Use [crate::Program::eval_segments_with] to observe bindings after
    /// each range. Ordinary evaluation returns just the final result.
    pub fn sequence_with(
        &self,
        ranges: &[Range<usize>],
        lookup: impl Fn(&str) -> Option<RangeInclusive<usize>>,
    ) -> Result<Expression<'s>, Error> {
        self.sequence_in(ranges, |_| None, lookup)
    }

    /// Like [Self::sequence_with], checking known functions from an enclosing
    /// scope. `enclosing` maps a local name without `@` to its positional arity
    /// from [Expression::declarations]. Dynamic values return `None`.
    pub fn sequence_in(
        &self,
        ranges: &[Range<usize>],
        enclosing: impl Fn(&str) -> Option<usize>,
        lookup: impl Fn(&str) -> Option<RangeInclusive<usize>>,
    ) -> Result<Expression<'s>, Error> {
        let syntax = |at| Error {
            kind: Kind::Syntax,
            span: at..at,
        };
        if ranges.is_empty() {
            return Err(syntax(0));
        }
        let mut reader = Reader::new(self, Some(&lookup), None);
        reader.enclosing = Some(&enclosing);
        let mut segments = Vec::with_capacity(ranges.len());
        let mut previous = 0;
        for (i, range) in ranges.iter().enumerate() {
            if range.start < previous || range.end < range.start {
                return Err(syntax(previous));
            }
            reader.i = self.index(range.start)?;
            reader.tokens = &self.tokens[..self.index(range.end)?];
            reader.source = &self.source[..range.end];
            let before = reader.scope.len();
            let (items, result) = reader.sequence("", 0)?;
            if result.is_some() && i + 1 != ranges.len() {
                return Err(syntax(range.end));
            }
            reader.code.statements.extend(items);
            reader.code.result = result;
            segments.push(Segment {
                end: reader.code.statements.len(),
                bindings: reader.scope.changes(before),
            });
            previous = range.end;
        }
        let mut expr = Expression::new(self.source, reader.code, reader.scope.finish());
        expr.segments = segments.into();
        Ok(expr)
    }

    /// Read one binding target following `as` and return its exclusive end.
    /// The same name, list and duplicate checks apply as in a program.
    pub fn binding_target(&self, start: usize) -> Result<(Pattern, usize), Error> {
        let mut reader = Reader::new(self, None, None);
        reader.i = self.index(start)?;
        let pattern = if reader.word() == "[" {
            let mut targets = Vec::new();
            reader.binding_list(&mut targets)?;
            Pattern::List(targets.into_iter().map(|(n, _)| n.to_owned()).collect())
        } else {
            Pattern::Name(reader.binding_name()?.to_owned())
        };
        Ok((pattern, self.tokens[reader.i - 1].span().end))
    }

    /// Parse one expression with the built-in functions. Return the byte just
    /// past the last consumed token. A delimiter, including a statement's
    /// semicolon, stays with the caller. Skip leading whitespace and comments.
    pub fn prefix(&self, start: usize) -> Result<(Expression<'s>, usize), Error> {
        self.prefix_with(start, |_| None, |_| false)
    }

    /// As [Self::prefix], with the registry of [crate::parse_with_registry] and
    /// a host decision at ambiguous punctuation. The predicate receives the byte
    /// of a possible continuation after a complete outer operand. Return true to
    /// leave that token to the host. It cannot cut a nested argument, grouping,
    /// array or block, or discard an incomplete right operand. In
    /// `str:len(@s):30` only the second colon can be a host delimiter.
    ///
    ///     use helixexpr::embed::Source;
    ///     let input = "@angle:20";
    ///     let (_, end) = Source::new(input)
    ///         .prefix_with(0, |_| None, |at| input[at..].starts_with(':'))
    ///         .unwrap();
    ///     assert_eq!(&input[..end], "@angle");
    pub fn prefix_with(
        &self,
        start: usize,
        lookup: impl Fn(&str) -> Option<RangeInclusive<usize>>,
        stop: impl FnMut(usize) -> bool,
    ) -> Result<(Expression<'s>, usize), Error> {
        self.prefix_in(start, |_| None, lookup, stop)
    }

    /// Like [Self::prefix_with], checking the static arities of enclosing
    /// functions in the same way as [Self::sequence_in]. The enclosing
    /// scope supplies positional counts only. Its option names are checked
    /// when the function value is called.
    pub fn prefix_in(
        &self,
        start: usize,
        enclosing: impl Fn(&str) -> Option<usize>,
        lookup: impl Fn(&str) -> Option<RangeInclusive<usize>>,
        mut stop: impl FnMut(usize) -> bool,
    ) -> Result<(Expression<'s>, usize), Error> {
        let i = self.index(start)?;
        let mut reader = Reader::new(self, Some(&lookup), None);
        reader.i = i;
        reader.enclosing = Some(&enclosing);
        reader.boundary = Some(Boundary {
            next: i,
            stopped: false,
            stop: &mut stop,
        });
        reader.code.result = Some(reader.read(Precedence::End, 0)?);
        if matches!(reader.word(), "." | "++" | "--") && !reader.at_boundary() {
            return Err(reader.err(Kind::Syntax));
        }
        let end = self.tokens[reader.i - 1].span().end;
        let expression =
            Expression::new(self.source, reader.code, reader.scope.finish());
        Ok((expression, end))
    }

    fn index(&self, start: usize) -> Result<usize, Error> {
        if !self.source.is_char_boundary(start) {
            let at = self
                .source
                .floor_char_boundary(start.min(self.source.len()));
            return Err(Error {
                kind: Kind::Syntax,
                span: at..at,
            });
        }
        let i = self.tokens.partition_point(|t| t.start < start);
        if i > 0 && self.tokens[i - 1].span().end > start {
            return Err(Error {
                kind: Kind::Syntax,
                span: self.tokens[i - 1].span(),
            });
        }
        Ok(i)
    }
}

impl<'s> Expression<'s> {
    /// Names introduced or replaced in a zero-based segment, paired with
    /// their static positional arities when known. Named options do not
    /// contribute to the count. Only the last declaration of
    /// each name is visible. Ordinary programs have a single segment.
    /// Unknown segment indices produce an empty iterator.
    pub fn declarations(
        &self,
        index: usize,
    ) -> impl Iterator<Item = (&'s str, Option<usize>)> + '_ {
        let bindings = if self.segments.is_empty() && index == 0 {
            self.bindings.as_ref()
        } else {
            self.segments.get(index).and_then(|s| s.bindings.as_ref())
        };
        bindings
            .into_iter()
            .flat_map(|m| m.iter())
            .map(|(&name, binding)| {
                let arity = match binding {
                    Binding::Lambda(_, arity) => Some(*arity),
                    _ => None,
                };
                (name, arity)
            })
    }
}

// Follow the outer tokens once, skipping each complete pair in one step.
// A recursive right operand and its caller may both see the same operator.
pub(super) struct Boundary<'a> {
    next: usize,
    stopped: bool,
    stop: &'a mut dyn FnMut(usize) -> bool,
}

impl Reader<'_, '_> {
    pub(super) fn at_boundary(&mut self) -> bool {
        let Some(b) = &mut self.boundary else {
            return false;
        };
        if b.stopped {
            return true;
        }
        while b.next <= self.i {
            if b.next == self.i {
                b.stopped = (b.stop)(self.tokens[self.i].start);
            }
            b.next = self.pairs.get(b.next).copied().unwrap_or(0).max(b.next) + 1;
        }
        b.stopped
    }
}

impl<'s> Source<'s> {
    /// Read only the leading static import declarations. The remaining body
    /// may contain arbitrary host statements. All ranges refer to the full source.
    pub fn imports(&self) -> Result<crate::imports::Header, Error> {
        use crate::imports::{Declaration, Header};
        let mut reader = Reader::new(self, None, None);
        let mut seen = std::collections::BTreeSet::new();
        let mut declarations = Vec::new();
        while reader.word() == "import"
            && self.tokens.get(reader.i + 1).is_some_and(|t| t.word == "(")
        {
            reader.i += 2;
            let word = reader.word();
            if !((word.starts_with(['"', '\'']) && word.len() >= 2)
                || (word.starts_with("q(") && word.len() >= 3))
            {
                return Err(reader.err(Kind::Syntax));
            }
            let path = super::decode_text(word);
            let path_span = reader.span();
            reader.i += 1;
            reader.expect(")")?;
            reader.expect("as")?;
            let alias_span = reader.span();
            let alias = reader.binding_name()?;
            if alias.starts_with("__") || !seen.insert(alias) {
                return Err(Error {
                    kind: if alias.starts_with("__") {
                        Kind::Syntax
                    } else {
                        Kind::Duplicate
                    },
                    span: alias_span,
                });
            }
            reader.expect(";")?;
            declarations.push(Declaration {
                path,
                path_span,
                alias: alias.into(),
                alias_span,
            });
        }
        Ok(Header {
            declarations,
            body: reader.span().start..self.source.len(),
        })
    }

    pub(crate) fn import_body(
        &self,
        start: usize,
        lookup: impl Fn(&str) -> Option<RangeInclusive<usize>>,
        syntax: bool,
    ) -> Result<(Expression<'s>, Option<ast::Expr>), Error> {
        let mut tree = ast::Builder::result_only();
        let mut reader = Reader::new(self, Some(&lookup), syntax.then_some(&mut tree));
        reader.static_imports = true;
        reader.i = self.index(start)?;
        let (code, scope) = reader.program()?;
        let tree = if syntax && code.result.is_some() {
            Some(tree.finish(true)?)
        } else {
            None
        };
        Ok((Expression::new(self.source, code, scope.finish()), tree))
    }
}

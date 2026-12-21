use crate::{
    Error, Expression, Kind, Value,
    ast::{self, BinaryOp, Precedence, UnaryOp},
    builtin::{Resolved, Special},
    diagnostic::MAX_DEPTH,
    format,
    program::{Call, Id, Node},
};
use chumsky::prelude::*;
use std::ops::{Range, RangeInclusive};

/// Parse and check static calls using only built-ins. To enable the standard
/// environment, use [parse_with_registry] with [crate::standard::arity].
pub fn parse(source: &str) -> Result<Expression<'_>, Error> {
    parse_with_functions(source, &[])
}

/// Register host call signatures. Explicit hosts take precedence over built-ins.
pub fn parse_with_functions<'s>(
    source: &'s str,
    functions: &[(&str, usize)],
) -> Result<Expression<'s>, Error> {
    parse_with_registry(source, |name| {
        functions
            .iter()
            .find(|(n, _)| *n == name)
            .map(|&(_, n)| n..=n)
    })
}

/// Resolve host functions at parse time. The range includes both endpoints.
/// Return None for names that should use the built-in implementation.
/// Each named call site is resolved once. For `if` the lookup precedes its
/// arguments, since only the built-in conditional gives each branch its own scope.
pub fn parse_with_registry(
    source: &str,
    lookup: impl Fn(&str) -> Option<RangeInclusive<usize>>,
) -> Result<Expression<'_>, Error> {
    read_program(source, &lookup, None)
}

pub(super) fn read_program<'s>(
    source: &'s str,
    lookup: &dyn Fn(&str) -> Option<RangeInclusive<usize>>,
    tree: Option<&mut ast::Builder>,
) -> Result<Expression<'s>, Error> {
    let digits = one_of('0'..='9').repeated().at_least(1);
    let decimal = digits
        .clone()
        .then(just('.').then(digits.clone()).or_not())
        .then(
            one_of("eE")
                .then(one_of("+-").or_not())
                .then(digits.clone())
                .or_not(),
        )
        .to_slice();
    let name = any()
        .filter(|c: &char| c.is_alphabetic() || *c == '_')
        .then(
            any()
                .filter(|c: &char| c.is_alphanumeric() || *c == '_')
                .repeated(),
        )
        .to_slice();
    let quoted = choice((
        just("'")
            .then(none_of("'").repeated())
            .then(just("'"))
            .to_slice(),
        just('"')
            .then(none_of("\"").repeated())
            .then(just('"'))
            .to_slice(),
    ));
    let token = choice((
        decimal,
        just('@')
            .then(choice((name, digits.to_slice(), quoted)))
            .to_slice(),
        just("q(")
            .then(
                choice((
                    just('\\').then(one_of("()\\")).ignored(),
                    none_of("()").ignored(),
                ))
                .repeated(),
            )
            .then(just(')'))
            .to_slice(),
        quoted,
        just("//").then(none_of("\n").repeated()).to_slice(),
        // A malformed q literal cannot turn into a host call.
        just("q(").not().ignore_then(name),
        choice((
            // Reserved for HXS path syntax.
            just("++"),
            just("--"),
            just("**"),
            just("=="),
            just("!="),
            just("<="),
            just(">="),
            just("=>"),
        ))
        .to_slice(),
        one_of("!().%+-*/<>=;,[]|:").to_slice(),
    ))
    .map_with(
        |s, e: &mut chumsky::input::MapExtra<'_, '_, &str, extra::Err<Simple<char>>>| {
            let span: SimpleSpan = e.span();
            (s, span.start..span.end)
        },
    )
    .padded();
    let mut tokens = token
        .repeated()
        .collect::<Vec<_>>()
        .then_ignore(end())
        .parse(source)
        .into_result()
        .map_err(|errors| {
            let span = errors[0].span();
            Error {
                kind: Kind::Syntax,
                span: span.start..span.end,
            }
        })?;
    tokens.retain(|(word, _)| !word.starts_with("//"));
    let mut pairs = vec![0; tokens.len()];
    let mut opens = Vec::new();
    for (i, (word, span)) in tokens.iter().enumerate() {
        match *word {
            // Recognize a stray dot as a whole token so a failed fractional
            // part points to the dot, not the character after it.
            "." => {
                return Err(Error {
                    kind: Kind::Syntax,
                    span: span.clone(),
                });
            }
            "(" => opens.push(i),
            ")" => {
                if let Some(start) = opens.pop() {
                    pairs[start] = i
                }
            }
            _ => {}
        }
    }
    Reader {
        host_arity: lookup,
        tree,
        tokens,
        pairs,
        i: 0,
        pipe: Pipe::Outside,
        scope: Vec::new(),
        expr: Expression::new(source),
    }
    .program()
}

pub(super) fn ident(s: &str) -> bool {
    !s.starts_with("q(")
        && !matches!(
            s,
            "Inf" | "NaN" | "true" | "false" | "null" | "and" | "or" | "not" | "as"
        )
        && s.starts_with(|c: char| c.is_alphabetic() || c == '_')
}

#[derive(Clone, Copy)]
enum Binding {
    Slot(usize),
    Lambda(Id),
}

#[derive(Clone, Copy)]
enum Pipe {
    Outside,
    Implicit,
    Explicit(usize),
}

enum Callee<'s> {
    Value(Id),
    List,
    // Resolve before parsing the arguments, but check arity after them.
    If(Option<RangeInclusive<usize>>),
    Named(&'s str),
}

// The infix and postfix operators that can follow a complete operand.
enum Operator {
    Binary(BinaryOp),
    Apply,
    Field,
    Pipe,
    Bind,
}

impl Operator {
    fn from_symbol(symbol: &str) -> Option<Self> {
        Some(match symbol {
            "(" => Self::Apply,
            ":" => Self::Field,
            "|" => Self::Pipe,
            "as" => Self::Bind,
            _ => Self::Binary(BinaryOp::from_symbol(symbol)?),
        })
    }

    fn precedence(&self) -> Precedence {
        match self {
            Self::Apply | Self::Field => Precedence::Postfix,
            Self::Pipe | Self::Bind => Precedence::Pipeline,
            Self::Binary(op) => op.binding_power().0,
        }
    }
}

struct Reader<'s, 'f> {
    tree: Option<&'f mut ast::Builder>,
    host_arity: &'f dyn Fn(&str) -> Option<RangeInclusive<usize>>,
    tokens: Vec<(&'s str, Range<usize>)>,
    pairs: Vec<usize>,
    i: usize,
    pipe: Pipe,
    scope: Vec<(&'s str, Binding)>,
    expr: Expression<'s>,
}
impl<'s> Reader<'s, '_> {
    fn program(mut self) -> Result<Expression<'s>, Error> {
        if self.tokens.is_empty() {
            return Err(self.err(Kind::Syntax));
        }
        while self.i < self.tokens.len() {
            let root = self.read(Precedence::End, 0)?;
            match self.word() {
                ";" => {
                    self.expr.statements.push(root);
                    self.i += 1;
                }
                "" => self.expr.result = Some(root),
                _ => return Err(self.err(Kind::Syntax)),
            }
        }
        Ok(self.expr)
    }

    fn word(&self) -> &'s str {
        self.tokens.get(self.i).map_or("", |x| x.0)
    }
    fn field_name(&self) -> Result<&'s str, Error> {
        let key = self.word();
        if key.starts_with(['\'', '"']) {
            Ok(&key[1..key.len() - 1])
        } else if ident(key) {
            Ok(key)
        } else {
            Err(self.err(Kind::Syntax))
        }
    }
    fn span(&self) -> Range<usize> {
        let end = self.expr.source.len();
        self.tokens.get(self.i).map_or(end..end, |x| x.1.clone())
    }
    fn err(&self, kind: Kind) -> Error {
        Error {
            kind,
            span: self.span(),
        }
    }
    fn expect(&mut self, s: &str) -> Result<(), Error> {
        if self.word() != s {
            return Err(self.err(Kind::Syntax));
        }
        self.i += 1;
        Ok(())
    }
    fn push(&mut self, node: Node, span: Range<usize>) -> Result<Id, Error> {
        let id = self.expr.push(node, span)?;
        if let Some(tree) = &mut self.tree {
            let term = &self.expr.terms[id];
            tree.add(
                &term.node,
                &self.expr.source[term.span.clone()],
                self.tokens[self.i - 1].0,
            );
        }
        Ok(id)
    }
    fn call(
        &mut self,
        name: &'s str,
        span: Range<usize>,
        pipe_input: Option<Id>,
        depth: usize,
    ) -> Result<Id, Error> {
        // Arguments may shadow the callee for subsequent expressions.
        let scope = self.scope.len();
        let value = if name.starts_with('@') {
            Some(self.reference(name, span.clone(), scope)?)
        } else {
            None
        };
        let (callee, close) = if name == "[" {
            (Callee::List, "]")
        } else {
            self.expect("(")?;
            let callee = match value {
                Some(id) => Callee::Value(id),
                None if name == Special::If.name() => {
                    Callee::If((self.host_arity)(name))
                }
                None => Callee::Named(name),
            };
            (callee, ")")
        };
        let outer = self.pipe;
        let mut args = Vec::new();
        if let Some(left) = pipe_input {
            args.push(left);
            self.pipe = Pipe::Implicit;
        }
        let conditional = matches!(callee, Callee::If(None));
        // In a piped if, two written arguments are branches. With three, the
        // first is the condition even when the placeholder occurs later.
        let written_condition = conditional && pipe_input.is_some() && {
            let mut nesting = 0i32;
            let mut commas = 0;
            for &(token, _) in &self.tokens[self.i..] {
                match token {
                    ")" if nesting == 0 => break,
                    "(" | "[" => nesting += 1,
                    ")" | "]" => nesting -= 1,
                    "," if nesting == 0 => commas += 1,
                    _ => {}
                }
            }
            commas == 2
        };
        self.arguments(
            &mut args,
            close,
            depth,
            conditional.then_some(1 + usize::from(written_condition)),
        )?;
        let pipe = pipe_input.map(|_| std::mem::replace(&mut self.pipe, outer));
        if let Some(tree) = &mut self.tree {
            // Retain the written arguments and call style before lowering.
            tree.call = match pipe {
                Some(pipe) => ast::CallStyle::Pipe(matches!(pipe, Pipe::Explicit(_))),
                None => ast::CallStyle::Ordinary,
            };
            return self.push(Node::Host(name.into(), args), span);
        }
        if let Some(Pipe::Explicit(slot)) = pipe {
            let left = args.remove(0);
            let binding = self.push(Node::Bind(slot, left), span.clone())?;
            let call = self.finish_call(callee, span.clone(), args, scope, false)?;
            return self.push(Node::Call(Call::Pipe, vec![binding, call]), span);
        }
        self.finish_call(callee, span, args, scope, pipe_input.is_some())
    }

    fn arguments(
        &mut self,
        args: &mut Vec<Id>,
        close: &str,
        depth: usize,
        branches: Option<usize>,
    ) -> Result<(), Error> {
        if self.word() != close {
            loop {
                let before = self.scope.len();
                args.push(self.read(Precedence::End, depth + 1)?);
                if branches.is_some_and(|n| args.len() > n) {
                    self.scope.truncate(before);
                }
                if self.word() != "," {
                    break;
                }
                self.i += 1;
            }
        }
        self.expect(close)?;
        Ok(())
    }

    fn apply(
        &mut self,
        id: Id,
        span: Range<usize>,
        mut args: Vec<Id>,
        implicit_pipe: bool,
    ) -> Result<Id, Error> {
        if self.tree.is_none()
            && let Node::Lambda(_, n, _) = self.expr.terms[id].node
            && n != args.len()
        {
            return Err(Error {
                kind: Kind::Arity,
                span,
            });
        }
        args.insert(0, id);
        let op = if implicit_pipe {
            Call::PipeApply
        } else {
            Call::Apply
        };
        self.push(Node::Call(op, args), span)
    }

    fn finish_call(
        &mut self,
        callee: Callee<'s>,
        span: Range<usize>,
        args: Vec<Id>,
        scope: usize,
        implicit_pipe: bool,
    ) -> Result<Id, Error> {
        let (name, host_arity) = match callee {
            Callee::Value(id) => return self.apply(id, span, args, implicit_pipe),
            Callee::List => return self.push(Node::Call(Call::List, args), span),
            Callee::If(arity) => (Special::If.name(), arity),
            Callee::Named(name) => (name, (self.host_arity)(name)),
        };
        if let Some(arity) = host_arity {
            if !arity.contains(&args.len()) {
                return Err(Error {
                    kind: Kind::Arity,
                    span,
                });
            }
            return self.push(Node::Host(name.into(), args), span);
        }
        let call = Resolved::lookup(name).ok_or_else(|| Error {
            kind: Kind::UnknownName,
            span: span.clone(),
        })?;
        if !call.arity().contains(&args.len()) {
            return Err(Error {
                kind: Kind::Arity,
                span,
            });
        }
        let node = match call {
            Resolved::Ordinary(op) => Node::Call(Call::Builtin(op), args),
            Resolved::Special(Special::If) => Node::Call(Call::If, args),
            Resolved::Special(Special::Fmt) => self.format_call(args, &span, scope)?,
            Resolved::Array(operation) => {
                let signature = operation.signature();
                // Check known callbacks before short-circuiting or null propagation.
                if let Node::Lambda(_, actual, _) =
                    self.expr.terms[args[signature.callback_index]].node
                    && actual != signature.callback_arity
                {
                    return Err(Error {
                        kind: Kind::Arity,
                        span,
                    });
                }
                Node::ArrayCall(operation, args)
            }
        };
        self.push(node, span)
    }

    fn format_call(
        &mut self,
        mut args: Vec<Id>,
        span: &Range<usize>,
        scope: usize,
    ) -> Result<Node, Error> {
        let explicit = args.len();
        if let Node::Literal(Value::Text(template)) = &self.expr.terms[args[0]].node
            && template.contains('@')
        {
            let literal = self.expr.terms[args[0]].span.clone();
            let template = template.clone();
            // Escapes can change byte offsets but never insert or remove an @.
            let mut markers = self.expr.source[literal.clone()].match_indices('@');
            let mut scanned = 0;
            for (pos, key) in format::captures(&template) {
                let name = &key[1..];
                let numeric =
                    !name.is_empty() && name.bytes().all(|c| c.is_ascii_digit());
                if !numeric
                    && !(name.starts_with(|c: char| c.is_alphabetic() || c == '_')
                        && name.chars().all(|c| c.is_alphanumeric() || c == '_'))
                {
                    return Err(Error {
                        kind: Kind::Syntax,
                        span: span.clone(),
                    });
                }
                let skipped = template[scanned..pos].matches('@').count();
                let start = literal.start + markers.nth(skipped).unwrap().0;
                scanned = pos + 1;
                let at = start..start + key.len();
                args.push(self.reference(&self.expr.source[at.clone()], at, scope)?);
            }
        }
        Ok(Node::Format { args, explicit })
    }

    fn reference(
        &mut self,
        word: &'s str,
        span: Range<usize>,
        scope: usize,
    ) -> Result<Id, Error> {
        if word.as_bytes()[1].is_ascii_digit() {
            if word.starts_with("@0") && word.len() > 2 {
                return Err(Error {
                    kind: Kind::Syntax,
                    span,
                });
            }
            // A word operator must not consume a suffix of a column number.
            if self.span().start == span.end
                && self
                    .word()
                    .starts_with(|c: char| c.is_alphanumeric() || c == '_')
            {
                return Err(self.err(Kind::Syntax));
            }
            let index = word[1..].parse().map_err(|_| Error {
                kind: Kind::Overflow,
                span: span.clone(),
            })?;
            return self.push(Node::Column(index), span);
        }
        let name = if word[1..].starts_with(['\'', '"']) {
            &word[2..word.len() - 1]
        } else {
            &word[1..]
        };
        // Quoted stream-like names refer to physical columns, even after a binding.
        if name.starts_with("__") && !word.starts_with("@__") {
            return self.push(Node::QuotedColumn(name.into()), span);
        }
        match self.lookup(name, scope) {
            Some(Binding::Lambda(id)) => Ok(id),
            Some(Binding::Slot(slot)) => self.push(Node::Slot(slot), span),
            None => self.push(Node::Name(name.into()), span),
        }
    }

    fn lookup(&self, name: &str, scope: usize) -> Option<Binding> {
        self.scope[..scope]
            .iter()
            .rev()
            .find(|(n, _)| *n == name)
            .map(|&(_, b)| b)
    }

    fn lambda(
        &mut self,
        before: usize,
        depth: usize,
        span: Range<usize>,
    ) -> Result<Id, Error> {
        let end = self.scope.len();
        let arity = end - before;
        let slot = self.expr.locals - arity;
        if let Some(tree) = &mut self.tree {
            tree.parameters.extend(slot..self.expr.locals);
        }
        let body = self.read(Precedence::End, depth + 1)?;
        if let Some(tree) = &mut self.tree {
            tree.params = self.scope[before..end]
                .iter()
                .map(|(name, _)| name.to_string())
                .collect();
        }
        self.scope.truncate(before);
        self.push(Node::Lambda(slot, arity, body), span)
    }

    fn read(&mut self, min: Precedence, depth: usize) -> Result<Id, Error> {
        if depth > MAX_DEPTH {
            return Err(self.err(Kind::Limit));
        }
        let word = self.word();
        let span = self.span();
        if word.is_empty() {
            return Err(self.err(Kind::Syntax));
        }
        self.i += 1;
        let mut left = match word {
            "(" if self.pairs[self.i - 1] != 0
                && self
                    .tokens
                    .get(self.pairs[self.i - 1] + 1)
                    .is_some_and(|t| t.0 == "=>") =>
            {
                let before = self.scope.len();
                if self.word() != ")" {
                    let mut names = std::collections::BTreeSet::new();
                    loop {
                        let param = self.word();
                        if !ident(param) {
                            return Err(self.err(Kind::Syntax));
                        }
                        if !names.insert(param) {
                            return Err(self.err(Kind::Duplicate));
                        }
                        self.scope.push((param, Binding::Slot(self.expr.locals)));
                        self.expr.locals += 1;
                        self.i += 1;
                        if self.word() != "," {
                            break;
                        }
                        self.i += 1;
                    }
                }
                self.expect(")")?;
                self.expect("=>")?;
                self.lambda(before, depth, span)?
            }
            "(" => {
                // Collapse redundant parentheses without recursing once per pair.
                let mut n = 1;
                while self.word() == "("
                    && self.pairs[self.i] + 1 == self.pairs[self.i - 1]
                {
                    n += 1;
                    self.i += 1
                }
                let inner = self.read(Precedence::End, depth + 1)?;
                for _ in 0..n {
                    self.expect(")")?
                }
                inner
            }
            "[" => self.call(word, span, None, depth)?,
            // Only a direct operand of unary minus can spell i64::MIN.
            // Power and postfix operations need the positive operand first.
            "-" if self.word().trim_start_matches('0') == "9223372036854775808"
                && !self
                    .tokens
                    .get(self.i + 1)
                    .and_then(|next| Operator::from_symbol(next.0))
                    .is_some_and(|op| op.precedence() >= UnaryOp::Neg.operand_min()) =>
            {
                let end = self.span().end;
                self.i += 1;
                self.push(Node::Literal(Value::Int(i64::MIN)), span.start..end)?
            }
            "-" | "+" | "not" => {
                let op = UnaryOp::from_symbol(word);
                let x = self.read(op.operand_min(), depth + 1)?;
                self.push(Node::Call(Call::Unary(op), vec![x]), span)?
            }
            "Inf" => self.push(Node::Literal(Value::Float(f64::INFINITY)), span)?,
            "NaN" => self.push(Node::Literal(Value::Float(f64::NAN)), span)?,
            "true" | "false" => {
                self.push(Node::Literal(Value::Bool(word == "true")), span)?
            }
            "null" => self.push(Node::Literal(Value::Null), span)?,
            _ if word.starts_with(['"', '\'']) || word.starts_with("q(") => {
                let raw = word.starts_with("q(");
                let mut chars = word[1 + usize::from(raw)..word.len() - 1].chars();
                let mut s = String::new();
                while let Some(c) = chars.next() {
                    if c != '\\' {
                        s.push(c);
                        continue;
                    }
                    match chars.next() {
                        Some('\\') => s.push('\\'),
                        Some(c @ ('(' | ')')) if raw => s.push(c),
                        Some('n') if !raw => s.push('\n'),
                        Some('t') if !raw => s.push('\t'),
                        Some('r') if !raw => s.push('\r'),
                        Some(c @ ('"' | '\'')) if !raw => s.push(c),
                        Some(c) => {
                            s.push('\\');
                            s.push(c)
                        }
                        None => s.push('\\'),
                    }
                }
                self.push(Node::Literal(Value::Text(s.into())), span)?
            }
            "_" if !matches!(self.pipe, Pipe::Outside) => {
                let slot = if let Pipe::Explicit(slot) = self.pipe {
                    slot
                } else {
                    let slot = self.expr.locals;
                    self.expr.locals += 1;
                    self.pipe = Pipe::Explicit(slot);
                    slot
                };
                self.push(Node::Slot(slot), span)?
            }
            _ if word.as_bytes()[0].is_ascii_digit() => {
                let v = if word.contains(['.', 'e', 'E']) {
                    let x = word.parse().map_err(|_| Error {
                        kind: Kind::Syntax,
                        span: span.clone(),
                    })?;
                    Value::Float(x)
                } else {
                    Value::Int(word.parse().map_err(|_| Error {
                        kind: Kind::Overflow,
                        span: span.clone(),
                    })?)
                };
                self.push(Node::Literal(v), span)?
            }
            _ if word.starts_with('@') && self.word() == "(" => {
                self.call(word, span, None, depth)?
            }
            _ if word.starts_with('@') => {
                self.reference(word, span, self.scope.len())?
            }
            _ if ident(word) => match self.word() {
                "(" => self.call(word, span, None, depth)?,
                "=>" => {
                    self.i += 1;
                    let before = self.scope.len();
                    self.scope.push((word, Binding::Slot(self.expr.locals)));
                    self.expr.locals += 1;
                    self.lambda(before, depth, span)?
                }
                _ => {
                    return Err(Error {
                        kind: Kind::Syntax,
                        span,
                    });
                }
            },
            _ => {
                return Err(Error {
                    kind: Kind::Syntax,
                    span,
                });
            }
        };
        let mut previous = Precedence::End;
        let mut bound = false;
        while let Some(op) = Operator::from_symbol(self.word()) {
            let level = op.precedence();
            if level < min {
                break;
            }
            if previous.requires_group_before(level)
                || (bound && matches!(op, Operator::Bind))
            {
                return Err(self.err(Kind::Syntax));
            }
            previous = level;
            let at = self.span();
            self.i += 1;
            left = match op {
                Operator::Binary(binary) => {
                    let before = self.scope.len();
                    let (_, right_min) = binary.binding_power();
                    let rhs = self.read(right_min, depth + 1)?;
                    if matches!(binary, BinaryOp::And | BinaryOp::Or) {
                        self.scope.truncate(before);
                    }
                    self.push(Node::Call(Call::Binary(binary), vec![left, rhs]), at)?
                }
                Operator::Apply => {
                    let mut args = vec![];
                    self.arguments(&mut args, ")", depth, None)?;
                    self.apply(left, at, args, false)?
                }
                Operator::Field => {
                    let key = self.field_name()?;
                    let id = self.push(Node::Field(left, key.into()), self.span())?;
                    self.i += 1;
                    id
                }
                Operator::Pipe => {
                    let name = self.word();
                    let loc = self.span();
                    if !(ident(name) || name.starts_with('@')) {
                        return Err(self.err(Kind::Syntax));
                    }
                    self.i += 1;
                    self.call(name, loc, Some(left), depth)?
                }
                Operator::Bind => {
                    bound = true;
                    self.bind(left, at)?
                }
            };
        }
        Ok(left)
    }

    fn bind(&mut self, mut left: Id, at: Range<usize>) -> Result<Id, Error> {
        let name = self
            .word()
            .strip_prefix('@')
            .filter(|s| s.starts_with(|c: char| c.is_alphabetic() || c == '_'))
            .ok_or_else(|| self.err(Kind::Syntax))?;
        let target = self.span();
        self.i += 1;
        let binding = if self.tree.is_none()
            && !name.starts_with("__")
            && matches!(self.expr.terms[left].node, Node::Lambda(..))
        {
            Binding::Lambda(left)
        } else {
            let slot = self.expr.locals;
            self.expr.locals += 1;
            left = self.push(Node::Bind(slot, left), at)?;
            Binding::Slot(slot)
        };
        if name.starts_with("__") {
            self.expr.persistent.push((left, name, target));
        }
        self.scope.push((name, binding));
        Ok(left)
    }
}

/// Caller-owned cache of successful parses, independent of row bindings.
/// Sources are borrowed for the lifetime of the cache.
#[derive(Default)]
pub struct ParseCache<'s> {
    entries: std::collections::BTreeMap<&'s str, Expression<'s>>,
}
impl<'s> ParseCache<'s> {
    pub fn parse(&mut self, source: &'s str) -> Result<&Expression<'s>, Error> {
        use std::collections::btree_map::Entry;
        Ok(match self.entries.entry(source) {
            Entry::Occupied(e) => e.into_mut(),
            Entry::Vacant(e) => e.insert(parse(source)?),
        })
    }
    pub fn clear(&mut self) {
        self.entries.clear()
    }
    pub fn len(&self) -> usize {
        self.entries.len()
    }
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

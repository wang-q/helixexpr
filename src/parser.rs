use super::*;
use chumsky::prelude::*;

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
pub fn parse_with_registry(
    source: &str,
    lookup: impl Fn(&str) -> Option<std::ops::RangeInclusive<usize>>,
) -> Result<Expression<'_>, Error> {
    read_program(source, &lookup, None)
}

pub(super) fn read_program<'s>(
    source: &'s str,
    lookup: &dyn Fn(&str) -> Option<std::ops::RangeInclusive<usize>>,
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
            just("**"),
            just("=="),
            just("!="),
            just("<="),
            just(">="),
            just("=>"),
        ))
        .to_slice(),
        one_of("!().%+-*/<>=;,[]|{}:").to_slice(),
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
    for (i, (word, _)) in tokens.iter().enumerate() {
        match *word {
            "(" => opens.push(i),
            ")" => {
                if let Some(start) = opens.pop() {
                    pairs[start] = i
                }
            }
            _ => {}
        }
    }
    let mut p = Reader {
        host_arity: lookup,
        source,
        tree,
        tokens,
        pairs,
        i: 0,
        pipe: Pipe::Outside,
        scope: Vec::new(),
        expr: Expression {
            terms: Arc::default(),
            steps: vec![],
            persistent: vec![],
            result: 0,
            locals: 0,
            len: source.len(),
        },
    };
    loop {
        let root = p.read(0, 0)?;
        if p.word() != ";" {
            p.expr.result = root;
            break;
        }
        p.expr.steps.push(root);
        p.i += 1;
    }
    if !p.word().is_empty() {
        return Err(p.err(Kind::Syntax));
    }
    Ok(p.expr)
}

fn ident(s: &str) -> bool {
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

struct Reader<'s, 'f> {
    source: &'s str,
    tree: Option<&'f mut ast::Builder>,
    host_arity: &'f dyn Fn(&str) -> Option<std::ops::RangeInclusive<usize>>,
    tokens: Vec<(&'s str, Range<usize>)>,
    pairs: Vec<usize>,
    i: usize,
    pipe: Pipe,
    scope: Vec<(&'s str, Binding)>,
    expr: Expression<'s>,
}
impl<'s> Reader<'s, '_> {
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
        self.tokens
            .get(self.i)
            .map_or(self.expr.len..self.expr.len, |x| x.1.clone())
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
        let depth = match &node {
            Node::Call(_, args) | Node::Host(_, args) | Node::Format(args, _) => {
                args.iter()
                    .map(|&i| self.expr.terms[i].depth)
                    .max()
                    .unwrap_or(0)
                    + 1
            }
            Node::Bind(_, i) | Node::Lambda(_, _, i) | Node::Field(i, _) => {
                self.expr.terms[*i].depth + 1
            }
            Node::Record(fields) => {
                fields
                    .iter()
                    .map(|(_, i)| self.expr.terms[*i].depth)
                    .max()
                    .unwrap_or(0)
                    + 1
            }
            _ => 0,
        };
        if depth > MAX_DEPTH {
            return Err(Error {
                kind: Kind::Limit,
                span,
            });
        }
        if let Some(tree) = &mut self.tree {
            tree.add(&node, &self.source[span.clone()], self.tokens[self.i - 1].0);
        }
        let id = self.expr.terms.len();
        // Cache a literal pattern at its call site. Dead branches never compile it.
        let pattern = match &node {
            Node::Call(name, args)
                if matches!(
                    name.as_str(),
                    "regex_match" | "regex_extract" | "regex_replace"
                ) && matches!(
                    self.expr.terms[args[1]].node,
                    Node::Literal(Value::Text(_))
                ) =>
            {
                Some(Box::default())
            }
            _ => None,
        };
        Arc::make_mut(&mut self.expr.terms).push(Term {
            pattern,
            node,
            span,
            depth,
            folded: None,
        });
        Ok(id)
    }
    fn call(
        &mut self,
        name: &'s str,
        span: Range<usize>,
        mut args: Vec<Id>,
        pipeline: bool,
        depth: usize,
    ) -> Result<Id, Error> {
        // Arguments may shadow the callee for subsequent expressions.
        let method = !args.is_empty() && !pipeline;
        let scope = self.scope.len();
        let callee = if name.starts_with('@') {
            Some(self.reference(name, span.clone(), scope)?)
        } else {
            None
        };
        let outer = self.pipe;
        if pipeline {
            self.pipe = Pipe::Implicit
        }
        let close = if name == "[" {
            "]"
        } else {
            self.expect("(")?;
            ")"
        };
        let conditional = name == "if" && (self.host_arity)("if").is_none();
        // In a piped if, two written arguments are branches. With three, the
        // first is the condition even when the placeholder occurs later.
        let written_condition = conditional && pipeline && {
            let mut nesting = 0i32;
            let mut commas = 0;
            for &(token, _) in &self.tokens[self.i..] {
                match token {
                    ")" if nesting == 0 => break,
                    "(" | "[" | "{" => nesting += 1,
                    ")" | "]" | "}" => nesting -= 1,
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
        if let Some(tree) = &mut self.tree {
            // Retain the written arguments and call style before lowering.
            tree.call = if pipeline {
                let explicit = matches!(self.pipe, Pipe::Explicit(_));
                self.pipe = outer;
                ast::CallStyle::Pipe(explicit)
            } else if method {
                ast::CallStyle::Method
            } else {
                ast::CallStyle::Ordinary
            };
            return self.push(Node::Host(name.into(), args), span);
        }
        if pipeline
            && let Pipe::Explicit(slot) = std::mem::replace(&mut self.pipe, outer)
        {
            let left = args.remove(0);
            let binding = self.push(Node::Bind(slot, left), span.clone())?;
            let call =
                self.finish_call(name, span.clone(), args, callee, scope, false)?;
            return self.push(Node::Call("pipe".into(), vec![binding, call]), span);
        }
        self.finish_call(name, span, args, callee, scope, pipeline)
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
                args.push(self.read(0, depth + 1)?);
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

    fn finish_call(
        &mut self,
        name: &'s str,
        span: Range<usize>,
        mut args: Vec<Id>,
        callee: Option<Id>,
        scope: usize,
        implicit_pipe: bool,
    ) -> Result<Id, Error> {
        if let Some(id) = callee {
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
            let op = if implicit_pipe { "pipe_apply" } else { "apply" };
            return self.push(Node::Call(op.into(), args), span);
        }
        if name != "["
            && let Some(arity) = (self.host_arity)(name)
        {
            if !arity.contains(&args.len()) {
                return Err(Error {
                    kind: Kind::Arity,
                    span,
                });
            }
            return self.push(Node::Host(name.into(), args), span);
        }
        if name == "[" {
            return self.push(Node::Call("list".into(), args), span);
        }
        let arity = builtin_arity(name).ok_or_else(|| Error {
            kind: Kind::UnknownName,
            span: span.clone(),
        })?;
        if !arity.contains(&args.len()) {
            return Err(Error {
                kind: Kind::Arity,
                span,
            });
        }
        // Check known callbacks before short-circuiting or null propagation.
        let callback = match name {
            "reduce" => Some((args[2], 2)),
            "map" | "filter" | "sort_by" | "partition" | "take_while"
            | "filter_index" | "flat_map" => Some((args[1], 1)),
            _ => None,
        };
        if let Some((id, expected)) = callback
            && let Node::Lambda(_, actual, _) = self.expr.terms[id].node
            && actual != expected
        {
            return Err(Error {
                kind: Kind::Arity,
                span,
            });
        }
        if name == "fmt"
            && let Node::Literal(Value::Text(template)) = &self.expr.terms[args[0]].node
            && template.contains('@')
        {
            let literal = self.expr.terms[args[0]].span.clone();
            let template = template.clone();
            let mut rest = template.as_str();
            let explicit = args.len();
            // Escapes can change byte offsets but never insert or remove an @.
            let mut markers = self.source[literal.clone()].match_indices('@');
            let mut scanned = 0;
            while let Some((_, tail)) = rest.split_once('%') {
                rest = tail;
                let Ok(field) = value::placeholder(&mut rest) else {
                    break;
                };
                let Some(field) = field else {
                    continue;
                };
                let key = field.split(':').next().unwrap();
                let Some(name) = key.strip_prefix('@') else {
                    continue;
                };
                let numeric =
                    !name.is_empty() && name.bytes().all(|c| c.is_ascii_digit());
                if !numeric
                    && !(name.starts_with(|c: char| c.is_alphabetic() || c == '_')
                        && name.chars().all(|c| c.is_alphanumeric() || c == '_'))
                {
                    return Err(Error {
                        kind: Kind::Syntax,
                        span,
                    });
                }
                let pos = template.len() - rest.len() - field.len() - 1;
                let skipped = template[scanned..pos].matches('@').count();
                let start = literal.start + markers.nth(skipped).unwrap().0;
                scanned = pos + 1;
                let at = start..start + key.len();
                args.push(self.reference(&self.source[at.clone()], at, scope)?);
            }
            if args.len() > explicit {
                return self.push(Node::Format(args, explicit), span);
            }
        }
        self.push(Node::Call(name.into(), args), span)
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
        let body = self.read(0, depth + 1)?;
        if let Some(tree) = &mut self.tree {
            tree.params = self.scope[before..end]
                .iter()
                .map(|(name, _)| name.to_string())
                .collect();
        }
        self.scope.truncate(before);
        self.push(Node::Lambda(slot, arity, body), span)
    }

    fn read(&mut self, min: u8, depth: usize) -> Result<Id, Error> {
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
                let inner = self.read(0, depth + 1)?;
                for _ in 0..n {
                    self.expect(")")?
                }
                inner
            }
            "[" => self.call(word, span, vec![], false, depth)?,
            // Only a direct operand of unary minus can spell i64::MIN.
            // Power and postfix operations need the positive operand first.
            "-" if self.word().trim_start_matches('0') == "9223372036854775808"
                && !self
                    .tokens
                    .get(self.i + 1)
                    .is_some_and(|next| matches!(next.0, "**" | "." | ":" | "(")) =>
            {
                let end = self.span().end;
                self.i += 1;
                self.push(Node::Literal(Value::Int(i64::MIN)), span.start..end)?
            }
            "-" | "+" | "not" => {
                let x = self.read(if word == "not" { 4 } else { 8 }, depth + 1)?;
                self.push(Node::Call(word.into(), vec![x]), span)?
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
                self.push(Node::Literal(Value::Text(s)), span)?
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
            "{" => {
                let mut fields = Vec::new();
                let mut seen = std::collections::BTreeSet::new();
                if self.word() != "}" {
                    loop {
                        let key = self.field_name()?;
                        if !seen.insert(key) {
                            return Err(self.err(Kind::Duplicate));
                        }
                        self.i += 1;
                        self.expect(":")?;
                        fields.push((key.into(), self.read(0, depth + 1)?));
                        if self.word() != "," {
                            break;
                        }
                        self.i += 1;
                    }
                }
                self.expect("}")?;
                self.push(Node::Record(fields), span)?
            }
            _ if word.starts_with('@') && self.word() == "(" => {
                self.call(word, span, vec![], false, depth)?
            }
            _ if word.starts_with('@') => {
                self.reference(word, span, self.scope.len())?
            }
            _ if ident(word) => match self.word() {
                "(" => self.call(word, span, vec![], false, depth)?,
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
        let mut pipeline = false;
        let mut bound = false;
        let mut compared = false;
        loop {
            let op = self.word();
            let prec = match op {
                "|" | "as" => 1,
                "or" => 2,
                "and" => 3,
                "eq" | "ne" | "lt" | "le" | "gt" | "ge" | "==" | "!=" | "<" | ">"
                | "<=" | ">=" => 4,
                "+" | "-" => 6,
                "*" | "/" | "%" => 7,
                "**" => 9,
                "." | ":" | "(" => 10,
                _ => break,
            };
            if prec < min {
                break;
            }
            if (pipeline && prec > 1) || (prec == 4 && compared) || (op == "as" && bound)
            {
                return Err(self.err(Kind::Syntax));
            }
            pipeline = prec == 1;
            compared = prec == 4;
            let at = self.span();
            self.i += 1;
            if op == "(" {
                let mut args = vec![];
                self.arguments(&mut args, ")", depth, None)?;
                left =
                    self.finish_call("", at, args, Some(left), self.scope.len(), false)?;
            } else if op == "as" {
                bound = true;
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
            } else if op == ":" {
                let key = self.field_name()?;
                left = self.push(Node::Field(left, key.into()), self.span())?;
                self.i += 1;
            } else if matches!(op, "|" | ".") {
                let name = self.word();
                let loc = self.span();
                if !(ident(name) || op == "|" && name.starts_with('@')) {
                    return Err(self.err(Kind::Syntax));
                }
                self.i += 1;
                left = self.call(name, loc, vec![left], op == "|", depth)?;
            } else {
                let before = self.scope.len();
                let rhs =
                    self.read(if op == "**" { prec } else { prec + 1 }, depth + 1)?;
                if matches!(op, "and" | "or") {
                    self.scope.truncate(before);
                }
                left = self.push(Node::Call(op.into(), vec![left, rhs]), at)?;
            }
        }
        Ok(left)
    }
}

/// Accepted argument counts for a built-in, before host overrides.
pub fn builtin_arity(name: &str) -> Option<std::ops::RangeInclusive<usize>> {
    Some(match name {
        "md5" | "sha256" | "base64" | "unbase64" => 1..=1,
        "regex_match" | "strptime" | "strftime" => 2..=2,
        "regex_extract" => 2..=3,
        "regex_replace" => 3..=3,
        "range" => 1..=3,
        "split" | "join" | "contains" | "starts_with" | "ends_with" => 2..=2,
        "truncate" | "substr" => 2..=3,
        "replace" => 3..=3,
        "type" | "is_inf" | "is_nan" | "is_finite" | "is_null" | "is_int"
        | "is_float" | "is_numeric" | "is_bool" | "is_string" | "is_list" => 1..=1,
        "str" | "unique" | "char_len" | "wordcount" => 1..=1,
        "trim" | "lower" | "upper" | "reverse" => 1..=1,
        "fmt" | "concat" => 1..=usize::MAX,
        "zip" => 2..=usize::MAX,
        "replace_nth" => 3..=3,
        "is_empty" | "flatten" => 1..=1,
        "partition" | "take_while" | "filter_index" | "flat_map" | "nth" | "take"
        | "drop" | "grouped" => 2..=2,
        "if" | "reduce" => 3..=3,
        "slice" => 2..=3,
        "sum" | "mean" => 1..=1,
        "min" | "max" => 1..=usize::MAX,
        "int" | "float" | "ceil" | "floor" | "round" | "sin" | "cos" | "tan" | "ln"
        | "log10" | "exp" => 1..=1,
        "sort_by" | "map" | "filter" | "item" | "pow" | "default" => 2..=2,
        "abs" | "sqrt" | "count" | "len" | "sort" | "first" | "last" | "sin_deg"
        | "sin_rad" => 1..=1,
        _ => return None,
    })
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

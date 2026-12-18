use super::*;
use chumsky::prelude::*;

pub fn parse(source: &str) -> Result<Expression<'_>, Error> {
    parse_with_functions(source, &[])
}

/// Register host call signatures. Implementations are supplied at evaluation time.
pub fn parse_with_functions<'s>(
    source: &'s str,
    functions: &[(&str, usize)],
) -> Result<Expression<'s>, Error> {
    let digits = one_of('0'..='9').repeated().at_least(1);
    let decimal = digits
        .clone()
        .then(just('.').then(digits.clone()).or_not())
        .then(
            one_of("eE")
                .then(one_of("+-").or_not())
                .then(digits)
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
    let token = choice((
        decimal,
        just('@').then(name).to_slice(),
        just("q(")
            .then(none_of("()").repeated())
            .then(just(')'))
            .to_slice(),
        just("'")
            .then(none_of("'").repeated())
            .then(just("'"))
            .to_slice(),
        just("//").then(none_of("\n").repeated()).to_slice(),
        name,
        just('"')
            .then(none_of("\"").repeated())
            .then(just('"'))
            .to_slice(),
        choice((
            just("++"),
            just("**"),
            just("=="),
            just("!="),
            just("<="),
            just(">="),
            just("=>"),
        ))
        .to_slice(),
        one_of("().%+-*/<>=;,[]|{}:").to_slice(),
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
        functions,
        tokens,
        pairs,
        i: 0,
        scope: Vec::new(),
        expr: Expression {
            terms: vec![],
            steps: vec![],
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
    !matches!(s, "true" | "false" | "null" | "and" | "or" | "not" | "as")
        && s.starts_with(|c: char| c.is_alphabetic() || c == '_')
}

#[derive(Clone, Copy)]
enum Binding {
    Slot(usize),
    Lambda(Id),
}

struct Reader<'s, 'f> {
    functions: &'f [(&'f str, usize)],
    tokens: Vec<(&'s str, Range<usize>)>,
    pairs: Vec<usize>,
    i: usize,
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
    fn push(&mut self, node: Node<'s>, span: Range<usize>) -> Result<Id, Error> {
        let depth = match &node {
            Node::Call(_, args) | Node::Host(_, args) => {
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
        if depth > 96 {
            return Err(Error {
                kind: Kind::Limit,
                span,
            });
        }
        let id = self.expr.terms.len();
        self.expr.terms.push(Term {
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
        depth: usize,
    ) -> Result<Id, Error> {
        // Arguments may shadow the callee for subsequent expressions.
        let callee = self.lookup(name);
        let close = if name == "[" {
            "]"
        } else {
            self.expect("(")?;
            ")"
        };
        if self.word() != close {
            loop {
                let before = self.scope.len();
                args.push(self.read(0, depth + 1)?);
                if name == "if"
                    && !matches!(callee, Some(Binding::Lambda(_)))
                    && args.len() > 1
                {
                    self.scope.truncate(before);
                }
                if self.word() != "," {
                    break;
                }
                self.i += 1;
            }
        }
        self.expect(close)?;
        if let Some(Binding::Lambda(id)) = callee {
            if !matches!(self.expr.terms[id].node, Node::Lambda(_, n, _) if n == args.len())
            {
                return Err(Error {
                    kind: Kind::Arity,
                    span,
                });
            }
            args.insert(0, id);
            return self.push(Node::Call("apply", args), span);
        }
        let arity = match name {
            "[" => return self.push(Node::Call("list", args), span),
            "range" => args.len().clamp(1, 3),
            "split" | "join" | "contains" | "starts_with" | "ends_with" => 2,
            "truncate" => args.len().clamp(2, 3),
            "substr" | "replace" => 3,
            "type" | "is_null" | "is_int" | "is_float" | "is_numeric" | "is_bool"
            | "is_string" | "is_list" => 1,
            "unique" | "char_len" | "wordcount" => 1,
            "trim" | "lower" | "upper" | "reverse" => 1,
            "fmt" | "concat" => args.len().max(1),
            "zip" => args.len().max(2),
            "replace_nth" => 3,
            "is_empty" | "flatten" => 1,
            "partition" | "take_while" | "filter_index" | "flat_map" | "nth"
            | "take" | "drop" | "grouped" => 2,
            "if" | "reduce" => 3,
            "slice" if args.len() == 2 => 2,
            "slice" => 3,
            "sum" | "mean" => 1,
            "min" | "max" if args.len() == 1 => 1,
            "sort_by" | "map" | "filter" | "item" | "min" | "max" => 2,
            "abs" | "sqrt" | "count" | "len" | "sort" | "first" | "last" | "sin_deg"
            | "sin_rad" => 1,
            _ => {
                let Some((_, arity)) = self.functions.iter().find(|(n, _)| *n == name)
                else {
                    return Err(Error {
                        kind: Kind::UnknownName,
                        span,
                    });
                };
                if args.len() != *arity {
                    return Err(Error {
                        kind: Kind::Arity,
                        span,
                    });
                }
                return self.push(Node::Host(name, args), span);
            }
        };
        if args.len() != arity {
            return Err(Error {
                kind: Kind::Arity,
                span,
            });
        }
        self.push(Node::Call(name, args), span)
    }

    fn lookup(&self, name: &str) -> Option<Binding> {
        self.scope
            .iter()
            .rev()
            .find(|(n, _)| *n == name)
            .map(|&(_, b)| b)
    }

    fn read(&mut self, min: u8, depth: usize) -> Result<Id, Error> {
        if depth > 96 {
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
                let a = self.word();
                if !ident(a) {
                    return Err(self.err(Kind::Syntax));
                }
                self.i += 1;
                self.expect(",")?;
                let b = self.word();
                if !ident(b) {
                    return Err(self.err(Kind::Syntax));
                }
                if a == b {
                    return Err(self.err(Kind::Duplicate));
                }
                self.i += 1;
                self.expect(")")?;
                self.expect("=>")?;
                let slot = self.expr.locals;
                self.expr.locals += 2;
                let before = self.scope.len();
                self.scope
                    .extend([(a, Binding::Slot(slot)), (b, Binding::Slot(slot + 1))]);
                let body = self.read(0, depth + 1)?;
                self.scope.truncate(before);
                self.push(Node::Lambda(slot, 2, body), span)?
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
            "[" => self.call(word, span, vec![], depth)?,
            "-" if self.word().trim_start_matches('0') == "9223372036854775808" => {
                let end = self.span().end;
                self.i += 1;
                self.push(Node::Literal(Value::Int(i64::MIN)), span.start..end)?
            }
            "-" | "+" | "not" => {
                let x = self.read(if word == "not" { 4 } else { 8 }, depth + 1)?;
                self.push(Node::Call(word, vec![x]), span)?
            }
            "true" | "false" => {
                self.push(Node::Literal(Value::Bool(word == "true")), span)?
            }
            "null" => self.push(Node::Literal(Value::Null), span)?,
            _ if word.starts_with('"') || word.starts_with("'") => self.push(
                Node::Literal(Value::Text(word[1..word.len() - 1].into())),
                span,
            )?,
            _ if word.starts_with("q(") => self.push(
                Node::Literal(Value::Text(word[2..word.len() - 1].into())),
                span,
            )?,
            _ if word.as_bytes()[0].is_ascii_digit() => {
                let v = if word.contains(['.', 'e', 'E']) {
                    let x = word.parse().map_err(|_| Error {
                        kind: Kind::Syntax,
                        span: span.clone(),
                    })?;
                    value::finite(x).map_err(|kind| Error {
                        kind,
                        span: span.clone(),
                    })?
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
                        fields.push((key, self.read(0, depth + 1)?));
                        if self.word() != "," {
                            break;
                        }
                        self.i += 1;
                    }
                }
                self.expect("}")?;
                self.push(Node::Record(fields), span)?
            }
            _ if word.starts_with('@') => {
                let name = &word[1..];
                match self.lookup(name) {
                    Some(Binding::Lambda(id)) => id,
                    Some(Binding::Slot(slot)) => self.push(Node::Slot(slot), span)?,
                    None => self.push(Node::Name(name), span)?,
                }
            }
            _ if ident(word) => match self.word() {
                "(" => self.call(word, span, vec![], depth)?,
                "=>" => {
                    self.i += 1;
                    let slot = self.expr.locals;
                    self.expr.locals += 1;
                    let before = self.scope.len();
                    self.scope.push((word, Binding::Slot(slot)));
                    let body = self.read(0, depth + 1)?;
                    self.scope.truncate(before);
                    self.push(Node::Lambda(slot, 1, body), span)?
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
        let mut compared = false;
        loop {
            let op = self.word();
            let prec = match op {
                "|" | "as" => 1,
                "or" => 2,
                "and" => 3,
                "eq" | "ne" | "lt" | "le" | "gt" | "ge" | "==" | "!=" | "<" | ">"
                | "<=" | ">=" => 4,
                "++" => 5,
                "+" | "-" => 6,
                "*" | "/" | "%" => 7,
                "**" => 9,
                "." | ":" => 10,
                _ => break,
            };
            if prec < min {
                break;
            }
            if prec == 4 && compared {
                return Err(self.err(Kind::Syntax));
            }
            compared = prec == 4;
            let at = self.span();
            self.i += 1;
            if op == "as" {
                let name = self
                    .word()
                    .strip_prefix('@')
                    .ok_or_else(|| self.err(Kind::Syntax))?;
                self.i += 1;
                let binding = if matches!(self.expr.terms[left].node, Node::Lambda(..)) {
                    Binding::Lambda(left)
                } else {
                    let slot = self.expr.locals;
                    self.expr.locals += 1;
                    left = self.push(Node::Bind(slot, left), at)?;
                    Binding::Slot(slot)
                };
                self.scope.push((name, binding));
            } else if op == ":" {
                let key = self.field_name()?;
                left = self.push(Node::Field(left, key), self.span())?;
                self.i += 1;
            } else if matches!(op, "|" | ".") {
                let name = self.word();
                let loc = self.span();
                if !ident(name) {
                    return Err(self.err(Kind::Syntax));
                }
                self.i += 1;
                left = self.call(name, loc, vec![left], depth)?;
            } else {
                let before = self.scope.len();
                let rhs =
                    self.read(if op == "**" { prec } else { prec + 1 }, depth + 1)?;
                if matches!(op, "and" | "or") {
                    self.scope.truncate(before);
                }
                left = self.push(Node::Call(op, vec![left, rhs]), at)?;
            }
        }
        Ok(left)
    }
}

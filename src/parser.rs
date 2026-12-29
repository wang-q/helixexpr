use crate::{
    Error, Expression, Kind, Value,
    ast::{self, BinaryOp, Precedence, UnaryOp},
    builtin::{RegisteredSignature, Resolved, Special},
    diagnostic::{LIMIT, MAX_DEPTH},
    format,
    higher_order::Operation,
    plan::ArrayInput,
    program::{
        Application, ApplyTarget, ArgumentName, Binding, Call, Code, HostArgs, Id,
        Input, Lambda, ListParam, Node, OptionParam, Parameters, Persistent,
    },
};
use chumsky::prelude::*;
use scope::Scope;
use std::{
    collections::BTreeSet,
    ops::{Range, RangeInclusive},
};

pub mod embed;
mod scope;

/// Parse and check static calls using only built-ins. After nested calls,
/// check the enclosing call's positional count, option names and then
/// the arity of any statically known callback.
/// Use [crate::standard::source] with [crate::standard::arity] to enable the
/// standard environment including output options.
pub fn parse(source: &str) -> Result<Expression<'_>, Error> {
    parse_with_functions(source, &[])
}

/// Register fixed host signatures. Short names override built-ins. Register
/// a qualified name outside the reserved `std:`, `str:` and `date:`
/// namespaces (except `date:now`) to also pass a function as a value.
/// Enabling `probability` also reserves `dist:` and `stat:`.
///
/// ```
/// use helixexpr::{parse_with_functions, Value::Int};
/// let expr = parse_with_functions("[len([1,2]),std:len([1,2])]", &[("len", 1)]).unwrap();
/// let result = expr.bind(&[]).unwrap().eval_with(&[], &mut |_, _| Ok(Int(99)));
/// assert_eq!(result, Ok(Some(helixexpr::Value::List([Int(99), Int(2)].into()))));
/// ```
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

/// Resolve positional host functions at parse time. The range includes both
/// endpoints. Return `None` for names that should use the built-in signature
/// and implementation. To declare host options, use
/// [embed::Source::with_named_arguments] and [embed::Source::program_with_registry].
/// Each named call site is resolved once. For `if` and `default`, lookup precedes
/// argument parsing because only the built-ins introduce branch scopes.
/// The reserved `std:`, `str:` and `date:` namespaces bypass the host
/// registry, except `date:now`, which uses the host only for its fixed
/// zero-argument optionless signature. With `probability` enabled, `dist:`
/// and `stat:` bypass the registry too. Other qualified names, including
/// function references, use their full spelling without whitespace or
/// comments. A reference requires a fixed arity.
pub fn parse_with_registry(
    source: &str,
    lookup: impl Fn(&str) -> Option<RangeInclusive<usize>>,
) -> Result<Expression<'_>, Error> {
    tokenize(source, false)?.program_with_registry(lookup)
}

// Prepare a whole script with the strict expression tokenizer before adding
// host-specific named argument options.
pub(crate) fn document(source: &str) -> Result<embed::Source<'_>, Error> {
    tokenize(source, false)
}

/// Resolve calls as in [parse_with_registry] and collect the syntax of the
/// result expression in the same pass. A statements-only program has no such
/// tree. A braced result retains the statements inside the braces.
/// The tree preserves aliases, pipes and explicit arguments under the
/// registry's scope rules, including host overrides of `if` or `default`.
///
/// All statements undergo the same checks as in [parse_with_registry]. The
/// additional written depth limit applies to the result tree, including any
/// statements inside it. To inspect the full syntax tree without checking
/// calls, use [ast::parse].
pub fn parse_with_result_ast(
    source: &str,
    lookup: impl Fn(&str) -> Option<RangeInclusive<usize>>,
) -> Result<(Expression<'_>, Option<ast::Expr>), Error> {
    tokenize(source, false)?.program_with_result_ast(lookup)
}

pub(super) fn read_syntax(source: &str) -> Result<ast::Expr, Error> {
    let mut tree = ast::Builder::default();
    let tokens = tokenize(source, false)?;
    let (code, _) = Reader::new(&tokens, None, Some(&mut tree)).program()?;
    tree.finish(code.result.is_some())
}

type Enclosing<'a> = dyn Fn(&str) -> Option<usize> + 'a;
type Registry<'a> = dyn Fn(&str) -> Option<RangeInclusive<usize>> + 'a;

#[derive(Clone, Copy)]
struct Token<'s> {
    word: &'s str,
    start: usize,
}

impl Token<'_> {
    fn span(&self) -> Range<usize> {
        self.start..self.start + self.word.len()
    }
}

// Chumsky collects directly from the token iterator. Discard comments
// before they ever take up space in the vector.
struct Tokens<'s>(Vec<Token<'s>>);

impl<'s> FromIterator<Token<'s>> for Tokens<'s> {
    fn from_iter<T: IntoIterator<Item = Token<'s>>>(iter: T) -> Self {
        Self(
            iter.into_iter()
                .filter(|token| !token.word.starts_with("//"))
                .collect(),
        )
    }
}

fn tokenize(source: &str, embedded: bool) -> Result<embed::Source<'_>, Error> {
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
    let token =
        choice((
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
                just("=="),
                just("!="),
                just("<="),
                just(">="),
                just("=>"),
            ))
            .to_slice(),
            one_of("!().%+-*/<>=;,[]{}|:").to_slice(),
            // Leave host punctuation and malformed literals in the stream.
            // The reader rejects them if an operand is required here.
            just("q(").or(any().to_slice()).filter(move |_| embedded),
        ))
        .map_with(
            |word,
             e: &mut chumsky::input::MapExtra<
                '_,
                '_,
                &str,
                extra::Err<Simple<char>>,
            >| {
                let span: SimpleSpan = e.span();
                Token {
                    word,
                    start: span.start,
                }
            },
        )
        .padded();
    let Tokens(tokens) = token
        .repeated()
        .collect::<Tokens>()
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
    let mut pairs = Vec::new();
    let mut opens = Vec::new();
    for (i, token) in tokens.iter().enumerate() {
        match token.word {
            // Recognize a stray dot as a whole token so a failed fractional
            // part points to the dot, not the character after it.
            "." if !embedded => {
                return Err(Error {
                    kind: Kind::Syntax,
                    span: token.span(),
                });
            }
            "(" | "[" | "{" => {
                if pairs.is_empty() {
                    pairs.resize(tokens.len(), 0);
                }
                opens.push(i);
            }
            ")" | "]" | "}" => {
                if let Some(start) = opens.pop()
                    && matches!(
                        (tokens[start].word, token.word),
                        ("(", ")") | ("[", "]") | ("{", "}")
                    )
                {
                    pairs[start] = i;
                }
            }
            _ => {}
        }
    }
    Ok(embed::Source {
        source,
        tokens,
        pairs,
        named_arguments: |_| None,
    })
}

fn decode_text(word: &str) -> String {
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
    s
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
enum Pipe {
    Outside,
    Implicit(Id),
    Explicit {
        input: Id,
        slot: usize,
        single: bool,
    },
}

// Positional operands followed by option values, all in source order.
// The last named.len() operands correspond to the keys in named.
struct Arguments<'s> {
    ids: Vec<Id>,
    named: Vec<Token<'s>>,
    // Attribute the host's generated option list to the closing parenthesis.
    close: Range<usize>,
}

impl Arguments<'_> {
    fn positional(&self) -> usize {
        self.ids.len() - self.named.len()
    }

    fn check_arity(
        &self,
        positional: RangeInclusive<usize>,
        span: &Range<usize>,
    ) -> Result<(), Error> {
        if !positional.contains(&self.positional()) {
            return Err(Error {
                kind: Kind::Arity,
                span: span.clone(),
            });
        }
        Ok(())
    }

    // The indices identify the options without reordering any expressions.
    fn check_signature<T, C: FromIterator<T>>(
        &self,
        positional: RangeInclusive<usize>,
        span: &Range<usize>,
        lookup: impl Fn(&str) -> Option<T>,
    ) -> Result<C, Error> {
        self.check_arity(positional, span)?;
        self.named
            .iter()
            .map(|key| {
                lookup(key.word).ok_or_else(|| Error {
                    kind: Kind::UnknownName,
                    span: key.span(),
                })
            })
            .collect()
    }

    fn check_registered(
        &self,
        signature: RegisteredSignature,
        span: &Range<usize>,
    ) -> Result<(), Error> {
        let names = signature.options.unwrap_or_default();
        self.check_signature(signature.positional, span, |key| {
            names.contains(&key).then_some(())
        })
    }

    fn host_call(
        mut self,
        name: &str,
        signature: RegisteredSignature,
        span: &Range<usize>,
        code: &mut Code,
    ) -> Result<Node, Error> {
        let empty_options = signature.options.is_some() && self.named.is_empty();
        self.check_registered(signature, span)?;
        // Pack options only after the written call has passed all checks.
        if !self.named.is_empty() {
            let mut pairs = Vec::with_capacity(self.named.len());
            let values = self.ids.drain(self.positional()..);
            for (key, value) in self.named.into_iter().zip(values) {
                let text =
                    code.push(Node::Literal(Value::Text(key.word.into())), key.span())?;
                pairs.push(
                    code.push(Node::Call(Call::List, vec![text, value]), key.span())?,
                );
            }
            self.ids
                .push(code.push(Node::Call(Call::List, pairs), self.close)?);
        }
        Ok(Node::Host(
            name.into(),
            HostArgs::Call {
                ids: self.ids,
                empty_options,
            },
        ))
    }
}

enum Callee<'s> {
    Value(Id),
    List,
    // Look up the host only after reading the arguments.
    Deferred(&'s str, Option<Resolved>),
    Builtin(Option<Resolved>),
    Host(&'s str, RegisteredSignature),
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
    registry: Option<&'f Registry<'f>>,
    static_imports: bool,
    enclosing: Option<&'f Enclosing<'f>>,
    named_arguments: embed::NamedArguments,
    tokens: &'f [Token<'s>],
    pairs: &'f [usize],
    boundary: Option<embed::Boundary<'f>>,
    i: usize,
    pipe: Pipe,
    scope: Scope<'s>,
    source: &'s str,
    code: Code,
}
impl<'s, 'f> Reader<'s, 'f> {
    fn new(
        input: &'f embed::Source<'s>,
        registry: Option<&'f Registry<'f>>,
        tree: Option<&'f mut ast::Builder>,
    ) -> Self {
        Self {
            registry,
            static_imports: false,
            enclosing: None,
            named_arguments: input.named_arguments,
            tree,
            tokens: &input.tokens,
            pairs: &input.pairs,
            boundary: None,
            i: 0,
            pipe: Pipe::Outside,
            scope: Scope::default(),
            source: input.source,
            code: Code::default(),
        }
    }

    fn program(mut self) -> Result<(Code, Scope<'s>), Error> {
        (self.code.statements, self.code.result) = self.sequence("", 0)?;
        Ok((self.code, self.scope))
    }

    // Both a script and a braced program require a first expression.
    // Only a top-level semicolon can discard a result-only syntax tree.
    fn sequence(
        &mut self,
        end: &str,
        depth: usize,
    ) -> Result<(Vec<Id>, Option<Id>), Error> {
        let mut statements = Vec::new();
        loop {
            let root = self.read(Precedence::End, depth)?;
            if self.word() == end {
                return Ok((statements, Some(root)));
            }
            self.expect(";")?;
            if end.is_empty()
                && let Some(tree) = &mut self.tree
            {
                tree.end_top_level_statement();
            }
            if self.registry.is_some() || !end.is_empty() {
                statements.push(root);
            }
            if self.word() == end {
                return Ok((statements, None));
            }
        }
    }

    fn compound(&mut self, span: Range<usize>, depth: usize) -> Result<Id, Error> {
        let before = self.scope.len();
        let (mut items, result) = self.sequence("}", depth + 1)?;
        self.expect("}")?;
        self.scope.truncate(before);

        let count = items.len() + usize::from(result.is_some());
        self.compose(count, &span, |tree| tree.compound(count, result.is_some()))?;
        if self.registry.is_none() {
            return Ok(0);
        }

        // Preserve known lambdas and literal templates, but never expose
        // an inner binding as a top-level session target.
        if items.is_empty()
            && let Some(id) = result
            && !matches!(self.code[id].node, Node::Bind(..) | Node::Unpack(..))
        {
            return Ok(id);
        }
        items.extend(result);
        self.emit(
            Node::Compound {
                items,
                has_result: result.is_some(),
            },
            span,
        )
    }

    fn word(&self) -> &'s str {
        self.tokens.get(self.i).map_or("", |token| token.word)
    }
    fn span(&self) -> Range<usize> {
        let end = self.source.len();
        self.tokens.get(self.i).map_or(end..end, Token::span)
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
    fn compose(
        &mut self,
        count: usize,
        span: &Range<usize>,
        build: impl FnOnce(&mut ast::Builder) -> ast::Expr,
    ) -> Result<(), Error> {
        if let Some(tree) = &mut self.tree {
            tree.compose(count, span, build)?;
        }
        Ok(())
    }

    fn literal(&mut self, value: Value, span: Range<usize>) -> Result<Id, Error> {
        if let Some(tree) = &mut self.tree {
            tree.literal(&value);
        }
        self.emit(Node::Literal(value), span)
    }

    // In syntax-only mode the operand stack is sufficient. No executable
    // node will read the placeholder ID or retain the source.
    fn emit(&mut self, node: Node, span: Range<usize>) -> Result<Id, Error> {
        if self.registry.is_some() {
            self.code.push(node, span)
        } else {
            Ok(0)
        }
    }

    fn named_callee<'n>(&self, name: &'n str) -> Callee<'n> {
        let builtin = Resolved::lookup(name);
        if name.starts_with("std:")
            || name.starts_with("str:")
            || (cfg!(feature = "probability")
                && (name.starts_with("dist:") || name.starts_with("stat:")))
            || (name.starts_with("date:") && name != "date:now")
        {
            // Explicit library names are independent of the host registry.
            return Callee::Builtin(builtin);
        }
        if self.registry.is_none() {
            // Syntax only needs to recognize the branch scopes.
            return Callee::Builtin(builtin);
        }
        let options = (self.named_arguments)(name);
        if name == "date:now" {
            let sig = self
                .host_signature(name, options)
                .filter(|sig| sig.positional == (0..=0) && sig.options.is_none());
            return match sig {
                Some(sig) => Callee::Host(name, sig),
                None => Callee::Builtin(builtin),
            };
        }
        // Preserve the registry's lookup order. Branches and calls with
        // option declarations look up their host before reading arguments.
        if name.contains(':')
            || options.is_some()
            || matches!(
                builtin,
                Some(Resolved::Special(Special::If | Special::Default))
            )
            || builtin
                .as_ref()
                .is_some_and(|op| op.signature().options.is_some())
        {
            match self.host_signature(name, options) {
                Some(sig) => Callee::Host(name, sig),
                None => Callee::Builtin(builtin),
            }
        } else {
            Callee::Deferred(name, builtin)
        }
    }

    fn host_signature(
        &self,
        name: &str,
        options: Option<&'static [&'static str]>,
    ) -> Option<RegisteredSignature> {
        let positional = self.registry?(name)?;
        Some(RegisteredSignature {
            positional,
            options,
        })
    }

    // The colon has already been consumed.
    fn field(&mut self, base: Id) -> Result<Id, Error> {
        let key = embed::field_key(self.word()).ok_or_else(|| self.err(Kind::Syntax))?;
        let span = self.span();
        self.compose(1, &span, |tree| tree.field(key))?;
        self.i += 1;
        self.emit(Node::Field(base, key.into()), span)
    }

    fn call(
        &mut self,
        name: &'s str,
        mut span: Range<usize>,
        pipe_input: Option<Id>,
        depth: usize,
    ) -> Result<Id, Error> {
        if self.static_imports && name == "import" && self.word() != ":" {
            return Err(Error {
                kind: Kind::Syntax,
                span,
            });
        }
        // Arguments may shadow the callee for subsequent expressions.
        let scope = self.scope.len();
        let field_pipe =
            pipe_input.is_some() && name.starts_with('@') && self.word() == ":";
        let value = if name.starts_with('@') {
            let mut id = self.reference(name, span.clone(), scope, field_pipe)?;
            if field_pipe {
                // The target is incomplete until its argument list. In
                // particular, an embedded host cannot split this path.
                while self.word() == ":" {
                    self.i += 1;
                    id = self.field(id)?;
                }
                // As for a postfix application, diagnose the call at '('.
                span = self.span();
            }
            Some(id)
        } else {
            None
        };
        let qualified;
        let name = if ident(name) && self.word() == ":" {
            self.i += 1;
            let member = self.word();
            if !ident(member) {
                // An unqualified bare name cannot introduce a record key.
                // For a built-in namespace, pinpoint the missing member.
                if !matches!(name, "std" | "str" | "date") && pipe_input.is_none() {
                    return Err(Error {
                        kind: Kind::Syntax,
                        span,
                    });
                }
                return Err(self.err(Kind::Syntax));
            }
            span.end = self.span().end;
            self.i += 1;
            qualified = format!("{name}:{member}");
            if pipe_input.is_none() && self.word() != "(" {
                return self.function_ref(qualified, span);
            }
            &qualified
        } else {
            name
        };
        let (callee, close) = if name == "[" {
            (Callee::List, "]")
        } else {
            self.expect("(")?;
            let callee = if let Some(id) = value {
                Callee::Value(id)
            } else {
                self.named_callee(name)
            };
            (callee, ")")
        };
        let branches = match &callee {
            Callee::Builtin(Some(Resolved::Special(Special::If))) => Some(2),
            Callee::Builtin(Some(Resolved::Special(Special::Default))) => Some(1),
            _ => None,
        };
        // A full argument list writes the first operand explicitly, even if
        // the pipe placeholder appears only in a later branch.
        let branch_start = branches.map(|branch_count| {
            if pipe_input.is_none() {
                return 1;
            }
            let mut nesting = 0i32;
            let mut commas = 0;
            for token in &self.tokens[self.i..] {
                match token.word {
                    ")" if nesting == 0 => break,
                    "(" | "[" | "{" => nesting += 1,
                    ")" | "]" | "}" => nesting -= 1,
                    "," if nesting == 0 => commas += 1,
                    _ => {}
                }
            }
            1 + usize::from(commas == branch_count)
        });
        let mut args = self.arguments(pipe_input, close, depth, branch_start)?;
        let count = args.ids.len();
        let pipe = pipe_input.map(|_| self.pipe);
        let explicit = pipe.map(|p| matches!(p, Pipe::Explicit { .. }));
        if field_pipe && let Some(has_placeholder) = explicit {
            // Count already includes the left operand, but not the field tree.
            self.compose(count + 1, &span, |tree| {
                tree.pipe_apply(count - 1, has_placeholder)
            })?;
        } else {
            self.compose(count, &span, |tree| tree.call(name, count, explicit))?;
        }
        if self.registry.is_none() {
            return Ok(0);
        }
        if let Some(Pipe::Explicit { slot, single, .. }) = pipe {
            let left = args.ids.remove(0);
            let binding = self.emit(Node::Bind(slot, left), span.clone())?;
            let mut node = self.call_node(callee, &span, args, scope, false)?;
            let mut array_first = false;
            if single && let Node::ArrayCall(operation, input, args) = &mut node {
                // A sole placeholder in the array position won't read the
                // complete result in a later argument or callback.
                if matches!(self.code[args[0]].node, Node::Slot(i) if i == slot) {
                    if matches!(
                        self.code.array_input(left, *operation),
                        ArrayInput::PrefixPipeline
                    ) {
                        *input = ArrayInput::PrefixPipeline;
                        args[0] = left;
                        return self.emit(node, span);
                    }
                    array_first = operation.produces_items();
                }
            } else if single
                && let Node::Apply(app) = &mut node
                && let Some((operation, _)) = self.code.alias_operation(app)
                && let Some(first) = app.args.get_mut(1)
                && matches!(self.code[*first].node, Node::Slot(i) if i == slot)
            {
                if operation.takes_prefix()
                    && matches!(
                        self.code.array_input(left, operation),
                        ArrayInput::PrefixPipeline
                    )
                {
                    *first = left;
                    return self.emit(node, span);
                }
                array_first = operation.produces_items();
            }
            let call = self.emit(node, span.clone())?;
            return self.emit(
                Node::Call(Call::Pipe { array_first }, vec![binding, call]),
                span,
            );
        }
        let node = self.call_node(callee, &span, args, scope, pipe_input.is_some())?;
        self.emit(node, span)
    }

    fn arguments(
        &mut self,
        receiver: Option<Id>,
        close: &str,
        depth: usize,
        branches: Option<usize>,
    ) -> Result<Arguments<'s>, Error> {
        let mut ids = Vec::new();
        if let Some(left) = receiver {
            ids.push(left);
        }
        let mut named = Vec::new();
        let mut seen = BTreeSet::new();
        if self.word() != close {
            loop {
                let before = self.scope.len();
                let word = self.word();
                if close == ")" && self.option_name() {
                    if word == "_" {
                        return Err(self.err(Kind::Syntax));
                    }
                    if !seen.insert(word) {
                        return Err(self.err(Kind::Duplicate));
                    }
                    named.push(self.tokens[self.i]);
                    let span = self.span();
                    self.i += 2;
                    ids.push(self.read(Precedence::End, depth + 1)?);
                    self.compose(1, &span, |tree| tree.named_argument(word))?;
                } else {
                    if !named.is_empty() {
                        return Err(self.err(Kind::Syntax));
                    }
                    ids.push(self.read(Precedence::End, depth + 1)?);
                }
                if branches.is_some_and(|n| ids.len() > n) {
                    self.scope.truncate(before);
                }
                if self.word() != "," {
                    break;
                }
                self.i += 1;
            }
        }
        let end = self.span();
        self.expect(close)?;
        Ok(Arguments {
            ids,
            named,
            close: end,
        })
    }

    fn option_name(&self) -> bool {
        self.tokens.get(self.i + 1).is_some_and(|t| t.word == "=") && ident(self.word())
    }

    fn function_arity(&self, id: Id) -> Option<usize> {
        match self.code[id].node {
            Node::Lambda(lambda) => Some(lambda.arity),
            Node::Input(i) => match &self.code.inputs[i].1 {
                Input::Name(name) if !name.starts_with("__") => self.enclosing?(name),
                _ => None,
            },
            _ => None,
        }
    }

    // A placeholder used directly as a callback has the arity of its pipe
    // input. Keep the slot for execution and for all literal checks.
    fn callback_source(&self, id: Id) -> Id {
        if let Pipe::Explicit { input, slot, .. } = self.pipe
            && self.registry.is_some()
            && matches!(self.code[id].node, Node::Slot(i) if i == slot)
        {
            return input;
        }
        id
    }

    fn check_callback(
        &self,
        operation: Operation,
        args: &[Id],
        span: &Range<usize>,
    ) -> Result<(), Error> {
        let signature = operation.signature();
        let source = self.callback_source(args[signature.callback_index]);
        if let Some(arity) = self.function_arity(source)
            && arity != signature.callback_arity
        {
            return Err(Error {
                kind: Kind::Arity,
                span: span.clone(),
            });
        }
        Ok(())
    }

    fn check_placeholder_signature(
        &self,
        id: Id,
        args: &Arguments<'s>,
        span: &Range<usize>,
    ) -> Result<(), Error> {
        let Pipe::Explicit { input, slot, .. } = self.pipe else {
            return Ok(());
        };
        if !matches!(self.code[id].node, Node::Slot(i) if i == slot) {
            return Ok(());
        }
        if let Node::Lambda(lambda) = self.code[input].node {
            let params = &self.code.parameters[lambda.index];
            let _: Vec<usize> =
                args.check_signature(lambda.arity..=lambda.arity, span, |name| {
                    params.option_index(name)
                })?;
            if let Some(Node::ArrayCall(operation, ..)) =
                self.code.builtin_reference(input)
            {
                self.check_callback(*operation, &args.ids, span)?;
            }
        } else if let Some(arity) = self.function_arity(input) {
            args.check_arity(arity..=arity, span)?;
        }
        Ok(())
    }

    fn apply_node(
        &self,
        id: Id,
        span: &Range<usize>,
        mut args: Arguments<'s>,
        implicit_pipe: bool,
    ) -> Result<Node, Error> {
        self.check_placeholder_signature(id, &args, span)?;
        let target = if let Node::Lambda(lambda) = self.code[id].node {
            let params = &self.code.parameters[lambda.index];
            let indices =
                args.check_signature(lambda.arity..=lambda.arity, span, |name| {
                    params.option_index(name)
                })?;
            if let Some(Node::ArrayCall(operation, ..)) = self.code.builtin_reference(id)
            {
                self.check_callback(*operation, &args.ids, span)?;
            }
            ApplyTarget::Local(indices)
        } else {
            if let Some(arity) = self.function_arity(id) {
                args.check_arity(arity..=arity, span)?;
            }
            let names = args
                .named
                .into_iter()
                .map(|key| ArgumentName {
                    name: key.word.into(),
                    span: key.span(),
                })
                .collect();
            ApplyTarget::Dynamic {
                names,
                implicit_pipe,
            }
        };
        args.ids.insert(0, id);
        Ok(Node::Apply(Application {
            args: args.ids,
            target,
        }))
    }

    fn call_node(
        &mut self,
        callee: Callee<'_>,
        span: &Range<usize>,
        arguments: Arguments<'s>,
        scope: usize,
        implicit_pipe: bool,
    ) -> Result<Node, Error> {
        let call = match callee {
            Callee::Value(id) => {
                return self.apply_node(id, span, arguments, implicit_pipe);
            }
            Callee::List => return Ok(Node::Call(Call::List, arguments.ids)),
            Callee::Host(name, sig) => {
                return arguments.host_call(name, sig, span, &mut self.code);
            }
            Callee::Deferred(name, builtin) => {
                if let Some(sig) = self.host_signature(name, None) {
                    return arguments.host_call(name, sig, span, &mut self.code);
                }
                builtin
            }
            Callee::Builtin(builtin) => builtin,
        }
        .ok_or_else(|| Error {
            kind: Kind::UnknownName,
            span: span.clone(),
        })?;
        let signature = call.signature();
        let keys = signature.options.unwrap_or_default();
        let indices = arguments.check_signature(signature.positional, span, |key| {
            keys.iter().position(|&name| name == key)
        })?;
        self.builtin_node(call, arguments.ids, span, scope, indices)
    }

    fn builtin_node(
        &mut self,
        call: Resolved,
        args: Vec<Id>,
        span: &Range<usize>,
        scope: usize,
        indices: Box<[usize]>,
    ) -> Result<Node, Error> {
        let node = match call {
            Resolved::Ordinary(op) => self.code.builtin(op, args, indices),
            Resolved::Regex(op) => self.code.regex(op, args),
            Resolved::Special(Special::If) => Node::Call(Call::If, args),
            Resolved::Special(Special::Default) => Node::Call(Call::Default, args),
            Resolved::Special(Special::Fmt) => self.format_call(args, span, scope)?,
            Resolved::Array(operation) => {
                self.check_callback(operation, &args, span)?;
                Node::ArrayCall(
                    operation,
                    self.code.array_input(args[0], operation),
                    args,
                )
            }
        };
        Ok(node)
    }

    // Lower a fixed, eager reference to a function with a forwarding call.
    // The body uses the already resolved operation, never another name lookup.
    fn function_ref(&mut self, name: String, span: Range<usize>) -> Result<Id, Error> {
        if let Some(tree) = &mut self.tree {
            tree.leaf(ast::Expr::FunctionRef(name.clone()));
        }
        if self.registry.is_none() {
            return Ok(0);
        }
        let error = |kind| Error {
            kind,
            span: span.clone(),
        };
        let (builtin, signature) = match self.named_callee(&name) {
            Callee::Builtin(None) => return Err(error(Kind::UnknownName)),
            Callee::Builtin(Some(Resolved::Special(_))) => {
                return Err(error(Kind::Type));
            }
            Callee::Builtin(Some(op)) => (Some(op), op.signature()),
            Callee::Host(_, sig) => (None, sig),
            _ => unreachable!("a qualified name is resolved immediately"),
        };
        let arity = *signature.positional.start();
        if arity != *signature.positional.end() {
            return Err(error(Kind::Type));
        }
        // A host supplies its own arity, possibly usize::MAX. Bound the
        // total slot count without expanding a host signature into terms.
        let slot = self.code.locals;
        let extra = usize::from(builtin.is_none() && signature.options.is_some());
        let end = slot
            .checked_add(arity)
            .and_then(|n| n.checked_add(extra))
            .filter(|&n| n <= LIMIT)
            .ok_or_else(|| error(Kind::Limit))?;
        self.code.locals = end;
        let (node, params) = if let Some(op) = builtin {
            let mut args = Vec::with_capacity(end - slot);
            for index in slot..end {
                args.push(self.emit(Node::Slot(index), span.clone())?);
            }
            let node =
                self.builtin_node(op, args, &span, self.scope.len(), Box::default())?;
            (
                node,
                Parameters::Builtin(signature.options.unwrap_or_default()),
            )
        } else {
            (
                Node::Host(name, HostArgs::Slots(slot..end)),
                Parameters::Host(signature.options),
            )
        };
        let body = self.emit(node, span.clone())?;
        let index = self.code.parameters.len();
        self.code.parameters.push(params);
        self.emit(
            Node::Lambda(Lambda {
                slot,
                arity,
                body,
                index,
            }),
            span,
        )
    }

    fn format_call(
        &mut self,
        mut args: Vec<Id>,
        span: &Range<usize>,
        scope: usize,
    ) -> Result<Node, Error> {
        let explicit = args.len();
        if let Node::Literal(Value::Text(template)) = &self.code[args[0]].node
            && template.contains('@')
        {
            let literal = self.code[args[0]].span.clone();
            let template = template.clone();
            // Escapes can change byte offsets but never insert or remove an @.
            let mut markers = self.source[literal.clone()].match_indices('@');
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
                args.push(self.reference(&self.source[at.clone()], at, scope, false)?);
            }
        }
        let cache = matches!(self.code[args[0]].node, Node::Literal(Value::Text(_)))
            .then(Default::default);
        Ok(Node::Format {
            args,
            explicit,
            cache,
        })
    }

    fn input(
        &mut self,
        input: Input,
        span: Range<usize>,
        written: bool,
    ) -> Result<Id, Error> {
        if written && let Some(tree) = &mut self.tree {
            tree.leaf(match &input {
                Input::Column(i) => ast::Expr::col_idx(*i),
                Input::Name(name) if name.starts_with("__") => {
                    ast::Expr::GlobalVar(name.clone())
                }
                Input::Name(name) | Input::QuotedColumn(name) => {
                    ast::Expr::col_name(name)
                }
            });
        }
        if self.registry.is_none() {
            return Ok(0);
        }
        self.code.input(input, span)
    }

    fn reference(
        &mut self,
        word: &'s str,
        span: Range<usize>,
        scope: usize,
        written: bool,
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
            return self.input(Input::Column(index), span, written);
        }
        let name = if word[1..].starts_with(['\'', '"']) {
            &word[2..word.len() - 1]
        } else {
            &word[1..]
        };
        // Quoted stream-like names refer to physical columns, even after a binding.
        if name.starts_with("__") && !word.starts_with("@__") {
            return self.input(Input::QuotedColumn(name.into()), span, written);
        }
        let Some(binding) = self.scope.lookup(name, scope) else {
            return self.input(Input::Name(name.into()), span, written);
        };
        if written && let Some(tree) = &mut self.tree {
            tree.leaf(match binding {
                Binding::Parameter(_) => ast::Expr::LambdaParam(name.into()),
                _ => ast::Expr::Variable(name.into()),
            });
        }
        match binding {
            Binding::Lambda(id, _) => Ok(id),
            Binding::Parameter(slot) | Binding::Slot(slot) => {
                self.emit(Node::Slot(slot), span)
            }
        }
    }

    // Brackets in a pattern contain a nonempty list of names, never expressions.
    // The caller supplies the spelling and scope rules for each name.
    fn list_pattern(
        &mut self,
        mut read_name: impl FnMut(&mut Self) -> Result<(), Error>,
    ) -> Result<Range<usize>, Error> {
        let start = self.span().start;
        self.expect("[")?;
        loop {
            read_name(self)?;
            if self.word() != "," {
                break;
            }
            self.i += 1;
        }
        let end = self.span().end;
        self.expect("]")?;
        Ok(start..end)
    }

    fn parameter(&mut self, seen: Option<&mut BTreeSet<&'s str>>) -> Result<(), Error> {
        let name = self.word();
        if !ident(name) {
            return Err(self.err(Kind::Syntax));
        }
        if let Some(seen) = seen
            && !seen.insert(name)
        {
            return Err(self.err(Kind::Duplicate));
        }
        self.scope
            .push((name, Binding::Parameter(self.code.local())));
        self.i += 1;
        Ok(())
    }

    fn lambda(&mut self, depth: usize) -> Result<Id, Error> {
        let span = self.span();
        let slot = self.code.locals;
        let before = self.scope.len();
        let mut lists = Vec::new();
        let mut options = Vec::new();
        let mut arity = 0;
        let paren = self.word() == "(";
        if paren {
            self.i += 1;
        }
        if !paren || self.word() != ")" {
            let mut seen = BTreeSet::new();
            loop {
                if paren && self.option_name() {
                    let name = self.word();
                    if name == "_" {
                        return Err(self.err(Kind::Syntax));
                    }
                    if !seen.insert(name) {
                        return Err(self.err(Kind::Duplicate));
                    }
                    self.i += 2;
                    // The declaration starts after its own default. Bindings made
                    // inside a default never enter the next one or the body.
                    let saved = self.scope.len();
                    let default = self.read(Precedence::End, depth + 1)?;
                    self.scope.truncate(saved);
                    let slot = self.code.local();
                    self.scope.push((name, Binding::Parameter(slot)));
                    options.push(OptionParam {
                        name: name.into(),
                        slot,
                        default,
                    });
                } else {
                    if !options.is_empty() {
                        return Err(self.err(Kind::Syntax));
                    }
                    if self.word() == "[" {
                        let first = self.code.locals;
                        let span =
                            self.list_pattern(|r| r.parameter(Some(&mut seen)))?;
                        lists.push(ListParam {
                            argument: arity,
                            width: self.code.locals - first,
                            span,
                        });
                    } else {
                        // A bare name is necessarily the only parameter.
                        self.parameter(paren.then_some(&mut seen))?;
                    }
                    arity += 1;
                }
                if !paren || self.word() != "," {
                    break;
                }
                self.i += 1;
            }
        }
        if paren {
            self.expect(")")?;
        }
        self.expect("=>")?;
        let end = self.scope.len() - options.len();
        let body = self.read(Precedence::End, depth + 1)?;
        if let Some(tree) = &mut self.tree {
            tree.compose(1 + options.len(), &span, |tree| {
                let mut names = self.scope.names(before, end).map(str::to_owned);
                let params = ListParam::by_argument(&lists, arity)
                    .map(|list| {
                        if let Some(list) = list {
                            ast::Pattern::List(names.by_ref().take(list.width).collect())
                        } else {
                            ast::Pattern::Name(names.next().expect("parameter"))
                        }
                    })
                    .collect();
                tree.lambda(params, options.iter().map(|o| o.name.clone()))
            })?;
        }
        self.scope.truncate(before);
        let index = self.code.parameters.len();
        if self.registry.is_some() {
            self.code.parameters.push(Parameters::new(lists, options));
        }
        self.emit(
            Node::Lambda(Lambda {
                slot,
                arity,
                body,
                index,
            }),
            span,
        )
    }

    fn primary(&mut self, depth: usize) -> Result<Id, Error> {
        let word = self.word();
        let span = self.span();
        // Only the tolerant document lexer leaves an incomplete raw opener.
        // Recover the lexer diagnostic at the offending delimiter or EOF.
        if word == "q(" {
            if let Err(error) = tokenize(&self.source[span.start..], false) {
                return Err(Error {
                    kind: error.kind,
                    span: span.start + error.span.start..span.start + error.span.end,
                });
            }
            return Err(self.err(Kind::Syntax));
        }
        if matches!(word, "" | "@" | "'" | "\"") {
            return Err(self.err(Kind::Syntax));
        }
        // Check the arrow after the matching delimiter, before interpreting
        // any names inside the brackets as expressions.
        let followed_by_arrow =
            |i: usize| self.tokens.get(i + 1).is_some_and(|t| t.word == "=>");
        let lambda = match word {
            "(" | "[" => {
                self.pairs[self.i] != 0 && followed_by_arrow(self.pairs[self.i])
            }
            "_" if !matches!(self.pipe, Pipe::Outside) => false,
            _ => followed_by_arrow(self.i) && ident(word),
        };
        if lambda {
            return self.lambda(depth);
        }
        self.i += 1;
        Ok(match word {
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
            "{" => self.compound(span, depth)?,
            "[" => self.call(word, span, None, depth)?,
            // Only a direct operand of unary minus can spell i64::MIN.
            // Postfix operations need the positive operand first.
            "-" if self.word().trim_start_matches('0') == "9223372036854775808"
                && !self
                    .tokens
                    .get(self.i + 1)
                    .and_then(|next| Operator::from_symbol(next.word))
                    .is_some_and(|op| op.precedence() >= UnaryOp::Neg.operand_min()) =>
            {
                let end = self.span().end;
                self.i += 1;
                self.literal(Value::Int(i64::MIN), span.start..end)?
            }
            "-" | "+" | "not" => {
                let op = UnaryOp::from_symbol(word);
                let x = self.read(op.operand_min(), depth + 1)?;
                self.compose(1, &span, |tree| tree.unary(op))?;
                self.emit(Node::Call(Call::Unary(op), vec![x]), span)?
            }
            "Inf" => self.literal(Value::Float(f64::INFINITY), span)?,
            "NaN" => self.literal(Value::Float(f64::NAN), span)?,
            "true" | "false" => self.literal(Value::Bool(word == "true"), span)?,
            "null" => self.literal(Value::Null, span)?,
            _ if word.starts_with(['"', '\'']) || word.starts_with("q(") => {
                self.literal(Value::Text(decode_text(word).into()), span)?
            }
            "_" if !matches!(self.pipe, Pipe::Outside) => {
                let (input, slot, single) = match self.pipe {
                    Pipe::Explicit { input, slot, .. } => (input, slot, false),
                    Pipe::Implicit(input) => (input, self.code.local(), true),
                    Pipe::Outside => unreachable!(),
                };
                self.pipe = Pipe::Explicit {
                    input,
                    slot,
                    single,
                };
                if let Some(tree) = &mut self.tree {
                    tree.leaf(ast::Expr::Underscore);
                }
                self.emit(Node::Slot(slot), span)?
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
                self.literal(v, span)?
            }
            _ if word.starts_with('@') && self.word() == "(" && !self.at_boundary() => {
                self.call(word, span, None, depth)?
            }
            _ if word.starts_with('@') => {
                self.reference(word, span, self.scope.len(), true)?
            }
            _ if ident(word) && matches!(self.word(), "(" | ":") => {
                self.call(word, span, None, depth)?
            }
            _ => {
                return Err(Error {
                    kind: Kind::Syntax,
                    span,
                });
            }
        })
    }

    fn read(&mut self, min: Precedence, depth: usize) -> Result<Id, Error> {
        if depth > MAX_DEPTH {
            return Err(self.err(Kind::Limit));
        }
        let mut left = self.primary(depth)?;
        let mut previous = Precedence::End;
        let mut bound = false;
        while let Some(op) = Operator::from_symbol(self.word()) {
            let level = op.precedence();
            if level < min || self.at_boundary() {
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
                    self.compose(2, &at, |tree| tree.binary(binary))?;
                    self.emit(Node::Call(Call::Binary(binary), vec![left, rhs]), at)?
                }
                Operator::Apply => {
                    let args = self.arguments(None, ")", depth, None)?;
                    self.compose(1 + args.ids.len(), &at, |tree| {
                        tree.apply(args.ids.len())
                    })?;
                    if self.registry.is_some() {
                        let node = self.apply_node(left, &at, args, false)?;
                        self.emit(node, at)?
                    } else {
                        0
                    }
                }
                Operator::Field => self.field(left)?,
                Operator::Pipe => {
                    let name = self.word();
                    let loc = self.span();
                    if !(ident(name) || (name.len() > 1 && name.starts_with('@'))) {
                        return Err(self.err(Kind::Syntax));
                    }
                    self.i += 1;
                    let outer = self.pipe;
                    self.pipe = Pipe::Implicit(self.callback_source(left));
                    let result = self.call(name, loc, Some(left), depth)?;
                    self.pipe = outer;
                    result
                }
                Operator::Bind => {
                    bound = true;
                    self.bind(left, at)?
                }
            };
        }
        Ok(left)
    }

    fn binding_name(&mut self) -> Result<&'s str, Error> {
        let name = self
            .word()
            .strip_prefix('@')
            .filter(|s| s.starts_with(|c: char| c.is_alphabetic() || c == '_'))
            .ok_or_else(|| self.err(Kind::Syntax))?;
        self.i += 1;
        Ok(name)
    }

    fn bind_slot(&mut self, root: Id, name: &'s str, span: Range<usize>) {
        let slot = self.code.local();
        if self.registry.is_some() && name.starts_with("__") {
            self.code.persistent.push(Persistent { root, slot, span });
        }
        self.scope.push((name, Binding::Slot(slot)));
    }

    fn binding_list(
        &mut self,
        targets: &mut Vec<(&'s str, Range<usize>)>,
    ) -> Result<Range<usize>, Error> {
        let mut seen = BTreeSet::new();
        self.list_pattern(|r| {
            let span = r.span();
            let name = r.binding_name()?;
            if !seen.insert(name) {
                return Err(Error {
                    kind: Kind::Duplicate,
                    span,
                });
            }
            targets.push((name, span));
            Ok(())
        })
    }

    fn bind(&mut self, left: Id, at: Range<usize>) -> Result<Id, Error> {
        if self.word() == "[" {
            let mut targets = Vec::new();
            let span = self.binding_list(&mut targets)?;
            self.compose(1, &span, |tree| {
                tree.bind(ast::Pattern::List(
                    targets.iter().map(|(n, _)| n.to_string()).collect(),
                ))
            })?;
            let first = self.code.locals;
            let id =
                self.emit(Node::Unpack(first..first + targets.len(), left), span)?;
            for (name, span) in targets {
                self.bind_slot(id, name, span);
            }
            return Ok(id);
        }
        let span = self.span();
        let name = self.binding_name()?;
        self.compose(1, &at, |tree| tree.bind(ast::Pattern::Name(name.into())))?;
        if self.registry.is_some()
            && !name.starts_with("__")
            && let Some(arity) = self.function_arity(left)
        {
            self.scope.push((name, Binding::Lambda(left, arity)));
            Ok(left)
        } else {
            let id = self.emit(Node::Bind(self.code.locals, left), at)?;
            self.bind_slot(id, name, span);
            Ok(id)
        }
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

//! Display the written expression before calls and bindings are lowered.
use super::{ColumnRef, Expr, Pattern, PipeRight, Precedence, UnaryOp, Value};
use Precedence::{End, Pipeline, Postfix};
use std::fmt::Write;

impl Expr {
    /// Display the last expression with the parentheses required by its grouping.
    /// A terminated statement keeps its semicolon. Literals retain their type
    /// and value, but their spelling may change. All statements inside braces
    /// are retained. Earlier top-level statements and comments are omitted.
    /// Use [Self::header_name] to derive a single TSV column label.
    pub fn format(&self) -> String {
        Printer::default().print(self)
    }

    pub(super) fn format_header(&self) -> String {
        Printer {
            header: true,
            ..Printer::default()
        }
        .print(self)
    }

    // The reader starts this operand at 'min'. Without a group, would the
    // next operator outside this subtree become part of it? Pass 'next' down
    // the right edge too: in 1 + (not 2) == 3, 'not' would absorb the '=='.
    fn needs_group(&self, min: Precedence, next: Precedence) -> bool {
        match self {
            Self::Binary { op, .. } => {
                let (level, right_min) = op.binding_power();
                level < min || next >= right_min || level.requires_group_before(next)
            }
            Self::Unary { op, .. } => next >= op.operand_min(),
            // The parser folds the sign of the minimum integer into the literal.
            Self::Int(n) if *n < 0 => next >= UnaryOp::Neg.operand_min(),
            Self::Float(n) if n.is_sign_negative() => next >= UnaryOp::Neg.operand_min(),
            Self::Lambda { .. } => next != End,
            Self::Pipe { .. } | Self::Bind { .. } => {
                min > Pipeline || Pipeline.requires_group_before(next)
            }
            _ => false,
        }
    }
}

#[derive(Default)]
struct Printer {
    text: String,
    in_pipe: bool,
    header: bool,
}

impl Printer {
    fn print(mut self, expr: &Expr) -> String {
        self.expr(expr, End, End);
        self.text
    }

    fn group(&mut self, expr: &Expr) {
        self.text.push('(');
        self.expr(expr, End, End);
        self.text.push(')');
    }

    fn expr(&mut self, expr: &Expr, min: Precedence, next: Precedence) {
        if expr.needs_group(min, next) {
            self.group(expr);
            return;
        }
        match expr {
            Expr::ColumnRef(ColumnRef::Index(idx)) => {
                write!(self.text, "@{idx}").unwrap()
            }
            Expr::ColumnRef(ColumnRef::WholeRow) => self.text.push_str("@0"),
            Expr::ColumnRef(ColumnRef::Name(name)) => {
                self.text.push('@');
                if !name.starts_with("__")
                    && name.starts_with(|c: char| c.is_alphabetic() || c == '_')
                    && name.chars().all(|c| c.is_alphanumeric() || c == '_')
                {
                    self.text.push_str(name);
                } else {
                    self.quoted_name(name);
                }
            }
            Expr::Variable(name) | Expr::GlobalVar(name) | Expr::LambdaParam(name) => {
                self.text.push('@');
                self.text.push_str(name);
            }
            Expr::Underscore => self.text.push('_'),
            Expr::Int(n) => write!(self.text, "{n}").unwrap(),
            // Keep a decimal point or exponent on integral floats. Infinities
            // use the language's capitalized spelling, as in structured values.
            Expr::Float(n) if n.is_finite() => write!(self.text, "{n:?}").unwrap(),
            Expr::Float(n) => write!(self.text, "{}", Value::Float(*n)).unwrap(),
            Expr::String(s) => self.string(s),
            Expr::Bool(b) => write!(self.text, "{b}").unwrap(),
            Expr::Null => self.text.push_str("null"),
            Expr::FunctionRef(name) => self.name(name),
            Expr::List(items) => self.delimited('[', items, ']'),
            Expr::Field(base, key) => {
                self.expr(base, End, Postfix);
                self.text.push(':');
                if crate::parser::ident(key)
                    && key.chars().all(|c| c.is_alphanumeric() || c == '_')
                    && key != "q"
                {
                    self.text.push_str(key);
                } else {
                    self.quoted_name(key);
                }
            }
            Expr::Unary { op, expr } => {
                let symbol = op.symbol();
                self.text.push_str(symbol);
                let start = self.text.len();
                self.expr(expr, op.operand_min(), next);
                if *op == UnaryOp::Not || self.text[start..].starts_with(symbol) {
                    self.text.insert(start, ' ');
                }
            }
            Expr::Binary { op, left, right } => {
                let (level, right_min) = op.binding_power();
                self.expr(left, End, level);
                write!(self.text, " {} ", op.symbol()).unwrap();
                self.expr(right, right_min, next);
            }
            Expr::Apply { callee, args } => {
                // Preserve suffix applications such as (@f)(x) and (std:abs)(x).
                match callee.as_ref() {
                    Expr::ColumnRef(_)
                    | Expr::FunctionRef(_)
                    | Expr::Variable(_)
                    | Expr::GlobalVar(_)
                    | Expr::LambdaParam(_) => self.group(callee),
                    _ => self.expr(callee, End, Postfix),
                }
                self.delimited('(', args, ')');
            }
            Expr::NamedArgument { name, value } => {
                self.name(name);
                self.text.push('=');
                self.expr(value, End, End);
            }
            Expr::Call { name, args } => self.call(name, args),
            Expr::Pipe { left, right } => {
                self.expr(left, End, Pipeline);
                self.text.push_str(" | ");
                let outer = std::mem::replace(&mut self.in_pipe, true);
                match right.as_ref() {
                    PipeRight::Call { name, args }
                    | PipeRight::CallWithPlaceholder { name, args } => {
                        self.call(name, args)
                    }
                    PipeRight::Apply { callee, args, .. } => {
                        self.expr(callee, End, Postfix);
                        self.delimited('(', args, ')');
                    }
                }
                self.in_pipe = outer;
            }
            Expr::Bind { expr, target } => {
                // Only one 'as' is allowed in an ungrouped pipeline.
                let mut head = expr.as_ref();
                while let Expr::Pipe { left, .. } = head {
                    head = left;
                }
                if matches!(head, Expr::Bind { .. }) {
                    self.group(expr);
                } else {
                    self.expr(expr, End, Pipeline);
                }
                self.text.push_str(" as ");
                self.pattern(target, "@");
            }
            Expr::Lambda {
                params,
                options,
                body,
            } => {
                // In pipe arguments, a bare underscore denotes the input.
                if options.is_empty()
                    && let [param] = params.as_slice()
                    && !(self.in_pipe && matches!(param, Pattern::Name(s) if s == "_"))
                {
                    self.pattern(param, "");
                } else {
                    self.text.push('(');
                    for (i, param) in params.iter().enumerate() {
                        if i > 0 {
                            self.text.push_str(", ");
                        }
                        self.pattern(param, "");
                    }
                    for (i, (name, default)) in options.iter().enumerate() {
                        if !params.is_empty() || i > 0 {
                            self.text.push_str(", ");
                        }
                        self.name(name);
                        self.text.push('=');
                        self.expr(default, End, End);
                    }
                    self.text.push(')');
                }
                self.text.push_str(" => ");
                self.expr(body, End, End);
            }
            Expr::Compound(body) => {
                self.text.push_str("{ ");
                for statement in body.statements() {
                    self.expr(statement, End, End);
                    self.text.push_str("; ");
                }
                if let Some(result) = body.result_expr() {
                    self.expr(result, End, End);
                    self.text.push(' ');
                }
                self.text.push('}');
            }
            Expr::Block(items) | Expr::Statements(items) => {
                if let Some(last) = items.last() {
                    self.expr(last, End, End);
                    if matches!(expr, Expr::Statements(_)) {
                        self.text.push(';');
                    }
                }
            }
        }
    }

    fn pattern(&mut self, pattern: &Pattern, prefix: &str) {
        let list = matches!(pattern, Pattern::List(_));
        if list {
            self.text.push('[');
        }
        for (i, name) in pattern.names().iter().enumerate() {
            if i > 0 {
                self.text.push_str(", ");
            }
            self.text.push_str(prefix);
            self.text.push_str(name);
        }
        if list {
            self.text.push(']');
        }
    }

    fn string(&mut self, s: &str) {
        // The lexer finds the closing quote before it decodes escapes.
        // Only q(...) can contain both quotes, and it has its own escapes.
        let (open, close) = if !s.contains('"') {
            ("\"", '"')
        } else if !s.contains('\'') {
            ("'", '\'')
        } else {
            ("q(", ')')
        };
        let raw = close == ')';
        self.text.push_str(open);
        for ch in s.chars() {
            match ch {
                '\\' => self.text.push_str("\\\\"),
                '(' | ')' if raw => {
                    self.text.push('\\');
                    self.text.push(ch);
                }
                '\n' if !raw => self.text.push_str("\\n"),
                '\r' if !raw => self.text.push_str("\\r"),
                '\t' if !raw => self.text.push_str("\\t"),
                _ => self.text.push(ch),
            }
        }
        self.text.push(close);
    }

    fn quoted_name(&mut self, name: &str) {
        let quote = if name.contains('"') { '\'' } else { '"' };
        self.text.push(quote);
        self.name(name);
        self.text.push(quote);
    }

    fn name(&mut self, name: &str) {
        // The parser reads quoted names literally. Only labels need to
        // distinguish a raw backslash from the escapes for control characters.
        if self.header && name.contains('\\') {
            self.text.push_str(&name.replace('\\', "\\\\"));
        } else {
            self.text.push_str(name);
        }
    }

    fn call(&mut self, name: &str, args: &[Expr]) {
        self.name(name);
        if name == "q" || name.ends_with(":q") {
            // A contiguous q( starts a text literal.
            self.text.push(' ');
        }
        self.delimited('(', args, ')');
    }

    fn delimited(&mut self, open: char, items: &[Expr], close: char) {
        self.text.push(open);
        for (i, item) in items.iter().enumerate() {
            if i > 0 {
                self.text.push_str(", ");
            }
            self.expr(item, End, End);
        }
        self.text.push(close);
    }
}

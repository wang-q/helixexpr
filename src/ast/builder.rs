use super::{BinaryOp, Expr, Pattern, PipeRight, UnaryOp};
use crate::{Error, Kind, Value, diagnostic::MAX_DEPTH};
use std::ops::Range;

// Grammar events arrive in postorder. Keep the written operands separate
// from executable term IDs: lowering can insert hidden arguments, reuse a
// lambda node, or turn a single pipe into several operations.
#[derive(Default)]
pub(crate) struct Builder {
    operands: Vec<Expr>,
    depths: Vec<usize>,
    result_only: bool,
    depth_error: Option<Error>,
}

impl Builder {
    pub fn result_only() -> Self {
        Self {
            result_only: true,
            ..Self::default()
        }
    }

    pub fn finish(self, returns_value: bool) -> Result<Expr, Error> {
        if let Some(error) = self.depth_error {
            return Err(error);
        }
        Ok(Self::program(self.operands, returns_value))
    }

    fn program(mut items: Vec<Expr>, returns_value: bool) -> Expr {
        match (returns_value, items.len()) {
            (false, _) => Expr::Statements(items),
            (true, 1) => items.pop().expect("single expression"),
            (true, _) => Expr::Block(items),
        }
    }

    pub fn compound(&mut self, count: usize, returns_value: bool) -> Expr {
        let body = if count == 1 && returns_value {
            self.pop()
        } else {
            Self::program(self.arguments(count), returns_value)
        };
        Expr::Compound(Box::new(body))
    }

    pub fn end_top_level_statement(&mut self) {
        if self.result_only {
            // The statement is outside the result tree, together with its
            // written depth. The parser still checks its executable form.
            self.depths.clear();
            self.operands.clear();
            self.depth_error = None;
        }
    }

    pub fn leaf(&mut self, expr: Expr) {
        if self.depth_error.is_none() {
            self.operands.push(expr);
            self.depths.push(0);
        }
    }

    pub fn literal(&mut self, value: &Value) {
        self.leaf(match value {
            Value::Int(x) => Expr::Int(*x),
            Value::Float(x) => Expr::Float(*x),
            Value::Bool(x) => Expr::Bool(*x),
            Value::Text(x) => Expr::String(x.to_string()),
            Value::Null => Expr::Null,
            _ => unreachable!("literal"),
        });
    }

    fn pop(&mut self) -> Expr {
        self.operands.pop().expect("written operand")
    }

    // Even a call without arguments adds one level. Preserve an oversized
    // tree's first error without interrupting static call checking.
    pub fn compose(
        &mut self,
        count: usize,
        span: &Range<usize>,
        build: impl FnOnce(&mut Self) -> Expr,
    ) -> Result<(), Error> {
        if self.depth_error.is_some() {
            return Ok(());
        }
        let start = self.depths.len() - count;
        let depth = self.depths.drain(start..).max().unwrap_or(0) + 1;
        if depth > MAX_DEPTH {
            let error = Error {
                kind: Kind::Limit,
                span: span.clone(),
            };
            if !self.result_only {
                return Err(error);
            }
            self.depth_error = Some(error);
            return Ok(());
        }
        let parent = build(self);
        debug_assert_eq!(self.operands.len(), start);
        self.depths.push(depth);
        self.operands.push(parent);
        Ok(())
    }

    pub fn unary(&mut self, op: UnaryOp) -> Expr {
        Expr::unary(op, self.pop())
    }

    pub fn binary(&mut self, op: BinaryOp) -> Expr {
        let right = self.pop();
        Expr::binary(op, self.pop(), right)
    }

    pub fn named_argument(&mut self, name: &str) -> Expr {
        Expr::NamedArgument {
            name: name.into(),
            value: Box::new(self.pop()),
        }
    }

    pub fn field(&mut self, key: &str) -> Expr {
        Expr::Field(Box::new(self.pop()), key.into())
    }

    pub fn bind(&mut self, target: Pattern) -> Expr {
        Expr::Bind {
            expr: Box::new(self.pop()),
            target,
        }
    }

    pub fn lambda(
        &mut self,
        params: Vec<Pattern>,
        names: impl ExactSizeIterator<Item = String>,
    ) -> Expr {
        let body = Box::new(self.pop());
        let defaults = self.arguments(names.len());
        let options = names.zip(defaults).collect();
        Expr::Lambda {
            params,
            options,
            body,
        }
    }

    fn arguments(&mut self, count: usize) -> Vec<Expr> {
        self.operands.split_off(self.operands.len() - count)
    }

    pub fn apply(&mut self, count: usize) -> Expr {
        let args = self.arguments(count);
        Expr::Apply {
            callee: Box::new(self.pop()),
            args,
        }
    }

    pub fn pipe_apply(&mut self, count: usize, has_placeholder: bool) -> Expr {
        let args = self.arguments(count);
        let callee = Box::new(self.pop());
        self.pipe(PipeRight::Apply {
            callee,
            args,
            has_placeholder,
        })
    }

    fn pipe(&mut self, right: PipeRight) -> Expr {
        Expr::Pipe {
            left: Box::new(self.pop()),
            right: Box::new(right),
        }
    }

    pub fn call(&mut self, name: &str, count: usize, pipe: Option<bool>) -> Expr {
        let args = self.arguments(count - usize::from(pipe.is_some()));
        if let Some(explicit) = pipe {
            let name = name.to_owned();
            let right = if explicit {
                PipeRight::CallWithPlaceholder { name, args }
            } else {
                PipeRight::Call { name, args }
            };
            self.pipe(right)
        } else if name == "[" {
            Expr::List(args)
        } else {
            Expr::Call {
                name: name.into(),
                args,
            }
        }
    }
}

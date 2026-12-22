// A separate shunting-yard model for prefix and binary operations in docs/spec/operators.md.
use helixexpr::{
    Error, Kind,
    ast::{BinaryOp, BinaryOp::*, Expr, UnaryOp, parse},
};
#[derive(Clone, Copy)]
enum Op {
    Prefix(UnaryOp),
    Binary(BinaryOp),
}
impl Op {
    fn priority(self) -> usize {
        match self {
            Op::Prefix(UnaryOp::Not) => 3,
            Op::Prefix(_) => 7,
            Op::Binary(Or) => 1,
            Op::Binary(And) => 2,
            Op::Binary(Add | Sub) => 5,
            Op::Binary(Mul | Div | Mod) => 6,
            Op::Binary(Pow) => 8,
            Op::Binary(_) => 4,
        }
    }
    fn reduce(self, stack: &mut Vec<Expr>) {
        let rhs = stack.pop().unwrap();
        let e = match self {
            Op::Prefix(op) => Expr::unary(op, rhs),
            Op::Binary(op) => Expr::binary(op, stack.pop().unwrap(), rhs),
        };
        stack.push(e)
    }
}
fn expected_tree(source: &str) -> Result<Expr, Error> {
    let (mut operators, mut values) = (Vec::<Op>::new(), Vec::new());
    let mut want = true;
    let mut offset = 0;
    for t in source.split(' ') {
        let start = offset;
        offset += t.len() + 1;
        if let Ok(n) = t.parse::<i64>() {
            values.push(Expr::Int(n));
            want = false;
            continue;
        }
        if want {
            operators.push(Op::Prefix(match t {
                "not" => UnaryOp::Not,
                "+" => UnaryOp::Pos,
                "-" => UnaryOp::Neg,
                _ => unreachable!(),
            }));
            continue;
        }
        let b = match t {
            "or" => Or,
            "and" => And,
            "==" => Eq,
            "eq" => StrEq,
            "<" => Lt,
            "ge" => StrGe,
            "+" => Add,
            "-" => Sub,
            "*" => Mul,
            "/" => Div,
            "%" => Mod,
            "**" => Pow,
            _ => unreachable!(),
        };
        let op = Op::Binary(b);
        while let Some(last) = operators.last().copied() {
            if last.priority() < op.priority()
                || (b == Pow && last.priority() == op.priority())
            {
                break;
            }
            if last.priority() == 4 && op.priority() == 4 {
                return Err(Error {
                    kind: Kind::Syntax,
                    span: start..start + t.len(),
                });
            }
            operators.pop().unwrap().reduce(&mut values);
        }
        operators.push(op);
        want = true;
    }
    while let Some(op) = operators.pop() {
        op.reduce(&mut values);
    }
    assert_eq!(values.len(), 1);
    Ok(values.pop().unwrap())
}
fn main() {
    let infix = ["or", "and", "eq", "<", "+", "-", "*", "/", "**"];
    let pre = ["", "+ ", "- ", "not "];
    let mut accepted = 0usize;
    let mut rejected = 0usize;
    for a in infix {
        for b in infix {
            for c in infix {
                for p in pre {
                    for q in pre {
                        for r in pre {
                            for t in pre {
                                let s = format!("{p}1 {a} {q}2 {b} {r}3 {c} {t}4");
                                let expected = expected_tree(&s);
                                let found = parse(&s);
                                assert_eq!(expected, found, "{s:?}");
                                if expected.is_ok() {
                                    accepted += 1;
                                } else {
                                    rejected += 1;
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    println!("precedence: {accepted} accepted, {rejected} rejected");
}

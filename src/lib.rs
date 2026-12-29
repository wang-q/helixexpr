//! Expressions with UTF-8 byte ranges and reusable positional bindings.
//!
//! Bind with `as @name` and read with `@name`. A list [pattern](ast::Pattern)
//! binds one name per item in `as [@x,@y]` or `[x,y] => @x * @y`.
//! Pass input names without the prefix to [Expression::bind] in the order
//! used by [Program::eval].
//! Each semicolon ends a statement. A program runs its [statements](ast::Expr::statements)
//! in order, then evaluates its optional [result expression](ast::Expr::result_expr).
//! A nonempty [block](ast::Expr::Compound) such as `{ @x+1 as @y; @y*@y }`
//! introduces a lexical scope. Without a result expression, a block yields
//! [Value::Null] and a top-level program yields `None`.
//! Use [Program::eval_bindings] to read the final visible locals as well.
//!
//! The default features are `cli` (the `hxe` executable) and `probability`
//! (the `dist:` distribution and `stat:` statistics functions). For a library
//! build without the CLI, disable defaults and opt into `probability` as needed.
//! This feature adds no dependencies. With it enabled, [parse] accepts calls
//! such as `dist:normal_quantile(0.5,mean=10,sd=2)` and `map(@groups,stat:sd)`.
//! Without it both namespaces are available to [parse_with_registry] hosts.
//!
//! ```
//! use helixexpr::{parse, Value::Int};
//! let tree = parse("[['x',@start]] as @row; reduce([2,3],@row:x,(s,x)=>@s+@x)").unwrap();
//! let program = tree.bind(&["start"]).unwrap();
//! assert_eq!(program.eval(&[Int(10)]), Ok(Some(Int(15))));
//! let steps = parse("1 as @x; @x + 2;").unwrap().bind(&[]).unwrap();
//! assert!(!steps.returns_value());
//! assert_eq!(steps.eval(&[]), Ok(None));
//! ```
#![forbid(unsafe_code)]

pub mod ast;
mod builtin;
mod diagnostic;
mod eval;
mod format;
mod function;
mod higher_order;
pub mod imports;
mod inspect;
mod parser;
mod plan;
mod program;
mod session;
mod shared;
pub mod standard;
mod transform;
mod value;
pub use builtin::{builtin_arity, builtin_named_arguments};
pub use diagnostic::{
    CallFrame, Callback, DetailedError, Error, EvaluationError, EvaluationReason,
    FormatError, Kind, LimitReason, MAX_DEPTH, NumericError, NumericTarget,
    SessionFailure,
};
pub use eval::{Evaluation, Host, WorkBudget, WorkSite, eval_row};
pub use function::{Closure, Function};
pub use inspect::{DateWarning, FormatWarning, Reference, ReferenceKind};
pub use parser::{
    ParseCache, embed, parse, parse_with_functions, parse_with_registry,
    parse_with_result_ast,
};
pub use program::{Expression, Program};
pub use session::{Session, TextRow};
pub use shared::{SharedList, SharedText};
pub use transform::DateFormatError;
pub use value::Value;
pub use value::Value as Number;

#[cfg(test)]
mod handbook;

// Keep each reported snippet location relative to its source document.
#[cfg(doctest)]
mod guide {
    #[doc = include_str!("../README.md")]
    struct Readme;

    #[doc = include_str!("../docs/host/README.md")]
    struct GettingStarted;

    #[doc = include_str!("../docs/host/rows.md")]
    struct Rows;

    #[doc = include_str!("../docs/host/functions.md")]
    struct Functions;

    #[doc = include_str!("../docs/host/libraries.md")]
    struct Libraries;
}

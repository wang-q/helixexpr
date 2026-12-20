//! Expressions with UTF-8 byte ranges and reusable positional bindings.
//!
//! Bind with `as @name` and read with `@name`. Pass input names
//! without the prefix to [Expression::bind] in the order used by [Program::eval].
//!
//! ```
//! use helixexpr::{parse, Value::Int};
//! let tree = parse("[['x',@start]] as @row; reduce([2,3],@row:x,(s,x)=>@s+@x)").unwrap();
//! let program = tree.bind(&["start"]).unwrap();
//! assert_eq!(program.eval(&[Int(10)]), Ok(Int(15)));
//! ```
#![forbid(unsafe_code)]

// Keep the lookup as a match and enumerate the same names in tests only.
macro_rules! function_arities {
    ($(#[$doc:meta])* pub fn $lookup:ident {
        $($($name:literal)|+ => $range:expr,)+
    }) => {
        $(#[$doc])*
        pub fn $lookup(name: &str) -> Option<std::ops::RangeInclusive<usize>> {
            match name {
                $($($name)|+ => Some($range),)+
                _ => None,
            }
        }

        #[cfg(test)]
        pub(super) const FUNCTION_NAMES: &[&str] = &[$($($name,)+)+];
    };
}

pub mod ast;
mod diagnostic;
mod eval;
mod format;
mod function;
mod higher_order;
mod inspect;
mod parser;
mod program;
mod session;
pub mod standard;
mod transform;
mod value;
pub use diagnostic::{
    CallFrame, Callback, DetailedError, Error, EvaluationError, EvaluationReason,
    FormatError, Kind, LimitReason, NumericError, NumericTarget,
};
pub use eval::{Host, eval_row};
pub use function::{Closure, Function};
pub use inspect::{FormatWarning, Reference, ReferenceKind};
pub use parser::{
    ParseCache, builtin_arity, parse, parse_with_functions, parse_with_registry,
};
pub use program::{Expression, Program};
pub use session::Session;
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
}

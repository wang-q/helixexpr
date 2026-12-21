//! CEL-Go's parser fuzz tests compare parsers, and JSONata's parser-recovery.js
//! edits partial programs. Keep the inputs deterministic and check them under
//! HelixExpr's grammar, including its separate executable and syntax APIs.
use super::*;
use helixexpr::ParseCache;
use test_case::test_case;

// A fully grouped inner expression may lose parentheses only when the next
// enclosing operator would still bind to the same operand. Include contexts
// whose meaning depends on the caller's scope, such as (_) and @x.
const CONTEXTS: &[&str] = &[
    "-(□)",
    "not (□)",
    "(□)**2",
    "2**(□)",
    "(□)+2",
    "1-(□)",
    "(□) == 2",
    "1 and (□)",
    "(□) as @x",
    "x=>(□)",
    "(□) | abs()",
    "1 | if(true,_,(□))",
    "(□):'q'",
    "(□)(2)",
    "@x(□)",
    "[(□),@x]",
    "if(false,(□),@x)",
];

#[test_case("-9223372036854775808"; "folded minimum")]
#[test_case("1e309"; "infinite literal")]
#[test_case("-0.0"; "signed zero")]
#[test_case("q('\"\\)\\\\)"; "both quotes and delimiters")]
#[test_case("@'__index'"; "quoted stream name")]
#[test_case("@'x'"; "lookup under shadowing")]
#[test_case("@'q'(2)"; "quoted callable")]
#[test_case("q (2)"; "host q")]
#[test_case("(@f)(1):q (2)"; "applied field")]
#[test_case("(_)=>@_"; "underscore parameter")]
#[test_case("(x,y)=>@x+@y"; "two parameters")]
#[test_case("1 as @x | abs()"; "bound pipeline")]
#[test_case("1 | max(_,_)"; "repeated placeholder")]
#[test_case("not 1 == 2"; "low precedence prefix")]
fn display_in_nested_contexts(atom: &str) {
    for inner in CONTEXTS {
        let operand = inner.replace('□', atom);
        for outer in CONTEXTS {
            let source = outer.replace('□', &operand);
            let tree = parse(&source).expect(&source);
            let shown = tree.format();
            let reread =
                parse(&shown).unwrap_or_else(|e| panic!("{source} -> {shown}: {e:?}"));
            assert_eq!(reread, tree, "{source} -> {shown}");
            assert_eq!(reread.format(), shown, "{source}");
        }
    }
}

#[test_case(-0.0, "(-0.0)**2", 0.0; "negative zero")]
#[test_case(f64::NEG_INFINITY, "(-Inf)**2", f64::INFINITY; "negative infinity")]
fn a_constructed_negative_float_is_grouped_as_the_base(
    base: f64,
    grouped: &str,
    squared: f64,
) {
    // A client can construct a signed Float directly. In source, a leading
    // sign at this position otherwise applies to the whole power.
    let tree = Expr::binary(BinaryOp::Pow, Expr::float(base), Expr::int(2));
    let shown = tree.format();
    assert_eq!(parse(&shown).unwrap(), parse(grouped).unwrap(), "{shown}");
    value(&shown, Value::Float(squared));
}

// No proper prefix can close the outer group. Every cut is a UTF-8 boundary.
// Try them again after caching the full source to catch cross-source reuse.
#[test_case("(@'中//文' + @价格)"; "quoted and named input")]
#[test_case("([1, // ] ) 😀\r\n 2.5e-3, @2])"; "comment and exponent")]
#[test_case("(map([1,2],x=>@x**2) | sum())"; "map and pipeline")]
#[test_case("((x=>y=>@x+@y)(2)(3))"; "curried application")]
#[test_case("([['q',x=>@x]]:'q'(7))"; "field application")]
#[test_case("(1 | if(true,_,2 as @x))"; "binding in a pipe branch")]
#[test_case("(q(中\\)😀\\\\))"; "escaped delimiters")]
#[test_case("(fmt('%(@价格)',1))"; "named template reference")]
fn truncate_and_restore(source: &str) {
    let mut cache = ParseCache::default();
    for cached in [0, 1] {
        for (end, _) in source.char_indices() {
            let part = &source[..end];
            let error = parse(part).expect_err(part);
            assert_eq!(error.kind, Kind::Syntax, "{part:?}");
            assert!(
                part.get(error.span.clone()).is_some(),
                "{part:?}: {error:?}"
            );
            assert_eq!(helixexpr::parse(part).expect_err(part), error, "{part:?}");
            assert_eq!(cache.parse(part).expect_err(part), error, "{part:?}");
        }
        assert_eq!(cache.len(), cached);
        cache.parse(source).expect(source);
        display::round_trip(&parse(source).unwrap());
        assert_eq!(cache.len(), 1);
    }
}

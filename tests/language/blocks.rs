use crate::{
    errors::{Stage::*, fails_at, fails_on},
    support::check,
};
use helixexpr::{Kind::*, Value, Value::*, parse};
use test_case::test_case;

fn pair(x: i64, y: i64) -> Value {
    List([Int(x), Int(y)].into())
}

#[test_case("100 as @x; { 1 as @x; }; @x", Int(100); "outer binding survives")]
#[test_case("1 as @x; [{ 2 as @x }, @x]", pair(2,1); "a single binding stays local")]
#[test_case("1 as @x; [{ [2] as [@x]; @x }, @x]", pair(2,1); "unpack stays local")]
#[test_case("1 as @x; [{ [2 as @x, @x] | sum() }, @x]", pair(4,1); "siblings share the block scope")]
#[test_case("1 as @x; { 2 as @x; { 3 as @x; }; @x } as @v; [@v,@x]", pair(2,1); "nested statements")]
#[test_case("10 as @x; [if({ 3 as @x; @x>0 }, @x, 0), @x]", pair(10,10); "condition block")]
#[test_case("10 as @x; [{ 3 as @x; if(@x>0, @x, 0) }, @x]", pair(3,10); "block around conditional")]
#[test_case("10 as @x; [if(true, {20} as @x, 0), @x]", pair(20,10); "branch binding")]
#[test_case("10 as @x; [if(true, {20}, 0) as @x, @x]", pair(20,20); "bind the conditional")]
#[test_case("10 as @x; [1 | if({ [3,4] as [@x,@y]; @x+@y }, 0), @x]", pair(7,10); "implicit piped branch")]
#[test_case("10 as @x; [1 | if(3 as @x, { _+@x }, 0), @x]", pair(4,3); "explicit piped condition")]
#[test_case("map([2,5],x=>{ @x+1 as @x } + @x)", pair(5,11); "expression after the block reads the parameter")]
#[test_case("10 as @x; (n=>[@n,@x]) as @f; [@f({ -3 as @x }), @x]",
    List([pair(-3,10),Int(10)].into()); "a block isolates argument bindings")]
#[test_case("10 as @x; (()=>@x) as @before; { 20 as @x; [@before(),()=>@x] } as [@a,@read]; \
    [@x,@a,{ 30 as @x; @read() }]", List([Int(10),Int(10),Int(20)].into()); "call site does not change lexical scope")]
#[test_case("9 as @f; [{ (x => @x+1) as @f }(2), @f]", pair(3,9); "known function")]
#[test_case("9 as @__f; [{ (x => @x+1) as @__f }(2), @__f]", pair(3,9); "function in local slot")]
#[test_case("1 as @x; (()=>@x) as @read; { 2 as @x; @read() }", Int(1); "definition scope")]
#[test_case("map([2,5], x => { @x+1 as @y; (()=>@y) as @read; 99 as @y; @read }) as @fs; \
    [first(@fs)(),last(@fs)()]", pair(3,6); "each invocation captures a separate binding")]
#[test_case("map([[2,5]], [x,y]=>{ @x*@y as @p; @p+1 })", List([Int(11)].into()); "destructured parameter")]
#[test_case("{ '};' as @s; // } ;\n @s }", Text("};".into()); "delimiters in quotes and comments")]
#[test_case("if({ 1; },2,3)", Int(3); "null condition")]
#[test_case("if({ 1 },2,3)", Int(2); "true condition")]
#[test_case("is_null({ 1; })", Bool(true); "null argument")]
#[test_case("{ 1 } | is_null()", Bool(false); "non-null input")]
#[test_case("[1,2] | map(_, x=>{ count(_) as @n; @x+@n })", pair(3,4); "placeholder in callback")]
#[test_case("10 | max({ 2 | pow(_,_) })", Int(10); "implicit outer input")]
#[test_case("10 | max({ _ | pow(2) })", Float(100.0); "outer input on inner left")]
#[test_case("10 | max({ _; 2 | pow(_,_) })", Float(4.0); "discarded placeholder suppresses insertion")]
#[test_case("{ 2 as @x; fmt('%(@x)') }", Text("2".into()); "local template reference")]
#[test_case("2 as @x; fmt({ '%(@x) %()' }, 3 as @x)", Text("2 3".into()); "literal before arguments")]
#[test_case("2 as @x; fmt({ 1; '%()' }, @x)", Text("2".into()); "dynamic template")]
#[test_case("if(true,7,fmt({ 1; '%(@absent)' }))", Int(7); "skipped dynamic template")]
#[test_case("if(false,map([],{ ((x,y)=>@x) as @__f }),42)", Int(42); "skipped dynamic callback")]
fn value(source: &str, expected: Value) {
    check(source, expected);
}

#[test_case("map([],x=>{ @x; abs() })", Check, Arity, "abs"; "check skipped callback body")]
#[test_case("map([],x=>{ @x; @absent })", Bind, UnknownName, "@absent"; "bind skipped callback body")]
#[test_case("if(true,7,fmt({ '%(@absent)' }))", Bind, UnknownName, "@absent"; "bind skipped literal template")]
#[test_case("if(false,map([],{ ((x,y)=>@x) as @f }),42)", Check, Arity, "map"; "known callback alias")]
#[test_case("[1,2] | map(x => { count(_) + @x })", Check, Arity, "map"; "placeholder suppresses first argument")]
#[test_case("(() => @x) as @read; { 20 as @x; @read() }", Bind, UnknownName, "@x"; "no dynamic lookup")]
fn first_error(
    source: &str,
    stage: crate::errors::Stage,
    kind: helixexpr::Kind,
    token: &str,
) {
    fails_on(source, stage, kind, token);
}

#[test]
fn statements_share_work_but_do_not_increase_depth() {
    let body = "1;".repeat(512);
    check(&format!("(x=>{{ {body} @x }})(7)"), Int(7));
    fails_at("{ range(0,600000); range(0,600000); }", Eval, Limit, 19..24);
}

#[test]
fn binding_a_discarded_value_has_the_same_cost_inside_a_block() {
    check("{ len(range(0,999996)) as @x; }", Null);
    check("{ len(range(0,999995)) as @x }", Int(999995));
    fails_at("{ len(range(0,999996)) as @x }", Eval, Limit, 6..11);
}

#[test_case("len(range(0,999993)); x => (1 as @t)", true; "without braces")]
#[test_case("len(range(0,999992)); x => { 1 as @t }", true; "last unit")]
#[test_case("len(range(0,999993)); x => { 1 as @t }", false; "one unit short")]
fn capture_analysis_counts_retained_blocks(source: &str, success: bool) {
    let p = parse(source).unwrap().bind(&[]).unwrap();
    for p in [&p, &p.optimized()] {
        for _ in 0..2 {
            let value = p.eval(&[]);
            if success {
                assert!(matches!(value, Ok(Some(Lambda(_)))), "{value:?}");
            } else {
                let start = source.find('1').unwrap();
                assert_eq!(
                    value,
                    Err(helixexpr::Error {
                        kind: Limit,
                        span: start..start + 1
                    })
                );
            }
        }
    }
}

#[test]
fn nested_statements_share_the_recursive_depth_limit() {
    // Only the call and conditional add runtime depth on each iteration.
    // Each call also suspends many enclosing blocks until that call returns.
    let body = format!(
        "{}if(@n==0,0,@self(@self,@n-1)){}",
        "{".repeat(80),
        "; 0 }".repeat(80)
    );
    let source = format!("((self,n)=>{body}) as @down; @down(@down,");
    check(&format!("{source}10)"), Int(0));
    fails_on(&format!("{source}100)"), Eval, Limit, "@n");
}

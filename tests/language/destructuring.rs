use crate::{
    errors::{Stage::*, fails_on},
    support::check,
};
use helixexpr::{Kind::*, Value, Value::*};
use test_case::test_case;

fn pair(x: i64, y: i64) -> Value {
    List([Int(x), Int(y)].into())
}

#[test_case("[2,5] as [@x,@y]; (()=>@x) as @old; [@y,@x] as [@x,@y]; [@old(),@x,@y]",
    List([Int(2), Int(5), Int(2)].into()); "swap leaves the old capture intact")]
#[test_case("map([[2,5],[3,7]], [x,y]=>()=>@x*@y) as @fs; map(@fs,f=>@f())",
    pair(10,21); "captures belong to one callback invocation")]
#[test_case("map([[1,2],[3,4]],[a,b]=>if([@b,@a] as [@x,@y],()=>@x*@y,null)) as @fs; map(@fs,f=>@f())",
    pair(2,12); "closure captures a destructured local")]
#[test_case("[1,2] as [@x,@y]; map([[3,4]], [x,y]=>@x*@y); [@x,@y]", pair(1,2); "parameter scope")]
#[test_case("[1,2] as [@x,@y]; if(true,[5,6] as [@x,@y],null); [@x,@y]", pair(1,2); "branch scope")]
#[test_case("map([[2,5] as [@x,@y]], [a,b]=>@x*@b)", List([Int(10)].into()); "later argument sees targets")]
#[test_case("[1,2] as [@x,@y]; fmt('%(@x)%(@y)',[3,4] as [@x,@y])", Text("12".into()); "template captures before arguments")]
#[test_case("map([[2,5]],[x,y]=>fmt('%(@x)%(@y)'))", List([Text("25".into())].into()); "template captures parameters")]
#[test_case("[x=>@x+1,4] as [@f,@x]; @f(@x)", Int(5); "function and argument")]
#[test_case("[3] as [@true]; @true", Int(3); "reserved name after at")]
#[test_case("[[2,5]] as [@row]; @row as [@x,@y]; @x*@y", Int(10); "separate layers")]
#[test_case("([2,5] as [@x,@y]) as @row; @row", pair(2,5); "preserve original array")]
#[test_case("([[1,2]] | first() as [@x,@y]) | if(true,_,null)", pair(1,2); "pipe after binding")]
#[test_case("[[2,5]] | map([_,y]=>@_+@y)", List([Int(7)].into()); "underscore is a name")]
#[test_case("[[2,5]] | map(_,[x,y]=>@x+@y)", List([Int(7)].into()); "explicit placeholder")]
#[test_case("([x,y]=>@x*@y) as @mul; [2,5] | @mul()", Int(10); "known piped function")]
#[test_case("first([[x,y]=>@x*@y]) as @mul; [2,5] | @mul(_)", Int(10); "stored piped function")]
#[test_case("first([[x,y]=>@x*@y])([2,5])", Int(10); "suffix call")]
#[test_case("(([x,y],[a,b])=>@x*@a+@y*@b)([2,5],[1,2])", Int(12); "two array arguments")]
#[test_case("(([x],a,[b,c],d)=>[@x,@a,@b,@c,@d])([1],2,[3,4],5)",
    List([Int(1),Int(2),Int(3),Int(4),Int(5)].into()); "mixed arguments")]
#[test_case("map([],[x,y]=>0)", List([].into()); "empty input")]
#[test_case("map(null,[x,y]=>0)", Null; "null input")]
#[test_case("zip([2,8],[5]) | map([x,y]=>@x*@y)", List([Int(10)].into()); "zip stops at shortest input")]
#[test_case("window([1,2,3],2) | map([x,y]=>@x*@y)", pair(2,6); "sliding pairs")]
#[test_case("range(0,3) | scan([1,0],([a,b],i)=>[@b,@a+@b])",
    List([pair(0,1),pair(1,1),pair(1,2)].into()); "destructure each accumulator")]
#[test_case("collect_by([[1,2],[3,4],[1,5]],[k,v]=>@k) | map([key,rows]=>[@key,reduce(@rows,0,(n,[k,v])=>@n+@v)])",
    List([pair(1,7),pair(3,4)].into()); "group rows and unpack each group")]
#[test_case("[[100,2],[50,3],[20,0]] | partition([price,qty]=>@qty>0) as [@orders,@skipped]; \
    [reduce(@orders,0,(total,[price,qty])=>@total+@price*@qty),len(@skipped)]",
    pair(350,1); "partition then reduce")]
#[test_case("zip([1,2],[3,4],[5,6]) | map([x,y,z]=>@z-@y+@x)", pair(3,4); "three columns")]
#[test_case("map(window([1,2,3,4,5,6],2,step=3),[a,b]=>@a+@b)", pair(3,9); "nonoverlapping windows with gaps")]
#[test_case("map(window([1,2,3],1,step=2),[x]=>@x)", pair(1,3); "singleton windows")]
#[test_case("map(zip([],[]),[x]=>0)", List([].into()); "no width check for empty zip")]
#[test_case("map(window([1],2),[x]=>0)", List([].into()); "no width check for empty windows")]
#[test_case("zip([1,2],[3,4]) | filter([x,y]=>@x==2)", List([pair(2,4)].into()); "keep whole rows")]
#[test_case("sort_by(window([1,2,3],2),[x,y]=>-@y)", List([pair(2,3),pair(1,2)].into()); "sort whole rows")]
#[test_case("zip([2,5],[3,7]) | map([x,y]=>()=>@x*@y) | map(f=>@f())", pair(6,35); "capture successive generated rows")]
#[test_case("reduce(zip([1,2],[3,4]),0,(n,[x,y])=>@n+@x*@y)", Int(11); "reduce generated rows")]
#[test_case("scan(window([1,2,3],2),[0,0],([a,b],[x,y])=>[@a+@x,@b+@y])",
    List([pair(1,2),pair(3,5)].into()); "unpack state and generated row")]
#[test_case("[x=>@x] as [@f]; if(true,1,@f())", Int(1); "destructured function checked only when invoked")]
fn unpack(source: &str, expected: Value) {
    check(source, expected);
}

#[test_case("first([([x,y],n)=>0])([1],int('bad'))", "int"; "later argument before stored parameter")]
#[test_case("(([x,y],[z,w])=>0)([1],[2])", "[x,y]"; "first of two mismatches")]
#[test_case("(([x,y],[z,w])=>0)([1,2],[2])", "[z,w]"; "second mismatch")]
#[test_case("map([[1]], [x,y]=>@x)", "[x,y]"; "direct first slot does not bypass width")]
#[test_case("map([[1]], [x,y]=>@y)", "[x,y]"; "direct last slot")]
#[test_case("map([[1]], first([[x,y]=>@x]))", "[x,y]"; "stored callback")]
#[test_case("map([null],[x,y]=>0)", "[x,y]"; "null element")]
#[test_case("any([[1,2],[3]], [x,y]=>false)", "[x,y]"; "reached row after false")]
#[test_case("[[1,2],[3],[4,5]] | filter([x,y]=>true)", "[x,y]"; "unused parameters")]
#[test_case("window([1,2,3],3) | map([x,y]=>0)", "[x,y]"; "lazy window still checks width")]
#[test_case("reduce([[1]],0,(n,[x,y])=>@n)", "[x,y]"; "reducer item")]
#[test_case("scan([1,2],[1,2],([a,b],i)=>[@a])", "[a,b]"; "second accumulator")]
#[test_case("[1] as [@x,@y]; int('bad')", "[@x,@y]"; "discarded statement")]
#[test_case("[int('bad')] as [@x,@y]", "int"; "left side first")]
#[test_case("map([[1]], [x,y]=>int('bad'))", "[x,y]"; "callback body last")]
#[test_case("([x]=>0)(1)", "[x]"; "single name still requires an array")]
#[test_case("map(zip([1],[2]),[价]=>0)", "[价]"; "generated pair too wide")]
#[test_case("map(zip([1],[2]),[x,y,z]=>@z)", "[x,y,z]"; "generated pair too short")]
#[test_case("reduce(zip([1],[2]),[0],([a,b],[x])=>@x)", "[a,b]"; "unpack state before row")]
#[test_case("map(range(0,1),[x]=>@x)", "[x]"; "generated scalar")]
fn first_error(source: &str, token: &str) {
    fails_on(source, Eval, Type, token);
}

#[test_case("map([[1,2]], [x,y]=>@x); @y", Bind, UnknownName, 25..27; "parameter does not escape")]
#[test_case("false and ([1,2] as [@x,@y]); @x", Bind, UnknownName, 30..32; "short circuit scope")]
#[test_case("[@x,1] as [@x,@y]", Bind, UnknownName, 1..3; "left hand side uses old scope")]
#[test_case("([x,y]=>@x*@y)(2,5)", Check, Arity, 14..15; "direct call still takes one argument")]
#[test_case("([x,y]=>@x*@y) as @mul; @mul(2,5)", Check, Arity, 24..28; "known function checks arity")]
#[test_case("if(true,1,map([],([x,y],z)=>0))", Check, Arity, 10..13; "unreached callback arity")]
#[test_case("[x=>@x] as [@f]; @f()", Eval, Arity, 17..19; "destructured function arity")]
fn failure_stage(
    source: &str,
    stage: crate::errors::Stage,
    kind: helixexpr::Kind,
    span: std::ops::Range<usize>,
) {
    crate::errors::fails_at(source, stage, kind, span);
}

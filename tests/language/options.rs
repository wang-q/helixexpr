//! Function values keep their positional arity and declared options.
use crate::{
    errors::{Stage, Stage::*, fails_at},
    support::check,
};
use helixexpr::{Kind::*, Value, Value::*};
use test_case::test_case;

fn pair(x: i64, y: i64) -> Value {
    List([Int(x), Int(y)].into())
}

#[test_case("((x,倍数=2)=>@x*@倍数)(3)", Int(6); "omitted")]
#[test_case("((x,倍数=2)=>@x*@倍数)(3,倍数=4)", Int(12); "specified")]
#[test_case("((a=2,b=@a+1)=>@b)()", Int(3); "options only")]
#[test_case("((a=2,b=@a+1)=>@b)(a=7)", Int(8); "earlier override")]
#[test_case("((x=2)=>@x)(x=null)", Null; "explicit null")]
#[test_case("((x=2)=>@x)(x=[])", List([].into()); "empty is present")]
#[test_case("(([a,b],c=@a*@b)=>@c)([2,3])", Int(6); "after unpack")]
#[test_case("((x,a=1,b=2)=>@x+@a*@b) as @f; 3 | @f(b=5,a=2)", Int(13); "implicit pipe")]
#[test_case("((x,a=1)=>@x+@a) as @f; 3 | @f(_,a=_)", Int(6); "repeat receiver")]
#[test_case("((x,a=1)=>@x+@a) as @f; 3 | @f(1,a=_)", Int(4); "placeholder only in option")]
#[test_case("[['f',(x,a=1)=>@x+@a]] as @m; 3 | @m:f(a=5)", Int(8); "field pipe")]
#[test_case("[['f',(x,a=1)=>@x+@a]] as @m; 3 | @m:f(5,a=_)", Int(8); "field placeholder")]
#[test_case("first([(x,a=1)=>@x+@a])(3,a=5)", Int(8); "stored postfix")]
#[test_case("((x,a=1)=>@x+@a) as @f; @f as @g; @g(3,a=2)", Int(5); "alias")]
#[test_case("((x,a=1)=>@x+@a) as @f; (f=>@f(3,a=4))(@f)", Int(7); "passed through a parameter")]
#[test_case("((x,b=2,a=@b)=>@a)(3,a=7 as @n,b=@n)+@n", Int(14); "caller scope and source order")]
#[test_case("7 as @a; ((a=@a,b=@a)=>@b) as @f; 9 as @a; @f()", Int(7); "definition scope")]
#[test_case("8 as @b; ((a=@b,b=5)=>[@a,@b])()", pair(8,5); "later parameter is not visible yet")]
#[test_case("7 as @t; ((a=3 as @t,b=@t)=>[@a,@t+@b])()", pair(3,14); "private binding per default")]
#[test_case("((x,f=y=>@x+@y)=>@f(2))(3)", Int(5); "lambda as default")]
#[test_case("((x,f=y=>@x+@y)=>@f(2))(3,f=y=>@y*4)", Int(8); "lambda as option")]
#[test_case("((x=3,y=fmt('%(@x)'))=>@y)()", Text("3".into()); "literal capture")]
#[test_case("8 as @n; first([(x=@n)=>@x]) as @f; 3 as @n; @f()", Int(8); "stored capture only in default")]
#[test_case("map([1,2],(x,y=@x+1)=>()=>@y) | map(f=>@f())", pair(2,3); "separate nested captures")]
#[test_case("map([1,2],x=>(y=@x+1)=>@y) | map(f=>@f())", pair(2,3); "capture in nested defaults")]
#[test_case("map([1,2],(x,y=@x+1)=>@y)", pair(2,3); "local callback")]
#[test_case("map([1,2],first([(x,y=@x+1)=>@y]))", pair(2,3); "stored callback")]
#[test_case("sum(map([1,2],(x,y=@x+1)=>@y))", Int(5); "aggregate map")]
#[test_case("zip([1,2],[2,3]) | map(([x,y],z=@x+@y)=>@z)", pair(3,5); "generated rows")]
#[test_case("reduce([1,2],0,(a,x,b=@a+@x)=>@b)", Int(3); "accumulator")]
#[test_case("scan([1,2],0,(a,x,b=@a+@x)=>@b)", pair(1,3); "new default per step")]
#[test_case("range(0,4) | take_until((x,stop=@x==1)=>@stop)", pair(0,1); "short prefix")]
#[test_case("map([],(x,y=int('bad'))=>@y)", List([].into()); "empty traversal")]
#[test_case("((x=int('bad'))=>@x)(x=null)", Null; "unused failure")]
#[test_case("if(false,0(1,bad=2),42)", Int(42); "dynamic check in skipped branch")]
fn values(source: &str, expected: Value) {
    check(source, expected);
}

#[test_case("((x,a=1)=>@x) as @f; @f(1,错=0)", Check, UnknownName, "错"; "unknown key")]
#[test_case("((x,a=1)=>@x) as @f; @f(1,x=0)", Check, UnknownName, "x"; "positional name is private")]
#[test_case("((x,a=1)=>@x) as @f; if(false,@f(1,2),3)", Check, Arity, "@f"; "extra positional even when skipped")]
#[test_case("((x,a=1)=>@x) as @f; 3 | @f(a=_)", Check, Arity, "@f"; "placeholder suppresses receiver")]
#[test_case("if(false,((a=1)=>0)(b=2),3)", Check, UnknownName, "b"; "static key even when skipped")]
#[test_case("map([], (x=1)=>@x)", Check, Arity, "map"; "no positional parameter")]
#[test_case("((a=abs())=>1)(a=2)", Check, Arity, "abs"; "unused default checked")]
#[test_case("((a=@missing)=>1)(a=2)", Bind, UnknownName, "@missing"; "unused default bound")]
#[test_case("((a=2 as @t,b=@t)=>0)()", Bind, UnknownName, "@t"; "default scope ends at comma")]
#[test_case("((a=2 as @t)=>@t)()", Bind, UnknownName, "@t"; "default scope excludes body")]
#[test_case("((a=2)=>@a)();@a", Bind, UnknownName, "@a"; "option scope excludes caller")]
#[test_case("first([(x,a=1)=>@x]) as @f; @f(1,错=0)", Eval, UnknownName, "错"; "stored unknown name")]
#[test_case("first([(x,a=1)=>@x]) as @f; @f(1,2)", Eval, Arity, "@f"; "stored extra positional")]
#[test_case("((x=int('甲'))=>0)()", Eval, Type, "int"; "unused option still evaluated")]
#[test_case("((x=0)=>1)(x=int('甲'))", Eval, Type, "int"; "explicit failure")]
#[test_case("map([1],(x,y=int('甲'))=>@x)", Eval, Type, "int"; "identity callback still evaluates defaults")]
fn failure(code: &str, stage: Stage, kind: helixexpr::Kind, token: &str) {
    let source = format!("'中'; {code}");
    let start = source.rfind(token).unwrap();
    fails_at(&source, stage, kind, start..start + token.len());
}

#[test_case("((x,a=1)=>@x) as @f; @f(1,错=2,错=3)", Duplicate, "错"; "duplicate even before signature checks")]
#[test_case("if(false,0(1,b=2,b=3),42)", Duplicate, "b"; "syntax before dynamic checks")]
#[test_case("([x,y],y=2)=>1", Duplicate, "y"; "unpacked name")]
#[test_case("(中=1,中=2)=>1", Duplicate, "中"; "two options")]
#[test_case("(a=1,b)=>1", Syntax, "b"; "positional after option")]
#[test_case("(a=1,[x])=>1", Syntax, "["; "pattern after option")]
#[test_case("(_=1)=>1", Syntax, "_"; "placeholder name")]
#[test_case("(a=)=>1", Syntax, ")"; "missing default")]
#[test_case("@f(a=2,1)", Syntax, "1"; "positional after named")]
fn grammar(source: &str, kind: helixexpr::Kind, token: &str) {
    let start = source.rfind(token).unwrap();
    fails_at(source, Grammar, kind, start..start + token.len());
}

#[test_case(-7)]
#[test_case(1)]
#[test_case(3)]
fn dependent_defaults_for_every_ordered_subset_of_overrides(x: i64) {
    let lambda = "(x,a=@x+1,b=@a*2,丙=@a+@b,d=@丙-@a+@x)=>[@x,@a,@b,@丙,@d]";
    let mut pending = vec![(String::new(), [None; 4])];
    let mut cases = 0;
    while let Some((args, given)) = pending.pop() {
        let a = given[0].unwrap_or(x + 1);
        let b = given[1].unwrap_or(a * 2);
        let c = given[2].unwrap_or(a + b);
        let d = given[3].unwrap_or(c - a + x);
        let expected = List([x, a, b, c, d].map(Int).into());
        let options = args.trim_start_matches(',');
        for source in [
            format!("({lambda})({x}{args})"),
            format!("first([{lambda}])({x}{args})"),
            format!("({lambda}) as @f; @f({x}{args})"),
            format!("({lambda}) as @f; {x} | @f({options})"),
            format!("({lambda}) as @f; {x} | @f(_{args})"),
            format!("[['f',{lambda}]] as @m; {x} | @m:f({options})"),
            format!("first([{lambda}]) as @f; {x} | @f(_{args})"),
        ] {
            check(&source, expected.clone());
        }
        cases += 1;
        // A distinct value at each written position exposes argument swaps.
        let value = 19 + 5 * given.iter().flatten().count() as i64;
        for (i, key) in ["a", "b", "丙", "d"].iter().enumerate() {
            if given[i].is_none() {
                let mut next = given;
                next[i] = Some(value);
                pending.push((format!("{args},{key}={value}"), next));
            }
        }
    }
    assert_eq!(cases, 1 + 4 + 12 + 24 + 24);
}

#[test]
fn a_wide_signature_matches_reversed_keys_without_inheriting_previous_values() {
    let n = 1024;
    let parameters = (0..n)
        .map(|i| format!("p{i}={i}"))
        .collect::<Vec<_>>()
        .join(",");
    let arguments = (0..n)
        .rev()
        .map(|i| format!("p{i}={}", i + 1))
        .collect::<Vec<_>>()
        .join(",");
    for f in [
        format!("({parameters})=>@p0+@p1023"),
        format!("first([({parameters})=>@p0+@p1023])"),
    ] {
        check(
            &format!("({f}) as @f; [@f({arguments}),@f()]"),
            pair(1025, 1023),
        );
    }
}

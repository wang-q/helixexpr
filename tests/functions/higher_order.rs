use super::{
    errors::{Stage::*, fails_on},
    support::check,
};
use helixexpr::{Kind::*, Value, Value::*, parse, parse_with_functions};
use test_case::test_case;

#[test_case("all(x=>@x>0)", Bool(true))]
#[test_case("any(x=>@x==3)", Bool(true))]
#[test_case("map(x=>@x+1)", ints(&[6,4,2]))]
#[test_case("filter(x=>@x<4)", ints(&[3,1]))]
#[test_case("filter_index(x=>@x<4)", ints(&[1,2]))]
#[test_case("flat_map(x=>[@x,@x])", ints(&[5,5,3,3,1,1]))]
#[test_case("group_by(x=>'a')", List([List([Text("a".into()),ints(&[5,3,1])].into())].into()))]
#[test_case("partition(x=>@x==3)", List([ints(&[3]), ints(&[5,1])].into()))]
#[test_case("sort_by(x=>@x)", ints(&[1,3,5]))]
#[test_case("reduce(10,(a,x)=>@a-@x)", Int(1))]
#[test_case("scan(10,(a,x)=>@a-@x)", ints(&[5,2,1]))]
#[test_case("take_while(x=>@x>1)", ints(&[5,3]))]
fn descending_range_matches_a_saved_list(call: &str, expected: Value) {
    for input in ["range(5,0,-2)", "range(5,0,-2) as @xs; @xs"] {
        check(&format!("{input} | {call}"), expected.clone());
    }
}

fn ints(items: &[i64]) -> Value {
    List(items.iter().copied().map(Int).collect())
}

#[test_case("range(3) | map(_,x=>@x)", ints(&[0,1,2]); "explicit pipe")]
#[test_case("(x=>@x) as @f; map(range(3),@f)", ints(&[0,1,2]); "stored callback")]
#[test_case("map(range(3),x=>last(range(@x)))", List([Null,Int(0),Int(1)].into()); "nested range")]
#[test_case("map(range(2),x=>y=>@x+@y) as @fs; first(@fs)(5)+last(@fs)(5)", Int(11); "escaping closures")]
fn range_consumers(source: &str, expected: Value) {
    check(source, expected);
}

#[test_case("any(range(9007199254740991.0,9007199254740996,1),x=>true)", Domain; "later float fails before first match")]
#[test_case("reduce(range(1,3,0),int('bad'),1)", Domain; "invalid step before seed and callback")]
#[test_case("first(range(0,9223372036854775807))", Limit; "excess length even for first")]
fn range_validation_precedes_the_consumer(source: &str, kind: helixexpr::Kind) {
    fails_on(source, Eval, kind, "range");
}

#[test_case("map(range(3),x=>@x)", "range", Int(3), ints(&[8]), ints(&[8]); "inner range is a host call")]
#[test_case("len(range(3))", "range", Int(3), ints(&[8]), Int(1); "query reads host result")]
#[test_case("range(3) | first()", "first", ints(&[0,1,2]), Int(8), Int(8); "outer query receives a real list")]
fn range_with_a_host_override(
    source: &str,
    name: &str,
    argument: Value,
    returned: Value,
    expected: Value,
) {
    let p = parse_with_functions(source, &[(name, 1)])
        .unwrap()
        .bind(&[])
        .unwrap();
    for program in [&p, &p.optimized()] {
        let mut calls = 0;
        let result = program.eval_with(&[], &mut |callee, args| {
            calls += 1;
            assert_eq!(callee, name);
            assert_eq!(args, std::slice::from_ref(&argument));
            Ok(returned.clone())
        });
        assert_eq!(result, Ok(Some(expected.clone())));
        assert_eq!(calls, 1);
    }
}

#[test_case(r#"group_by(@xs,x=>first(@x))"#; "ordinary")]
#[test_case(r#"@xs | group_by(x=>first(@x))"#; "implicit pipe")]
#[test_case(r#"@xs | group_by(_,first([x=>first(@x)]))"#; "explicit pipe with function value")]
fn groups_retain_records_duplicates_and_first_seen_order(call: &str) {
    let src =
        format!(r#"[["中",2],["a",3],["中",2],["",null],["中",4]] as @xs; {call}"#);
    let pair = |k: &str, v: Value| List([Text(k.into()), v].into());
    check(
        &src,
        List(
            [
                pair(
                    "中",
                    List(
                        [pair("中", Int(2)), pair("中", Int(2)), pair("中", Int(4))]
                            .into(),
                    ),
                ),
                pair("a", List([pair("a", Int(3))].into())),
                pair("", List([pair("", Null)].into())),
            ]
            .into(),
        ),
    );
}

#[test_case("group_by([],x=>1)", List([].into()); "empty skips key body")]
#[test_case("group_by(null,1)", Null; "null skips dynamic callable check")]
#[test_case("group_by([null],x=>'ok'):ok", List([Null].into()); "null item")]
#[test_case("lookup(group_by(['01','1','01'],x=>@x),'01')", List(vec![Text("01".into());2].into()); "text identifiers")]
#[test_case("first(group_by([x=>@x+2],x=>'f'):f)(3)", Int(5); "function as a record")]
fn group_values(source: &str, expected: Value) {
    check(source, expected);
}

#[test_case("group_by([1],x=>@x)", Eval, Type, "group_by"; "numeric key")]
#[test_case("['中',null] | group_by(x=>@x)", Eval, Type, "group_by"; "null key after a valid one")]
#[test_case("group_by([],1)", Eval, Type, "group_by"; "empty validates callback type")]
#[test_case("group_by([],first([(x,y)=>@x]))", Eval, Arity, "group_by"; "dynamic key arity")]
#[test_case("if(true,1,group_by(null,(x,y)=>@x))", Check, Arity, "group_by"; "static key arity")]
#[test_case("group_by([])", Check, Arity, "group_by"; "missing callback")]
#[test_case("group_by([1,2,3],x=>fmt('%(:180000)',@x))", Eval, Limit, "group_by"; "group keys consume budget")]
fn invalid_grouping(
    source: &str,
    stage: super::errors::Stage,
    kind: helixexpr::Kind,
    token: &str,
) {
    fails_on(source, stage, kind, token);
}

#[test_case(1000,1000; "one item per key")]
#[test_case(10000,100; "many nonadjacent items")]
fn grouped_totals_fit_the_shared_budget(n: i64, k: i64) {
    let source = format!(
        "map(range({n}),i=>[str(@i%{k}),1]) | group_by(p=>first(@p)) | map(g=>[first(@g),last(@g) | map(p=>last(@p)) | sum()])"
    );
    check(
        &source,
        List(
            (0..k)
                .map(|i| List([Text(i.to_string().into()), Int(n / k)].into()))
                .collect(),
        ),
    );
}

#[test]
fn grouping_error_leaves_the_last_committed_state() {
    let e = parse("default(@__n,0)+1 as @__n; group_by([@1],x=>@x)").unwrap();
    for optimized in [false, true] {
        let s = helixexpr::Session::new(&e, &["v"], &[]).unwrap();
        let mut s = if optimized { s.optimized() } else { s };
        s.eval_fields(&[b"A"], 1, "a").unwrap();
        let err = s.eval_fields(&[b"1"], 2, "a").unwrap_err();
        assert_eq!((err.kind, err.span), (Type, 27..35));
        assert_eq!(s.get("__n"), Some(&Int(1)));
        s.eval_fields(&[b"B"], 2, "a").unwrap();
        assert_eq!(s.get("__n"), Some(&Int(2)));
    }
}

#[test_case("scan(@xs,18,(a,x)=>@a/@x)"; "ordinary")]
#[test_case("@xs | scan(18,(a,x)=>@a/@x)"; "implicit pipe")]
#[test_case("@xs | scan(_,18,first([(a,x)=>@a/@x]))"; "explicit pipe and function value")]
fn scan_keeps_each_new_accumulator(call: &str) {
    check(
        &format!("[3,2] as @xs; {call}"),
        List([Float(6.0), Float(3.0)].into()),
    );
}

#[test_case("scan([],5,(a,x)=>int('bad'))", List([].into()); "empty skips body and seed")]
#[test_case("scan(null,5,1)", Null; "null evaluates seed but returns null")]
#[test_case("scan([1,2,3],[],(a,x)=>concat(@a,[@x]))", List([List([Int(1)].into()),List([Int(1),Int(2)].into()),List([Int(1),Int(2),Int(3)].into())].into()); "array snapshots")]
#[test_case("scan([2,3],null,(a,x)=>default(@a,1)*@x)", List([Int(2),Int(6)].into()); "null seed")]
#[test_case("scan([1,2,3],0,(a,x)=>null)", List(vec![Null;3].into()); "null results are retained")]
#[test_case("last(scan([1e16,1,-1e16],0,(a,x)=>@a+@x))", Float(0.0); "ordinary addition")]
#[test_case("sum([1e16,1,-1e16])", Float(1.0); "compensated sum")]
#[test_case("map(scan([1,2],x=>@x,(a,x)=>v=>@a(@v)+@x),f=>@f(10))", List([Int(11),Int(13)].into()); "functions capture previous step")]
fn scan_values(source: &str, expected: Value) {
    check(source, expected);
}

#[test_case("scan([1,null],0,(a,x)=>@a+@x)", Eval, Type, "+"; "addition never skips null")]
#[test_case("scan([],0,1)", Eval, Type, "scan"; "empty validates callback")]
#[test_case("scan([],1,first([x=>@x]))", Eval, Arity, "scan"; "dynamic arity")]
#[test_case("if(false,scan(null,0,x=>@x),1)", Check, Arity, "scan"; "known arity in skipped branch")]
#[test_case("scan([1],(a,x)=>@x)", Check, Arity, "scan"; "missing seed")]
#[test_case("scan([1,2,3],0,(a,x)=>fmt('%(:340000)',@x))", Eval, Limit, "fmt"; "constructing accumulators consumes budget")]
fn scan_errors(
    source: &str,
    stage: super::errors::Stage,
    kind: helixexpr::Kind,
    token: &str,
) {
    fails_on(source, stage, kind, token);
}

#[test]
fn scan_and_reduce_agree_on_the_last_step() {
    let source = "(a,x)=>@a*10+@x";
    check(
        &format!("({source}) as @f; last(scan([3,2,5],7,@f))==reduce([3,2,5],7,@f)"),
        Bool(true),
    );
}

#[test]
fn ten_thousand_integer_prefixes_fit_the_work_budget() {
    check(
        "scan(range(10000),0,(a,x)=>@a+@x)",
        List((0..10000).map(|i| Int(i * (i + 1) / 2)).collect()),
    );
}

#[test_case("any([1,'bad'],x=>int(@x)>0)",Bool(true); "any stops at first true")]
#[test_case("[0,'bad'] | all(x=>int(@x)>0)",Bool(false); "all stops at first false")]
#[test_case("[0,null,'0'] | any(first([x=>@x]))",Bool(true); "any uses truthiness and a function value")]
#[test_case("['0',[0],1] | all(_,first([x=>@x]))",Bool(true); "all accepts non boolean values")]
#[test_case("any([0,[],false,'',null],x=>@x)",Bool(false); "no matches")]
#[test_case("all([true,1,null],x=>@x)",Bool(false); "missing last item")]
#[test_case("any([],x=>int('bad'))",Bool(false); "empty any")]
#[test_case("all([],x=>int('bad'))",Bool(true); "empty all")]
#[test_case("any(null,1)",Null; "missing any input")]
#[test_case("all(null,1)",Null; "missing all input")]
#[test_case("any([1,2],x=>if(@x==1,true,range(1000001)))",Bool(true); "skip expensive second callback")]
fn predicate_values(source: &str, expected: Value) {
    check(source, expected);
}

#[test_case("any(['bad',1],x=>int(@x)>0)", Eval, Type, "int"; "first error precedes true")]
#[test_case("all(['bad',0],x=>int(@x)>0)", Eval, Type, "int"; "first error precedes false")]
#[test_case("any([1,int('bad')],x=>@x)", Eval, Type, "int"; "array built before any")]
#[test_case("all([0,int('bad')],x=>@x)", Eval, Type, "int"; "array built before all")]
#[test_case("any([],1)", Eval, Type, "any"; "empty still requires a predicate")]
#[test_case("all([],first([(a,b)=>@a]))", Eval, Arity, "all"; "empty checks dynamic arity")]
#[test_case("if(false,any(null,(a,b)=>@a),1)", Check, Arity, "any"; "known arity in skipped branch")]
#[test_case("all([1])", Check, Arity, "all"; "missing predicate")]
#[test_case("any([1,2],x=>if(true,1,missing()))", Check, UnknownName, "missing"; "static call check")]
#[test_case("all([0,1],x=>if(@x,@missing,0))", Bind, UnknownName, "@missing"; "input binding precedes short circuit")]
fn predicate_errors(
    source: &str,
    stage: super::errors::Stage,
    kind: helixexpr::Kind,
    token: &str,
) {
    fails_on(source, stage, kind, token);
}

#[test_case("any([1],2,3)"; "ordinary")]
#[test_case("[1] | any(2,3)"; "implicit pipe")]
#[test_case("2 | any([1],_,3)"; "explicit pipe")]
fn host_override_uses_its_own_signature_for_an_array_function(source: &str) {
    let program = parse_with_functions(source, &[("any", 3)])
        .unwrap()
        .bind(&[])
        .unwrap();
    for program in [&program, &program.optimized()] {
        let mut calls = 0;
        let result = program.eval_with(&[], &mut |name, args| {
            calls += 1;
            assert_eq!(name, "any");
            assert_eq!(args, [List([Int(1)].into()), Int(2), Int(3)]);
            Ok(Int(73))
        });
        assert_eq!(result, Ok(Some(Int(73))));
        assert_eq!(calls, 1);
    }
}

#[test]
fn scan_keeps_accumulators_without_rebuilding_them() {
    check(
        "map(scan([1,2,3],0,(a,x)=>fmt('%(:180000)',@x)),s=>len(@s))",
        List([Int(180000), Int(180000), Int(180000)].into()),
    );
}

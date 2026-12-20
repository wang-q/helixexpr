use super::{
    errors::{Stage::*, fails_on},
    support::check,
};
use helixexpr::{Kind::*, Value, Value::*, parse};
use test_case::test_case;

#[test_case(r#"group_by(@xs,x=>first(@x))"#; "ordinary")]
#[test_case(r#"@xs.group_by(x=>first(@x))"#; "method")]
#[test_case(r#"@xs | group_by(x=>first(@x))"#; "implicit pipe")]
#[test_case(r#"@xs | group_by(_,first([x=>first(@x)]))"#; "explicit pipe with function value")]
fn groups_retain_records_duplicates_and_first_seen_order(call: &str) {
    let src =
        format!(r#"[["中",2],["a",3],["中",2],["",null],["中",4]] as @xs; {call}"#);
    let pair = |k: &str, v: Value| List(vec![Text(k.into()), v]);
    check(
        &src,
        List(vec![
            pair(
                "中",
                List(vec![
                    pair("中", Int(2)),
                    pair("中", Int(2)),
                    pair("中", Int(4)),
                ]),
            ),
            pair("a", List(vec![pair("a", Int(3))])),
            pair("", List(vec![pair("", Null)])),
        ]),
    );
}

#[test_case("group_by([],x=>1)", List(vec![]); "empty skips key body")]
#[test_case("group_by(null,1)", Null; "null skips dynamic callable check")]
#[test_case("group_by([null],x=>'ok'):ok", List(vec![Null]); "null item")]
#[test_case("lookup(group_by(['01','1','01'],x=>@x),'01')", List(vec![Text("01".into());2]); "text identifiers")]
#[test_case("first(group_by([x=>@x+2],x=>'f'):f)(3)", Int(5); "function as a record")]
fn group_values(source: &str, expected: Value) {
    check(source, expected);
}

#[test_case("group_by([1],x=>@x)", Eval, Type, "group_by"; "numeric key")]
#[test_case("['中',null].group_by(x=>@x)", Eval, Type, "group_by"; "null key after a valid one")]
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
                .map(|i| List(vec![Text(i.to_string()), Int(n / k)]))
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

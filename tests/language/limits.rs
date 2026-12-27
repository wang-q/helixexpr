use helixexpr::{Kind::*, Session, Value::*, parse};
use test_case::test_case;

use crate::errors::{Stage::*, fails_at};
use crate::support::check;

#[test]
fn short_circuit_with_exactly_enough_work_for_the_first_item() {
    check("any(range(0,999994),x=>true)", Bool(true));
}

#[test_case(999995, 23..27; "first callback body")]
#[test_case(999996, 0..3; "first visit")]
#[test_case(1000000, 4..9; "complete range before iteration")]
fn short_circuit_still_pays_for_the_full_range(n: usize, span: std::ops::Range<usize>) {
    fails_at(&format!("any(range(0,{n}),x=>true)"), Eval, Limit, span);
}

#[test_case("1+".repeat(200) + "1", 193..194; "term depth")]
#[test_case("- ".repeat(150) + "1", 194..195; "prefix depth")]
fn depth_limit(source: String, span: std::ops::Range<usize>) {
    fails_at(&source, Grammar, Limit, span);
}

#[test]
fn depth_limit_counts_nested_additions_not_list_items() {
    let chain = "1+".repeat(96) + "1";
    let sum = format!("sum([{}])", ["1"; 98].join(","));
    for (source, expected) in [(&chain, 97), (&sum, 98)] {
        let p = parse(source).unwrap().bind(&[]).unwrap();
        for q in [&p, &p.optimized()] {
            assert_eq!(q.eval(&[]), Ok(Some(Int(expected))));
        }
    }
    let e = parse(&(chain + "+1")).unwrap_err();
    assert_eq!((e.kind, e.span), (Limit, 193..194));
}

#[test_case(200; "two hundred pairs")]
#[test_case(10000; "ten thousand pairs")]
fn redundant_parentheses(count: usize) {
    let source = format!("{}1{}", "(".repeat(count), ")".repeat(count));
    check(&source, Int(1));
}

#[test_case(r#"len(map(range(0,1001),i=>"TEXT"))"#, 1001; "literal")]
#[test_case(r#""TEXT" as @s; len(map(range(0,1001),i=>@s))"#, 1001; "variable")]
#[test_case(r#"len(map(range(0,1001),i=>if(true,"TEXT",null)))"#, 1001; "constant conditional")]
#[test_case(r#"len(map(range(0,33),i=>map(range(0,31),j=>"TEXT")))"#, 33; "nested callbacks")]
#[test_case(r#""TEXT" as @s; len(map(range(0,1001),i=>if(true,"TEXT",@s)))"#, 1001; "unselected slot read")]
#[test_case(r#""TEXT" as @s; len(map(range(0,1001),i=>if(false,"TEXT",@s)))"#, 1001; "selected slot read")]
#[test_case(r#""TEXT" as @s; (i=>@s) as @f; len(map(range(0,1001),@f))"#, 1001; "captured text")]
#[test_case(r#"len(map(range(0,1001),i=>str:upper("a")))"#, 1001; "small computed value")]
fn reading_a_text_value_has_fixed_cost(source: &str, count: i64) {
    check(&source.replace("TEXT", &"a".repeat(1000)), Int(count));
}

#[test_case("str:len", 1000; "character length")]
#[test_case("str:byte_len", 2665; "byte length")]
fn cached_lengths_are_independent_of_the_source_of_text(function: &str, expected: i64) {
    let text = "a中😀".repeat(333) + "b";
    let source = format!(
        r#""{text}" as @s; all(range(0,1001),i=>{function}(if(@1,"{text}",@s)) == {expected})"#
    );
    let p = parse(&source).unwrap().bind_row(&["flag"], &[]).unwrap();
    for program in [&p, &p.optimized()] {
        for flag in ["1", "0"] {
            assert_eq!(program.eval_row(&[flag]), Ok(Some(Bool(true))));
        }
    }
}

#[test_case("n=>@x;", false; "unused lambda statement")]
#[test_case("n=>@x", true; "returned lambda captures")]
#[test_case("if(true,n=>@x,null);", false; "selected branch constructs a closure")]
fn capturing_a_large_text_shares_its_storage(tail: &str, returned: bool) {
    let source = format!(r#"fmt("%(:500001)",0) as @x; {tail}"#);
    let p = parse(&source).unwrap().bind(&[]).unwrap();
    for p in [&p, &p.optimized()] {
        for result in [p.eval(&[]).unwrap(), p.eval_detailed(&[]).unwrap()] {
            assert_eq!(result.is_some(), returned);
            if let Some(value) = result {
                let Lambda(f) = value else {
                    panic!("expected a closure")
                };
                let Text(s) = f.call(vec![Null]).unwrap() else {
                    panic!("expected text")
                };
                assert_eq!(s.len(), 500001);
            }
        }
    }
}

#[test_case("range(0,1000) as @a; len(map(range(0,1001),i=>@a))", 1001; "reuse a list")]
#[test_case("range(0,1000) as @a; sum(map(range(0,1001),i=>len(@a)))", 1001000; "read a list length")]
#[test_case("range(0,1000) as @a; sum(map(range(0,1001),i=>nth(@a,1)))", 1001; "select one item")]
#[test_case("range(0,1000) as @a; count(scan(range(0,1001),@a,(a,i)=>@a))", 1001; "save the same accumulator")]
#[test_case("range(0,1000) as @a; count(map(range(0,1001),i=>any(@a,x=>true)))", 1001; "stop at the first item")]
fn using_a_shared_array_does_not_walk_all_items(source: &str, expected: i64) {
    check(source, Int(expected));
}

#[test_case(r#"len(map(range(0,1001),i=>str:wordcount("TEXT")))"#, "str:wordcount"; "literal scan")]
#[test_case(r#""TEXT" as @s; len(map(range(0,1001),i=>str:wordcount(@s)))"#, "str:wordcount"; "slot scan")]
#[test_case(r#""TEXT" as @s; len(map(range(0,1001),i=>str:contains(@s,"z")))"#, "str:contains"; "substring search")]
#[test_case(r#"len(map(range(0,1001),i=>str:substr("TEXT",0)))"#, "str:substr"; "new substring")]
#[test_case("len(reverse(range(0,600000)))", "reverse"; "new order")]
#[test_case("range(0,1000) as @a; len(flat_map(range(0,1000),i=>@a))", "flat_map"; "expand arrays")]
#[test_case("range(0,1000) as @a; len(map(range(0,1001),i=>sum(@a)))", "sum"; "sum all items")]
fn data_processing_charges_the_operation(source: &str, token: &str) {
    let source = source.replace("TEXT", &"a".repeat(1000));
    let at = source.find(token).unwrap();
    fails_at(&source, Eval, Limit, at..at + token.len());
}

#[test]
fn reject_oversized_seed() {
    let e = parse("@__x").unwrap();
    let err = Session::new(&e, &[], &[("__x", Text("x".repeat(1_000_000).into()))])
        .err()
        .unwrap();
    assert_eq!((err.kind, err.span), (Limit, 0..4));
}

#[test_case("len(@a)", 2; "read root only")]
#[test_case("len(first(@a))", 2; "select one branch")]
#[test_case("count(reverse(@a))", 2; "reorder two references")]
#[test_case("count(flatten(@a))", 4; "expand one level")]
fn bounded_access_to_deep_shared_values(tail: &str, expected: i64) {
    let source = format!("reduce(range(0,80),1,(a,x)=>[@a,@a]) as @a; {tail}");
    check(&source, Int(expected));
}

#[test_case("window([1,@deep,2],1,step=2)==[[1],[2]]"; "gap between full windows")]
#[test_case("last(window([1,2,@deep],2,step=2))==[1,2]"; "tail after a full window")]
#[test_case("(window([1,@deep],1,step=2) | map(w=>first(@w)))==[1]"; "skipped item before mapping")]
#[test_case("is_empty(window([@deep],2,step=2))"; "no full window")]
#[test_case("last(zip([1,@deep],[2]))==[1,2]"; "zip ignores the deep tail of the first column")]
#[test_case("(zip([1],[2,3],[4,@deep]) | map(p=>sum(@p)))==[7]"; "zip ignores the deep tail of the last column")]
#[test_case("is_empty(zip([@deep],null))"; "no complete rows")]
#[test_case("(window([1,@deep,2],1,step=2) | map([x]=>@x))==[1,2]"; "unpack skipped windows")]
#[test_case("(zip([1,@deep],[2]) | map([x,y]=>@x+@y))==[3]"; "unpack only the common prefix")]
fn skipped_items_do_not_increase_result_depth(tail: &str) {
    let source = format!("reduce(range(0,95),null,(a,x)=>[@a]) as @deep; {tail}");
    check(&source, Bool(true));
}

#[test_case("@a == @a", "=="; "equality")]
#[test_case("str(@a)", "str"; "render")]
#[test_case("sort(@a)", "sort"; "sort keys")]
#[test_case("sort_by(@a,x=>@x)", "sort_by"; "callback keys")]
#[test_case("collect_by(@a,x=>@x)", "collect_by"; "nested grouping keys")]
#[test_case("chunk_by(@a,x=>@x)", "chunk_by"; "adjacent keys")]
#[test_case("unique(@a)", "unique"; "unique keys")]
#[test_case("frequency(@a)", "frequency"; "frequency keys")]
#[test_case("contains(@a,1)", "contains"; "membership")]
fn full_traversals_stop_before_expanding_shared_values(tail: &str, token: &str) {
    let source = format!("reduce(range(0,80),1,(a,x)=>[@a,@a]) as @a; {tail}");
    let at = source.find(token).unwrap();
    fails_at(&source, Eval, Limit, at..at + token.len());
}

#[test_case("reduce(range(0,95),null,(a,x)=>[@a]) as @deep; list(()=>@deep)", "list"; "list wraps a closure at maximum depth")]
#[test_case("reduce(range(0,97),null,(a,x)=>[@a])", "["; "grow one level per iteration")]
#[test_case("scan(range(0,96),null,(a,x)=>[@a])", "scan"; "scan adds a result level")]
#[test_case("collect_by(reduce(range(0,96),null,(a,x)=>[@a]),x=>1)", "collect_by"; "groups add two result levels")]
#[test_case("chunk_by(reduce(range(0,96),null,(a,x)=>[@a]),x=>1)", "chunk_by"; "chunks add a result level")]
#[test_case("window(reduce(range(0,96),null,(a,x)=>[@a]),1)", "window"; "window add a result level")]
#[test_case("zip([0],reduce(range(0,96),null,(a,x)=>[@a]))", "zip"; "zip adds a result level")]
#[test_case("frequency(reduce(range(0,96),null,(a,x)=>[@a]))", "frequency"; "counted pairs add a result level")]
#[test_case("window(reduce(range(0,96),null,(a,x)=>[@a]),1) | map([x]=>0)", "window"; "window depth before unpacking")]
#[test_case("zip([0],reduce(range(0,96),null,(a,x)=>[@a])) | any([x,y]=>true)", "zip"; "zip depth before unpacking")]
fn construction_obeys_value_depth_even_without_recursive_calls(
    source: &str,
    token: &str,
) {
    let at = source.find(token).unwrap();
    fails_at(source, Eval, Limit, at..at + token.len());
}

#[test_case("null", Ok(helixexpr::Value::Null); "missing base ignores exponent")]
#[test_case("'bad'", Err(Type); "invalid base precedes exponent")]
#[test_case("2", Err(Limit); "converting an exponent scans text")]
fn power_only_charges_the_conversions_it_performs(
    base: &str,
    expected: Result<helixexpr::Value, helixexpr::Kind>,
) {
    let code = format!(r#"fmt("%(:500001)",0) as @s; pow({base},@s)"#);
    let at = code.find("pow").unwrap();
    let p = parse(&code).unwrap().bind(&[]).unwrap();
    let expected = expected.map(Some).map_err(|kind| helixexpr::Error {
        kind,
        span: at..at + 3,
    });
    for q in [&p, &p.optimized()] {
        assert_eq!(q.eval(&[]), expected);
    }
}

#[test_case("str:regex_match(@s,'[')", Domain; "invalid pattern precedes subject scan")]
#[test_case("str:regex_extract(@s,'a',group=-1)", Bounds; "negative capture number")]
#[test_case("str:regex_extract(@s,'a',group=1.5)", Domain; "fractional capture number")]
#[test_case("str:regex_replace(@s,'a',1)", Type; "invalid replacement")]
#[test_case("str:regex_replace(@s,'[',1)", Domain; "pattern before replacement")]
#[test_case("date:format(1,@s)", Type; "wrong date type precedes format scan")]
#[test_case("date:floor(1,@s)", Type; "wrong date type precedes unit scan")]
#[test_case("date:floor(date:make(2024,1,1),@s)", Limit; "scan the unit before rejecting its name")]
#[test_case("str:regex_extract(@s,'a',group=1)", Limit; "valid capture number requires a scan")]
#[test_case("date:format(date:from_rfc3339('2024-01-01T00:00:00Z'),@s)", Limit; "valid date requires a format scan")]
fn validation_before_a_scan_keeps_the_first_error(call: &str, kind: helixexpr::Kind) {
    let prefix = r#"fmt("%(:500001)",0) as @s; "#;
    let source = format!("{prefix}{call}");
    let start = prefix.len();
    fails_at(&source, Eval, kind, start..start + call.find('(').unwrap());
}

#[test]
fn invalid_rfc3339_text_precedes_format_scan() {
    let prefix = r#"fmt("%(:500001)",0) as @s; "#;
    let source = format!("{prefix}date:format(date:from_rfc3339('bad'),@s)");
    let start = prefix.len() + "date:format(".len();
    fails_at(
        &source,
        Eval,
        Domain,
        start..start + "date:from_rfc3339".len(),
    );
}

#[test_case("abs(", ")", "@x"; "one argument")]
#[test_case("max(0,", ")", "0"; "two arguments")]
fn eager_calls_reach_the_depth_limit_without_losing_the_innermost_span(
    prefix: &str,
    suffix: &str,
    token: &str,
) {
    let n = helixexpr::MAX_DEPTH;
    let source = format!("{}@x{}", prefix.repeat(n), suffix.repeat(n));
    let p = parse(&source).unwrap().bind(&["x"]).unwrap();
    for q in [&p, &p.optimized()] {
        assert_eq!(q.eval(&[Int(1)]), Ok(Some(Int(1))));
    }
    let deeper = format!("{prefix}{source}{suffix}");
    let error = parse(&deeper).unwrap_err();
    let start = deeper.rfind(token).unwrap();
    assert_eq!(
        (error.kind, error.span),
        (Limit, start..start + token.len())
    );
}

#[test]
fn recursive_defaults_share_the_function_call_depth_limit() {
    let source = "((self,n,k=if(@n>0,@self(@self,@n-1),0))=>@k) as @f; ";
    check(&format!("{source}@f(@f,2)"), Int(0));
    check(&format!("{source}@f(@f,150,k=null)"), Null);
    fails_at(&format!("{source}@f(@f,150)"), Eval, Limit, 14..16);
}

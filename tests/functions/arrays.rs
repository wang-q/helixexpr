use helixexpr::{Error, Kind, Kind::*, Value, Value::*, parse};
use test_case::test_case;

use crate::errors::{Stage, Stage::*, fails_at, fails_at_call, fails_on};
use crate::support::{both, check, values};

#[test_case("slice([1,2,3],1,end=3)", vec![Int(2), Int(3)]; "slice half open interval")]
#[test_case("[1,2,3] | slice(2)", vec![Int(3)]; "slice piped start")]
#[test_case("slice([1],2)", vec![]; "slice past end")]
#[test_case("slice([1,2],1,end=0)", vec![]; "slice inverted bounds")]
#[test_case("slice([1],0,end=10)", vec![Int(1)]; "slice clamps end")]
#[test_case("slice([1],-1)", vec![Int(1)]; "slice negative start")]
#[test_case("slice([1],-0.0)", vec![Int(1)]; "slice negative floating zero")]
fn slices(source: &str, expected: Vec<Value>) {
    check(source, List(expected.into()));
}

#[test_case("window([],1)", vec![]; "empty input")]
#[test_case("window([null],1)", vec![List([Null].into())]; "null occupies one position")]
#[test_case("window([1,2],2.0)", vec![List([Int(1),Int(2)].into())]; "exact length with a float width")]
#[test_case("window([1,2],9223372036854775807)", vec![]; "larger than any input")]
#[test_case("window([1,2,3],2,step=9223372036854775807)", vec![List([Int(1),Int(2)].into())]; "huge step keeps the first window")]
#[test_case("window([1,2,3,4,5,6],3,step=2.0)", vec![List([Int(1),Int(2),Int(3)].into()),List([Int(3),Int(4),Int(5)].into())]; "overlap with an integral float step")]
#[test_case("[1,2,3,4,5] | window(2,step=2)", vec![List([Int(1),Int(2)].into()),List([Int(3),Int(4)].into())]; "disjoint windows drop the short tail")]
#[test_case("3 | window(['中',null,1,4,5],2,step=_)", vec![List([Text("中".into()),Null].into()),List([Int(4),Int(5)].into())]; "gaps between windows")]
#[test_case("[1,2,3] | window(_,2)", vec![List([Int(1),Int(2)].into()),List([Int(2),Int(3)].into())]; "default step with an explicit receiver")]
#[test_case("[8,5,9,9] | window(2) | map(p=>last(@p)-first(@p))", vec![Int(-3),Int(4),Int(0)]; "adjacent differences")]
#[test_case("window([1,2,6,4,5],3) | map(w=>mean(@w))", vec![Float(3.),Float(4.),Float(5.)]; "moving means")]
#[test_case("window([1,null,null,4],2) | map(w=>mean(@w))", vec![Float(1.),Null,Float(4.)]; "missing observations keep their positions")]
#[test_case("window([x=>@x+1,x=>@x*2],1) | map(w=>first(@w)(3))", vec![Int(4),Int(6)]; "functions are valid payloads")]
fn full_window(source: &str, expected: Vec<Value>) {
    check(source, List(expected.into()));
}

#[test_case("[1,2,3,4,5] | window(_, 3, step=2)"; "explicit receiver")]
#[test_case("window([1,2,3,4,5], 3, step=2)"; "named step")]
#[test_case("[1,2,3,4,5] | window(3, step=2)"; "piped named step")]
#[test_case("2 | window([1,2,3,4,5], 3, step=_)"; "explicit named placeholder")]
fn window_step_spellings(source: &str) {
    check(
        source,
        List(
            [
                List([Int(1), Int(2), Int(3)].into()),
                List([Int(3), Int(4), Int(5)].into()),
            ]
            .into(),
        ),
    );
}

#[test_case("frequency([])", List([].into()); "empty array")]
#[test_case("frequency(null)", Null; "missing input")]
#[test_case("frequency([null,1,null])", List([List([Null,Int(2)].into()),List([Int(1),Int(1)].into())].into()); "null is counted")]
#[test_case("frequency(['中','', '中','甲','']) | lookup('中')", Int(2); "text pairs support lookup")]
#[test_case("frequency(['b','a','a','b','c']) | sort_by(p=>-last(@p)) | map(p=>first(@p)) | join('')",
    Text("bac".into()); "stable ties retain first occurrence")]
#[test_case("frequency(['b','a','a','b','c']) | sort_by(p=>[-last(@p),first(@p)]) | map(p=>first(@p)) | join('')",
    Text("abc".into()); "explicit tiebreaker")]
#[test_case("frequency(map(range(0,10000),i=>@i%2))",
    List([List([Int(0),Int(5000)].into()),List([Int(1),Int(5000)].into())].into()); "many repeats")]
fn counts_in_first_seen_order(source: &str, expected: Value) {
    check(source, expected);
}

#[test_case("slice(1,2)"; "slice integer")]
#[test_case("item(1,2)"; "item integer")]
#[test_case("slice(1.5,2)"; "slice float")]
#[test_case("item('上海',-1)"; "item rejects text with a valid negative index")]
#[test_case("nth('上海',2)"; "nth rejects text before bounds checking")]
#[test_case("slice('abcd',1,end=3)"; "slice rejects text")]
#[test_case("slice('上海',1.2)"; "slice rejects text before checking the index")]
fn indexing_requires_a_list(source: &str) {
    fails_at_call(source, Eval, Type);
}

#[test_case("reduce([1,2,3],0,(acc,x)=>@acc+@x)", 6; "reduce sum")]
#[test_case(
    "((a,b)=>@a+@b) as @add; [1,2] | reduce(10,@add)",
    13;
    "reduce piped callback with seed"
)]
#[test_case("((a,b)=>@a-@b) as @sub; @sub(8,3)", 5; "call binary function by name")]
#[test_case("reduce([],7,(a,b)=>1/0)", 7; "reduce empty list skips callback")]
#[test_case(
    "10 as @x; reduce([[['v',3]],[['v',4]]],@x,(x,r)=>@x+@r:v)+@x",
    27;
    "reduce shadows outer binding"
)]
#[test_case("reduce([[1,2],[3]],0,(a,x)=>reduce(@x,@a,(s,x)=>@s+@x))", 6; "reduce nested lists")]
fn reductions(source: &str, expected: i64) {
    check(source, Int(expected));
}

#[test_case("reduce([],0,(a,a)=>@a)", Grammar, Duplicate, 15..16; "reduce duplicate parameter")]
#[test_case("reduce([],0,x=>@x)", Check, Arity, 0..6; "reduce unary callback")]
#[test_case("map([],(a,b)=>@a)", Check, Arity, 0..3; "map binary callback")]
fn invalid_callbacks(
    source: &str,
    stage: Stage,
    kind: Kind,
    span: std::ops::Range<usize>,
) {
    fails_at(source, stage, kind, span);
}

#[test_case("sum([])", Int(0); "sum empty list")]
#[test_case("mean([])", Null; "mean empty list")]
#[test_case("sum([1,2,3])", Int(6); "sum integers")]
#[test_case("mean([1,2,3])", Float(2.); "mean integers")]
#[test_case(
    "mean([9007199254740993,-9007199254740992])",
    Float(0.5);
    "mean preserves large integer difference"
)]
#[test_case("sum([1,2.5])", Float(3.5); "sum mixed numbers")]
#[test_case("mean([1,2.5])", Float(1.75); "mean mixed numbers")]
#[test_case("[['xs',[3,2,1]]] as @r; min(@r:xs)", Int(1); "min association field")]
#[test_case("max([1,2.5])", Float(2.5); "max mixed numbers")]
#[test_case("min([])", Null; "min empty list")]
#[test_case(
    "max([9007199254740993,9007199254740992.0])",
    Int(9007199254740993);
    "max distinguishes large integer and float"
)]
fn statistics(source: &str, expected: Value) {
    check(source, expected);
}

#[test_case("sum(['1'])", Type; "sum text")]
#[test_case("max(['1'])", Type; "max text")]
#[test_case("sum([9223372036854775807,1])", Overflow; "sum integer overflow")]
fn invalid_statistics(source: &str, kind: Kind) {
    fails_at_call(source, Eval, kind);
}

#[test]
fn sum_bound_list() {
    let p = parse("sum(@xs)").unwrap().bind(&["xs"]).unwrap();
    for q in [&p, &p.optimized()] {
        assert_eq!(q.eval(&[List([Int(1), Int(2)].into())]), Ok(Some(Int(3))));
    }
}

fn check_array_sources(
    expr: &str,
    literal: &str,
    xs: Value,
    expected: impl Fn(&str) -> Result<Value, Error>,
) {
    let args = [
        xs.clone(),
        List([List([Text("xs".into()), xs].into())].into()),
    ];
    for input in ["@xs", "@row:xs", literal] {
        let source = expr.replace("@xs", input);
        let p = parse(&source).unwrap().bind(&["xs", "row"]).unwrap();
        let want = expected(&source).map(Some);
        for q in [&p, &p.optimized()] {
            values::same(&q.eval(&args), &want, &source);
        }
    }
}

#[test_case("slice(@xs,1)", List([Int(3)].into()); "slice")]
#[test_case("window(@xs,2) | map(w=>sum(@w))", List([Int(5)].into()); "window input")]
#[test_case("chunk_by(@xs,x=>true) | first()", List([Int(2),Int(3)].into()); "chunk input")]
#[test_case("collect_by(@xs,x=>true) | first() | last()", List([Int(2),Int(3)].into()); "collect input")]
#[test_case("frequency(@xs) | map(p=>last(@p))", List([Int(1),Int(1)].into()); "frequency input")]
#[test_case("sum(@xs)", Int(5); "sum")]
#[test_case("mean(@xs)", Float(2.5); "mean")]
#[test_case("min(@xs)", Int(2); "min")]
#[test_case("max(@xs)", Int(3); "max")]
#[test_case("reduce(@xs,1,(a,x)=>@a*@x)", Int(6); "reduce")]
#[test_case("fmt('%(2) %() %%',first(@xs),last(@xs))", Text("3 2 %".into()); "fmt first and last")]
fn array_operations_share_input_rules(expr: &str, expected: Value) {
    check_array_sources(expr, "[2,3]", List([Int(2), Int(3)].into()), |_| {
        Ok(expected.clone())
    });
}

#[test_case("slice(@xs,NaN)", Domain, "slice"; "slice nan start")]
#[test_case("item(@xs,-3)", Bounds, "item"; "item outside list")]
#[test_case("nth(@xs,Inf)", Domain, "nth"; "nth infinite index")]
#[test_case("replace_nth(@xs,-3,1)", Bounds, "replace_nth"; "replace_nth outside list")]
#[test_case("sum(@xs)", Type, "sum"; "sum text element")]
#[test_case("mean(@xs)", Type, "mean"; "mean text element")]
#[test_case("min(@xs)", Type, "min"; "min text element")]
#[test_case("max(@xs)", Type, "max"; "max text element")]
#[test_case("reduce(@xs,0,(a,x)=>@a+@x)", Type, "+"; "reduce addition")]
#[test_case("fmt('%(2)',first(@xs))", Arity, "fmt"; "fmt absent second argument")]
fn failures_keep_the_operator_location_across_input_sources(
    expr: &str,
    kind: Kind,
    token: &str,
) {
    let xs = List([Int(1), Text("bad".into())].into());
    check_array_sources(expr, "[1,'bad']", xs, |source| {
        let at = source.find(token).unwrap();
        Err(Error {
            kind,
            span: at..at + token.len(),
        })
    });
}

#[test]
fn explicit_format_arguments() {
    check(
        "fmt('%[2] %{1} %()', '001', '中文')",
        Text("中文 001 001".into()),
    );
}

#[test_case("fmt()", Check, Arity; "fmt missing template")]
#[test_case("fmt('%()')", Eval, Arity; "fmt missing data")]
#[test_case("fmt('%(0)',2)", Eval, Bounds; "fmt zero index")]
#[test_case("fmt('%(x)',1)", Eval, Syntax; "fmt invalid index")]
#[test_case("fmt('%(@x+1)',1)", Check, Syntax; "fmt expression in name")]
#[test_case("fmt('%')", Eval, Syntax; "fmt dangling percent")]
#[test_case("fmt('%()',[])", Eval, Type; "fmt list argument")]
fn invalid_format_arguments(source: &str, stage: Stage, kind: Kind) {
    fails_at(source, stage, kind, 0..3);
}

#[test_case("item(@xs,@i)", 7..11; "item call")]
#[test_case("nth(@xs,@i)", 7..10; "nth call")]
#[test_case("@xs | nth(@i)", 13..16; "piped nth")]
fn array_access_rejects_fractional_bound_indices(
    expr: &str,
    span: std::ops::Range<usize>,
) {
    let source = format!("'中'; {expr}");
    let p = parse(&source).unwrap().bind(&["xs", "i"]).unwrap();
    let xs = List([Int(10), Int(20), Int(30)].into());
    for q in [&p, &p.optimized()] {
        assert_eq!(
            q.eval(&[xs.clone(), Float(-0.9)]),
            Err(Error {
                kind: Domain,
                span: span.clone(),
            })
        );
        assert_eq!(q.eval(&[xs.clone(), Float(1.0)]), Ok(Some(Int(20))));
    }
}

#[test_case("item(@xs,-1.9)", "item"; "item negative fraction")]
#[test_case("nth(@xs,0.3/0.1)", "nth"; "nth division gives a noninteger float")]
#[test_case("replace_nth(@xs,-2.8,0)", "replace_nth"; "replace nth negative fraction")]
#[test_case("slice(@xs,-3.9)", "slice"; "slice fractional start")]
#[test_case("slice(@xs,-3,end=-1.1)", "slice"; "slice fractional end")]
#[test_case("take(@xs,0.5)", "take"; "take short fraction")]
#[test_case("drop(@xs,-1.9)", "drop"; "drop negative fraction")]
#[test_case("grouped(@xs,1.9)", "grouped"; "grouped fractional size")]
#[test_case("window(@xs,1.9)", "window"; "window fractional width")]
#[test_case("window(@xs,1,step=1.9)", "window"; "window fractional step")]
fn array_positions_and_sizes_reject_fractions(expr: &str, token: &str) {
    let xs = List([Int(10), Int(20), Int(30)].into());
    check_array_sources(expr, "[10,20,30]", xs, |source| {
        let start = source.find(token).unwrap();
        Err(Error {
            kind: Domain,
            span: start..start + token.len(),
        })
    });
}

#[test_case("nth(@xs,null)", Type, "nth"; "nth null index")]
#[test_case("nth(@xs,0.5)", Domain, "nth"; "nth fractional index")]
#[test_case("@xs | nth('2')", Type, "nth"; "piped nth text index")]
#[test_case("nth(@xs,NaN)", Domain, "nth"; "nth nan index")]
#[test_case("nth(@xs,9223372036854775808.0)", Overflow, "nth"; "nth index overflow")]
#[test_case("replace_nth(@xs,'2',42)", Type, "replace_nth"; "replace nth text index")]
#[test_case("replace_nth(@xs,1.1,42)", Domain, "replace_nth"; "replace nth fractional index")]
#[test_case("slice(@xs,Inf)", Domain, "slice"; "slice infinite start")]
#[test_case("slice(@xs,0,end=1e30)", Overflow, "slice"; "slice end overflow")]
#[test_case("slice(@xs,'bad',end=1e30)", Type, "slice"; "slice invalid start before invalid end")]
#[test_case("slice(@xs,0,end=1.9)", Domain, "slice"; "slice fractional end")]
#[test_case("slice(@xs,-0.5,end=1e30)", Domain, "slice"; "slice fractional start before overflowing end")]
#[test_case("grouped(@xs,'2')", Type, "grouped"; "grouped text size")]
#[test_case("grouped(@xs,0)", Domain, "grouped"; "grouped zero size")]
#[test_case("grouped(@xs,1.9)", Domain, "grouped"; "grouped fractional size")]
#[test_case("window(@xs,'2')", Type, "window"; "window text width")]
#[test_case("window(@xs,0)", Domain, "window"; "window zero width")]
#[test_case("window(@xs,-1)", Domain, "window"; "window negative width")]
#[test_case("@xs | window(1.9)", Domain, "window"; "window fractional width")]
#[test_case("window(@xs,NaN)", Domain, "window"; "window nan width")]
#[test_case("window(@xs,1e30)", Overflow, "window"; "window overflowing width")]
#[test_case("window(@xs,1,step=null)", Type, "window"; "window null step")]
#[test_case("window(@xs,1,step='2')", Type, "window"; "window text step")]
#[test_case("@xs | window(1,step=0)", Domain, "window"; "window zero step")]
#[test_case("window(@xs,1,step=-1)", Domain, "window"; "window negative step")]
#[test_case("window(@xs,1,step=1.5)", Domain, "window"; "window fractional step")]
#[test_case("window(@xs,1,step=Inf)", Domain, "window"; "window infinite step")]
#[test_case("window(@xs,1,step=NaN)", Domain, "window"; "window nan step")]
#[test_case("window(@xs,1,step=1e30)", Overflow, "window"; "window overflowing step")]
#[test_case("@xs | window(_,1,step=null)", Type, "window"; "piped named window null step")]
#[test_case("@xs | window(_,1,step='2')", Type, "window"; "piped named window text step")]
#[test_case("@xs | window(_,1,step=0)", Domain, "window"; "piped named window zero step")]
#[test_case("@xs | window(_,1,step=-1)", Domain, "window"; "piped named window negative step")]
#[test_case("@xs | window(_,1,step=1.5)", Domain, "window"; "piped named window fractional step")]
#[test_case("@xs | window(_,1,step=Inf)", Domain, "window"; "piped named window infinite step")]
#[test_case("@xs | window(_,1,step=NaN)", Domain, "window"; "piped named window nan step")]
#[test_case("@xs | window(_,1,step=1e30)", Overflow, "window"; "piped named window overflowing step")]
#[test_case("window(@xs,0,step='bad')", Domain, "window"; "width checked before step")]
#[test_case("@xs | join(_,1)", Type, "join"; "piped join numeric separator")]
#[test_case("join(@xs,null)", Type, "join"; "join null separator")]
fn validates_array_parameters_when_input_is_missing_or_empty(
    expr: &str,
    kind: Kind,
    token: &str,
) {
    let expr = format!("'中'; {expr}");
    for (literal, xs) in [("null", Null), ("[]", List([].into()))] {
        check_array_sources(&expr, literal, xs, |source| {
            let start = source.find(token).unwrap();
            Err(Error {
                kind,
                span: start..start + token.len(),
            })
        });
    }
}

#[test_case("nth(@xs,2)"; "nth")]
#[test_case("replace_nth(@xs,999,42)"; "replace nth without a length to check")]
#[test_case("slice(@xs,1.0)"; "slice without end")]
#[test_case("slice(@xs,-3,end=2)"; "slice with end")]
#[test_case("grouped(@xs,1.0)"; "grouped")]
#[test_case("window(@xs,1.0)"; "window")]
#[test_case("@xs | window(1.0,step=2)"; "piped window with a step")]
#[test_case("window(@xs,1.0,step=2)"; "window with a named step")]
#[test_case("join(@xs,',')"; "join")]
fn propagates_missing_array_with_valid_parameters(expr: &str) {
    check_array_sources(expr, "null", Null, |_| Ok(Null));
}

#[test_case("window(@xs, 3, step=2, step=1)", Grammar, Duplicate, "step"; "duplicate named step")]
#[test_case("window(@xs, 3, size=2)", Check, UnknownName, "size"; "unknown option")]
#[test_case("window(@xs, 3, step=2, 1)", Grammar, Syntax, "1"; "positional after named option")]
#[test_case("if(false, window([1], 1, size=2), 0)", Check, UnknownName, "size"; "skipped branch option check")]
#[test_case("'中'; window([1], 1, 尺=2)", Check, UnknownName, "尺"; "multibyte option name")]
fn invalid_window_options_point_at_the_offending_token(
    source: &str,
    stage: Stage,
    kind: Kind,
    token: &str,
) {
    let at = source.rfind(token).unwrap();
    fails_at(source, stage, kind, at..at + token.len());
}

#[test_case("window(@xs, step=2)"; "missing size")]
#[test_case("window(step=2)"; "missing input and size")]
#[test_case("window(@xs, 3, 2, step=1)"; "extra positional argument before step")]
fn window_named_step_requires_exactly_two_positional_arguments(source: &str) {
    fails_at(source, Check, Arity, 0..6);
}

#[test_case("item(@xs,-1.0)", Int(30); "item negative integer valued float")]
#[test_case("nth(@xs,-3)", Int(10); "nth first from end")]
#[test_case("nth(@xs,-4)", Null; "nth before start")]
#[test_case("item(@xs,int(-0.9))", Int(10); "item explicit truncation")]
#[test_case("nth(@xs,2/2)", Int(20); "nth exact quotient")]
#[test_case("nth(@xs,-9223372036854775808)", Null; "nth minimum index")]
#[test_case(
    "replace_nth(@xs,-2.0,0)",
    List([Int(10), Int(0), Int(30)].into());
    "replace nth negative integer valued float"
)]
#[test_case(
    "slice(@xs,-3.0,end=-1.0)",
    List([Int(10), Int(20)].into());
    "slice negative integer valued floats"
)]
#[test_case("slice(@xs,-999,end=1)", List([Int(10)].into()); "slice clamps start")]
#[test_case("slice(@xs,-1,end=-2)", List([].into()); "slice inverted negative endpoints")]
#[test_case("slice(@xs,0,end=-999)", List([].into()); "slice end before start")]
fn relative_indices_and_slice_endpoints(expr: &str, expected: Value) {
    let xs = List([Int(10), Int(20), Int(30)].into());
    let p = parse(expr).unwrap().bind(&["xs"]).unwrap();
    for q in [&p, &p.optimized()] {
        values::same(
            &q.eval(std::slice::from_ref(&xs)),
            &Ok(Some(expected.clone())),
            expr,
        );
    }
    check(&expr.replace("@xs", "[10,20,30]"), expected);
}

#[test_case("['10',2,'1',null,true,false,[]]", "[null,false,true,2,'1','10',[]]"; "mixed types")]
#[test_case("[2,10,'11']", "[2,10,'11']"; "text last")]
#[test_case("[10,'11',2]", "[2,10,'11']"; "text in middle")]
#[test_case("['11',2,10]", "[2,10,'11']"; "text first")]
#[test_case("[[1,10],[],[1,2],[1],[1,null]]", "[[],[1],[1,null],[1,2],[1,10]]"; "nested lists")]
#[test_case("[1.0,1,1.0]", "[1.0,1,1.0]"; "stable numeric ties")]
#[test_case(
    "[9007199254740993,9007199254740992.0]",
    "[9007199254740992.0,9007199254740993]";
    "large integer and float"
)]
#[test_case("[null,null]", "[null,null]"; "two nulls")]
#[test_case("[[['x',1]]]", "[[['x',1]]]"; "single association")]
#[test_case("[1,[[[['x',2]]]]]", "[1,[[[['x',2]]]]]"; "nested association")]
fn direct_and_identity_sorts_agree(xs: &str, expected: &str) {
    let want = both(expected).unwrap();
    for source in [format!("sort({xs})"), format!("sort_by({xs},x=>@x)")] {
        check(&source, want.clone());
    }
}

#[test_case("[[['x',x=>1]]]"; "association")]
#[test_case("[1,[[[['x',x=>2]]]]]"; "nested association")]
fn sorts_reject_function_values(xs: &str) {
    for (name, tail) in [("sort", ""), ("sort_by", ",x=>@x")] {
        let source = format!("{name}({xs}{tail})");
        fails_at(&source, Eval, Type, 0..name.len());
    }
}

#[test]
fn sort_by_association_key() {
    let expected = both("[[['x',1]],[['x',2]]]").unwrap();
    check("sort_by([[['x',2]],[['x',1]]],r=>@r:x)", expected);
}

#[test]
fn numeric_ordering_rejects_text() {
    fails_on("1 < '2'", Eval, Type, "<");
}

#[test_case("str:take('中😀文',-1.0)", Text("中😀".into()); "take negative integer valued float")]
#[test_case("str:drop('中😀文',-1.0)", Text("文".into()); "drop negative integer valued float")]
#[test_case("take([1,2],-5)", List([].into()); "take before start")]
#[test_case("drop([1,2],-5)", List([Int(1), Int(2)].into()); "drop before start")]
#[test_case("str:truncate('中文本',1.0,suffix='')", Text("中".into()); "truncate integer valued float")]
#[test_case(
    "grouped([1,2],1.0)",
    List([List([Int(1)].into()), List([Int(2)].into())].into());
    "grouped integer valued float"
)]
#[test_case("len(range(0,0.9,step=0.3))", Int(3); "range decimal step up")]
#[test_case("len(range(0.9,0,step=-0.3))", Int(3); "range decimal step down")]
#[test_case("range(1,0,step=-0.5)", List([Float(1.), Float(0.5)].into()); "range floating values")]
#[test_case(
    "range(-1e308,1e308,step=1e308)",
    List([Float(-1e308), Float(0.)].into());
    "range large opposite endpoints"
)]
#[test_case("range(0,1e-20,step=1.0)", List([Float(0.)].into()); "range tiny positive end")]
#[test_case("sum([null,null])", Int(0); "sum all null")]
#[test_case("mean([1,null,3])", Float(2.); "mean skips null")]
#[test_case("mean([null])", Null; "mean all null")]
#[test_case("sum([null,1.5,2])", Float(3.5); "sum mixed numbers and null")]
#[test_case("min([1,2],5)", Int(1); "min list and scalar")]
#[test_case("max([null,2],1,[3.0])", Float(3.); "max multiple lists and scalar")]
#[test_case("min([null])", Null; "min all null")]
#[test_case("is_nan(max([null,NaN],5))", Bool(true); "max propagates nan")]
#[test_case("len(range(0,3,step=0.4))", Int(8); "range fractional last step")]
fn sequence_boundaries(source: &str, expected: Value) {
    check(source, expected);
}

#[test_case("grouped([1],0.9)", Domain; "grouped fractional size below one")]
#[test_case("grouped([],-1)", Domain; "grouped negative size on empty list")]
#[test_case("window('abc',0)", Type; "window validates input before width")]
#[test_case("window(range(0,131071),65536)", Limit; "window cost exceeds 32 bits")]
#[test_case("frequency('abc')", Type; "frequency requires an array")]
#[test_case("str:truncate('abc',-1)", Bounds; "truncate negative width")]
#[test_case("range(0,Inf)", Domain; "range infinite end")]
#[test_case("range(0,1,step=1e-30)", Limit; "range too many fractional steps")]
#[test_case("range(1e20,2e20,step=1)", Domain; "range step too small to advance")]
#[test_case("min([[1]],2)", Type; "min nested list")]
#[test_case("max(1,['2'])", Type; "max list containing text")]
#[test_case("range(0,1e30)", Limit; "range oversized float")]
fn invalid_sequence_boundaries(source: &str, kind: Kind) {
    fails_at_call(source, Eval, kind);
}

#[test_case(
    "180000000 as @start; [180000000,180000003,180000010] as @positions; @positions | map(p => @p - @start)",
    List([Int(0), Int(3), Int(10)].into());
    "map offsets from captured origin"
)]
#[test_case(
    "[1,2,3] | map(x => @x*@x) | filter(x => @x>1)",
    List([Int(4), Int(9)].into());
    "filter after map"
)]
#[test_case(
    "map([1,2], x => map([3], y => @x+@y))",
    List([List([Int(4)].into()), List([Int(5)].into())].into());
    "nested map"
)]
#[test_case("map([],x=>1%false)", List([].into()); "map empty list skips body")]
#[test_case("item(sort([3,1,2]),0)", Int(1); "item after sort")]
#[test_case("count([1,2])", Int(2); "count elements")]
#[test_case("item([\"001\"],0)", Text("001".into()); "item keeps leading zeros")]
#[test_case("first([])", Null; "first empty list")]
#[test_case("last([1,2])", Int(2); "last element")]
#[test_case("[3,2,1] | sort() | first()", Int(1); "first after piped sort")]
#[test_case(
    "sort([2,1.0,1])",
    List([Float(1.), Int(1), Int(2)].into());
    "sort keeps numeric tie order"
)]
fn collections(source: &str, expected: Value) {
    check(source, expected);
}

#[test]
fn item_on_empty_list() {
    fails_at_call("item([],0)", Eval, Bounds);
}

#[test]
fn sort_once_per_row_and_borrow_columns() {
    let n = 4096;
    let p = helixexpr::parse_with_functions(
        "sort_by(@rows,i=>key(item(@keys,@i)))",
        &[("key", 1)],
    )
    .unwrap()
    .bind(&["rows", "keys"])
    .unwrap();
    let args = [
        List((0..n).map(Int).collect()),
        List((0..n).rev().map(Int).collect()),
    ];
    for program in [&p, &p.optimized()] {
        let mut calls = 0;
        let sorted = program
            .eval_with(&args, &mut |_, v| {
                calls += 1;
                Ok(v[0].clone())
            })
            .unwrap();
        assert_eq!(calls, n);
        assert_eq!(sorted.as_ref(), Some(&args[1]));
    }
}

#[test_case("window([1],1,step=2,step=bad())"; "before unknown call")]
#[test_case("window([1],1,2,step=3,step=4)"; "before second option")]
#[test_case("[1] | window(1,2,step=3,step=4)"; "after implicit receiver")]
fn first_conflicting_step_wins(source: &str) {
    let start = source.rfind("step").unwrap();
    fails_at(source, Grammar, Duplicate, start..start + 4);
}

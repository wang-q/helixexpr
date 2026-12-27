use super::{
    errors::{Stage::*, fails_on},
    support::check,
};
use helixexpr::{Kind::*, Value, Value::*, parse, parse_with_functions};
use test_case::test_case;

#[test_case("all(x=>@x>0)", Bool(true))]
#[test_case("any(x=>@x==3)", Bool(true))]
#[test_case("chunk_by(x=>@x>1)", List([ints(&[5,3]),ints(&[1])].into()))]
#[test_case("map(x=>@x+1)", ints(&[6,4,2]))]
#[test_case("filter(x=>@x<4)", ints(&[3,1]))]
#[test_case("filter_index(x=>@x<4)", ints(&[1,2]))]
#[test_case("flat_map(x=>[@x,@x])", ints(&[5,5,3,3,1,1]))]
#[test_case("collect_by(x=>@x%3)", List([
    List([Int(2), ints(&[5])].into()),
    List([Int(0), ints(&[3])].into()),
    List([Int(1), ints(&[1])].into()),
].into()))]
#[test_case("group_by(x=>'a')", List([List([Text("a".into()),ints(&[5,3,1])].into())].into()))]
#[test_case("partition(x=>@x==3)", List([ints(&[3]), ints(&[5,1])].into()))]
#[test_case("sort_by(x=>@x)", ints(&[1,3,5]))]
#[test_case("reduce(10,(a,x)=>@a-@x)", Int(1))]
#[test_case("scan(10,(a,x)=>@a-@x)", ints(&[5,2,1]))]
#[test_case("take_until(x=>@x==3)", ints(&[5,3]))]
#[test_case("take_while(x=>@x>1)", ints(&[5,3]))]
fn descending_range_matches_a_saved_list(call: &str, expected: Value) {
    for input in ["range(5,0,step=-2)", "range(5,0,step=-2) as @xs; @xs"] {
        check(&format!("{input} | {call}"), expected.clone());
    }
}

#[test_case("null,false,0,0.0,-0.0,'',[]", &[], &[0,1,2,3,4,5,6]; "all false values")]
#[test_case("1,-1,0.1,NaN,Inf,true,'0','false',[null]", &[0,1,2,3,4,5,6,7,8], &[]; "nonempty values")]
#[test_case("null,std:abs,[],x=>int('bad'),0,date:parse('2000-01-01 00:00:00','%F %T')",
    &[1,3,5], &[0,2,4]; "functions and dates are true without calling the functions")]
fn partition_and_filter_use_the_same_truth_test(
    results: &str,
    accepted: &[i64],
    rejected: &[i64],
) {
    let setup =
        format!("[{results}] as @v; range(0,len(@v)) as @xs; (i=>item(@v,@i)) as @p;");
    let expected = List([ints(accepted), ints(rejected)].into());
    for call in [
        "partition(@xs,@p)",
        "@xs | std:partition(@p)",
        "@p | partition(@xs,_)",
        "(std:partition)(@xs,@p)",
        "[filter(@xs,@p),filter(@xs,i=>not @p(@i))]",
    ] {
        check(&format!("{setup} {call}"), expected.clone());
    }
}

#[test]
fn partition_by_text_length_preserves_order_and_duplicates() {
    check(
        "partition(['','中','ab','','中'],str:len)",
        List(
            [
                List([Text("中".into()), Text("ab".into()), Text("中".into())].into()),
                List([Text("".into()), Text("".into())].into()),
            ]
            .into(),
        ),
    );
}

#[test_case("assoc(@r,'pt') | list() | drop(1)"; "drop the key")]
#[test_case("assoc(@r,'pt') | if(is_null(_),[],[last(_)])"; "wrap the value")]
fn flat_map_skips_missing_keys_and_keeps_each_present_value_as_one_item(body: &str) {
    let rows = "[[],[['pt',null],['pt',9]],[['pt',[]]],[['pt',[1,2]]],[['pt',0]]]";
    let expected = List([Null, ints(&[]), ints(&[1, 2]), Int(0)].into());
    check(&format!("flat_map({rows},r=>{body})"), expected);
}

const FETCH_PATH: &str = "((r,path)=>reduce(@path,[@r],(xs,k)=>flat_map(@xs, \
    x=>assoc(default(@x,[]),@k) | list() | drop(1)))) as @fetch";

#[test_case("[]", "['address','city']", ints(&[]); "missing address")]
#[test_case("[['address',null]]", "['address','city']", ints(&[]); "null address")]
#[test_case("[['address',[]]]", "['address','city']", ints(&[]); "missing city")]
#[test_case("[['address',[['city',null]]]]", "['address','city']", List([Null].into()); "null city")]
#[test_case("[['address',[['pt',[1,2]]]]]", "['address','pt']", List([ints(&[1,2])].into()); "coordinate pair")]
#[test_case("[]", "[]", List([ints(&[])].into()); "empty path keeps the root")]
fn fetch_path_preserves_the_terminal_value(row: &str, path: &str, expected: Value) {
    check(&format!("{FETCH_PATH}; @fetch({row},{path})"), expected);
}

#[test]
fn fetch_path_rejects_a_malformed_address() {
    let source =
        format!("{FETCH_PATH}; @fetch([['address','oops']],['address','city'])");
    fails_on(&source, Eval, Type, "assoc");
}

#[test_case("take_until([],x=>int('bad'))", ints(&[]); "empty input")]
#[test_case("take_until(null,0)", Null; "missing input")]
#[test_case("take_until([3,1],x=>@x>=3)", ints(&[3]); "first item is the stop")]
#[test_case("take_until([1,2],x=>@x>=3)", ints(&[1,2]); "no stop")]
#[test_case("take_until([1,null,2],x=>if(is_null(@x),'stop',''))",
    List([Int(1), Null].into()); "truthy stop retains a null item")]
#[test_case("[[1,2],[3,4],[5]] | take_until([x,y]=>@x+@y>=7)",
    pairs(&[[1,2],[3,4]]); "destructure only visited rows")]
#[test_case("scan([],7,(a,x)=>int('bad')) | take_until(x=>int('bad'))",
    ints(&[]); "empty scan skips both bodies")]
#[test_case("scan(null,7,0) | take_until(0)", Null; "missing scan skips dynamic callback checks")]
#[test_case("[1,9,'bad'] | scan(0,(s,x)=>@s+int(@x)) | take_until(s=>@s>=3)",
    ints(&[1,10]); "keep overshoot")]
#[test_case("[1,9,'bad'] | scan(0,(s,x)=>@s+int(@x)) | take_while(s=>@s<3)",
    ints(&[1]); "drop overshoot")]
#[test_case("take_until(scan([1,2,'bad'],0,(s,x)=>@s+int(@x)),s=>@s>=3)",
    ints(&[1,3]); "ordinary nested calls")]
#[test_case("scan([1,2,'bad'],0,(s,x)=>@s+int(@x)) | take_until(_,s=>@s>=3) | sum()",
    Int(4); "one placeholder returns an ordinary array")]
#[test_case("scan([1,2,'bad'],0,(s,x)=>@s+int(@x)) | take_while(_,s=>@s<3)",
    ints(&[1]); "one placeholder preserves the exclusive stop")]
#[test_case("[1,2,'bad'] | scan(_,0,(s,x)=>@s+int(@x)) | take_until(_,s=>@s>=3)",
    ints(&[1,3]); "placeholders connect both calls")]
#[test_case("({ scan([1,2,'bad'],0,(s,x)=>@s+int(@x)) }) | take_until(s=>@s>=3)",
    ints(&[1,3]); "a block that only wraps the scan")]
#[test_case("scan([[1,2],[4]],0,(s,[x,y])=>@s+@x+@y) | take_until(s=>@s==3)",
    ints(&[3]); "scan stops before a malformed row")]
#[test_case("scan([1,2],[],(s,x)=>[@x,@x+1]) | take_while([x,y]=>@y<=2)",
    pairs(&[[1,2]]); "destructure a scan result")]
#[test_case("((s,x)=>@s+int(@x)) as @step; (s=>@s>=3) as @stop; \
    scan([1,2,'bad'],0,@step) | take_until(@stop)",
    ints(&[1,3]); "stored step and predicate")]
#[test_case("scan(range(0,200000),0,(s,x)=>@s+1) | take_until(s=>@s>=3)",
    ints(&[1,2,3]); "work is bounded by the reached steps")]
#[test_case("scan([1,9223372036854775807],0,(s,x)=>@s+@x) | take_until(s=>true)",
    ints(&[1]); "stop before overflowing the accumulator")]
#[test_case("scan([1],null,(s,x)=>reduce(range(0,96),null,(a,i)=>[@a])) | take_while(x=>false)",
    ints(&[]); "a discarded state needs no extra array layer")]
fn prefixes_and_short_scans(source: &str, expected: Value) {
    check(source, expected);
}

#[test_case("[1,2,'bad'] | map(x=>int(@x)) | take_until(x=>@x==2)",
    ints(&[1,2]); "map stops before converting a trailing value")]
#[test_case("take_while(filter([1,2,'bad'], x=>int(@x)>0), x=>@x<2)",
    ints(&[1]); "nested filter stops before a trailing value")]
#[test_case("[1,2,'bad'] | flat_map(x=>[int(@x),@x*10]) | take_until(x=>@x==10)",
    ints(&[1,10]); "flat_map stops inside an expansion")]
#[test_case("scan([1,2,'bad'],0,(s,x)=>@s+int(@x)) | map(x=>@x) | take_until(s=>@s>=3)",
    ints(&[1,3]); "map passes the stop back to scan")]
#[test_case("[1,2,3,'bad'] | map(x=>int(@x)) | filter(_, x=>@x%2!=0) \
    | scan(_, 0, (s,x)=>@s+@x) | take_until(_, s=>@s>=4)",
    ints(&[1,4]); "one array-position placeholder links each step")]
#[test_case("flat_map([[],null,[1,2],'end'],x=>@x) | take_until(x=>@x=='end')",
    List([Null,Int(1),Int(2),Text("end".into())].into()); "arrays expand one level and scalars stay single")]
#[test_case("zip([1,2],[3,4]) | map([x,y]=>@x+@y) | filter(x=>@x>0) | take_until(x=>true)",
    ints(&[4]); "destructure a generated row")]
#[test_case("range(0,200000) | map(x=>@x+1) | filter(x=>@x%2==0) | take_until(x=>@x>=6)",
    ints(&[2,4,6]); "only reached callbacks count against the budget")]
#[test_case("map(null,0) | flat_map(0) | filter(0) | scan(0,0) | take_while(0)",
    Null; "null propagates across all steps")]
#[test_case("map([1,2,'bad'],x=>()=>int(@x)) | take_until(f=>@f()==2) as @fs; \
    first(@fs)()+last(@fs)()", Int(3); "each retained closure captures its own item")]
fn prefixes_stop_preceding_array_steps(source: &str, expected: Value) {
    check(source, expected);
}

#[test_case(" | map(x=>@x)", 80; "long implicit pipe")]
#[test_case(" | flat_map(_, x=>[@x,@x])", 40; "nested expansions with a sole placeholder")]
fn a_long_prefix_pipeline_only_evaluates_the_reached_items(stage: &str, count: usize) {
    check(
        &format!(
            "[1,'bad'] | map(x=>int(@x)){} | take_until(x=>true)",
            stage.repeat(count)
        ),
        ints(&[1]),
    );
}

#[test_case("take_until([1],(x,y)=>true)", Check, Arity, "take_until"; "static callback arity")]
#[test_case("if(true,0,scan([1],0,(s,x)=>missing()) | take_until(x=>true))",
    Check, UnknownName, "missing"; "skipping a traversal does not skip static checking")]
#[test_case("take_until([],false)", Eval, Type, "take_until"; "empty validates a dynamic predicate")]
#[test_case("scan([],0,false) | take_until(x=>true)", Eval, Type, "scan"; "empty validates the step")]
#[test_case("scan([1,2,int('bad')],0,(s,x)=>@s+@x) | take_until(s=>@s>=3)",
    Eval, Type, "int"; "input construction remains eager")]
#[test_case("scan([1,2,'bad'],0,(s,x)=>@s+int(@x)) as @states; @states | take_while(s=>@s<3)",
    Eval, Type, "int"; "binding keeps the complete scan")]
#[test_case("scan([1,2,'bad'],0,(s,x)=>@s+int(@x)) | take_until(_,s=>@s==count(_))",
    Eval, Type, "int"; "predicate uses the complete scan")]
#[test_case("scan([1,2,'bad'],0,(s,x)=>@s+int(@x)) | sort() | take_while(s=>@s<3)",
    Eval, Type, "int"; "sorting requires the complete scan")]
#[test_case("map([1,2,'bad'],x=>int(@x)) | map(_, x=>@x+count(_)) | take_until(x=>true)",
    Eval, Type, "int"; "an intermediate callback reads a complete array")]
#[test_case("map([1,2,'bad'],x=>int(@x)) | take(1)",
    Eval, Type, "int"; "take with a count still sees the complete map")]
#[test_case("map([1,2,'bad'],x=>int(@x)) as @xs; @xs | take_until(x=>true)",
    Eval, Type, "int"; "binding keeps the complete map")]
#[test_case("map([1,2,'bad'],x=>int(@x)) | group_by(x=>str(@x)) | take_until(x=>true)",
    Eval, Type, "int"; "grouping receives the complete map")]
#[test_case("flat_map([1],x=>[1,int('bad')]) | take_until(x=>true)",
    Eval, Type, "int"; "each callback's array is constructed before its items are read")]
#[test_case("map([1],x=>@x) | filter(false) | take_until(x=>true)",
    Eval, Type, "filter"; "validate every step's callback before traversing")]
#[test_case("filter([1],x=>false) | map(false) | take_until(x=>true)",
    Eval, Type, "map"; "an empty intermediate array still requires a function")]
#[test_case("{ 0; scan([1,2,'bad'],0,(s,x)=>@s+int(@x)) } | take_until(s=>@s>=3)",
    Eval, Type, "int"; "a block with a statement runs normally")]
#[test_case("scan(range(0,1000001),0,(s,x)=>@s+1) | take_until(s=>true)",
    Eval, Limit, "range"; "source construction still counts against the work budget")]
#[test_case("scan([1],null,(s,x)=>reduce(range(0,96),null,(a,i)=>[@a])) | take_until(x=>true)",
    Eval, Limit, "take_until"; "preserving the state checks the output array depth")]
#[test_case("std:map as @m; @m([0],x=>item([],0)) | take_until(0)",
    Eval, Type, "take_until"; "predicate is prepared before any callback runs")]
fn prefix_errors(
    source: &str,
    stage: super::errors::Stage,
    kind: helixexpr::Kind,
    token: &str,
) {
    fails_on(source, stage, kind, token);
}

#[test_case("count()", Int(3); "length")]
#[test_case("len()", Int(3); "array length")]
#[test_case("is_empty()", Bool(false); "nonempty")]
#[test_case("first()", ints(&[1,2]); "first pair")]
#[test_case("last()", ints(&[3,4]); "last pair")]
#[test_case("map(w=>first(@w))", ints(&[1,2,3]); "map")]
#[test_case("map(first([w=>sum(@w)]))", ints(&[3,5,7]); "stored callback")]
#[test_case("filter(w=>sum(@w)>4)", pairs(&[[2,3],[3,4]]); "filter reads selected pairs again")]
#[test_case("filter_index(w=>last(@w)>2)", ints(&[1,2]); "indices in input order")]
#[test_case("take_while(w=>last(@w)<3)", pairs(&[[1,2]]); "stop on second pair")]
#[test_case("all(w=>last(@w)>first(@w))", Bool(true); "check every pair")]
#[test_case("partition(w=>first(@w)==2)", List([pairs(&[[2,3]]),pairs(&[[1,2],[3,4]])].into()); "partition retains pairs")]
#[test_case("chunk_by(w=>last(@w)>2) | map(g=>first(@g))", pairs(&[[1,2],[2,3]]); "chunk by predicate")]
#[test_case("collect_by(w=>[first(@w)%2]) | first() | last()", pairs(&[[1,2],[3,4]]); "collect pairs under an array key")]
#[test_case("group_by(w=>str(first(@w)%2)) | lookup('1')", pairs(&[[1,2],[3,4]]); "group by computed text key")]
#[test_case("sort_by(w=>-last(@w))", pairs(&[[3,4],[2,3],[1,2]]); "sort retains original pairs")]
#[test_case("flat_map(w=>@w)", ints(&[1,2,2,3,3,4]); "flatten the pairs")]
#[test_case("filter(w=>true)", pairs(&[[1,2],[2,3],[3,4]]); "unused callback parameter")]
#[test_case("scan(0,(acc,w)=>@acc+last(@w))", ints(&[2,5,9]); "scan")]
#[test_case("reduce(0,(acc,w)=>@acc+first(@w))", Int(6); "reduce")]
#[test_case("any(w=>first(@w)==1 or int('bad'))", Bool(true); "short circuit")]
#[test_case("map(w=>x=>@x+sum(@w)) | map(f=>@f(10))", ints(&[13,15,17]); "pairs escape into closures")]
fn generated_pairs_match_a_saved_list(call: &str, expected: Value) {
    for input in [
        "window([1,2,3,4],2)",
        "window([1,2,0,2,3,0,3,4,0],2,step=3)",
        "zip([1,2,3,4],[2,3,4])",
    ] {
        check(&format!("{input} | {call}"), expected.clone());
        check(&format!("{input} as @ws; @ws | {call}"), expected.clone());
    }
}

#[test_case("[1,2] | zip([3,null],[4,5,6]) | last()", List([Int(2),Null,Int(5)].into()); "a null element keeps its column")]
#[test_case("zip([1,2],[3],[4,5],[6]) | map(p=>sum(@p))", ints(&[14]); "stop at shortest of four columns")]
#[test_case("zip([x=>@x+1,x=>@x*2],[3,4]) | map(p=>first(@p)(last(@p)))", ints(&[4,8]); "functions in a column")]
#[test_case("is_empty(zip([1],null,[2]))", Bool(true); "null column is empty")]
#[test_case("count(zip(null,[1]))", Int(0); "count empty result")]
#[test_case("last(zip([1],[]))", Null; "no last row")]
#[test_case("map(zip([1],null),p=>int('bad'))", ints(&[]); "missing column gives an empty array")]
#[test_case("[1,2,3] as @xs; zip(@xs,[4]) | map(p=>sum(@p)+last(@xs))", ints(&[8]); "a shared column keeps its unused tail")]
fn zip_consumers(source: &str, expected: Value) {
    check(source, expected);
}

#[test_case("first(zip(null,[],1))", Type, "zip"; "check later columns even if empty")]
#[test_case("map(zip(null,[1]),1)", Type, "map"; "empty array still validates the callback")]
#[test_case("reduce(zip([1],2),int('bad'),1)", Type, "zip"; "invalid column before seed")]
#[test_case("first(zip([1,2],[3,reduce(range(0,95),null,(a,x)=>[@a])]))", Limit, "zip"; "query checks depth of a later row")]
#[test_case("any(zip([1,reduce(range(0,95),null,(a,x)=>[@a])],[2,3]),p=>true)", Limit, "zip"; "short circuit checks depth of a later row")]
fn zip_errors_precede_consumption(source: &str, kind: helixexpr::Kind, token: &str) {
    fails_on(source, Eval, kind, token);
}

#[test_case("len(window(null,2))", Int(0); "length of missing value")]
#[test_case("is_empty(window(null,2))", Bool(true); "missing value is empty")]
#[test_case("first(window(null,2))", Null; "first of missing value")]
#[test_case("map(window(null,2),1)", Null; "missing skips dynamic check")]
#[test_case("reduce(window(null,2),5,1)", Int(5); "missing input returns seed")]
#[test_case("count(window([1],2))", Int(0); "too short")]
#[test_case("last(window([],1))", Null; "no last window")]
#[test_case("count(window([1],9223372036854775807))", Int(0); "huge size yields no windows")]
#[test_case("last(window([1,2,3],1,step=9223372036854775807))", ints(&[1]); "last with a huge step")]
#[test_case("count(window(range(0,2000),1000,step=1000))", Int(2); "only selected windows count towards the work limit")]
fn missing_or_short_window_inputs(source: &str, expected: Value) {
    check(source, expected);
}

#[test_case("count(window(null,2))", Type,"count"; "count requires an array")]
#[test_case("map(window([],2),1)", Type,"map"; "empty checks callback")]
#[test_case("first(window(null,0))", Domain,"window"; "width checked before first")]
#[test_case("reduce(window([1],0),int('bad'),1)", Domain,"window"; "width checked before seed")]
#[test_case("reduce(window([1],2,step=0),int('bad'),1)", Domain,"window"; "step checked before seed even if no window fits")]
#[test_case("is_empty(window(range(0,2000),1000))", Limit,"window"; "charge complete output before query")]
#[test_case("first(window(reduce(range(0,96),null,(a,x)=>[@a]),1))", Limit,"window"; "query checks full result depth")]
#[test_case("any(window(reduce(range(0,96),null,(a,x)=>[@a]),1),w=>true)", Limit,"window"; "consumer checks full result depth")]
#[test_case("first(window([1,2,reduce(range(0,95),null,(a,x)=>[@a])],1,step=2))", Limit,"window"; "query checks depth of later selected windows")]
fn window_errors_precede_consumption(source: &str, kind: helixexpr::Kind, token: &str) {
    fails_on(source, Eval, kind, token);
}

fn ints(items: &[i64]) -> Value {
    List(items.iter().copied().map(Int).collect())
}

fn pairs(items: &[[i64; 2]]) -> Value {
    List(items.iter().map(|pair| ints(pair)).collect())
}

#[test_case("range(0,3) | map(_,x=>@x)", ints(&[0,1,2]); "explicit pipe")]
#[test_case("(x=>@x) as @f; map(range(0,3),@f)", ints(&[0,1,2]); "stored callback")]
#[test_case("map(range(0,3),x=>last(range(0,@x)))", List([Null,Int(0),Int(1)].into()); "nested range")]
#[test_case("map(range(0,2),x=>y=>@x+@y) as @fs; first(@fs)(5)+last(@fs)(5)", Int(11); "escaping closures")]
fn range_consumers(source: &str, expected: Value) {
    check(source, expected);
}

#[test_case("any(range(9007199254740991.0,9007199254740996,step=1),x=>true)", Domain; "later float fails before first match")]
#[test_case("reduce(range(1,3,step=0),int('bad'),1)", Domain; "invalid step before seed and callback")]
#[test_case("first(range(0,9223372036854775807))", Limit; "excess length even for first")]
fn range_validation_precedes_the_consumer(source: &str, kind: helixexpr::Kind) {
    fails_on(source, Eval, kind, "range");
}

#[test_case("map(range(3),x=>@x)", "range", vec![Int(3)], ints(&[8]), ints(&[8]); "inner range is a host call")]
#[test_case("len(range(3))", "range", vec![Int(3)], ints(&[8]), Int(1); "query reads host result")]
#[test_case("range(0,3) | first()", "first", vec![ints(&[0,1,2])], Int(8), Int(8); "outer query receives a real list")]
#[test_case("window([1,2,3],2) | first()", "window", vec![ints(&[1,2,3]),Int(2)], ints(&[8]), Int(8); "host windows before a query")]
#[test_case("window([1,2,3],2,3) | last()", "window", vec![ints(&[1,2,3]),Int(2),Int(3)], ints(&[8]), Int(8); "host override with a step")]
#[test_case("map(window([1,2,3],2),x=>@x+1)", "window", vec![ints(&[1,2,3]),Int(2)], ints(&[8]), ints(&[9]); "host windows before map")]
#[test_case("std:map as @m; window([1,2,3],2) | @m(x=>@x+1) | take_until(x=>true)",
    "window", vec![ints(&[1,2,3]),Int(2)], ints(&[8,9]), ints(&[9]); "host windows before a map alias")]
#[test_case("window([1,2,3],2) | count()", "count", vec![pairs(&[[1,2],[2,3]])], Int(9), Int(9); "host receives complete windows")]
#[test_case("zip([1],[2]) | last()", "zip", vec![ints(&[1]),ints(&[2])], ints(&[8]), Int(8); "host zip before a query")]
#[test_case("map(zip([1],[2]),x=>@x+1)", "zip", vec![ints(&[1]),ints(&[2])], ints(&[8]), ints(&[9]); "host zip before map")]
#[test_case("zip([1,2],[3]) | count()", "count", vec![pairs(&[[1,3]])], Int(9), Int(9); "host receives complete pairs")]
#[test_case("scan([1,2],0,7) | take_until(x=>@x>=3)", "scan", vec![ints(&[1,2]),Int(0),Int(7)],
    ints(&[1,3,2]), ints(&[1,3]); "host scan supplies the input to take_until")]
#[test_case("scan([1,2,99],0,(s,x)=>@s+@x) | take_until(false)", "take_until", vec![ints(&[1,3,102]),Bool(false)],
    Int(9), Int(9); "host take_until receives the complete scan")]
#[test_case("scan([1,2,99],0,(s,x)=>@s+@x) | take_while(_,false)", "take_while", vec![ints(&[1,3,102]),Bool(false)],
    Int(9), Int(9); "host take_while receives the complete scan")]
#[test_case("[1,2,99] | map(x=>@x+1) | filter(_,7) | map(x=>@x*2) | take_until(x=>true)",
    "filter", vec![ints(&[2,3,100]),Int(7)], ints(&[4,5]), ints(&[8]); "host filter receives the complete upstream array")]
fn series_calls_respect_host_overrides(
    source: &str,
    name: &str,
    arguments: Vec<Value>,
    returned: Value,
    expected: Value,
) {
    let p = parse_with_functions(source, &[(name, arguments.len())])
        .unwrap()
        .bind(&[])
        .unwrap();
    for program in [&p, &p.optimized()] {
        let mut calls = 0;
        let result = program.eval_with(&[], &mut |callee, args| {
            calls += 1;
            assert_eq!(callee, name);
            assert_eq!(args, arguments);
            Ok(returned.clone())
        });
        assert_eq!(result, Ok(Some(expected.clone())));
        assert_eq!(calls, 1);
    }
}

#[test]
fn the_builtin_step_option_does_not_apply_to_overrides() {
    let source = "window([1,2,3], 2, step=1)";
    for (arity, kind, token) in [(3, Arity, "window"), (2, UnknownName, "step")] {
        let error = parse_with_functions(source, &[("window", arity)]).unwrap_err();
        assert_eq!(error.kind, kind);
        assert_eq!(&source[error.span], token);
    }
    fails_on(
        "(x=>@x) as @window; @window([1], step=1)",
        Check,
        UnknownName,
        "step",
    );
}

#[test_case("", &[]; "empty")]
#[test_case("AAABBA", &[3,2,1]; "a key reappears")]
#[test_case("AAAABB", &[4,2]; "same totals different boundaries")]
#[test_case("青青青青", &[4]; "one run")]
#[test_case("青山青山", &[1,1,1,1]; "all boundaries")]
fn run_lengths(input: &str, expected: &[i64]) {
    check(
        &format!("str:split('{input}','') | chunk_by(x=>@x) | map(g=>count(@g))"),
        ints(expected),
    );
}

#[test]
fn chunk_by_preserves_records_when_a_device_changes_state() {
    let row = |time, online| List([Int(time), Bool(online)].into());
    check(
        "[[1,true],[3,true],[4,false],[9,true]] | chunk_by(r=>last(@r))",
        List(
            [
                List([row(1, true), row(3, true)].into()),
                List([row(4, false)].into()),
                List([row(9, true)].into()),
            ]
            .into(),
        ),
    );
}

#[test_case("chunk_by([],x=>int('bad'))", ints(&[]); "empty skips body")]
#[test_case("chunk_by(null,1)", Null; "null skips dynamic callable check")]
#[test_case("chunk_by([null,null,1,null],x=>@x) | map(g=>count(@g))", ints(&[2,1,1]); "null is a key")]
#[test_case("2 as @n; (x=>floor(@x/@n)) as @f; 1 as @n; chunk_by(range(0,5),@f)",
    List([ints(&[0,1]),ints(&[2,3]),ints(&[4])].into()); "stored callback captures the original binding")]
#[test_case("first(first(chunk_by([x=>@x+2],x=>'f')))(3)", Int(5); "function as a record")]
#[test_case("count(chunk_by(range(0,10000),x=>@x%2))", Int(10000); "many singletons")]
fn chunk_values(source: &str, expected: Value) {
    check(source, expected);
}

#[test_case("collect_by(@xs,x=>first(@x))"; "collect text")]
#[test_case("@xs | collect_by(x=>first(@x))"; "collect text piped")]
#[test_case("@xs | collect_by(_,first([x=>first(@x)]))"; "collect text with stored function")]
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

#[test_case("collect_by([],x=>int('bad'))", List([].into()); "empty skips key evaluation")]
#[test_case("collect_by(null,1)", Null; "null skips dynamic callback check")]
#[test_case("collect_by([null],x=>null)",
    List([List([Null, List([Null].into())].into())].into()); "null item and key")]
#[test_case("(collect_by([x=>@x+2],x=>[3]) | first() | last() | first())(5)", Int(7); "closure in a group")]
#[test_case("collect_by([3,2,1,0],x=>@x%2)", List([
    List([Int(1), ints(&[3, 1])].into()),
    List([Int(0), ints(&[2, 0])].into()),
].into()); "computed key in first appearance order")]
#[test_case("collect_by([1.0,1],x=>@x) | first() | first() | type()", Text("float".into()); "preserve first key type")]
#[test_case("collect_by([1,1.0],x=>@x) | first() | first() | type()", Text("int".into()); "retain initial integer")]
#[test_case("count(collect_by(range(0,10000),x=>@x))", Int(10000); "many keys")]
#[test_case("count(collect_by(range(0,10000),x=>[[false],null,@x%17]))", Int(17); "reused composite keys")]
#[test_case("2 as @n; (x=>@x%@n) as @f; 1 as @n; count(collect_by(range(0,6),@f))", Int(2); "captured key function")]
#[test_case("lookup(collect_by(['a','b','a'],x=>@x),'a')",
    List(vec![Text("a".into()); 2].into()); "text keys still support lookup")]
#[test_case("collect_by([1,2,3],x=>@x==2) | map(g=>count(last(@g)))", ints(&[2,1]); "boolean keys")]
#[test_case("group_by([],x=>1)", List([].into()); "empty skips key body")]
#[test_case("group_by(null,1)", Null; "null skips dynamic callable check")]
#[test_case("group_by([null],x=>'ok'):ok", List([Null].into()); "null item")]
#[test_case("lookup(group_by(['01','1','01'],x=>@x),'01')", List(vec![Text("01".into());2].into()); "text identifiers")]
#[test_case("first(group_by([x=>@x+2],x=>'f'):f)(3)", Int(5); "function as a record")]
fn group_values(source: &str, expected: Value) {
    check(source, expected);
}

#[test_case("map(@rows,r=>first(@r)) | unique() \
    | map(k=>[@k,filter(@rows,r=>contains([@k],first(@r)))])"; "filter each distinct key")]
#[test_case("zip(map(@rows,r=>first(@r)),range(0,count(@rows)),@rows) \
    | sort_by(p=>first(@p)) | chunk_by(p=>first(@p)) | sort_by(g=>item(first(@g),1)) \
    | map(g=>[first(first(@g)),map(@g,p=>last(@p))])"; "restore precomputed keys by source index")]
#[test_case("collect_by(@rows,r=>first(@r))"; "collect by original key")]
fn mixed_keys_keep_the_first_representative_and_all_records(grouping: &str) {
    let source = format!(
        "[[1,20],['1',10],[1.0,30],[null,40],['',50],[float('NaN'),60],\
         [null,70],[float('NaN'),80]] as @rows; {grouping}"
    );
    let row = |key, amount| List([key, Int(amount)].into());
    let group = |key, rows: Vec<Value>| List([key, List(rows.into())].into());
    let one = Text("1".into());
    let empty = Text("".into());
    let nan = Float(f64::NAN);
    check(
        &source,
        List(
            [
                group(Int(1), vec![row(Int(1), 20), row(Float(1.0), 30)]),
                group(one.clone(), vec![row(one, 10)]),
                group(Null, vec![row(Null, 40), row(Null, 70)]),
                group(empty.clone(), vec![row(empty, 50)]),
                group(nan.clone(), vec![row(nan.clone(), 60), row(nan, 80)]),
            ]
            .into(),
        ),
    );
}

#[test_case("chunk_by(1,x=>@x)", Eval, Type, "chunk_by"; "non-array input")]
#[test_case("chunk_by([],1)", Eval, Type, "chunk_by"; "empty validates callback type")]
#[test_case("'中'; chunk_by([1,2],x=>if(@x==2,y=>@y,@x))", Eval, Type, "chunk_by"; "invalid key after a valid one")]
#[test_case("chunk_by([1])", Check, Arity, "chunk_by"; "missing callback")]
#[test_case("collect_by(42,x=>@x)", Eval, Type, "collect_by"; "scalar input")]
#[test_case("collect_by([],1)", Eval, Type, "collect_by"; "empty validates key function")]
#[test_case("collect_by([1],x=>y=>@y)", Eval, Type, "collect_by"; "function key")]
#[test_case("'🧭'; collect_by([0,1],x=>if(@x,[null,[y=>@y]],1))", Eval, Type, "collect_by"; "nested function key")]
#[test_case("collect_by([],first([(x,y)=>@x]))", Eval, Arity, "collect_by"; "dynamic arity")]
#[test_case("if(true,1,collect_by(null,(x,y)=>@x))", Check, Arity, "collect_by"; "check unselected branch")]
#[test_case("collect_by([])", Check, Arity, "collect_by"; "missing key function")]
#[test_case("collect_by([1,2,3],x=>[fmt('%(:180000)',@x)])", Eval, Limit, "collect_by"; "composite keys consume budget")]
#[test_case("lookup(collect_by(['x',1],x=>@x),'x')", Eval, Type, "lookup"; "nontext tail rejects lookup")]
#[test_case("group_by([1],x=>@x)", Eval, Type, "group_by"; "numeric key")]
#[test_case("zip(['EWR'],['IAH'],[1400]) | group_by(r=>take(@r,2))", Eval, Type, "group_by"; "a route pair is not a text key")]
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
        "map(range(0,{n}),i=>[str(@i%{k}),1]) | group_by(p=>first(@p)) | map(g=>[first(@g),last(@g) | map(p=>last(@p)) | sum()])"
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

#[test_case("group_by([@1],x=>@x)", 27..35; "text key")]
#[test_case("collect_by([@1],x=>if(is_int(@x),[y=>@y],@x))", 27..37; "nested function key")]
fn grouping_error_leaves_the_last_committed_state(
    call: &str,
    span: std::ops::Range<usize>,
) {
    let source = format!("default(@__n,0)+1 as @__n; {call}");
    let e = parse(&source).unwrap();
    for optimized in [false, true] {
        let s = helixexpr::Session::new(&e, &["v"], &[]).unwrap();
        let mut s = if optimized { s.optimized() } else { s };
        s.eval_fields(&[b"A"], 1, "a").unwrap();
        let err = s.eval_fields(&[b"1"], 2, "a").unwrap_err();
        assert_eq!((err.kind, err.span), (Type, span.clone()));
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
        "scan(range(0,10000),0,(a,x)=>@a+@x)",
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
#[test_case("any([1,2],x=>if(@x==1,true,range(0,1000001)))",Bool(true); "skip expensive second callback")]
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
        "map(scan([1,2,3],0,(a,x)=>fmt('%(:180000)',@x)),s=>str:len(@s))",
        List([Int(180000), Int(180000), Int(180000)].into()),
    );
}
#[test_case("(std:map)([1,\"bad\"],std:int) | take_until(x=>true)", ints(&[1]); "direct grouped reference")]
#[test_case("std:map as @m; @m([1,\"bad\"],std:int) | take_until(x=>true)", ints(&[1]); "local map alias")]
#[test_case("(std:take_until)(map([1,\"bad\"],std:int),x=>true)", ints(&[1]); "grouped take_until")]
#[test_case("std:take_until as @t; map([1,\"bad\"],std:int) | @t(x=>true)", ints(&[1]); "local take_until alias")]
#[test_case("std:map as @m; std:take_until as @t; @m([1,\"bad\"],std:int) | @t(_,x=>true)", ints(&[1]); "both ends aliased")]
#[test_case("std:map as @m; std:take_while as @t; [1,\"bad\"] | @m(std:int) | @t(x=>false)", ints(&[]); "alias chain")]
#[test_case("std:map as @m; @m as @f; @f([1,\"bad\"],std:int) | take_until(x=>true)", ints(&[1]); "chained map alias")]
#[test_case("std:map as @m; std:take_until as @t; range(0,200000) | @m(x=>@x+1) | @t(x=>@x>=3)", ints(&[1,2,3]); "alias traversal stops against the work budget")]
#[test_case("std:map as @m; window(null,1) | @m(0) | take_until(0)", Null; "missing windows skip callback checks")]
fn known_builtin_aliases_take_prefix(source: &str, expected: Value) {
    check(source, expected);
}

#[test_case("std:map as @m; @m([1,\"bad\"],std:int) as @ys; @ys | take_until(x=>true)", Eval, Type, "std:int"; "bound result still materializes")]
#[test_case("std:map as @m; @m as @f; ((xs,f)=>map(@xs,@f)) as @m; @m([1,\"bad\"],std:int) | take_until(x=>true)", Eval, Type, "std:int"; "user function boundary does not stream")]
fn alias_traversal_stops_at_general_boundaries(
    source: &str,
    stage: crate::errors::Stage,
    kind: helixexpr::Kind,
    token: &str,
) {
    fails_on(source, stage, kind, token);
}

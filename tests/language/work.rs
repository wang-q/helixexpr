//! Small expressions with exactly enough work left, or one unit less.
use helixexpr::{CallFrame, Callback, Error, Kind, LimitReason, Value::Text, parse};
use test_case::test_case;

// Count nodes first. Other terms show input bytes, output bytes, visits or slots.
#[test_case("str:wordcount('中x')", 2 + 4; "scan UTF-8")]
#[test_case("str:upper('中a')", 2 + 4 + 4; "scan and build UTF-8")]
#[test_case("str:lower('İ')", 2 + 2 + 3; "case conversion expands the byte count")]
#[test_case("str:trim('　中 ')", 2 + 7 + 3; "trim both ends")]
#[test_case("str:concat('中','','42','😀')", 5 + 3 + 2 + 4; "concatenate text by byte length")]
#[test_case("str:concat('中',str(null),str(42),'😀')", 7 + 2 + 3 + 2 + 4; "convert the scalar before writing the text")]
#[test_case("str:reverse('中😀')", 2 + 7 + 7; "reverse UTF-8 by scalar")]
#[test_case("str:replace('中','','!')", 4 + 3 + 5; "insert at scalar boundaries")]
#[test_case("str:replace('中x','x','')", 4 + 4 + 1 + 3; "scan subject and pattern then emit")]
#[test_case("str:starts_with('中文','中')", 3 + 3; "test a prefix")]
#[test_case("str:ends_with('中','中文')", 3 + 3; "suffix longer than input")]
#[test_case("str:eq('😀','中文')", 3 + 4; "text equality")]
#[test_case("str:ne('中文','😀')", 3 + 4; "text inequality")]
#[test_case("str:lt('😀','中文')", 3 + 4; "text less")]
#[test_case("str:le('中文','😀')", 3 + 4; "text less or equal")]
#[test_case("str:gt('😀','中文')", 3 + 4; "text greater")]
#[test_case("str:ge('中文','😀')", 3 + 4; "text greater or equal")]
#[test_case("str:min('😀','中文')", 3 + 4; "text minimum charges the shorter left input")]
#[test_case("str:max('中文','😀')", 3 + 4; "text maximum charges the shorter right input")]
#[test_case("str:contains('x中','中')", 3 + 4 + 3; "search for UTF-8")]
#[test_case("str:take('中x',1)", 3 + 4 + 3; "take one scalar")]
#[test_case("str:drop('x中',1)", 3 + 4 + 3; "drop one scalar")]
#[test_case("str:substr('x中',1,length=1)", 4 + 4 + 3; "select one scalar")]
#[test_case("str:truncate('abc',2,suffix='中')", 4 + 3 + 1 + 3; "add a UTF-8 suffix")]
#[test_case("str(['中',null])", 4 + 2 + 12; "include quotes brackets and comma")]
#[test_case("int('123')", 2 + 3; "parse an integer")]
#[test_case("min(int('12'),[3,null,4])", 7 + 3 + 2 + 3; "convert a scalar and visit all array entries")]
#[test_case("range(0.5,1.5,step=0.25)", 4 + 4; "generate fractional steps")]
#[test_case("fmt('中%(:4)%%',1)", 3 + 10 + 8; "template and escaped output")]
#[test_case("fmt('%(:中>3)','a')", 3 + 9 + 7; "multi-byte fill counts bytes")]
#[test_case("fmt('%(1)%(1)','中')", 3 + 8 + 6; "repeated positions each emit a value")]
#[test_case("str:regex_match('中文','中')", 3 + 3 + 6; "pattern and subject")]
#[test_case("str:regex_extract('a中','(中)',group=1)", 4 + 5 + 4 + 3; "return a capture")]
#[test_case("str:regex_extract('中','(x)?中',group=1)", 4 + 7 + 3; "unmatched group produces no bytes")]
#[test_case("str:regex_replace('中','x','abc')", 4 + 1 + 3 + 3 + 3; "no match still copies the subject")]
#[test_case("str:regex_replace('a中','a','x')", 4 + 1 + 4 + 1 + 1 + 4; "copy the trailing gap")]
#[test_case("str:regex_replace('aba','a','中')", 4 + 1 + 3 + 3 + 2 * 3 + 7; "expand twice and copy the gap")]
#[test_case("str:base64('中')", 2 + 3 + 4; "encode")]
#[test_case("str:unbase64('5Lit')", 2 + 4 + 3; "decode")]
#[test_case("str:md5('中')", 2 + 3 + 32; "digest")]
#[test_case("str:sha256('中')", 2 + 3 + 64; "hex sha256 output")]
#[test_case("date:format(date:from_rfc3339('2024-01-01T00:00:00Z'),'%Y')", 4 + 20 + 2 + 4; "parse and format time")]
#[test_case("date:from_rfc3339('2024-01-01T00:00:00Z')", 2 + 20; "read RFC 3339 text")]
#[test_case("date:parse('2024-01-01T00:00:00','%Y-%m-%dT%H:%M:%S')", 3 + 19 + 17; "parse time and template")]
#[test_case("date:floor(date:make(2024,2,29),'month')", 6 + 5; "read UTC floor unit")]
#[test_case("str:split('中,a',',')", 3 + 5 + 1 + 4 + 2; "split into two slots")]
#[test_case("str:split('中😀','')", 3 + 7 + 7 + 2; "empty delimiter creates one slot per scalar")]
#[test_case("str:split(',,',',')", 3 + 2 + 1 + 3; "empty fields still need slots")]
#[test_case("join(['中','a'],',')", 5 + 2 + 2 + 5; "join two slots")]
#[test_case("sum([1,2])", 4 + 2 + 2; "visit numeric values")]
#[test_case("reverse(range(0,5))", 4 + 5 + 5; "reorder uniquely held items")]
#[test_case("sort([2,1])", 4 + 2 + 2 + 2; "validate keys and reorder")]
#[test_case("unique([2,1,2])", 5 + 3 + 4 + 2; "store only distinct values")]
#[test_case("frequency(['中',1,'中'])", 5 + 3 + 10 + 2 * 3; "inspect the full list and store two counted pairs")]
#[test_case("contains(['中',2],'中')", 5 + 2 + 6 + 4; "validate the entire array and target")]
#[test_case("flatten([[1],2])", 5 + 3 + 2 + 2; "visit and emit flattened items")]
#[test_case("slice([1,2,3],1)", 6 + 3 + 2; "copy a subrange")]
#[test_case("replace_nth([1,2],0,3)", 6 + 2 + 2; "replace one slot")]
#[test_case("concat(null,[null],null)", 5 + 1 + 1; "skip missing arguments and keep null items")]
#[test_case("concat([1,2],[3])", 6 + 3 + 3; "concatenate arrays")]
#[test_case("grouped([1,2,3],2)", 6 + 3 + 3 + 2; "two groups")]
#[test_case("window([1,2,3,4],3)", 7 + 4 + 2 * (3 + 1); "overlapping slots and two windows")]
#[test_case("window([1,2,3,4],3) | first()", 1 + 7 + 4 + 2 * (3 + 1); "first still pays for both windows")]
#[test_case("window([1,2,3,4,5,6],2,step=3)", 10 + 6 + 2 * (2 + 1); "skipped positions are not copied")]
#[test_case("window([1,2,3,4,5,6],3,step=2) | last()", 1 + 10 + 6 + 2 * (3 + 1); "last pays for both selected windows")]
#[test_case("zip([1,2],[3])", 6 + 3 + 2 + 1; "one zipped pair")]
#[test_case("zip([1],[2],[3,4])", 8 + 4 + 3 + 1; "three columns stop at shortest")]
#[test_case("zip([1,2],[3,4]) | first()", 8 + 4 + 2 * 3; "first pays for both pairs")]
#[test_case("zip([1],[2,3],[4]) | count()", 9 + 4 + 3 + 1; "count pays for one complete row")]
#[test_case("map([1,2],x=>@x)", 4 + 2 + 2 + 2 + 2; "visit read and store")]
#[test_case("filter([0,2],x=>@x)", 4 + 2 + 2 + 2 + 1; "store only selected items")]
#[test_case("filter_index([0,2],x=>@x)", 4 + 2 + 2 + 2 + 1; "store only selected indices")]
#[test_case("flat_map([1,2],x=>@x)", 4 + 2 + 2 + 2 + 2; "scalar flat map results")]
#[test_case("flat_map([[1],[2,3]],x=>@x)", 7 + 5 + 2 + 2 + 3; "store expanded items")]
#[test_case("sort_by(['中','q'],x=>@x)", 4 + 2 + 2 + 2 + 6 + 2; "account for both sort keys")]
#[test_case("scan([1,2],0,(a,x)=>@a)", 5 + 2 + 2 + 2 + 2; "store two accumulators")]
#[test_case("partition([1,2],x=>true)", 4 + 2 + 2 + 2 + 2 + 2; "partition and store both lists")]
#[test_case("collect_by(['中','中'],x=>@x)", 4 + 2 + 2 + 2 + 8 + 2 + 3; "full key and group membership")]
#[test_case("collect_by([[1,'中'],[1.0,'中']],x=>@x)", 8 + 6 + 2 + 2 + 2 * 6 + 2 + 3; "two full array keys but one group")]
#[test_case("collect_by([1,2,1],x=>@x)", 5 + 3 + 3 + 3 + 3 + 3 + 2 * 3; "two distinct keys")]
#[test_case("group_by(['中','中'],x=>@x)", 4 + 2 + 2 + 2 + 8 + 3; "group two values under one key")]
#[test_case("chunk_by(['中','中'],x=>@x)", 4 + 2 + 2 + 2 + 8 + 2 + 1; "two keys and slots in one chunk")]
#[test_case("chunk_by([1,2,1],x=>@x)", 5 + 3 + 3 + 3 + 3 + 3 + 3; "a returning key costs another chunk")]
#[test_case("lookup([['x',1],['y',2]],'x')", 9 + 6 + 2 + 1; "validate both pairs and compare one key")]
#[test_case("assoc([['x',1],['文',2]],'中')", 9 + 6 + 2 + 3; "only compare equal byte lengths on miss")]
// Fit the preflight bound exactly. The next statement must still be able to
// spend the difference between that bound and the actual output size.
#[test_case("fmt('%(:.12)','a'); str:wordcount('123456789')", 3 + 7 + 12; "text precision is checked but only one byte is emitted")]
#[test_case("str:regex_replace('aa','aa','$0'); abs(1)", 4 + 2 + 2 + 2 + 2 + 4; "whole match preflight")]
#[test_case("str:regex_replace('x','x','$$'); 1+2", 4 + 1 + 1 + 2 + 2 + 4; "escaped dollars still count in the bound")]
#[test_case("str:regex_replace('中','中','$0$0'); str:wordcount('ab')", 4 + 3 + 3 + 4 + 4 + 10; "repeated multi-byte backreferences")]
fn operation_work(call: &str, units: usize) {
    let name = call.split_once('(').unwrap().0;
    exact_work(call, units, name);
}

#[test]
fn utc_field_extraction_work() {
    exact_work("date:year(date:make(2024,2,29))", 5, "29");
}

#[test_case("'中' == '中文'", 3 + 3, "=="; "shorter left text")]
#[test_case("'中文' != '中'", 3 + 3, "!="; "shorter right text")]
#[test_case("[1,2]", 3 + 2, "["; "list literal slots")]
#[test_case("[1,'中'] == [2,'中文']", 7 + 4 + 6 + 9, "=="; "complete keys after mismatch")]
#[test_case("[] != [['中']]", 5 + 2 + 1 + 6, "!="; "nested list key")]
#[test_case("['中'] == '中'", 4 + 1 + 5 + 4, "=="; "list and scalar key")]
#[test_case("[['文',1],['中',2]]:中", 8 + 6 + 2 + 6, "中"; "same width keys before hit")]
#[test_case("[['中',1],['文',2]]:中", 8 + 6 + 2 + 3, "中"; "shape only after hit")]
fn operator_work(expression: &str, units: usize, token: &str) {
    exact_work(expression, units, token);
}

fn exact_work(call: &str, units: usize, token: &str) {
    // The referenced input costs one unit in addition to its byte length,
    // and evaluating the first statement costs one more.
    let prefix = "@pad; ";
    let source = format!("{prefix}{call}");
    let p = parse(&source).unwrap().bind(&["pad"]).unwrap();
    let bytes = 1_000_000 - 2 - units;
    let fits = [Text("a".repeat(bytes).into())];
    let over = [Text("a".repeat(bytes + 1).into())];
    let at = prefix.len() + call.rfind(token).unwrap();
    let expected = Error {
        kind: Kind::Limit,
        span: at..at + token.len(),
    };
    for program in [&p, &p.optimized()] {
        program.eval(&fits).unwrap().expect("result");
        assert_eq!(program.eval(&over).unwrap_err(), expected, "{call}");
        let err = program.eval_detailed(&over).unwrap_err();
        assert_eq!(err.error, expected);
        assert_eq!(err.limit_reason, Some(LimitReason::Work));
    }
}

#[test_case("str:truncate(\"上海\",2,suffix=\"甲乙\")", 4, "\"甲乙\""; "no truncation")]
#[test_case("str:truncate(\"上海\",1,suffix=\"甲乙\")", 13, "str:truncate"; "read and write one scalar")]
#[test_case("str:truncate(\"上海\",0,suffix=\"甲乙\")", 10, "str:truncate"; "empty result")]
fn truncate_work(call: &str, units: usize, token: &str) {
    exact_work(call, units, token);
}

#[test_case("sqrt(int('16'))", 5, "int"; "scalar conversion")]
#[test_case("pow(int('2'),int('-10'))", 9, "int"; "base and exponent conversion")]
fn explicit_conversion_work(call: &str, units: usize, token: &str) {
    exact_work(call, units, token);
}

#[test_case("sqrt('16')", 2, "'16'"; "scalar type error")]
#[test_case("pow('2','-10')", 3, "'-10'"; "power type error")]
fn rejected_math_arguments_charge_only_nodes(call: &str, units: usize, token: &str) {
    let prefix = "@pad; ";
    let source = format!("{prefix}{call}");
    let p = parse(&source).unwrap().bind(&["pad"]).unwrap();
    let bytes = 1_000_000 - 2 - units;
    let fits = [Text("a".repeat(bytes).into())];
    let over = [Text("a".repeat(bytes + 1).into())];
    let at = prefix.len() + call.rfind(token).unwrap();
    for program in [&p, &p.optimized()] {
        assert_eq!(program.eval(&fits).unwrap_err().kind, helixexpr::Kind::Type);
        let err = program.eval_detailed(&over).unwrap_err();
        assert_eq!(
            err.error,
            Error {
                kind: Kind::Limit,
                span: at..at + token.len(),
            },
            "{call}"
        );
        assert_eq!(err.limit_reason, Some(LimitReason::Work));
    }
}

// The outer call and its n-item input use 2 + 2*n units. The steps below
// distinguish paying for a visit, running the callback and collecting its result.
#[test_case("map([0,1],x=>@x)", 6, "map", Some(0); "first visit")]
#[test_case("map([0,1],x=>@x)", 6 + 1, "@x", Some(0); "first body")]
#[test_case("map([0,1],x=>@x)", 6 + 2, "map", Some(0); "first result slot")]
#[test_case("any([0,1,2],x=>@x)", 8 + 2, "any", Some(1); "any second visit")]
#[test_case("all([1,0,2],x=>@x)", 8 + 2 + 1, "@x", Some(1); "all second body")]
#[test_case("filter([0,1],x=>@x)", 6 + 2 + 2, "filter", Some(1); "only selected item needs space")]
#[test_case("filter_index([0,1],x=>@x)", 6 + 2 + 2, "filter_index", Some(1); "selected index slot")]
#[test_case("take_while([1,0,2],x=>@x)", 8 + 3, "take_while", Some(1); "visit stopping item")]
#[test_case("flat_map([1],x=>[@x,@x])", 4 + 1 + 5 + 1, "flat_map", Some(0); "expanded result slots")]
#[test_case("sort_by(['中'],x=>@x)", 4 + 2 + 3, "sort_by", Some(0); "full key size")]
#[test_case("sort_by(['中'],x=>@x)", 4 + 2 + 4, "sort_by", Some(0); "sort result slot")]
#[test_case("collect_by(['中'],x=>@x)", 4 + 2 + 4 + 1 + 2, "collect_by", Some(0); "new key and pair")]
#[test_case("collect_by([1,1],x=>@x)", 6 + 7 + 2, "collect_by", Some(1); "repeated key still costs work")]
#[test_case("collect_by([1,1],x=>@x)", 6 + 7 + 3, "collect_by", Some(1); "another member in a group")]
#[test_case("group_by(['中'],x=>@x)", 4 + 2 + 4 + 2, "group_by", Some(0); "new key and pair")]
#[test_case("group_by(['a','a'],x=>@x)", 6 + 7 + 2 + 1, "group_by", Some(1); "existing group member")]
#[test_case("chunk_by(['中'],x=>@x)", 4 + 2 + 3, "chunk_by", Some(0); "charge the complete key")]
#[test_case("chunk_by([1,1],x=>@x)", 6 + 5 + 3, "chunk_by", Some(1); "another member in a chunk")]
#[test_case("chunk_by([1,2],x=>@x)", 6 + 5 + 4, "chunk_by", Some(1); "new chunk slot")]
#[test_case("partition([false],x=>@x)", 4 + 2, "partition", Some(0); "rejected member")]
#[test_case("partition([true],x=>@x)", 4 + 3 + 1, "partition", None; "outer array after iteration")]
#[test_case("reduce([1,2],0,(a,x)=>@a)", 6 + 1 + 2, "reduce", Some(1); "second reduction visit")]
#[test_case("scan([1,2],0,(a,x)=>@a)", 6 + 1 + 3 + 2, "scan", Some(1); "second snapshot slot")]
fn callback_limit_location(call: &str, units: usize, token: &str, item: Option<usize>) {
    let prefix = "@pad; ";
    let source = format!("{prefix}{call}");
    let name = call.split_once('(').unwrap().0;
    let p = parse(&source)
        .unwrap()
        .with_source_id("work")
        .bind(&["pad"])
        .unwrap();
    let input = [Text("x".repeat(1_000_000 - 2 - units).into())];
    let start = source.find(token).unwrap();
    let expected = Error {
        kind: Kind::Limit,
        span: start..start + token.len(),
    };
    let frames: Vec<_> = item
        .into_iter()
        .map(|index| CallFrame {
            source_id: Some("work".into()),
            span: prefix.len()..prefix.len() + name.len(),
            callback: Some(Callback {
                name: name.into(),
                index,
            }),
        })
        .collect();
    for program in [&p, &p.optimized()] {
        assert_eq!(program.eval(&input).unwrap_err(), expected);
        let report = program.eval_detailed(&input).unwrap_err();
        assert_eq!(report.error, expected);
        assert_eq!(report.limit_reason, Some(LimitReason::Work));
        assert_eq!(report.frames, frames);
    }
}

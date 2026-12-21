//! Small expressions with exactly enough work left, or one unit less.
use helixexpr::{Error, Kind, LimitReason, Value::Text, parse};
use test_case::test_case;

// Count nodes first. Other terms show input bytes, output bytes, visits or slots.
#[test_case("wordcount('中x')", 2 + 4; "scan UTF-8")]
#[test_case("upper('中a')", 2 + 4 + 4; "scan and build UTF-8")]
#[test_case("replace('中x','x','')", 4 + 4 + 1 + 3; "scan subject and pattern then emit")]
#[test_case("starts_with('中文','中')", 3 + 3; "test a prefix")]
#[test_case("contains('x中','中')", 3 + 4 + 3; "search for UTF-8")]
#[test_case("take('中x',1)", 3 + 4 + 3; "take one scalar")]
#[test_case("drop('x中',1)", 3 + 4 + 3; "drop one scalar")]
#[test_case("substr('x中',1,1)", 4 + 4 + 3; "select one scalar")]
#[test_case("truncate('abc',2,'中')", 4 + 3 + 1 + 3; "add a UTF-8 suffix")]
#[test_case("str(['中',null])", 4 + 2 + 12; "include quotes brackets and comma")]
#[test_case("int('123')", 2 + 3; "parse an integer")]
#[test_case("sqrt('16')", 2 + 2; "parse a scalar math argument")]
#[test_case("fmt('中%(:4)%%',1)", 3 + 10 + 8; "template and escaped output")]
#[test_case("regex_match('中文','中')", 3 + 3 + 6; "pattern and subject")]
#[test_case("regex_extract('a中','(中)',1)", 4 + 5 + 4 + 3; "return a capture")]
#[test_case("regex_replace('aba','a','中')", 4 + 1 + 3 + 3 + 2 * 3 + 7; "expand twice and copy the gap")]
#[test_case("base64('中')", 2 + 3 + 4; "encode")]
#[test_case("unbase64('5Lit')", 2 + 4 + 3; "decode")]
#[test_case("md5('中')", 2 + 3 + 32; "digest")]
#[test_case("strftime('2024-01-01T00:00:00Z','%Y')", 3 + 20 + 2 + 4; "parse and format time")]
#[test_case("strptime('2024-01-01T00:00:00','%Y-%m-%dT%H:%M:%S')", 3 + 19 + 17; "parse time and template")]
#[test_case("split('中,a',',')", 3 + 5 + 1 + 4 + 2; "split into two slots")]
#[test_case("join(['中','a'],',')", 5 + 2 + 2 + 5; "join two slots")]
#[test_case("sum([1,2])", 4 + 2 + 2; "visit numeric values")]
#[test_case("reverse(range(5))", 3 + 5 + 5; "reorder uniquely held items")]
#[test_case("sort([2,1])", 4 + 2 + 2 + 2; "validate keys and reorder")]
#[test_case("unique([2,1,2])", 5 + 3 + 4 + 2; "store only distinct values")]
#[test_case("contains(['中',2],'中')", 5 + 2 + 6 + 4; "validate the entire array and target")]
#[test_case("flatten([[1],2])", 5 + 3 + 2 + 2; "visit and emit flattened items")]
#[test_case("slice([1,2,3],1)", 6 + 3 + 2; "copy a subrange")]
#[test_case("replace_nth([1,2],0,3)", 6 + 2 + 2; "replace one slot")]
#[test_case("concat([1,2],[3])", 6 + 3 + 3; "concatenate arrays")]
#[test_case("grouped([1,2,3],2)", 6 + 3 + 3 + 2; "two groups")]
#[test_case("zip([1,2],[3])", 6 + 3 + 2 + 1; "one zipped pair")]
#[test_case("map([1,2],x=>@x)", 4 + 2 + 2 + 2 + 2; "visit read and store")]
#[test_case("filter([0,2],x=>@x)", 4 + 2 + 2 + 2 + 1; "store only selected items")]
#[test_case("flat_map([[1],[2,3]],x=>@x)", 7 + 5 + 2 + 2 + 3; "store expanded items")]
#[test_case("sort_by(['中','q'],x=>@x)", 4 + 2 + 2 + 2 + 6 + 2; "account for both sort keys")]
#[test_case("scan([1,2],0,(a,x)=>@a)", 5 + 2 + 2 + 2 + 2; "store two accumulators")]
#[test_case("partition([1,2],x=>true)", 4 + 2 + 2 + 2 + 2 + 2; "partition and store both lists")]
#[test_case("group_by(['中','中'],x=>@x)", 4 + 2 + 2 + 2 + 8 + 3; "group two values under one key")]
#[test_case("lookup([['x',1],['y',2]],'x')", 9 + 6 + 2 + 1; "validate both pairs and compare one key")]
fn operation_work(call: &str, units: usize) {
    // The referenced input costs one unit in addition to its byte length,
    // and evaluating the first statement costs one more.
    let prefix = "@pad; ";
    let source = format!("{prefix}{call}");
    let p = parse(&source).unwrap().bind(&["pad"]).unwrap();
    let bytes = 1_000_000 - 2 - units;
    let fits = [Text("a".repeat(bytes).into())];
    let over = [Text("a".repeat(bytes + 1).into())];
    let expected = Error {
        kind: Kind::Limit,
        span: prefix.len()..prefix.len() + call.find('(').unwrap(),
    };
    for program in [&p, &p.optimized()] {
        program.eval(&fits).unwrap().expect("result");
        assert_eq!(program.eval(&over).unwrap_err(), expected, "{call}");
        let err = program.eval_detailed(&over).unwrap_err();
        assert_eq!(err.error, expected);
        assert_eq!(err.limit_reason, Some(LimitReason::Work));
    }
}

use helixexpr::{Kind, Kind::*, Value, Value::*, parse};
use test_case::test_case;

use crate::errors::{Stage, Stage::*, fails_at, fails_at_call};
use crate::support::check;

#[test_case("len(range(1,10,step=3))", Int(3); "exclusive upper bound")]
#[test_case("count(range(3,3,step=-1))", Int(0); "equal endpoints")]
#[test_case("is_empty(range(1,4,step=-2))", Bool(true); "opposite direction")]
#[test_case("first(range(0,0))", Null; "first of empty")]
#[test_case("last(range(1,4,step=-1))", Null; "last of empty")]
#[test_case("first(range(9223372036854775806,9223372036854775807,step=2))", Int(i64::MAX-1); "overflow after first")]
#[test_case("last(range(9223372036854775807,-9223372036854775808,step=-9223372036854775808))", Int(-1); "minimum step")]
#[test_case("last(range(-9223372036854775808,9223372036854775807,step=9223372036854775807))", Int(i64::MAX-1); "last offset exceeds i64")]
#[test_case("range(9007199254740992,9007199254740994,step=1.5) | count()", Int(1); "float reaches endpoint early")]
#[test_case("range(-1,0.5,step=0.1) | last()", Float(0.4000000000000001); "float with one rounding")]
fn direct_range_queries(source: &str, expected: Value) {
    check(source, expected);
}

#[test_case("range(0,3)", List([Int(0), Int(1), Int(2)].into()); "range from zero")]
#[test_case("range(3,1)", List([].into()); "range empty ascending")]
#[test_case("range(4,-1,step=-2)", List([Int(4), Int(2), Int(0)].into()); "range descending by two")]
#[test_case(
    "range(-9223372036854775808,9223372036854775807,step=9223372036854775807)",
    List([Int(i64::MIN),Int(-1),Int(i64::MAX-1)].into());
    "ascending offset exceeds i64"
)]
#[test_case(
    "range(9223372036854775807,-9223372036854775808,step=-9223372036854775807)",
    List([Int(i64::MAX),Int(0),Int(-i64::MAX)].into());
    "descending offset exceeds i64"
)]
#[test_case(
    "concat([1],null,[],[[2]],null,['中'])",
    List([Int(1),List([Int(2)].into()),Text("中".into())].into());
    "concat skips missing arrays without flattening nested elements"
)]
#[test_case(
    "range(9223372036854775806,9223372036854775807,step=2)",
    List([Int(i64::MAX - 1)].into());
    "range final step beyond i64"
)]
#[test_case(
    "range(1,5) | reverse() | join(',')",
    Text("4,3,2,1".into());
    "reverse and join range"
)]
#[test_case(
    "' aß中 ' | str:trim() | str:upper() | str:lower()",
    Text("ass中".into());
    "trim and change unicode case"
)]
#[test_case("str:split('中😀','') | reverse() | join('')", Text("😀中".into()); "reverse unicode scalars")]
#[test_case(
    "str:split('a,,b,',',')",
    List([
        Text("a".into()),
        Text("".into()),
        Text("b".into()),
        Text("".into()),
    ].into());
    "split keeps empty fields"
)]
#[test_case(
    "str:split('中😀','')",
    List([Text("中".into()), Text("😀".into())].into());
    "split unicode scalars"
)]
#[test_case("str:split('','')", List([].into()); "split empty text")]
#[test_case(
    "map(range(1,4),n=>pow(@n,2))",
    List([Int(1), Int(4), Int(9)].into());
    "map squares over range"
)]
fn sequences_and_text(source: &str, expected: Value) {
    check(source, expected);
}

#[test_case("range()", Check, Arity; "range missing end")]
#[test_case("zip([])", Check, Arity; "zip missing second list")]
#[test_case("type()", Check, Arity; "type missing value")]
#[test_case("is_numeric(1,2)", Check, Arity; "is_numeric extra value")]
#[test_case("str:starts_with(1,2)", Eval, Type; "starts_with numbers")]
#[test_case("str:ends_with(1,2)", Eval, Type; "ends_with numbers")]
#[test_case("str:wordcount([])", Eval, Type; "wordcount list")]
#[test_case("str:len([])", Eval, Type; "char_len list")]
#[test_case("str:substr('abc')", Check, Arity; "substr missing start")]
#[test_case("str:substr('abc',1,2,3)", Check, Arity; "substr extra argument")]
#[test_case("str:substr('abc',NaN)", Eval, Domain; "substr nan start")]
#[test_case("str:substr('abc',1,length=-Inf)", Eval, Domain; "substr infinite length")]
#[test_case("str:substr('abc',1e30)", Eval, Overflow; "substr start overflow")]
#[test_case("str:substr('abc','1')", Eval, Type; "substr text start")]
#[test_case("str:substr('abc',1,length=false)", Eval, Type; "substr boolean length")]
#[test_case("str:substr('abc',1.9,length=1)", Eval, Domain; "substr fractional start")]
#[test_case("str:substr('a中😀b',-3,length=-1.9)", Eval, Domain; "substr negative fractional length")]
#[test_case("str:take('中文',0.5)", Eval, Domain; "take less than one scalar")]
#[test_case("str:drop('中😀文',-1.9)", Eval, Domain; "drop fractional cut point")]
#[test_case("str:truncate('中文本',1.9,suffix='')", Eval, Domain; "truncate fractional length")]
#[test_case("str:truncate('中',-1)", Eval, Bounds; "truncate negative width")]
#[test_case("str:truncate(1,2)", Eval, Type; "truncate numeric input")]
#[test_case("str:truncate('a',2,suffix=1)", Eval, Type; "truncate numeric suffix")]
#[test_case("str:truncate('a',2,'',1)", Check, Arity; "truncate extra argument")]
#[test_case("str:replace(1,2,3)", Eval, Type; "replace numeric arguments")]
#[test_case(
    "str:replace(join(range(0,1000),''),'',join(range(0,1000),''))",
    Eval, Limit;
    "replace output budget"
)]
#[test_case("concat()", Check, Arity; "concat missing arguments")]
#[test_case("zip([],1)", Eval, Type; "zip scalar after empty list")]
#[test_case("concat([],1)", Eval, Type; "concat mixed list and scalar")]
#[test_case("nth(1,2)", Eval, Type; "nth scalar")]
#[test_case("replace_nth([],0,1)", Eval, Bounds; "replace_nth empty list")]
#[test_case("filter_index([], (x,y)=>true)", Check, Arity; "filter_index binary callback")]
#[test_case("flat_map([],1)", Eval, Type; "flat_map scalar callback")]
#[test_case("range(1,2,3,4)", Check, Arity; "range extra argument")]
#[test_case("range(1,2,step=0)", Eval, Domain; "range zero step")]
#[test_case("range(0,9223372036854775807)", Eval, Limit; "range element limit")]
#[test_case("join(range(0,100000),'0123456789')", Eval, Limit; "join output budget")]
#[test_case("join([null,[]],',')", Eval, Type; "join nested list after null")]
#[test_case("str:split(1,'')", Eval, Type; "split number on empty text")]
#[test_case("str:split(1,2)", Eval, Type; "split numeric arguments")]
#[test_case("join(1,2)", Eval, Type; "join numeric arguments")]
#[test_case("str:reverse(fmt('%(:500001)',0))", Eval, Limit; "reverse text budget")]
#[test_case("reverse(42)", Eval, Type; "reverse number")]
#[test_case("sort('ab')", Eval, Type; "sort still requires a list")]
#[test_case("str:is_empty(x=>@x)", Eval, Type; "functions are not text")]
fn invalid_sequences(source: &str, stage: Stage, kind: Kind) {
    fails_at_call(source, stage, kind);
}

#[test_case("nth([3],0)", Int(3); "nth first element")]
#[test_case("nth([],0)", Null; "nth empty list")]
#[test_case("[1] as @a; nth(@a,1)", Null; "nth past bound list")]
#[test_case("nth([1],-1)", Int(1); "nth last element")]
#[test_case(
    "[1] as @a; [replace_nth(@a,0,2),@a]",
    List([List([Int(2)].into()), List([Int(1)].into())].into());
    "replace_nth preserves input"
)]
#[test_case("take([1],-1)", List([].into()); "take negative count")]
#[test_case("str:take('甲乙丙',-1)", Text("甲乙".into()); "negative cut counts characters")]
#[test_case("take([1,2,3],-1)", List([Int(1), Int(2)].into()); "negative cut counts list items")]
#[test_case("drop([1],9223372036854775807)", List([].into()); "drop maximum count")]
#[test_case("str:take('中😀a',2)", Text("中😀".into()); "take unicode scalars")]
#[test_case("str:drop('中😀a',2)", Text("a".into()); "drop unicode scalars")]
#[test_case("is_empty([])", Bool(true); "is_empty list")]
#[test_case("str:is_empty(' ')", Bool(false); "is_empty space")]
#[test_case("str:concat('中','a')", Text("中a".into()); "concat unicode text")]
#[test_case("concat([1],[],[2])", List([Int(1), Int(2)].into()); "concat lists")]
#[test_case("flatten([1,[],[[2]]])", List([Int(1), List([Int(2)].into())].into()); "flatten one level")]
#[test_case(
    "zip([1,2],[3],[4])",
    List([List([Int(1), Int(3), Int(4)].into())].into());
    "zip stops at shortest"
)]
#[test_case("zip([], [1])", List([].into()); "zip empty input")]
#[test_case(
    "grouped([1,2,3],2)",
    List([List([Int(1), Int(2)].into()), List([Int(3)].into())].into());
    "grouped partial tail"
)]
#[test_case("grouped([1],1)", List([List([Int(1)].into())].into()); "grouped single element")]
#[test_case(
    "partition([2,1,3],x=>@x>1)",
    List([List([Int(2), Int(3)].into()), List([Int(1)].into())].into());
    "partition preserves order"
)]
#[test_case(
    "partition([],x=>true)",
    List([List([].into()), List([].into())].into());
    "partition empty list"
)]
#[test_case(
    "[1,0,2] | take_while(x=>if(@x==2,1/0,true) and @x>0)",
    List([Int(1)].into());
    "take_while stops before error"
)]
#[test_case(
    "1 as @n; filter_index([2,1,3],x=>@x>@n)",
    List([Int(0), Int(2)].into());
    "filter_index captures threshold"
)]
#[test_case(
    "flat_map([1,2],x=>if(@x==1,@x,[@x,@x]))",
    List([Int(1), Int(2), Int(2)].into());
    "flat_map scalar and list results"
)]
#[test_case("is_empty(date:parse('2024-02-29 12:00:00','%F %T'))", Bool(false); "datetime is not empty")]
#[test_case("str:trim('　中　')", Text("中".into()); "trim ideographic spaces")]
fn sequence_transforms(source: &str, expected: Value) {
    check(source, expected);
}

#[test_case("str:replace('甲乙甲','甲','丙')"; "ordinary")]
#[test_case("'甲乙甲' | str:replace('甲','丙')"; "implicit pipe")]
#[test_case("'甲乙甲' | str:replace(_,'甲','丙')"; "explicit pipe")]
fn replace_keeps_argument_order(source: &str) {
    check(source, Text("丙乙丙".into()));
}

// Seven nodes, 12 template bytes, the formatted field and its two copies.
// 7 + 12 + 3 * 333325 leaves six bytes to scan and emit the original scalar.
#[test_case("中", Ok(Int(666_651)); "exact fit")]
#[test_case("😀", Err(Limit); "one extra byte")]
fn replace_counts_utf8_bytes_around_empty_matches(
    ch: &str,
    expected: Result<Value, Kind>,
) {
    let source = format!("str:len(str:replace('{ch}','',fmt('%(:0>333325)',0)))");
    let p = parse(&source).unwrap().bind(&[]).unwrap();
    let expected = expected
        .map(Some)
        .map_err(|kind| helixexpr::Error { kind, span: 8..19 });
    for p in [&p, &p.optimized()] {
        assert_eq!(p.eval(&[]), expected);
    }
}

#[test_case("str:take('甲乙丙',1.5)", 0..8; "ordinary")]
#[test_case("'甲乙丙' | str:take(1.5)", 14..22; "implicit pipe")]
#[test_case("'甲乙丙' | str:take(_,1.5)", 14..22; "explicit pipe")]
fn fractional_cut_points_report_the_call_name(
    source: &str,
    span: std::ops::Range<usize>,
) {
    fails_at(source, Eval, Domain, span);
}

#[test_case(List([Null].into()), List([Int(1)].into()), Ok(List([Null,Int(1)].into())); "null member retained")]
#[test_case(Int(42), Text("甲".into()), Err(Type); "no scalar conversion")]
#[test_case(Text("甲".into()), Null, Err(Type); "text is not a list")]
#[test_case(Text("甲".into()), Text("乙".into()), Err(Type); "two strings")]
#[test_case(Null, Null, Ok(List([].into())); "two missing lists")]
#[test_case(Null, List([Int(1)].into()), Ok(List([Int(1)].into())); "missing first list")]
#[test_case(Null, Text("甲".into()), Err(Type); "missing list then text")]
#[test_case(List([Int(1)].into()), Null, Ok(List([Int(1)].into())); "missing list")]
#[test_case(List([Int(1)].into()), Text("甲".into()), Err(Type); "mixed inputs")]
fn value_concat_agrees_with_the_builtin(
    left: Value,
    right: Value,
    expected: Result<Value, Kind>,
) {
    assert_eq!(left.concat(&right), expected);
    let p = parse("concat(@a,@b)").unwrap().bind(&["a", "b"]).unwrap();
    let args = [left, right];
    let expected = expected
        .map(Some)
        .map_err(|kind| helixexpr::Error { kind, span: 0..6 });
    for p in [&p, &p.optimized()] {
        assert_eq!(p.eval(&args), expected);
    }
}

#[test_case("take(null,2)"; "take at a positive position")]
#[test_case("take(null,-1)"; "take at a negative position")]
#[test_case("drop(null,2)"; "drop at a positive position")]
#[test_case("drop(null,-1)"; "drop at a negative position")]
#[test_case("take(null,0)"; "take at zero")]
#[test_case("null | drop(-1)"; "drop in a pipe")]
fn missing_sequence_remains_null(source: &str) {
    check(source, Null);
}

#[test_case("take(null,null)", Type, 0..4; "missing cut point")]
#[test_case("'中'; take(null,'2')", Type, 7..11; "invalid cut point after multibyte source")]
#[test_case("'中'; take(null,1.5)", Domain, 7..11; "fractional cut point after multibyte source")]
#[test_case("drop(null,NaN)", Domain, 0..4; "nonfinite cut point")]
#[test_case("'中'; null | take(0.5)", Domain, 14..18; "fractional cut point after unicode text")]
#[test_case("null | drop(-1.9)", Domain, 7..11; "fractional cut point in pipe")]
#[test_case("drop(null,1e30)", Overflow, 0..4; "out of range cut point")]
#[test_case("str:contains(null,[])", Type, 0..12; "array is not a text pattern")]
#[test_case("str:contains(null,x=>@x)", Type, 0..12; "function is not a text pattern")]
#[test_case("str:contains(x=>@x,null)", Type, 0..12; "function is not text input")]
fn missing_sequence_preserves_other_argument_errors(
    source: &str,
    kind: Kind,
    span: std::ops::Range<usize>,
) {
    fails_at(source, Eval, kind, span);
}

#[test_case("str:contains(null,'ul')", 0..12; "missing text")]
#[test_case("str:contains(null,'')", 0..12; "empty pattern against missing text")]
#[test_case("str:contains('null',null)", 0..12; "missing pattern")]
#[test_case("str:contains(null,null)", 0..12; "both text arguments are missing")]
#[test_case("'ul' | str:contains(null,_)", 7..19; "piped pattern on missing text")]
#[test_case("null | str:contains('ul')", 7..19; "missing text in an implicit pipe")]
#[test_case("'null' | str:contains(_,null)", 9..21; "missing pattern in an explicit pipe")]
#[test_case("'中'; str:contains(null,'ul')", 7..19; "missing text after multibyte source")]
fn contains_rejects_missing_text(source: &str, span: std::ops::Range<usize>) {
    fails_at(source, Eval, Type, span);
}

#[test_case(
    "unique([1,1.0,'1',true,null,null,1])",
    List([Int(1), Text("1".into()), Bool(true), Null].into());
    "unique mixed types"
)]
#[test_case("unique([0.0,-0.0,0])", List([Float(0.0)].into()); "unique retains first zero sign")]
#[test_case(
    "unique([9007199254740993,9007199254740992.0]) | len()",
    Int(2);
    "unique distinguishes large integers"
)]
#[test_case(
    "unique([[['x',[1]]],[['x',[1.0]]]]) | len()",
    Int(1);
    "unique compares nested numbers"
)]
#[test_case("contains([1],'1')", Bool(false); "contains distinguishes number and text")]
#[test_case("contains([[1]],[1.0])", Bool(true); "contains compares nested numbers")]
#[test_case("contains([],null)", Bool(false); "contains empty list")]
#[test_case("contains([null],null)", Bool(true); "null matches a null member")]
#[test_case("contains([null],'null')", Bool(false); "literal text differs from a null member")]
#[test_case("str:contains('null','ul')", Bool(true); "literal text still matches")]
#[test_case("str:contains('','')", Bool(true); "empty text still matches an empty substring")]
#[test_case("str:contains('123',str(2))", Bool(true); "numeric text pattern")]
#[test_case("str:contains(str(123),'2')", Bool(true); "numeric text input")]
#[test_case("str:take('null',-1)", Text("nul".into()); "take literal null text")]
#[test_case("str:drop('null',2)", Text("ll".into()); "drop literal null text")]
#[test_case("str:take('',2)", Text("".into()); "take empty text is text")]
#[test_case("str:drop('',-1)", Text("".into()); "drop empty text is text")]
#[test_case("str:contains('中文','文')", Bool(true); "contains unicode text")]
#[test_case("str:starts_with('中文','中')", Bool(true); "starts_with unicode prefix")]
#[test_case("str:ends_with('中文','中')", Bool(false); "ends_with mismatched suffix")]
#[test_case("str:len('中😀')", Int(2); "char_text length counts unicode scalars")]
#[test_case("str:wordcount(' a　中  b ')", Int(3); "wordcount unicode whitespace")]
#[test_case("str:substr('中',-1,length=1)", Text("中".into()); "substr negative unicode start")]
#[test_case("str:substr('a',0,length=-1)", Text("".into()); "substr excludes last scalar")]
#[test_case("str:substr('abc',int(1.9),length=int(1.9))", Text("b".into()); "substr explicit truncation")]
#[test_case("str:substr('abc',-4,length=2)", Text("a".into()); "substr partially before start")]
#[test_case("str:substr('abc',-5,length=2)", Text("".into()); "substr entirely before start")]
#[test_case("str:substr('abc',1,length=0)", Text("".into()); "substr zero length")]
#[test_case("str:substr('abc',2,length=-2)", Text("".into()); "substr end before start")]
#[test_case("str:substr('abc',0,length=-9223372036854775808)", Text("".into()); "substr minimum length")]
#[test_case("str:substr('abc',-9223372036854775808,length=1)", Text("".into()); "substr minimum start")]
#[test_case("str:substr('abc',9223372036854775807,length=1)", Text("".into()); "substr maximum start")]
#[test_case("str:substr('a中😀b',-3.0,length=-1.0)", Text("中😀".into()); "substr negative integer valued floats")]
#[test_case("str:substr('abcdef',-3)", Text("def".into()); "substr with omitted length")]
#[test_case("'abcdef' | str:substr(_,1,length=-2)", Text("bcd".into()); "substr piped placeholder")]
#[test_case("str:substr('a中😀b',1,length=2)", Text("中😀".into()); "substr unicode scalars")]
#[test_case("str:substr('abc',1,length=9223372036854775807)", Text("bc".into()); "substr maximum length")]
#[test_case("str:substr('abc',5,length=2)", Text("".into()); "substr past end")]
#[test_case("str:truncate('hello world',5)", Text("he...".into()); "truncate default ellipsis")]
#[test_case("str:truncate('中文😀',2,suffix='…')", Text("中…".into()); "truncate unicode suffix")]
#[test_case("str:truncate('abc',2)", Text("..".into()); "truncate suffix is clipped to width")]
#[test_case("str:truncate('abc',3)", Text("abc".into()); "truncate exact fit")]
#[test_case("str:replace('中😀','','-')", Text("-中-😀-".into()); "replace empty pattern between scalars")]
#[test_case("str:replace('aaa','aa','x')", Text("xa".into()); "replace nonoverlapping matches")]
#[test_case("str:len(\"中文\")", Int(2); "text length counts unicode scalars")]
fn membership_and_text(source: &str, expected: Value) {
    check(source, expected);
}

#[test_case(
    "map([null,true,1,1.0,'1',[],[['x',1]]],x=>type(@x))",
    List(
        ["null", "bool", "int", "float", "string", "list", "list"]
            .map(|s| Text(s.into()))
            .to_vec().into(),
    );
    "type names"
)]
#[test_case(
    "[is_list([['x',1]]),is_null(null),is_bool(true),is_int(1),is_float(1.0),is_string('001'),is_list([]),is_numeric(1),is_numeric(1.0)]",
    List(vec![Bool(true); 9].into());
    "predicates accept matching types"
)]
#[test_case(
    "[is_null(''),is_bool(1),is_int(1.0),is_float(1),is_string(1),is_list(null),is_numeric('001'),is_numeric(false)]",
    List(vec![Bool(false); 8].into());
    "predicates reject other types"
)]
fn inspect_types_without_coercion(source: &str, expected: Value) {
    check(source, expected);
}

#[test_case("<", "lt", true; "less than")]
#[test_case("<=", "le", true; "less or equal")]
#[test_case(">", "gt", false; "greater than")]
#[test_case(">=", "ge", false; "greater or equal")]
fn text_ordering_requires_string_functions(op: &str, name: &str, expected: bool) {
    let source = format!("'10' {op} '2'");
    fails_at(&source, Eval, Type, 5..5 + op.len());
    let source = format!("str:{name}(@左,@右)");
    let p = parse(&source).unwrap().bind(&["左", "右"]).unwrap();
    for q in [&p, &p.optimized()] {
        assert_eq!(
            q.eval(&[Text("10".into()), Text("2".into())]),
            Ok(Some(Bool(expected)))
        );
        assert_eq!(
            q.eval(&[Text("中".into()), Text("中".into())]),
            Ok(Some(Bool(op.ends_with('='))))
        );
    }
}

#[test_case("str:concat('a',str(null))", "a"; "concat trailing null")]
#[test_case("str:concat(str(null),str(null))", ""; "concat two nulls")]
#[test_case("str:concat('a','null')", "anull"; "concat literal null text")]
#[test_case("str:concat('a',str(null),'b')", "ab"; "concat middle null")]
#[test_case("str:concat(str(null),'x')", "x"; "concat leading null")]
#[test_case("join([1,null,3],',')", "1,,3"; "join middle null")]
#[test_case("join([1,'null',3],',')", "1,null,3"; "join literal null text")]
#[test_case("join([null,null],',')", ","; "join two nulls")]
#[test_case("join([null],',')", ""; "join one null")]
#[test_case("join([null,0,false,null],'|')", "|0|false|"; "join preserves zero and false")]
#[test_case("fmt('%()',null)", ""; "fmt empty field")]
#[test_case("fmt('[%(:>3)]',null)", "[   ]"; "fmt padded field")]
#[test_case("fmt('%(2)%[1]%{2}',null,'a')", "aa"; "fmt indexed fields")]
#[test_case("type(null)", "null"; "type of null")]
#[test_case("type('null')", "string"; "type of literal null text")]
fn null_in_text_output(source: &str, expected: &str) {
    check(source, Text(expected.into()));
}

#[test]
fn null_bound_as_an_input() {
    let p = parse(concat!(
        "[@x,type(@x),@x=='',@x=='null',is_null(@x),str:concat('a',str(@x)),",
        "join([1,@x,3],','),fmt('%()',@x),str:concat(str(@x),'b'),join(@x,',')]",
    ))
    .unwrap()
    .bind(&["x"])
    .unwrap();
    for q in [&p, &p.optimized()] {
        assert_eq!(
            q.eval(&[Null]),
            Ok(Some(List(
                [
                    Null,
                    Text("null".into()),
                    Bool(false),
                    Bool(false),
                    Bool(true),
                    Text("a".into()),
                    Text("1,,3".into()),
                    Text("".into()),
                    Text("b".into()),
                    Null
                ]
                .into()
            )))
        );
    }
}

// The exact product of the binary64 approximation to 0.1 and 10 exceeds
// one by 2^-54. Rounding before subtracting one would produce zero.
#[test_case("nth(range(-1,0.5,step=0.1),10)", Float(5.551115123125783e-17); "one rounding ascending")]
#[test_case("nth(range(1,-0.5,step=-0.1),10)", Float(-5.551115123125783e-17); "one rounding descending")]
#[test_case("range(1.0,1,step=0.1)", List([].into()); "equal mixed endpoints")]
#[test_case("range(2,3,step=-1.0)", List([].into()); "descending step towards larger end")]
#[test_case("range(2,1,step=1.0)", List([].into()); "ascending step towards smaller end")]
#[test_case("range(0,1.0000000000000009,step=1)", List([Float(0.)].into()); "four ULPs above one")]
#[test_case("range(0,1.0000000000000011,step=1)", List([Float(0.),Float(1.)].into()); "five ULPs above one")]
#[test_case("range(9007199254740992,9007199254740994,step=1.5)", List([Float(9007199254740992.)].into()); "rounded item reaches endpoint")]
#[test_case("range(-9007199254740992,-9007199254740994,step=-1.5)", List([Float(-9007199254740992.)].into()); "rounded item reaches lower endpoint")]
#[test_case("range(0.0,5e-324,step=1e308)", List([Float(0.)].into()); "positive quotient underflows to zero")]
#[test_case("range(1e308,-1e308,step=-1e308)", List([Float(1e308),Float(0.)].into()); "negative distance overflows")]
fn floating_range_endpoints(source: &str, expected: Value) {
    check(source, expected);
}

#[test_case("range(1,1,step=-0.0)"; "negative zero on empty interval")]
#[test_case("range(NaN,1,step=1)"; "nan start")]
#[test_case("range(1,NaN,step=-1)"; "nan end")]
#[test_case("range(1,1,step=NaN)"; "nan step on empty interval")]
#[test_case("range(Inf,Inf,step=-1)"; "equal infinite endpoints")]
#[test_case("range(1,2,step=-Inf)"; "infinite step even in wrong direction")]
#[test_case("range(9007199254740991.0,9007199254740996,step=1)"; "ascending step stalls after advancing")]
#[test_case("range(-9007199254740991.0,-9007199254740996,step=-1)"; "descending step stalls after advancing")]
fn floating_range_domain(source: &str) {
    fails_at_call(source, Eval, Domain);
}

#[test_case("count(list(reduce(range(0,96),null,(a,x)=>[@a])))", Int(1); "reuse at maximum depth")]
#[test_case("list(null)", List([].into()); "missing")]
#[test_case("list([])", List([].into()); "empty list")]
#[test_case("list(list([null,[1]]))", List([Null,List([Int(1)].into())].into()); "preserve nested positions")]
#[test_case("list(false)", List([Bool(false)].into()); "false")]
#[test_case("list(0)", List([Int(0)].into()); "zero")]
#[test_case("list('')", List([Text("".into())].into()); "empty field")]
#[test_case("type(first(list(x=>1%false)))", Text("lambda".into()); "unevaluated function")]
#[test_case("3 as @list; list(x=>@x+@list) as @fs; 9 as @list; first(@fs)(2)", Int(5); "closure capture")]
fn explicit_list_conversion(source: &str, expected: Value) {
    check(source, expected);
}

#[test_case("str:reverse('ab')", Text("ba".into()); "reverse text")]
#[test_case("str:reverse('')", Text("".into()); "empty text")]
#[test_case("'中😀' | str:reverse()", Text("😀中".into()); "reverse multibyte text")]
#[test_case("str:reverse('é')", Text("\u{301}e".into()); "combining mark")]
#[test_case("str:reverse('👩‍💻')", Text("💻‍👩".into()); "zero width joiner")]
fn text_reversal(source: &str, expected: Value) {
    check(source, expected);
}

#[test_case("first('')", 0..5; "first empty text")]
#[test_case("last('')", 0..4; "last empty text")]
#[test_case("'中😀' | first()", 12..17; "piped first")]
#[test_case("'中😀' | last(_)", 12..16; "piped last")]
#[test_case("last('é')", 0..4; "last combining mark")]
#[test_case("first('👩‍💻')", 0..5; "first emoji scalar")]
fn endpoints_reject_text(source: &str, span: std::ops::Range<usize>) {
    fails_at(source, Eval, Type, span);
}
#[test_case("str:truncate('上海',0)", Text("".into()); "truncate zero width")]
#[test_case("str:truncate('上海',1)", Text(".".into()); "truncate single scalar suffix")]
#[test_case("str:truncate('上海',1,suffix='甲乙')", Text("甲".into()); "truncate clips suffix")]
#[test_case("str:truncate('上海',2)", Text("上海".into()); "truncate exact width")]
#[test_case("str:truncate('abcdef',4)", Text("a...".into()); "truncate keeps text prefix")]
#[test_case("str:truncate('上海',1,suffix='')", Text("上".into()); "truncate empty suffix")]
fn truncate_width(source: &str, expected: Value) {
    check(source, expected);
}

#[test_case("str:truncate('a',-1,suffix=1)", Eval, Type; "suffix type before bounds")]
#[test_case("str:truncate('a',1.5,suffix=1)", Eval, Domain; "length domain before suffix")]
#[test_case("str:truncate('a',-1,suffix='')", Eval, Bounds; "negative width")]
fn truncate_check_order(source: &str, stage: Stage, kind: Kind) {
    fails_at_call(source, stage, kind);
}

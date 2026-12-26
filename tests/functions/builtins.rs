use helixexpr::{Error, Kind, Kind::*, Value, Value::*, parse};
use test_case::test_case;

use crate::errors::{Stage, Stage::*, fails_at, fails_at_call, fails_on};
use crate::support::check;

#[test_case("int('9007199254740993')", Int(9007199254740993); "int large decimal text")]
#[test_case("int('-3.8')", Int(-3); "int truncates negative decimal")]
#[test_case("float('1e3')", Float(1000.0); "float exponent")]
#[test_case("int(true)", Int(1); "int true")]
#[test_case("float(false)", Float(0.0); "float false")]
#[test_case("float(null)", Null; "float null")]
#[test_case("round(-2.5)", Int(-3); "round negative tie")]
#[test_case("floor(-1.2)", Int(-2); "floor negative fraction")]
#[test_case("ceil(-1.2)", Int(-1); "ceil negative fraction")]
#[test_case("ceil(9223372036854775807)", Int(i64::MAX); "ceil maximum integer")]
#[test_case("sin(0)", Float(0.0); "sin zero")]
#[test_case("cos(0)", Float(1.0); "cos zero")]
#[test_case("tan(0)", Float(0.0); "tan zero")]
#[test_case("ln(1)", Float(0.0); "ln one")]
#[test_case("log10(100)", Float(2.0); "log10 one hundred")]
#[test_case("exp(0)", Float(1.0); "exp zero")]
#[test_case("pow(2,3)", Float(8.0); "pow integer arguments")]
#[test_case("pow(-1,9007199254740993)", Float(-1.0); "pow large odd exponent")]
#[test_case("min(4,1,2)", Int(1); "min multiple values")]
#[test_case("max(2)", Int(2); "max single value")]
#[test_case(
    "map([false,0,0.0,[],null,'','0'],x=>default(@x,7))",
    List([
        Bool(false),
        Int(0),
        Float(0.0),
        List([].into()),
        Int(7),
        Text("".into()),
        Text("0".into()),
    ].into());
    "default on false values and text zero"
)]
fn numeric_and_defaults(source: &str, expected: Value) {
    check(source, expected);
}

#[test_case("'中' as @x; int(@x)", Eval, Type, "int"; "int nonnumeric unicode text")]
#[test_case("int('9223372036854775808')", Eval, Overflow, "int"; "int above maximum")]
#[test_case("int('-9223372036854775809')", Eval, Overflow, "int"; "int below minimum")]
#[test_case("round(1e30)", Eval, Overflow, "round"; "round overflow")]
#[test_case("sin('invalid')", Eval, Type, "sin"; "sin invalid text")]
#[test_case("min()", Check, Arity, "min"; "min no arguments")]
#[test_case("default(null,1%false)", Eval, Type, "%"; "default evaluates fallback")]
fn numeric_errors(source: &str, stage: Stage, kind: Kind, token: &str) {
    fails_on(source, stage, kind, token);
}

#[test_case("sum(map([9223372036854775807,1,-1],x=>@x))", Int(i64::MAX); "integer overflow only after cancellation")]
#[test_case("map([1e16,1,-1e16],x=>@x) | sum()", Float(1.); "float compensation")]
#[test_case("sum(map([9007199254740993,-9007199254740992.0],x=>@x))", Float(1.); "integer residual before the first float")]
#[test_case("sum(map([1e308,1e308,-1e308,-1e308,4e-323,null],x=>@x))", Float(4e-323); "scaled float replay with a subnormal and a null")]
#[test_case("sum(map([1,1e308,1e308,-1e308,-1e308],x=>@x))", Float(1.); "scaled float replay preserves an integer prefix")]
#[test_case("sum(map([1e308,1e308,-Inf],x=>@x))", Float(f64::NEG_INFINITY); "avoid confusing temporary overflow with infinity")]
#[test_case("sum(map([Inf,-Inf],x=>@x))", Float(f64::NAN); "mixed infinities")]
#[test_case("sum(map([null,null],x=>@x))", Int(0); "all nulls")]
#[test_case("mean(map([],x=>@x))", Null; "empty mean")]
#[test_case("mean(map([null,1e308,1e308],x=>@x))", Float(1e308); "scaled mean divides by nonnull count")]
#[test_case("mean(map([null,9223372036854775807,1],x=>@x))", Float(4611686018427387904.0); "mean accepts a wide integer sum")]
#[test_case("zip(range(0,3),range(3,0,step=-1)) | map([a,b]=>@a*@b) | sum()", Int(4); "zip rows with a destructured product")]
fn aggregating_mapped_numbers(source: &str, expected: Value) {
    check(source, expected);
}

#[test_case("sum(map(null,0))", Type, "sum"; "null input stays nonnumeric")]
#[test_case("mean(map([1],x=>true))", Type, "mean"; "booleans are not aggregate numbers")]
#[test_case("sum(map([9223372036854775807,1],x=>@x))", Overflow, "sum"; "integer total overflow")]
#[test_case("'中'; sum(map([1,2],x=>if(@x==1,'bad',int('甲'))))", Type, "int"; "a later callback fails before aggregation")]
#[test_case("sum(map([1], x=>reduce(range(0,96),null,(a,i)=>[@a])))", Limit, "map"; "discarding a result must keep the map output depth check")]
fn mapped_aggregate_errors(source: &str, kind: Kind, token: &str) {
    fails_on(source, Eval, kind, token);
}

#[test_case("sum"; "sum")]
#[test_case("mean"; "mean")]
fn mapped_aggregates_match_materialized_arrays(operation: &str) {
    let direct_source = format!("{operation}(map(@xs,x=>@x))");
    let saved_source = format!("map(@xs,x=>@x) as @ys; {operation}(@ys)");
    let direct = parse(&direct_source).unwrap().bind(&["xs"]).unwrap();
    let saved = parse(&saved_source).unwrap().bind(&["xs"]).unwrap();
    let optimized_direct = direct.optimized();
    let optimized_saved = saved.optimized();
    let mut seed = 82161_u64;
    let mut sample = || {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        seed
    };
    for index in 0..4096 {
        let length = index % 45;
        let prefix = index % 49;
        let input = [List(
            (0..length)
                .map(|i| {
                    let bits = sample();
                    let case = (bits >> 59) % if i < prefix { 4 } else { 12 };
                    match case {
                        0 => Null,
                        1 => Int(bits as i64),
                        2 => Int((1_i64 << 53) + (bits as i8 as i64)),
                        3 => Int(bits as i16 as i64),
                        4 => Float(-0.0),
                        5 => Float(f64::from_bits(bits % 16)),
                        6 => Float(f64::MAX),
                        7 => Float(-f64::MAX),
                        8 => Float(f64::INFINITY),
                        9 => Float(f64::NEG_INFINITY),
                        _ => Float(f64::from_bits(bits)),
                    }
                })
                .collect(),
        )];
        for (a, b) in [(&direct, &saved), (&optimized_direct, &optimized_saved)] {
            match (a.eval(&input), b.eval(&input)) {
                (Ok(Some(Float(actual))), Ok(Some(Float(expected)))) => {
                    if !(actual.is_nan() && expected.is_nan()) {
                        assert_eq!(
                            actual.to_bits(),
                            expected.to_bits(),
                            "{operation} {input:?}"
                        );
                    }
                }
                (Err(actual), Err(expected)) => {
                    assert_eq!(actual.kind, expected.kind, "{operation} {input:?}");
                }
                (actual, expected) => {
                    assert_eq!(actual, expected, "{operation} {input:?}")
                }
            }
        }
    }
}

#[test]
fn square_root_requires_explicit_rounding_for_oversized_integer_text() {
    fails_on("sqrt('9223372036854775808')", Eval, Overflow, "sqrt");
    let expected = Float(9.223372036854776e18_f64.sqrt());
    check("sqrt(float('9223372036854775808'))", expected.clone());
    check("sqrt('9.223372036854776e18')", expected);
}

#[test_case("min([x=>1])", "min"; "only a function in an array")]
#[test_case("min([x=>1,2])", "min"; "minimum after a function")]
#[test_case("max([2,x=>1])", "max"; "maximum before a function")]
#[test_case("max(null,[null,x=>1],3)", "max"; "null does not mask a function")]
#[test_case("min(x=>int('bad'),[4,2])", "min"; "direct lambda is not invoked")]
#[test_case("'中'; max(x=>1)", "max"; "direct lambda with multibyte prefix")]
fn extrema_reject_functions(source: &str, token: &str) {
    fails_on(source, Eval, Type, token);
}

const EXTREMA_DATES: &str = "\
    date:parse('2024-03-01 01:00 +0800','%F %R %z') as @early; \
    date:parse('2024-02-29 18:00 +0000','%F %R %z') as @late; ";

#[test_case("min(@late,@early)", "2024-02-29T17:00:00Z"; "minimum follows UTC across dates")]
#[test_case("max(@early,@late)", "2024-02-29T18:00:00Z"; "maximum follows UTC across dates")]
#[test_case("min([@late,null,@early],[])", "2024-02-29T17:00:00Z"; "array minimum skips null")]
#[test_case("max([],[@early],null,[@late])", "2024-02-29T18:00:00Z"; "maximum across arrays")]
#[test_case("min([@late,@early])", "2024-02-29T17:00:00Z"; "minimum of an array")]
#[test_case("[@late,@early] | max()", "2024-02-29T18:00:00Z"; "implicit pipe")]
#[test_case("@early | min(@late,_)", "2024-02-29T17:00:00Z"; "explicit pipe")]
#[test_case("max(null,@early)", "2024-02-29T17:00:00Z"; "single datetime")]
fn datetime_extrema(source: &str, expected: &str) {
    check(
        &format!("{EXTREMA_DATES}{source}"),
        DateTime(expected.parse().unwrap()),
    );
}

#[test_case("min(@early,5)", "min"; "scalar datetime before number")]
#[test_case("max(5,@early)", "max"; "scalar number before datetime")]
#[test_case("min([@early],5)", "min"; "array datetime with scalar number")]
#[test_case("max(@early,[5])", "max"; "scalar datetime with array number")]
#[test_case("min([@early,5])", "min"; "mixed array")]
#[test_case("min(NaN,@early)", "min"; "nan before datetime")]
#[test_case("max(@early,[NaN])", "max"; "nan after datetime")]
#[test_case("min(@early,'2')", "min"; "scalar numeric text with datetime")]
#[test_case("max(true,@early)", "max"; "scalar boolean with datetime")]
#[test_case("min([[@early]])", "min"; "nested arrays are invalid")]
#[test_case("max(@early,x=>1)", "max"; "datetime with function")]
#[test_case("sum([@early])", "sum"; "sum remains numeric")]
#[test_case("mean([@early])", "mean"; "mean remains numeric")]
fn datetime_aggregate_errors(source: &str, token: &str) {
    fails_on(&format!("{EXTREMA_DATES}{source}"), Eval, Type, token);
}

#[test_case("min([true,2])", "min"; "boolean in list")]
#[test_case("max([1,'2'])", "max"; "numeric text in list")]
#[test_case("min('2',3)", "min"; "direct numeric text")]
#[test_case("max(true,false)", "max"; "direct booleans")]
#[test_case("min(null,'5.0',true)", "min"; "missing value before numeric text")]
#[test_case("max('NaN',1)", "max"; "nan text is not parsed")]
#[test_case("min('9223372036854775808',1)", "min"; "unparsed text cannot overflow")]
#[test_case("'中'; '10' | std:max(5)", "std:max"; "numeric text in implicit pipe")]
#[test_case("'中'; false | std:min([null,1],_)", "std:min"; "boolean in explicit pipe")]
#[test_case("sum([x=>1,2])", "sum"; "sum rejects function")]
#[test_case("mean([x=>1,2])", "mean"; "mean rejects function")]
fn aggregate_element_errors(source: &str, token: &str) {
    fails_on(source, Eval, Type, token);
}

#[test_case("str:split(12,'2')"; "split input")]
#[test_case("str:split('12',2)"; "split separator")]
#[test_case("join([1,2],3)"; "join separator")]
#[test_case("str:starts_with('123',1)"; "prefix")]
#[test_case("str:starts_with(123,'1')"; "prefix input")]
#[test_case("str:ends_with('123',3)"; "suffix")]
#[test_case("str:ends_with(123,'3')"; "suffix input")]
#[test_case("str:replace(123,'2','x')"; "replace input")]
#[test_case("str:replace('123',2,'x')"; "replace pattern")]
#[test_case("str:replace('123','2',3)"; "replacement")]
#[test_case("str:substr(123,1,length=1)"; "substring input")]
#[test_case("str:truncate(123,2)"; "truncate input")]
#[test_case("str:truncate('abcd',2,suffix=3)"; "truncate suffix")]
#[test_case("str:len(123)"; "character count")]
#[test_case("str:wordcount(null)"; "word count")]
fn requires_text(source: &str) {
    fails_at_call(source, Eval, Type);
}

#[test_case("str:md5('abc')", "900150983cd24fb0d6963f7d28e17f72"; "md5 digest")]
#[test_case(
    "str:sha256('abc')",
    "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
    "sha256 digest"
)]
#[test_case("str:base64('中文')", "5Lit5paH"; "base64 unicode")]
#[test_case("str:unbase64('5Lit5paH')", "中文"; "unbase64 unicode")]
#[test_case("str:regex_extract('中文123','[0-9]+')", "123"; "regex_extract entire match")]
#[test_case("str:regex_extract('r12','r([0-9]+)',group=1)", "12"; "regex_extract capture")]
#[test_case(
    "str:regex_replace('x12y34','([0-9]+)','<$1>')",
    "x<12>y<34>";
    "regex_replace numbered capture"
)]
#[test_case(
    "str:regex_replace('ab','(?P<n>.)','${n}-$n-$$')",
    "a-a-$b-b-$";
    "regex_replace named capture and literal dollar"
)]
fn text_codecs_and_patterns(source: &str, expected: &str) {
    check(source, Text(expected.into()));
}

#[test_case("str:regex_match('中文','^中')", Bool(true); "regex_match unicode prefix")]
#[test_case("str:regex_extract('a','b')", Null; "regex_extract no match")]
#[test_case("str:regex_extract('a','(b)?a',group=1)", Null; "regex_extract unmatched optional capture")]
#[test_case("str:regex_extract('a','a',group=4)", Null; "regex_extract missing capture")]
#[test_case(r"str:regex_extract('a12','\d+')", Text("12".into()); "regex_extract escaped digits")]
#[test_case("if(false,str:regex_match('a','['),true)", Bool(true); "unused invalid regex")]
#[test_case(
    "map(['x','y'],p=>str:regex_match('xx',@p))",
    List([Bool(true), Bool(false)].into());
    "map changing patterns"
)]
#[test_case(
    "filter(['x','y','xx'],v=>str:regex_match(@v,'^x+$'))",
    List([Text("x".into()), Text("xx".into())].into());
    "filter repeated pattern"
)]
fn regex_results(source: &str, expected: Value) {
    check(source, expected);
}

#[test_case("str:regex_match('a','[')", Domain, "str:regex_match"; "regex_match invalid pattern")]
#[test_case("str:regex_match(1,2)", Type, "str:regex_match"; "regex_match numbers")]
#[test_case(
    "str:regex_extract('x','.',group=-1)",
    Bounds, "str:regex_extract";
    "regex_extract negative capture"
)]
#[test_case(
    "str:regex_extract('x','.',group=-0.5)",
    Domain, "str:regex_extract";
    "regex_extract negative fractional capture"
)]
#[test_case(
    "str:regex_extract('z','(a)',group=0.5)",
    Domain, "str:regex_extract";
    "regex_extract checks capture even on no match"
)]
#[test_case(
    "str:regex_extract('x','.',group=1e30)",
    Overflow, "str:regex_extract";
    "regex_extract capture overflow"
)]
#[test_case(
    "str:regex_replace(join(range(0,2000),''),'',join(range(0,2000),''))",
    Limit,
    "str:regex_replace";
    "regex_replace output budget"
)]
#[test_case("str:unbase64('!')", Domain, "str:unbase64"; "unbase64 invalid alphabet")]
#[test_case("str:unbase64('/w==')", Domain, "str:unbase64"; "unbase64 invalid utf8")]
#[test_case("str:md5(1)", Type, "str:md5"; "md5 number")]
#[test_case("str:base64(null)", Type, "str:base64"; "base64 null")]
#[test_case("str:regex_extract('x','[',group=-1)", Domain, "str:regex_extract"; "invalid pattern precedes negative group")]
#[test_case("str:regex_replace('x','[',7)", Domain, "str:regex_replace"; "invalid pattern precedes template type")]
#[test_case("str:regex_replace('x','x',7)", Type, "str:regex_replace"; "nontext template after valid pattern")]
fn codec_and_pattern_errors(source: &str, kind: Kind, token: &str) {
    fails_on(source, Eval, kind, token);
}

#[test_case(Float(1.0), Ok(Text("中".into())); "integral float")]
#[test_case(Float(-0.0), Ok(Text("中😀".into())); "negative zero selects the full match")]
#[test_case(Int(3), Ok(Null); "missing group")]
#[test_case(Int(i64::MAX), Ok(Null); "largest representable group")]
#[test_case(Float(9_223_372_036_854_774_784.0), Ok(Null); "float below i64 upper bound")]
#[test_case(Float(0.5), Err(Domain); "positive fraction below one")]
#[test_case(Float(-0.4), Err(Domain); "negative fraction near zero")]
#[test_case(Float(1.7), Err(Domain); "fraction between two groups")]
#[test_case(Float(2.9), Err(Domain); "fraction after the last group")]
#[test_case(Float(-1.0), Err(Bounds); "negative integral float")]
#[test_case(Float(f64::NAN), Err(Domain); "not a number")]
#[test_case(Float(f64::INFINITY), Err(Domain); "positive infinity")]
#[test_case(Float(f64::NEG_INFINITY), Err(Domain); "negative infinity")]
#[test_case(Float(9_223_372_036_854_775_808.0), Err(Overflow); "first float above i64 maximum")]
#[test_case(Text("1".into()), Err(Type); "numeric text")]
#[test_case(Bool(true), Err(Type); "boolean")]
#[test_case(Null, Err(Type); "null")]
fn regex_capture_group_from_column(group: Value, expected: Result<Value, Kind>) {
    for source in [
        "'前'; str:regex_extract('中😀','(中)(😀)',group=@g)",
        "'前'; @g | str:regex_extract('中😀','(中)(😀)',group=_)",
        "'前'; '中😀' | str:regex_extract('(中)(😀)',group=@g)",
    ] {
        let start = source.find("str:regex_extract").unwrap();
        let expected = expected.clone().map(Some).map_err(|kind| Error {
            kind,
            span: start..start + "str:regex_extract".len(),
        });
        let program = parse(source).unwrap().bind(&["g"]).unwrap();
        let inputs = std::slice::from_ref(&group);
        for p in [&program, &program.optimized()] {
            assert_eq!(p.eval(inputs), expected, "{source}");
            assert_eq!(
                p.eval_detailed(inputs)
                    .map_err(|diagnostic| diagnostic.error),
                expected,
                "{source}"
            );
        }
    }
}

#[test_case(r"'a\tb\nc\rd'", "a\tb\nc\rd"; "quoted controls")]
#[test_case(r"q(a\nb)", r"a\nb"; "q raw backslash")]
#[test_case(r"q(a\(b\)\\)", "a(b)\\"; "q escaped delimiters")]
fn string_escapes(source: &str, expected: &str) {
    check(source, Text(expected.into()));
}

#[test]
fn utc_dates() {
    let date = "date:parse('2024-02-29 01:02:03','%F %T')";
    check(&format!("type({date})"), Text("datetime".into()));
    check(
        &format!("date:format({date},'%Y%m%d')"),
        Text("20240229".into()),
    );
    check(&format!("{date} == {date}"), Bool(true));
}

#[test]
fn date_from_rfc3339_converts_offset_across_midnight() {
    check(
        "date:from_rfc3339('2020-01-01T00:01:00+02:00') | date:format('%F %R')",
        Text("2019-12-31 22:01".into()),
    );
}

#[test_case(
    "date:parse('2023-02-29 00:00:00','%F %T')",
    Domain,
    "date:parse";
    "date:parse invalid leap day"
)]
#[test_case(
    "date:format(date:from_rfc3339('2024-01-01T00:00:00Z'),'%Q')",
    Domain, "date:format";
    "date:format invalid specifier"
)]
#[test_case("date:format(1,2)", Type, "date:format"; "date:format wrong input type")]
#[test_case("date:parse(1,2)", Type, "date:parse"; "date:parse wrong input type")]
fn utc_date_errors(source: &str, kind: Kind, token: &str) {
    fails_on(source, Eval, kind, token);
}

#[test_case(
    "2024-01-01 00:30:00 +08:00",
    "%F %T %z",
    "2023-12-31 16:30:00 +0000";
    "positive offset crosses year"
)]
#[test_case(
    "2024-12-31 23:30:00 -03:30",
    "%F %T %:z",
    "2025-01-01 03:00:00 +0000";
    "negative half hour offset crosses year"
)]
#[test_case("2024-01-01 00:30:00", "%F %T", "2024-01-01 00:30:00 +0000"; "implicit utc")]
#[test_case(
    "2024-01-01 00:30:00 %Z",
    "%F %T %%Z",
    "2024-01-01 00:30:00 +0000";
    "escaped zone specifier"
)]
#[test_case("2024-01-01T00:30:00Z", "%+", "2024-01-01 00:30:00 +0000"; "rfc3339 utc")]
fn utc_offsets_are_validated_before_conversion(input: &str, fmt: &str, want: &str) {
    check(
        &format!("date:format(date:parse('{input}','{fmt}'),'%F %T %z')"),
        Text(want.into()),
    );
}

#[test_case("+25:00", "%z"; "positive hour overflow")]
#[test_case("-24:00", "%:z"; "negative hour overflow")]
#[test_case("+05:60", "%z"; "minute overflow")]
#[test_case("PST", "%Z"; "zone abbreviation")]
#[test_case("America/New_York", "%Z"; "zone identifier")]
fn invalid_utc_offsets(zone: &str, fmt: &str) {
    fails_on(
        &format!("date:parse('2024-01-01 00:30:00 {zone}','%F %T {fmt}')"),
        Eval,
        Domain,
        "date:parse",
    );
}

#[test_case("str(null)", ""; "str null")]
#[test_case("str('null')", "null"; "str literal null text")]
#[test_case("str(true)", "true"; "str boolean")]
#[test_case("str(1.5)", "1.5"; "str float")]
#[test_case("str(9007199254740993)", "9007199254740993"; "str exact large integer")]
#[test_case("str(-Inf)", "-Inf"; "str negative infinity")]
#[test_case("str([])", "[]"; "str empty list")]
#[test_case("str(zip([],[]))", "[]"; "str zip empty lists")]
#[test_case(
    "str([['z',null],['a',[1,1.0,'1',true,-0.0,Inf,-Inf,NaN]]])",
    r#"[["z",null],["a",[1,1.0,"1",true,-0.0,Inf,-Inf,NaN]]]"#;
    "str preserves order and numeric types"
)]
#[test_case("str([null,'null',''])", r#"[null,"null",""]"#; "str distinguishes null from text")]
#[test_case("str:concat('x=',str([1,2]))", "x=[1,2]"; "concat explicit list text")]
#[test_case("str:concat(str(123),str([]))", "123[]"; "concat number and list text")]
#[test_case("fmt('%()',str([1,2,3]))", "[1,2,3]"; "fmt explicit list text")]
#[test_case("[[1,2],[3]] | map(x=>str(@x)) | join(';')", "[1,2];[3]"; "join after mapping str")]
fn explicit_text_conversion(source: &str, expected: &str) {
    check(source, Text(expected.into()));
}

#[test]
fn concat_preserves_list_arguments() {
    check("concat([1],[2])", List([Int(1), Int(2)].into()));
}

#[test_case("str()", Check, Arity, "str"; "str no arguments")]
#[test_case("str(1,2)", Check, Arity, "str"; "str extra argument")]
#[test_case("str:concat('x=',[1])", Eval, Type, "str:concat"; "concat text and list")]
#[test_case("join([[1]],',')", Eval, Type, "join"; "join nested list")]
#[test_case("str:concat('x=',[['a',1]])", Eval, Type, "str:concat"; "concat text and association")]
#[test_case("fmt('%()',[['x',1]])", Eval, Type, "fmt"; "fmt association")]
fn text_conversion_errors(source: &str, stage: Stage, kind: Kind, token: &str) {
    fails_on(source, stage, kind, token);
}

#[test]
fn structured_text_escapes_and_limits() {
    let p = parse("str(@v)").unwrap().bind(&["v"]).unwrap();
    for q in [&p, &p.optimized()] {
        let v = List(
            [List(
                [
                    Text("a\"".into()),
                    List(
                        [
                            Text("中😀\n\r\t\\\"\0".into()),
                            DateTime("2024-01-01T00:00:00Z".parse().unwrap()),
                        ]
                        .into(),
                    ),
                ]
                .into(),
            )]
            .into(),
        );
        assert_eq!(
            q.eval(&[v]),
            Ok(Some(Text(
                r#"[["a\"",["中😀\n\r\t\\\"\u0000","2024-01-01T00:00:00+00:00"]]]"#
                    .into()
            )))
        );
        let e = q
            .eval(&[List([Text("\0".repeat(180000).into())].into())])
            .unwrap_err();
        assert_eq!((e.kind, e.span), (Limit, 0..3));
    }
}

#[test_case("fmt('%(1:08b)',42)", "00101010"; "fmt padded binary")]
#[test_case("fmt('%(:#X) %(:#o) %(:#b)',255,8,5)", "0XFF 0o10 0b101"; "fmt radix prefixes")]
#[test_case("fmt('%[:+05] %{:>5.2}',42,3.125)", "+0042  3.12"; "fmt signs and precision")]
#[test_case("fmt('%(:*^6.2)','中文文本')", "**中文**"; "fmt unicode fill and clipping")]
#[test_case("fmt('%(:.2e)',12.5)", "1.25e1"; "fmt scientific notation")]
#[test_case("fmt('%(2:.3) %()',1,2)", "002 1"; "fmt explicit and implicit positions")]
#[test_case("fmt('%(:e)',42)", "4.2e1"; "integer exponent")]
#[test_case("fmt('%(:E)',42)", "4.2E1"; "integer upper exponent")]
#[test_case("fmt('%(:+.1E)',4.0)", "+4.0E0"; "positive float")]
#[test_case("fmt('%(:?)',4.0)", "4.0"; "debug float")]
fn formatting(source: &str, expected: &str) {
    check(source, Text(expected.into()));
}

#[test_case("fmt('%(:100000000)',1)", Limit; "excessive width")]
#[test_case("fmt('%(:.10000000)',1.0)", Limit; "excessive precision")]
#[test_case("fmt('%(:.100000)',1.0)", Limit; "precision boundary")]
#[test_case("fmt('%(:wat)',1)", Syntax; "invalid format")]
fn format_specification_errors(source: &str, kind: Kind) {
    fails_on(source, Eval, kind, "fmt");
}

// Four nodes and 15 template bytes leave 999981 output bytes.
#[test_case("str:len(fmt('中%(:999977)%%',0))"; "unicode before padding")]
#[test_case("str:len(fmt('%(:999977)%%中',0))"; "unicode after padding")]
fn format_counts_literal_bytes_and_each_escaped_percent_once(source: &str) {
    check(source, Int(999_979));
}

#[test_case("str:len(fmt('中%(:999978)%%',0))"; "one byte over before padding")]
#[test_case("str:len(fmt('%(:999978)%%中',0))"; "one byte over after padding")]
#[test_case("str:len(fmt('中%(:999994)',0))"; "unicode exceeds budget")]
#[test_case("str:len(fmt('%(:999996)%%',0))"; "escaped percent exceeds budget")]
#[test_case("0 as @n; str:len(fmt('%(@n:999994)中'))"; "named value and unicode")]
fn format_output_limit(source: &str) {
    fails_on(source, Eval, Limit, "fmt");
}

#[test]
fn format_limit_in_an_unused_branch() {
    check("if(false,fmt('%(:999996)中中',0),1)", Int(1));
}

#[test_case("fmt(('%(@x)'))", "1"; "grouped literal")]
#[test_case("fmt('%(@x)')", "1"; "ordinary call")]
#[test_case("'%(@x)' | fmt()", "1"; "implicit pipe")]
#[test_case("2 | fmt('%(@x) %()',_)", "1 2"; "piped data")]
#[test_case("fmt('ok',x=>1)", "ok"; "unused function argument")]
fn literal_templates(call: &str, result: &str) {
    check(&format!("1 as @x; {call}"), Text(result.into()));
}

#[test]
fn a_placeholder_passes_a_template_as_a_value() {
    fails_on("1 as @x; '%(@x)' | fmt(_)", Eval, Syntax, "fmt");
    check("'%()' | fmt(_,2)", Text("2".into()));
}

#[test_case("2 as @x; fmt('%(@x) %()',3 as @x)", "2 3"; "capture before argument rebinding")]
#[test_case("12.345 as @price; fmt('%(@price:.2)')", "12.35"; "named precision")]
#[test_case(
    "1 as @x; 2 as @x; fmt('%[@x] %() %{@x} %(1) %()',10,20)",
    "2 10 2 10 20";
    "repeated binding and positional fields"
)]
#[test_case("fmt('%%(@missing)')", "%(@missing)"; "escaped unknown name")]
#[test_case("'X%()' as @t; fmt(@t,3)", "X3"; "dynamic template")]
#[test_case("fmt('%(:5)|%(:<5)|%(:^5)',42,42,42)", "   42|42   | 42  "; "integer alignment")]
#[test_case(
    "fmt('%(:05)|%(:0>5)|%(:#06x)',-42,-42,42)",
    "-0042|00-42|0x002a";
    "sign aware padding"
)]
#[test_case(
    "fmt('%(:6.2)|%(:06.2)|%(:.0)',1.5,-1.5,2.5)",
    "  1.50|-01.50|2";
    "float precision and rounding"
)]
#[test_case("fmt('%(:6)|%(:4)',true,'中')", "true  |中   "; "boolean and unicode widths")]
#[test_case(
    "map([1,2],x=>fmt('N%(@x:03)')) | join(',')",
    "N001,N002";
    "map parameter in template"
)]
fn template_scope_and_alignment(source: &str, expected: &str) {
    check(source, Text(expected.into()));
}

#[test_case("fmt('中文%(@未定义)')", "@未定义"; "unicode name")]
#[test_case("fmt('%(@x)',3 as @x)", "@x"; "binding in argument")]
fn unbound_template_input(source: &str, token: &str) {
    fails_on(source, Bind, UnknownName, token);
}

#[test]
fn template_diagnostic_skips_escaped_reference() {
    let source = r#"fmt("%%(@x)\n%(@x)")"#;
    let at = source.rfind("@x").unwrap();
    fails_at(source, Bind, UnknownName, at..at + 2);
}

#[test]
fn template_captures_label_and_parameter() {
    let p = parse("x=>fmt('%(@label):%(@x)')")
        .unwrap()
        .bind(&["label"])
        .unwrap();
    let closure = p.capture(&[Text("A".into())]).unwrap();
    assert_eq!(closure.call(Int(3)), Ok(Text("A:3".into())));
}

#[test_case("1 as @x; fmt(str:concat('%(@x)',''))", Syntax; "name in dynamic template")]
#[test_case("1 as @x; fmt('%(@x) %(1)')", Arity; "missing indexed argument")]
#[test_case("1 as @x; fmt('%(@x) %()')", Arity; "missing implicit argument")]
fn template_argument_errors(source: &str, kind: Kind) {
    fails_on(source, Eval, kind, "fmt");
}

#[test]
fn template_row_input_indices() {
    let p = parse("fmt('%(@0) %(@1) %(@price) %(@__sum)')")
        .unwrap()
        .bind_row(&["price"], &["__sum"])
        .unwrap();
    assert_eq!(p.input_indices(), &[0, 1, 2]);
    for q in [&p, &p.optimized()] {
        assert_eq!(
            q.eval(&[Text("row".into()), Int(3), Int(7)]),
            Ok(Some(Text("row 3 3 7".into())))
        );
    }
}

#[test_case("2 | pow(3,_)", Float(9.0); "pow second argument")]
#[test_case("2 | max(_+1, _*3)", Int(6); "repeated placeholder")]
#[test_case("2 | map([1,2],x=>@x+_)", List([Int(3), Int(4)].into()); "map captures pipe input")]
#[test_case("2 | max(_,3 | min(_,4))", Int(3); "nested explicit pipes")]
#[test_case("[1,2] | join(',')", Text("1,2".into()); "join implicit input")]
#[test_case("'abc' | first([str:upper(_)])", Text("ABC".into()); "call on placeholder")]
#[test_case("10 | max(2 | pow(_,_))", Int(10); "outer implicit input")]
#[test_case("2 | pow(3 | max(_,4),_)", Float(16.); "restore outer placeholder")]
fn pipe_positions(source: &str, expected: Value) {
    check(source, expected);
}

#[test]
fn repeated_placeholder_evaluates_the_input_once() {
    let expr =
        helixexpr::parse_with_functions("tick(1) | max(tick(2),_+_)", &[("tick", 1)])
            .unwrap();
    let p = expr.bind(&[]).unwrap();
    for q in [&p, &p.optimized()] {
        let mut seen = Vec::new();
        let v = q.eval_with(&[], &mut |_, args| {
            seen.push(args[0].clone());
            Ok(args[0].clone())
        });
        assert_eq!(v, Ok(Some(Int(2))));
        assert_eq!(seen, [Int(1), Int(2)]);
    }
}

#[test_case("true | if(_ as @ok,@ok,false)", Bool(true); "condition binds input")]
#[test_case("1 | if(true as @ok,_,@ok)", Int(1); "selected branch uses input")]
#[test_case("1 as @x; [true | if([2,3] as @x,0),@x]", List([List([Int(2), Int(3)].into()), Int(1)].into()); "array comma inside first branch")]
#[test_case("1 as @x; [true | if(max(2,3) as @x,0),@x]", List([Int(3), Int(1)].into()); "call comma inside first branch")]
#[test_case("1 as @x; [true | if(2 as @x // ,)\n,0),@x]", List([Int(2), Int(1)].into()); "comment inside first branch")]
#[test_case("1 as @x; [false | if(_,3,2 as @x),@x]", List([Int(2), Int(1)].into()); "restore binding after last branch")]
#[test_case("if(true,1,int('bad'))", Int(1); "unused conversion")]
fn pipe_branch_scope(source: &str, expected: Value) {
    check(source, expected);
}

#[test]
fn pipe_condition_binding_does_not_escape() {
    fails_at("true | if(1 as @x,0); @x", Bind, UnknownName, 22..24);
}

#[test_case("_", Grammar, Syntax, "_"; "placeholder outside pipeline")]
#[test_case("int('bad') | if(true,1,_)", Eval, Type, "int"; "input before branch")]
#[test_case("if(true,1,@missing)", Bind, UnknownName, "@missing"; "unused input")]
#[test_case("if(true,1,missing())", Check, UnknownName, "missing"; "unused call")]
#[test_case("if(true,1,2 + )", Grammar, Syntax, ")"; "unused syntax error")]
fn branch_and_pipeline_errors(source: &str, stage: Stage, kind: Kind, token: &str) {
    fails_on(source, stage, kind, token);
}

#[test_case("1 | pow(2,3)", "pow"; "pow implicit input")]
#[test_case("str:truncate('abc',1,'!','?')", "str:truncate"; "truncate extra argument")]
#[test_case("[1,2] | slice(0,1,2)", "slice"; "slice piped input")]
#[test_case("'ab' | str:regex_extract('(a)',1,2)", "str:regex_extract"; "regex_extract piped input")]
#[test_case("if(true,1,map([],(a,b)=>@a))", "map"; "map callback in unused branch")]
#[test_case("map(null,(a,b)=>@a)", "map"; "map callback on null")]
#[test_case("(x=>@x) as @f; null | reduce(0,@f)", "reduce"; "reduce named callback on null")]
#[test_case("if(true,1,abs(1,2))", "abs"; "abs in unused branch")]
fn static_arity_checks(source: &str, name: &str) {
    fails_on(source, Check, Arity, name);
}

#[test]
fn host_can_supply_degree_functions() {
    check("sin(90)", Float(90f64.sin()));
    let p = helixexpr::parse_with_functions("sin(90)", &[("sin", 1)])
        .unwrap()
        .bind(&[])
        .unwrap();
    for q in [&p, &p.optimized()] {
        let result = q.eval_with(&[], &mut |name, args| {
            assert_eq!((name, args), ("sin", [Int(90)].as_slice()));
            Ok(Float(1.0))
        });
        assert_eq!(result, Ok(Some(Float(1.0))));
    }
}

#[test_case("date:now()"; "date:now")]
#[test_case("env('TEST')"; "env")]
#[test_case("cwd()"; "cwd")]
#[test_case("version()"; "version")]
#[test_case("platform()"; "platform")]
#[test_case("print(1)"; "print")]
#[test_case("eprint(2)"; "eprint")]
fn process_state_and_output_are_host_calls(source: &str) {
    let signatures = [
        ("date:now", 0),
        ("env", 1),
        ("cwd", 0),
        ("version", 0),
        ("platform", 0),
        ("print", 1),
        ("eprint", 1),
    ];
    let name = source.split_once('(').unwrap().0;
    fails_on(source, Check, UnknownName, name);
    let p = helixexpr::parse_with_functions(source, &signatures)
        .unwrap()
        .bind(&[])
        .unwrap();
    for q in [&p, &p.optimized()] {
        let mut calls = 0;
        let value = q.eval_with(&[], &mut |called, _| {
            assert_eq!(called, name);
            calls += 1;
            Ok(Int(11))
        });
        assert_eq!(value, Ok(Some(Int(11))));
        assert_eq!(calls, 1);
    }
}

#[test_case("fmt('%(:.0)','中😀x')", ""; "zero precision")]
#[test_case("fmt('%(:>4.2)','中😀x')", "  中😀"; "borrow a Unicode prefix and pad")]
#[test_case("fmt('%(:中<4.3)','中😀x')", "中😀x中"; "full precision and wide padding")]
fn formatted_text_counts_scalars_before_padding(source: &str, expected: &str) {
    check(source, Text(expected.into()));
}

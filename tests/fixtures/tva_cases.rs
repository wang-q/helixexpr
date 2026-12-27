// Adapted from tva 5cd509f, src/libs/expr. Trailing comments preserve
// differing expectations from the original unit tests.
#![allow(clippy::approx_constant)]
use helixexpr::{
    Kind::{self, *},
    Value::{self, *},
};

pub fn run(mut check: impl FnMut(&str, Result<Value, Kind>)) {
    numeric(&mut check);
    strings(&mut check);
    fold(&mut check);
    lists(&mut check);
    runtime(&mut check);
    values(&mut check);
    hashes(&mut check);
    regex(&mut check);
    dates(&mut check);
    logical(&mut check);
    conditions(&mut check);
    text_cases(&mut check);
    array_cases(&mut check);
    list_operations(&mut check);
    numeric_edges(&mut check);
}

fn numeric(check: &mut impl FnMut(&str, Result<Value, Kind>)) {
    check("abs(-5)", Ok(Int(5)));
    check("abs(5)", Ok(Int(5)));
    check("abs(0)", Ok(Int(0)));
    check("abs(-3.5)", Ok(Float(3.5)));
    check("abs(3.14)", Ok(Float(3.14)));
    check("abs(0.0)", Ok(Float(0.0)));
    check("abs(null)", Err(Type)); // tva: Ok(Null)
    check("abs(true)", Err(Type)); // tva: Ok(Int(1))
    check("abs(false)", Err(Type)); // tva: Ok(Int(0))
    check("round(3.7)", Ok(Int(4)));
    check("round(3.2)", Ok(Int(3)));
    check("round(5.0)", Ok(Int(5)));
    check("round(2.5)", Ok(Int(3)));
    check("round(3.5)", Ok(Int(4)));
    check("round(-2.3)", Ok(Int(-2)));
    check("round(-2.7)", Ok(Int(-3)));
    check("round(5)", Ok(Int(5)));
    check("round(null)", Err(Type)); // tva: Ok(Null)
    check("round(true)", Err(Type)); // tva: Ok(Int(1))
    check("round(false)", Err(Type)); // tva: Ok(Int(0))
    check("min(3, 1, 2)", Ok(Int(1)));
    check("min(3.5, 1.2, 2.8)", Ok(Float(1.2)));
    check("min(42)", Ok(Int(42)));
    check("min(null)", Ok(Null));
    check("min(null, null)", Ok(Null));
    check("min(true, false)", Err(Type)); // tva: Ok(Int(0))
    check("min(\"10\", \"5\")", Err(Type)); // tva: Ok(Int(5))
    check("min(3, 1.5, \"2\")", Err(Type)); // tva: Ok(Float(1.5))
    check("max(3, 5, 2)", Ok(Int(5)));
    check("max(3.5, 5.2, 2.8)", Ok(Float(5.2)));
    check("max(42)", Ok(Int(42)));
    check("max(null)", Ok(Null));
    check("max(null, null)", Ok(Null));
    check("max(true, false)", Err(Type)); // tva: Ok(Int(1))
    check("max(\"10\", \"5\")", Err(Type)); // tva: Ok(Int(10))
    check("int(3.7)", Ok(Int(3)));
    check("int(-3.7)", Ok(Int(-3)));
    check("int(42)", Ok(Int(42)));
    check("int(null)", Ok(Null));
    check("int(true)", Ok(Int(1)));
    check("int(false)", Ok(Int(0)));
    check("float(42)", Ok(Float(42.0)));
    check("float(-42)", Ok(Float(-42.0)));
    check("float(null)", Ok(Null));
    check("float(true)", Ok(Float(1.0)));
    check("float(false)", Ok(Float(0.0)));
    check("ceil(3.2)", Ok(Int(4)));
    check("ceil(-3.7)", Ok(Int(-3)));
    check("ceil(-3.2)", Ok(Int(-3)));
    check("ceil(-3.8)", Ok(Int(-3)));
    check("ceil(5)", Ok(Int(5)));
    check("ceil(null)", Err(Type)); // tva: Ok(Null)
    check("ceil(true)", Err(Type)); // tva: Ok(Int(1))
    check("ceil(false)", Err(Type)); // tva: Ok(Int(0))
    check("floor(3.7)", Ok(Int(3)));
    check("floor(-3.2)", Ok(Int(-4)));
    check("floor(5)", Ok(Int(5)));
    check("floor(null)", Err(Type)); // tva: Ok(Null)
    check("floor(true)", Err(Type)); // tva: Ok(Int(1))
    check("floor(false)", Err(Type)); // tva: Ok(Int(0))
    check("sqrt(16.0)", Ok(Float(4.0)));
    check("sqrt(9)", Ok(Float(3.0)));
    check("sqrt(16)", Ok(Float(4.0)));
    check("sqrt(0.0)", Ok(Float(0.0)));
    check("sqrt(1.0)", Ok(Float(1.0)));
    check("sqrt(true)", Err(Type)); // tva: Ok(Float(1.0))
    check("sqrt(false)", Err(Type)); // tva: Ok(Float(0.0))
    check("sqrt(null)", Err(Type)); // tva: Ok(Null)
    check("sqrt(-4.0)", Ok(Float(f64::NAN)));
    check("pow(2.0, 3.0)", Ok(Float(8.0)));
    check("pow(2, 10)", Ok(Int(1024))); // tva: Ok(Float(1024.0))
    check("pow(5, 0)", Ok(Int(1))); // tva: Ok(Float(1.0))
    check("pow(0, 5)", Ok(Int(0))); // tva: Ok(Float(0.0))
    check("pow(2, -1)", Ok(Float(0.5)));
    check("pow(null, 2)", Err(Type)); // tva: Ok(Null)
    check("pow(2, null)", Err(Type)); // tva: Ok(Null)
    check("sin(0.0)", Ok(Float(0.0)));
    check("sin(3.141592653589793 / 2.0)", Ok(Float(1.0)));
    check("sin(null)", Err(Type)); // tva: Ok(Null)
    check("cos(0.0)", Ok(Float(1.0)));
    check("cos(3.141592653589793)", Ok(Float(-1.0)));
    check("cos(null)", Err(Type)); // tva: Ok(Null)
    check("tan(0.0)", Ok(Float(0.0)));
    check("tan(3.141592653589793 / 4.0)", Ok(Float(1.0)));
    check("tan(null)", Err(Type)); // tva: Ok(Null)
    check("ln(1.0)", Ok(Float(0.0)));
    check("ln(2.718281828459045)", Ok(Float(1.0)));
    check("ln(null)", Err(Type)); // tva: Ok(Null)
    check("ln(true)", Err(Type)); // tva: Ok(Float(0.0))
    check("log10(1.0)", Ok(Float(0.0)));
    check("log10(10.0)", Ok(Float(1.0)));
    check("log10(100.0)", Ok(Float(2.0)));
    check("log10(null)", Err(Type)); // tva: Ok(Null)
    check("log10(true)", Err(Type)); // tva: Ok(Float(0.0))
    check("exp(0.0)", Ok(Float(1.0)));
    check("exp(1.0)", Ok(Float(2.718281828459045)));
    check("exp(null)", Err(Type)); // tva: Ok(Null)
    check("exp(true)", Err(Type)); // tva: Ok(Float(2.718281828459045))
    check("abs(\"-42\")", Err(Type)); // tva: Ok(Int(42))
    check("abs(\"-3.14\")", Err(Type)); // tva: Ok(Float(3.14))
    check("abs(\"0\")", Err(Type)); // tva: Ok(Int(0))
    check("abs(\"abc\")", Err(Type));
    check("int(\"42\")", Ok(Int(42)));
    check("int(\"3.14\")", Ok(Int(3)));
    check("int(\"-42\")", Ok(Int(-42)));
    check("int(\"abc\")", Err(Type));
    check("float(\"3.14\")", Ok(Float(3.14)));
    check("float(\"-3.14\")", Ok(Float(-3.14)));
    check("float(\"abc\")", Err(Type));
    check("ceil(\"3.2\")", Err(Type)); // tva: Ok(Int(4))
    check("ceil(\"abc\")", Err(Type));
    check("floor(\"3.7\")", Err(Type)); // tva: Ok(Int(3))
    check("floor(\"abc\")", Err(Type));
    check("sqrt(\"16\")", Err(Type)); // tva: Ok(Float(4.0))
    check("sqrt(\"abc\")", Err(Type));
    check("round(\"3.7\")", Err(Type)); // tva: Ok(Int(4))
    check("round(\"3.2\")", Err(Type)); // tva: Ok(Int(3))
    check("round(\"abc\")", Err(Type));
}

fn strings(check: &mut impl FnMut(&str, Result<Value, Kind>)) {
    // Text cleanup no longer formats scalars or propagates null.
    check("str:trim(null)", Err(Type));
    check("str:upper(null)", Err(Type));
    check("str:lower(null)", Err(Type));
    check("str:trim(123)", Err(Type));
    check("str:trim(true)", Err(Type));
    check("str:upper(123)", Err(Type));
    check("str:lower(123)", Err(Type));
    check("str:contains(\"hello world\", \"foo\")", Ok(Bool(false)));
    check("str:starts_with(\"hello\", \"lo\")", Ok(Bool(false)));
    check("str:ends_with(\"hello\", \"he\")", Ok(Bool(false)));
    check("str:wordcount(\"hello\")", Ok(Int(1)));
    check("str:len(\"\")", Ok(Int(0)));
    check("str:trim(\"  hello  \")", Ok(Text("hello".into())));
    check("str:upper(\"hello\")", Ok(Text("HELLO".into())));
    check("str:lower(\"HELLO\")", Ok(Text("hello".into())));
    check("str:len(\"hello\")", Ok(Int(5)));
    check("str:is_empty(\"\")", Ok(Bool(true)));
    check("str:is_empty(\"hello\")", Ok(Bool(false)));
    check("is_empty(null)", Ok(Bool(true)));
    check("is_empty(123)", Ok(Bool(false)));
    check("is_empty(true)", Ok(Bool(false)));
    check("str:take(\"hello\", 2)", Ok(Text("he".into())));
    check("str:take(\"hello\", 10)", Ok(Text("hello".into())));
    check("str:take(\"hello\", 0)", Ok(Text("".into())));
    check("str:drop(\"hello\", 2)", Ok(Text("llo".into())));
    check("str:drop(\"hello\", 10)", Ok(Text("".into())));
    check("str:drop(\"hello\", 0)", Ok(Text("hello".into())));
    check(
        "str:concat(\"hello\", \"world\")",
        Ok(Text("helloworld".into())),
    );
    check("str:concat(\"a\", \"b\", \"c\")", Ok(Text("abc".into())));
    check("concat()", Err(Arity)); // tva function directly returned empty text
    check("str:concat(\"hello\")", Ok(Text("hello".into())));
    check("fmt(\"hello\")", Ok(Text("hello".into())));
    check(
        "fmt(\"Hello, %()!\", \"world\")",
        Ok(Text("Hello, world!".into())),
    );
    check(
        "fmt(\"%(1) + %(2) = %(3)\", \"1\", \"2\", \"3\")",
        Ok(Text("1 + 2 = 3".into())),
    );
    check(
        "fmt(\"Hello, %[]!\", \"world\")",
        Ok(Text("Hello, world!".into())),
    );
    check(
        "fmt(\"Hello, %{}!\", \"world\")",
        Ok(Text("Hello, world!".into())),
    );
    check("fmt(\"100%% complete\")", Ok(Text("100% complete".into())));
    check("fmt(\"%(1:08b)\", 42)", Ok(Text("00101010".into())));
    check("fmt(\"%(1:.2)\", 3.14159)", Ok(Text("3.14".into())));
    check("fmt(\"%(1:>10)\", \"hi\")", Ok(Text("        hi".into())));
    check("fmt(\"Hello, %()!\")", Err(Arity));
    check("fmt(\"%(5)\", \"1\")", Err(Arity));
}

fn fold(check: &mut impl FnMut(&str, Result<Value, Kind>)) {
    check("- 42", Ok(Int(-42)));
    check("not true", Ok(Bool(false)));
    check("10 + 5", Ok(Int(15)));
    check("10 - 3", Ok(Int(7)));
    check("6 * 7", Ok(Int(42)));
    check("20 / 4", Ok(Float(5.0))); // tva: Ok(Int(5))
    check("17 % 5", Ok(Int(2)));
    check("pow(2, 10)", Ok(Int(1024))); // tva: Ok(Int(1024))
    check("10 + 2.5", Ok(Float(12.5)));
    check("10 - 3.5", Ok(Float(6.5)));
    check("5 * 2.5", Ok(Float(12.5)));
    check("10 / 2.5", Ok(Float(4.0)));
    check("5 < 10", Ok(Bool(true)));
    check("10 >= 5", Ok(Bool(true)));
    check("5 == 5", Ok(Bool(true)));
    check("5 != 10", Ok(Bool(true)));
    check("3.14 >= 2.71", Ok(Bool(true)));
    check("3.14 == 3.14", Ok(Bool(true)));
    check("3.14 != 2.71", Ok(Bool(true)));
    check("2.71 < 3.14", Ok(Bool(true)));
    check("3.14 <= 3.14", Ok(Bool(true)));
    check("3.14 > 2.71", Ok(Bool(true)));
    check("str:eq(\"test\",\"test\")", Ok(Bool(true)));
    check("str:ne(\"a\",\"b\")", Ok(Bool(true)));
    check("str:lt(\"a\",\"b\")", Ok(Bool(true)));
    check("str:le(\"a\",\"a\")", Ok(Bool(true)));
    check("str:gt(\"b\",\"a\")", Ok(Bool(true)));
    check("str:ge(\"b\",\"a\")", Ok(Bool(true)));
    check("1.5 + 2.5", Ok(Float(4.0)));
    check("5.0 - 3.0", Ok(Float(2.0)));
    check("2.5 * 4.0", Ok(Float(10.0)));
    check("10.0 / 2.0", Ok(Float(5.0)));
    check("pow(2.0, 3.0)", Ok(Float(8.0)));
    check("10.5 - 3", Ok(Float(7.5)));
    check("2.5 * 4", Ok(Float(10.0)));
    check("10.0 / 4", Ok(Float(2.5)));
    check("true and false", Ok(Bool(false)));
    check("true and true", Ok(Bool(true)));
    check("false or true", Ok(Bool(true)));
    check("false or false", Ok(Bool(false)));
}

fn lists(check: &mut impl FnMut(&str, Result<Value, Kind>)) {
    check("first([])", Ok(Null));
    check("first(null)", Ok(Null));
    check("first(42)", Err(Type));
    check("last([])", Ok(Null));
    check("last(null)", Ok(Null));
    check("last(42)", Err(Type));
    check("sort([])", Ok(List([].into())));
    check("sort(null)", Ok(Null));
    check("sort(42)", Err(Type));
    check("unique([])", Ok(List([].into())));
    check("unique(null)", Ok(Null));
    check("unique(42)", Err(Type));
    check("slice([],0)", Ok(List([].into())));
    check("slice(null,0)", Ok(Null));
    check("slice(42,0)", Err(Type));
    check("reverse(null)", Ok(Null));
    check("reverse(42)", Err(Type));
    check("join([],\",\")", Ok(Text("".into())));
    check("join([1],\",\")", Ok(Text("1".into())));
    check("join(null,\",\")", Ok(Null));
    check("join(42,\",\")", Err(Type));
    check("range(0,0)", Ok(List([].into())));
    check("range(0,-3)", Ok(List([].into())));
    check("range(5,5)", Ok(List([].into())));
    check("range(0,10,step=5)", Ok(List([Int(0), Int(5)].into())));
    check("range(0,\"hello\")", Err(Type));
    check("range(\"hello\",10)", Err(Type));
    check("range(0,10,step=\"hello\")", Err(Type));
    check("map([1,2],42)", Err(Type));
    check("filter([1,2],42)", Err(Type));
    check("map([1,2],()=>42)", Err(Arity));
    check("filter([1,2],()=>true)", Err(Arity));
    check("sort_by([3,1,2],()=>1)", Err(Arity));
    check(
        "take_while([1,2,3,4,5],x=>@x<4)",
        Ok(List([Int(1), Int(2), Int(3)].into())),
    );
    check("take_while([1,2,3],x=>@x<0)", Ok(List([].into())));
    check("is_empty([])", Ok(Bool(true)));
    check("is_empty([1])", Ok(Bool(false)));
    check("is_empty(null)", Ok(Bool(true)));
    check("take([1,2,3,4],2)", Ok(List([Int(1), Int(2)].into())));
    check(
        "take([1,2,3,4],10)",
        Ok(List([Int(1), Int(2), Int(3), Int(4)].into())),
    );
    check("take([1,2,3,4],0)", Ok(List([].into())));
    check("drop([1,2,3,4],2)", Ok(List([Int(3), Int(4)].into())));
    check("drop([1,2,3,4],10)", Ok(List([].into())));
    check(
        "drop([1,2,3,4],0)",
        Ok(List([Int(1), Int(2), Int(3), Int(4)].into())),
    );
}

// Use first([…]) to test placeholders inside binary expressions and nested calls.
fn runtime(check: &mut impl FnMut(&str, Result<Value, Kind>)) {
    check("10 / 0", Ok(Float(f64::INFINITY)));
    check("10 % 0", Ok(Float(f64::NAN)));
    check("str:eq(\"hello\",\"hello\")", Ok(Bool(true)));
    check("str:ne(\"hello\",\"world\")", Ok(Bool(true)));
    check("str:lt(\"apple\",\"banana\")", Ok(Bool(true)));
    check("str:le(\"apple\",\"apple\")", Ok(Bool(true)));
    check("str:gt(\"banana\",\"apple\")", Ok(Bool(true)));
    check("str:ge(\"apple\",\"apple\")", Ok(Bool(true)));
    check("10 - 3", Ok(Int(7)));
    check("pow(2, 3)", Ok(Int(8))); // tva: Ok(Float(8.0))
    check("5 <= 5", Ok(Bool(true)));
    check("5 >= 5", Ok(Bool(true)));
    check("'  hello  ' | str:trim()", Ok(Text("hello".into())));
    check(
        "'hello world' | str:replace(_,'world','Rust')",
        Ok(Text("hello Rust".into())),
    );
    check("[1,2,3] | join(_,',')", Ok(Text("1,2,3".into())));
    check("'hello' | str:upper(_)", Ok(Text("HELLO".into())));
    check("'hello' | str:replace(_,'l','L')", Ok(Text("heLLo".into())));
    check("'hello' | str:substr(_,1,length=2)", Ok(Text("el".into())));
    check("'hello' | str:upper()", Ok(Text("HELLO".into())));
    check(
        "'hello' as @s; @s | str:substr(_,1,length=2)",
        Ok(Text("el".into())),
    );
    check("5 | first([_ + 10])", Ok(Int(15)));
    check("10 | first([_ - 3])", Ok(Int(7)));
    check("5 | first([_ * 4])", Ok(Int(20)));
    check("10 | first([_ / 2])", Ok(Float(5.0)));
    check("10 | first([_ % 3])", Ok(Int(1)));
    check("3 | first([pow(_,2)])", Ok(Int(9))); // tva: Ok(Float(9.0))
    check("10 | first([_ - 3])", Ok(Int(7)));
    check("2 | first([pow(_,3)])", Ok(Int(8))); // tva: Ok(Float(8.0))
    check("false | first([_ and true])", Ok(Bool(false)));
    check("true | first([_ and true])", Ok(Bool(true)));
    check("true | first([_ or false])", Ok(Bool(true)));
    check("false | first([_ or false])", Ok(Bool(false)));
    check("5 | first([_ == 5])", Ok(Bool(true)));
    check("3 | first([_ == 5])", Ok(Bool(false)));
    check("3 | first([_ != 5])", Ok(Bool(true)));
    check("5 | first([_ != 5])", Ok(Bool(false)));
    check("5 | first([_ < 10])", Ok(Bool(true)));
    check("15 | first([_ < 10])", Ok(Bool(false)));
    check("10 | first([_ <= 10])", Ok(Bool(true)));
    check("15 | first([_ <= 10])", Ok(Bool(false)));
    check("15 | first([_ > 10])", Ok(Bool(true)));
    check("5 | first([_ > 10])", Ok(Bool(false)));
    check("10 | first([_ >= 10])", Ok(Bool(true)));
    check("5 | first([_ >= 10])", Ok(Bool(false)));
    check("\"hello\" | first([str:eq(_,\"hello\")])", Ok(Bool(true)));
    check("\"world\" | first([str:eq(_,\"hello\")])", Ok(Bool(false)));
    check("\"world\" | first([str:ne(_,\"hello\")])", Ok(Bool(true)));
    check("\"hello\" | first([str:ne(_,\"hello\")])", Ok(Bool(false)));
    check("\"a\" | first([str:lt(_,\"b\")])", Ok(Bool(true)));
    check("\"c\" | first([str:lt(_,\"b\")])", Ok(Bool(false)));
    check("\"b\" | first([str:le(_,\"b\")])", Ok(Bool(true)));
    check("\"c\" | first([str:le(_,\"b\")])", Ok(Bool(false)));
    check("\"c\" | first([str:gt(_,\"b\")])", Ok(Bool(true)));
    check("\"a\" | first([str:gt(_,\"b\")])", Ok(Bool(false)));
    check("\"b\" | first([str:ge(_,\"b\")])", Ok(Bool(true)));
    check("\"a\" | first([str:ge(_,\"b\")])", Ok(Bool(false)));
}

// Map internal predicates and conversions to their public equivalents.
fn values(check: &mut impl FnMut(&str, Result<Value, Kind>)) {
    check("10.0 + 3.0", Ok(Float(13.0)));
    check("10 + 3", Ok(Int(13)));
    check("10 + 3.5", Ok(Float(13.5)));
    check("10.0 - 3.0", Ok(Float(7.0)));
    check("10 - 3", Ok(Int(7)));
    check("10 - 3.5", Ok(Float(6.5)));
    check("10.0 * 3.0", Ok(Float(30.0)));
    check("10 * 3", Ok(Int(30)));
    check("10 * 3.5", Ok(Float(35.0)));
    check("10 < 5", Ok(Bool(false)));
    check("5 < 10", Ok(Bool(true)));
    check("10 > 5", Ok(Bool(true)));
    check("5 > 10", Ok(Bool(false)));
    check("10 == 5", Ok(Bool(false)));
    check("5 == 5", Ok(Bool(true)));
    check("pow(2, 3)", Ok(Int(8))); // tva: Ok(Float(8.0))
    check("if(null,true,false)", Ok(Bool(false)));
    check("if(true,true,false)", Ok(Bool(true)));
    check("if(false,true,false)", Ok(Bool(false)));
    check("if(0,true,false)", Ok(Bool(false)));
    check("if(5,true,false)", Ok(Bool(true)));
    check("if(0.0,true,false)", Ok(Bool(false)));
    check("if(1.5,true,false)", Ok(Bool(true)));
    check("if(\"\",true,false)", Ok(Bool(false)));
    check("if(\"hello\",true,false)", Ok(Bool(true)));
    check("null == null", Ok(Bool(true)));
    check("null < 1", Err(Type)); // tva: Ok(Bool(true))
    check("1 > null", Err(Type)); // tva: Ok(Bool(true))
    check("false < true", Err(Type)); // tva: Ok(Bool(true))
    check("true == true", Ok(Bool(true)));
    check("true > false", Err(Type)); // tva: Ok(Bool(true))
    check("1 < 2", Ok(Bool(true)));
    check("5 == 5", Ok(Bool(true)));
    check("10 > 3", Ok(Bool(true)));
    check("1.5 < 2.5", Ok(Bool(true)));
    check("3.0 == 3.0", Ok(Bool(true)));
    check("1 < 2.0", Ok(Bool(true)));
    check("5 == 5.0", Ok(Bool(true)));
    check("1.5 < 2", Ok(Bool(true)));
    check("\"apple\" < \"banana\"", Err(Type));
    check("\"zebra\" > \"apple\"", Err(Type));
    check("\"same\" == \"same\"", Ok(Bool(true)));
    check("null < true", Err(Type)); // tva: Ok(Bool(true))
    check("false < 0", Err(Type)); // tva: Ok(Bool(true))
    check("100 < \"a\"", Err(Type)); // tva: Ok(Bool(true))
    check("\"z\" < []", Err(Type)); // tva: Ok(Bool(true))
    check("[1, \"a\"] < [1, \"c\"]", Err(Type)); // tva: Ok(Bool(true))
    check("[1, \"a\"] < [2, \"b\"]", Err(Type)); // tva: Ok(Bool(true))
    check("[1, \"c\"] < [2, \"b\"]", Err(Type)); // tva: Ok(Bool(true))
    check("is_numeric(42)", Ok(Bool(true)));
    check("is_numeric(3.14)", Ok(Bool(true)));
    check("is_numeric(null)", Ok(Bool(false)));
    check("is_numeric(true)", Ok(Bool(false)));
    check("is_numeric(\"123\")", Ok(Bool(false)));
    check("is_numeric([])", Ok(Bool(false)));
    check("is_null(null)", Ok(Bool(true)));
    check("is_null(42)", Ok(Bool(false)));
    check("is_null(false)", Ok(Bool(false)));
    check("is_null(\"\")", Ok(Bool(false)));
    check("type(null)", Ok(Text("null".into())));
    check("type(true)", Ok(Text("bool".into())));
    check("type(42)", Ok(Text("int".into())));
    check("type(3.14)", Ok(Text("float".into())));
    check("type(\"hello\")", Ok(Text("string".into())));
    check("type([])", Ok(Text("list".into())));
    check("fmt(\"%()\",null)", Ok(Text("".into())));
    check("fmt(\"%()\",true)", Ok(Text("true".into())));
    check("fmt(\"%()\",false)", Ok(Text("false".into())));
    check("fmt(\"%()\",42)", Ok(Text("42".into())));
    check("fmt(\"%()\",3.14)", Ok(Text("3.14".into())));
    check("fmt(\"%()\",\"hello\")", Ok(Text("hello".into())));
    check("str:concat(\"\",\"hello\")", Ok(Text("hello".into())));
    check("str:concat(\"\",str(42))", Ok(Text("42".into())));
    check("str:concat(\"\",str(null))", Ok(Text("".into()))); // tva: Ok(Text("null".into()))
    check("str:concat(\"\",str(true))", Ok(Text("true".into())));
    check("1++2", Err(Syntax)); // tva: Ok(Text("12".into()))
    check("int(42)", Ok(Int(42)));
    check("int(3.7)", Ok(Int(3)));
    check("int(\"123\")", Ok(Int(123)));
    check("int(\"abc\")", Err(Type));
    check("int(true)", Ok(Int(1)));
    check("int(false)", Ok(Int(0)));
    check("int(null)", Ok(Null));
    check("int([])", Err(Type));
    check("if(is_float(3.14),3.14,null)", Ok(Float(3.14)));
    check("if(is_float(42),42,null)", Ok(Null));
    check("if(is_float(null),null,null)", Ok(Null));
    check("if([],true,false)", Ok(Bool(false)));
    check("if([1],true,false)", Ok(Bool(true)));
}

fn hashes(check: &mut impl FnMut(&str, Result<Value, Kind>)) {
    for (source, output) in [
        ("str:md5('hello')", "5d41402abc4b2a76b9719d911017c592"),
        ("str:md5('')", "d41d8cd98f00b204e9800998ecf8427e"),
        (
            "str:md5('The quick brown fox jumps over the lazy dog')",
            "9e107d9d372bb6826bd81d3542a419d6",
        ),
        ("str:md5('你好世界')", "65396ee4aad0b4f17aacd1c6112ee364"),
        (
            "str:sha256('hello')",
            "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824",
        ),
        (
            "str:sha256('')",
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
        ),
        (
            "str:sha256('The quick brown fox jumps over the lazy dog')",
            "d7a8fbb307d7809469ca9abcb0082e4f8d5651e46d3cdb762d02d0bf37c9e592",
        ),
        ("str:base64('hello')", "aGVsbG8="),
        ("str:base64('')", ""),
        (
            "str:base64('Hello, World! @#$%')",
            "SGVsbG8sIFdvcmxkISBAIyQl",
        ),
        ("str:base64('你好')", "5L2g5aW9"),
        (
            "str:unbase64(str:base64('Line 1\nLine 2\nLine 3'))",
            "Line 1\nLine 2\nLine 3",
        ),
        ("str:unbase64('aGVsbG8=')", "hello"),
        ("str:unbase64(str:base64('test 123'))", "test 123"),
        ("str:unbase64('')", ""),
    ] {
        check(source, Ok(Text(output.into())));
    }
    for input in ["not-valid-base64!!!", "aGVsbG8@", "/w=="] {
        check(&format!("str:unbase64('{input}')"), Err(Domain));
    }
    for source in [
        "str:eq(str:md5('test'),str:md5('test'))",
        "str:eq(str:sha256('test'),str:sha256('test'))",
        "str:ne(str:md5('test1'),str:md5('test2'))",
    ] {
        check(source, Ok(Bool(true)));
    }
}

fn regex(check: &mut impl FnMut(&str, Result<Value, Kind>)) {
    for (input, pattern, expected) in [
        ("hello world", "hello.*", true),
        ("hello world", "^foo", false),
        ("", "^$", true),
        ("", ".+", false),
        ("Hello World", "hello", false),
        ("Hello World", "(?i)hello", true),
        ("hello.world", r"hello\.world", true),
        ("helloXworld", "hello.world", true),
        ("user@example.com", r"^\S+@\S+\.\S+$", true),
        ("https://example.com/path", "^https?://", true),
        ("你好世界", "你好", true),
        ("你好123", r"\p{Han}+", true),
        ("line1\nline2\nline3", "^line2$", false),
        ("line1\nline2\nline3", "(?m)^line2$", true),
    ] {
        check(
            &format!("str:regex_match('{input}','{pattern}')"),
            Ok(Bool(expected)),
        );
    }
    for (source, output) in [
        (r"str:regex_extract('hello 123 world','\d+')", "123"),
        (
            r"str:regex_extract('hello 123 world','(\d+)',group=1)",
            "123",
        ),
        (
            r"str:regex_extract('Call me at 123-456-7890','(\d{3}-\d{3}-\d{4})')",
            "123-456-7890",
        ),
        (
            r"str:regex_replace('hello 123 world 456','\d+','XXX')",
            "hello XXX world XXX",
        ),
        (
            "str:regex_replace('hello world','(world)','$1!')",
            "hello world!",
        ),
        (
            r"str:regex_replace('hello world','\d+','XXX')",
            "hello world",
        ),
        ("str:regex_replace('ab','','-')", "-a-b-"),
        (
            r"str:regex_replace('hello 123 world 456','\d+','')",
            "hello  world ",
        ),
        (
            "str:regex_replace('hello world','(world)','[$1]')",
            "hello [world]",
        ),
        (
            "str:regex_replace('hello world','world','$$100')",
            "hello $100",
        ),
        (
            "str:regex_replace('hello world','(?<name>world)','$name')",
            "hello world",
        ),
    ] {
        check(source, Ok(Text(output.into())));
    }
    let pattern = r"(\d{4})-(\d{2})-(\d{2})";
    for (i, output) in ["2024-03-15", "2024", "03", "15"].iter().enumerate() {
        check(
            &format!("str:regex_extract('Date: 2024-03-15','{pattern}',group={i})"),
            Ok(Text(output.to_string().into())),
        );
    }
    for source in [
        r"str:regex_extract('hello world','\d+')",
        r"str:regex_extract('hello 123','(\d+)',group=5)",
        r"str:regex_extract('','\d+')",
    ] {
        check(source, Ok(Null));
    }
    for source in [
        "str:regex_match('hello','[invalid')",
        "str:regex_extract('hello','[invalid')",
        "str:regex_replace('hello','[invalid','replacement')",
    ] {
        check(source, Err(Domain));
    }
    check(
        r"str:regex_extract('hello 123','(\d+)',group='group')",
        Err(Type),
    );
    check(
        r"str:regex_extract('hello 123 world','(\d+)',group=1.0)",
        Ok(Text("123".into())),
    );
    // D02: group numbers must have integer values.
    check("str:regex_extract('abc','(a)(b)',group=1.49)", Err(Domain));
    check("str:regex_extract('abc','(a)(b)',group=1.5)", Err(Domain));
}

fn dates(check: &mut impl FnMut(&str, Result<Value, Kind>)) {
    for (input, format, utc) in [
        (
            "2024-03-15 14:30:00",
            "%Y-%m-%d %H:%M:%S",
            "2024-03-15T14:30:00Z",
        ),
        (
            "15-Mar-2024 14:30:00",
            "%d-%b-%Y %H:%M:%S",
            "2024-03-15T14:30:00Z",
        ),
        (
            "2024-03-15 14:30:45",
            "%Y-%m-%d %H:%M:%S",
            "2024-03-15T14:30:45Z",
        ),
        (
            "2024-03-15 14:30:00 +05:00",
            "%Y-%m-%d %H:%M:%S %z",
            "2024-03-15T09:30:00Z",
        ),
        (
            "2024-03-15 14:30:00.123",
            "%Y-%m-%d %H:%M:%S%.3f",
            "2024-03-15T14:30:00.123Z",
        ),
    ] {
        check(
            &format!("date:parse('{input}','{format}')"),
            Ok(DateTime(utc.parse().unwrap())),
        );
    }
    for (input, format, output) in [
        ("2024-03-15 14:30:00", "%Y/%m/%d", "2024/03/15"),
        (
            "2024-03-15 14:30:45",
            "%Y-%m-%d %H:%M:%S",
            "2024-03-15 14:30:45",
        ),
        ("2024-03-15 14:30:45", "%H:%M", "14:30"),
        ("2024-03-15 14:30:45", "%B %d, %Y", "March 15, 2024"),
        (
            "2024-12-25 10:00:00",
            "%Y-%m-%d %H:%M:%S",
            "2024-12-25 10:00:00",
        ),
        ("2024-06-15 18:30:00", "%Y", "2024"),
        ("2024-06-15 18:30:00", "%m/%d/%Y", "06/15/2024"),
        ("2024-06-15 18:30:00", "%H:%M", "18:30"),
    ] {
        check(
            &format!(
                "date:format(date:parse('{input}','%Y-%m-%d %H:%M:%S'),'{format}')"
            ),
            Ok(Text(output.into())),
        );
    }
    for (format, output) in [
        ("%d-%m-%Y", "15-03-2024"),
        ("%Y-%m-%dT%H:%M:%SZ", "2024-03-15T14:30:00Z"),
        ("", ""),
    ] {
        check(
            &format!(
                "date:from_rfc3339('2024-03-15T14:30:00Z') | date:format('{format}')"
            ),
            Ok(Text(output.into())),
        );
    }
    for source in [
        "date:parse('2024-03-15','%Y-%m-%d')",
        "date:parse('not-a-date','%Y-%m-%d')",
        "date:parse('2024-03-15','%d/%m/%Y')",
        "date:from_rfc3339('not-a-datetime')",
    ] {
        check(source, Err(Domain));
    }
    for input in ["123", "3.14", "true", "null"] {
        check(&format!("date:format({input},'%Y-%m-%d')"), Err(Type));
    }
    check("date:format([1],'%Y')", Err(Type));
    check("date:format(x=>1,'%Y')", Err(Type));
}

fn logical(check: &mut impl FnMut(&str, Result<Value, Kind>)) {
    check("if(true,1,0)", Ok(Int(1)));
    check("if(false,1,0)", Ok(Int(0)));
    check("if(true,'yes',null)", Ok(Text("yes".into())));
    check("if(false,1,2.5)", Ok(Float(2.5)));
    check("if(true,if(false,1,2),3)", Ok(Int(2)));
    for (condition, text) in [
        ("1", "true"),
        ("0", "false"),
        ("[1,2]", "true"),
        ("[]", "false"),
    ] {
        check(
            &format!("if({condition},'true','false')"),
            Ok(Text(text.into())),
        );
    }
    for (condition, number) in [
        ("'hello'", 1),
        ("''", 0),
        ("0.1", 1),
        ("0.0", 0),
        ("-1.5", 1),
    ] {
        check(&format!("if({condition},1,0)"), Ok(Int(number)));
    }

    check("default(null,'fallback')", Ok(Text("fallback".into())));
    check("default(false,0)", Ok(Bool(false)));
    check("default('value','fallback')", Ok(Text("value".into())));
    check("default(true,'fallback')", Ok(Bool(true)));
    check("default(42,0)", Ok(Int(42)));
    check("default(0,999)", Ok(Int(0)));
    check("default(3.14,0.0)", Ok(Float(3.14)));
    check("default(0.0,999.0)", Ok(Float(0.0)));
    check("default('hello','fallback')", Ok(Text("hello".into())));
    check("default('','fallback')", Ok(Text("".into())));
    check("default([1,2],null)", Ok(List([Int(1), Int(2)].into())));
    check("default([],'empty')", Ok(List([].into())));
    check(
        "default(null,default(null,'final'))",
        Ok(Text("final".into())),
    );
    check("default(null,default(42,'final'))", Ok(Int(42)));
    check("default(10,20)", Ok(Int(10)));
    check("default(0,20)", Ok(Int(0)));
}

fn conditions(check: &mut impl FnMut(&str, Result<Value, Kind>)) {
    for source in [
        "true and true",
        "false or true",
        "true or false",
        "not false",
        "true or (1 / 0)",
        "true or null",
        "true or (1 / 0) or (2 / 0)",
        "false | first([not _])",
        "true and 1",
        "1 or false",
        "not 0",
        "not ''",
        "not []",
        "not null",
        "not 0.0",
        "not -0.0",
        "'0' and ' '",
        "0 or [null]",
        "not 0 and 1",
    ] {
        check(source, Ok(Bool(true)));
    }
    for source in [
        "false and (1 / 0)",
        "true and false",
        "false or false",
        "false and null",
        "false and (1 / 0) and (2 / 0)",
        "not true",
        "not 'hello'",
        "true | first([not _])",
        "not -1",
        "not -0.1",
        "not ' '",
        "not [null]",
        "0 and (1 / 0)",
        "1 and ''",
        "not date:parse('2024-03-15 14:30:00','%Y-%m-%d %H:%M:%S')",
    ] {
        check(source, Ok(Bool(false)));
    }
    check("if(1,2,3)", Ok(Int(2)));
    // TVA kept only Bool(true). Partition now uses the same truth test as filter.
    check(
        "partition([1],x=>@x)",
        Ok(List([List([Int(1)].into()), List([].into())].into())),
    );
    check(
        "partition([true,1,false],x=>@x)",
        Ok(List(
            [
                List([Bool(true), Int(1)].into()),
                List([Bool(false)].into()),
            ]
            .into(),
        )),
    );
    check("take_while([1],x=>null)", Ok(List([].into())));
    check(
        "take_while([1,2,0,3],x=>@x)",
        Ok(List([Int(1), Int(2)].into())),
    );
    check(
        "filter([0,1,null,2],x=>@x)",
        Ok(List([Int(1), Int(2)].into())),
    );
    check(
        "filter_index([0,1,null,2],x=>@x)",
        Ok(List([Int(1), Int(3)].into())),
    );
}

fn text_cases(check: &mut impl FnMut(&str, Result<Value, Kind>)) {
    for (source, out) in [
        ("str:trim('  hello  ')", "hello"),
        ("str:upper('hello')", "HELLO"),
        ("str:lower('HELLO')", "hello"),
        ("str:substr('hello world',0,length=5)", "hello"),
        ("str:substr('hello',10,length=5)", ""),
        ("str:substr('hello',3,length=10)", "lo"),
        ("str:replace('hello world','world','rust')", "hello rust"),
        ("str:replace('hello world','foo','bar')", "hello world"),
        ("str:truncate('hello world',8)", "hello..."),
        ("str:truncate('hello world',8,suffix='>>')", "hello >>"),
        ("str:truncate('hi',10)", "hi"),
        ("str:truncate('hello world',8.0)", "hello..."),
    ] {
        check(source, Ok(Text(out.into())));
    }
    check("str:truncate('hello world',8.7)", Err(Domain));
    check("str:take('hello',2.5)", Err(Domain));
    check("str:take('hello',-1)", Ok(Text("hell".into())));
    check("str:drop('hello',2.5)", Err(Domain));
    check("str:drop('hello',-1)", Ok(Text("o".into())));
    for (source, out) in [
        ("str:concat(str(1),str(2),str(3))", "123"),
        ("str:concat('count: ',str(42))", "count: 42"),
    ] {
        check(source, Ok(Text(out.into())));
    }
    for (source, n) in [
        ("str:len('hello')", 5),
        ("len(null)", 0),
        ("str:len(str(12345))", 5),
        ("str:len(str(true))", 4),
        ("str:len('中文')", 2),
        ("str:wordcount('hello world foo bar')", 4),
        ("str:wordcount('   multiple   spaces   ')", 2),
        ("str:wordcount('')", 0),
        ("str:len('hello')", 5),
        ("str:len('你好世界')", 4),
    ] {
        check(source, Ok(Int(n)));
    }
    for source in [
        "str:contains('hello world','world')",
        "str:starts_with('hello','he')",
        "str:ends_with('hello','lo')",
    ] {
        check(source, Ok(Bool(true)));
    }
    check(
        "str:split('a,b,c',',')",
        Ok(List(
            [Text("a".into()), Text("b".into()), Text("c".into())].into(),
        )),
    );
    check(
        "str:split('',',')",
        Ok(List([Text(String::new().into())].into())),
    );
    for source in [
        "str:truncate('hello','5')",
        "str:take('hello','2')",
        "str:drop('hello','2')",
    ] {
        check(source, Err(Type));
    }
    check("fmt()", Err(Arity));
}

fn array_cases(check: &mut impl FnMut(&str, Result<Value, Kind>)) {
    check(
        "3.7 | range(0,_)",
        Ok(List(
            vec![0.0, 1.0, 2.0, 3.0].into_iter().map(Float).collect(),
        )),
    );
    check(
        "range(1.2,4)",
        Ok(List(vec![1.2, 2.2, 3.2].into_iter().map(Float).collect())),
    );
    check(
        "range(0,3.7)",
        Ok(List(
            vec![0.0, 1.0, 2.0, 3.0].into_iter().map(Float).collect(),
        )),
    );
    check(
        "range(0,10,step=2.5)",
        Ok(List(
            vec![0.0, 2.5, 5.0, 7.5].into_iter().map(Float).collect(),
        )),
    );
    check(
        "range(2.7,5.2)",
        Ok(List(vec![2.7, 3.7, 4.7].into_iter().map(Float).collect())),
    );
    let ints = |xs: &[i64]| List(xs.iter().copied().map(Int).collect());
    for (source, expected) in [
        ("replace_nth([1,2,3],1,99)", vec![1, 99, 3]),
        ("replace_nth([1,2,3],0,100)", vec![100, 2, 3]),
        ("replace_nth([1,2,3],2,99)", vec![1, 2, 99]),
        ("[1,2,3] as @xs; replace_nth(@xs,0,100); @xs", vec![1, 2, 3]),
        ("replace_nth([1,2,3],1.0,99)", vec![1, 99, 3]),
        ("reverse([1])", vec![1]),
        ("unique([1,1,1])", vec![1]),
        ("unique([1,2,3])", vec![1, 2, 3]),
        ("slice([1,2,3],2,end=1)", vec![]),
    ] {
        check(source, Ok(ints(&expected)));
    }
    check("slice([1,2,3,4],1.2,end=3.7)", Err(Domain));
    for (source, expected) in [
        ("range(10,0,step=-1)", vec![10, 9, 8, 7, 6, 5, 4, 3, 2, 1]),
        ("concat([1,2],[3,4])", vec![1, 2, 3, 4]),
        ("concat([1],[2],[3])", vec![1, 2, 3]),
        ("concat([],[])", vec![]),
        ("concat([1,2],null,[3,4])", vec![1, 2, 3, 4]),
        ("zip([1,2],null,[10,20])", vec![]),
        ("filter_index([1,2,3,4,5],x=>@x%2==0)", vec![1, 3]),
        ("filter_index([1,3,5],x=>@x%2==0)", vec![]),
        ("flat_map([1,2],x=>@x*2)", vec![2, 4]),
    ] {
        check(source, Ok(ints(&expected)));
    }
    check(
        "sort(['banana','apple','cherry'])",
        Ok(List(
            [
                Text("apple".into()),
                Text("banana".into()),
                Text("cherry".into()),
            ]
            .into(),
        )),
    );
    check(
        "replace_nth([[1,2],[3,4]],0,[99,100])",
        Ok(List([ints(&[99, 100]), ints(&[3, 4])].into())),
    );
    check("replace_nth([1,2,3],5,99)", Err(Bounds));
    check("nth([10,20,30],1.4)", Err(Domain));
    check("nth([10,20,30],1.7)", Err(Domain));
    for source in ["grouped([1,2,3,4],2)", "grouped([1,2,3,4],2.0)"] {
        check(source, Ok(List([ints(&[1, 2]), ints(&[3, 4])].into())));
    }
    check(
        "grouped([1,2,3,4,5],2)",
        Ok(List([ints(&[1, 2]), ints(&[3, 4]), ints(&[5])].into())),
    );
    check("grouped([1,2,3],0)", Err(Domain));
    for source in [
        "replace_nth(null,0,99)",
        "nth(null,1)",
        "grouped(null,2)",
        "filter_index(null,x=>true)",
        "map(null,x=>@x)",
        "filter(null,x=>true)",
        "sort_by(null,x=>@x)",
        "take_while(null,x=>true)",
        "flat_map(null,x=>@x)",
        "partition(null,x=>true)",
        "flatten(null)",
    ] {
        check(source, Ok(Null));
    }
    check("reduce(null,42,1)", Ok(Int(42)));
    for source in [
        "replace_nth(42,0,99)",
        "replace_nth([1,2],'hello',99)",
        "nth([1,2],'hello')",
        "slice([1,2],'hello')",
        "slice([1,2,3],0,end='hello')",
        "grouped(123,2)",
        "grouped([1,2],'hello')",
        "filter_index(123,x=>true)",
        "partition([1,2],42)",
        "flat_map([1,2],42)",
    ] {
        check(source, Err(Type));
    }
}

fn list_operations(check: &mut impl FnMut(&str, Result<Value, Kind>)) {
    let ints = |xs: &[i64]| List(xs.iter().copied().map(Int).collect());
    let strings =
        |xs: &[&str]| List(xs.iter().map(|s| Text(s.to_string().into())).collect());
    for (source, expected) in [
        ("map([1,2,3],x=>@x*2)", vec![2, 4, 6]),
        ("map([],x=>@x)", vec![]),
        ("filter([1,2,3,4],x=>@x>2)", vec![3, 4]),
        ("filter([],x=>true)", vec![]),
        ("sort_by([-5,3,-1,4],x=>abs(@x))", vec![-1, 3, 4, -5]),
        ("reverse([1,2,3])", vec![3, 2, 1]),
        ("reverse([])", vec![]),
        ("sort([3,1,2])", vec![1, 2, 3]),
        ("unique([1,2,1,3])", vec![1, 2, 3]),
        ("slice([1,2,3,4,5],1,end=3)", vec![2, 3]),
        ("slice([1,2,3,4,5],2)", vec![3, 4, 5]),
        ("slice([1,2,3,4,5],10)", vec![]),
        ("range(0,4)", vec![0, 1, 2, 3]),
        ("range(2,4)", vec![2, 3]),
        ("range(0,10,step=3)", vec![0, 3, 6, 9]),
        ("range(0,-5,step=-1)", vec![0, -1, -2, -3, -4]),
        ("range(0,10,step=-1)", vec![]),
        ("take_while([],x=>true)", vec![]),
        ("take_while([1,2,3],x=>true)", vec![1, 2, 3]),
        ("take_while([1,2,5,2],x=>@x<3)", vec![1, 2]),
    ] {
        check(source, Ok(ints(&expected)));
    }
    check("take([1,2,3],2.5)", Err(Domain));
    check("take([1,2,3],-1)", Ok(ints(&[1, 2])));
    check("drop([1,2,3,4],2.5)", Err(Domain));
    check("drop([1,2,3],-1)", Ok(ints(&[3])));
    for (source, expected) in [
        ("flatten([[1,2],[3,4]])", vec![1, 2, 3, 4]),
        ("flatten([[1,2],3,[4,5]])", vec![1, 2, 3, 4, 5]),
        ("flatten([])", vec![]),
        ("zip([],[])", vec![]),
    ] {
        check(source, Ok(ints(&expected)));
    }
    for (source, n) in [
        ("reduce([1,2,3],0,(a,x)=>@a+@x)", 6),
        ("reduce([2,3,4],1,(a,x)=>@a*@x)", 24),
        ("reduce([],42,(a,x)=>@a+@x)", 42),
        ("first([1,2,3])", 1),
        ("last([1,2,3])", 3),
        ("nth([10,20,30],0)", 10),
        ("nth([10,20,30],2)", 30),
        ("str:len(str(123))", 3),
    ] {
        check(source, Ok(Int(n)));
    }
    check("nth([10,20,30],5)", Ok(Null));
    check(
        "sort_by(['cherry','apple','pear'],x=>str:len(@x))",
        Ok(strings(&["pear", "apple", "cherry"])),
    );
    check("unique(['a','b','a'])", Ok(strings(&["a", "b"])));
    check(
        "sort([2.5,1,1.5])",
        Ok(List([Int(1), Float(1.5), Float(2.5)].into())),
    );
    check("join(['a','b','c'],',')", Ok(Text("a,b,c".into())));
    check(
        "sort(['10',2,'1'])",
        Ok(List([Int(2), Text("1".into()), Text("10".into())].into())),
    );
    check("join([1,'a',true],'|')", Ok(Text("1|a|true".into())));
    check("range(0,10,step=0)", Err(Domain));
    check("reduce([1],0,x=>@x)", Err(Arity));
    check("reduce([1,2],0,()=>42)", Err(Arity));
    check("zip()", Err(Arity));
    for source in [
        "range(0,'hello')",
        "reduce([1,2],0,42)",
        "sort_by([1,2],42)",
        "sort_by(42,x=>@x)",
        "take_while(42,x=>true)",
        "take_while([1,2],42)",
        "take([1,2],'2')",
        "drop([1,2],'2')",
        "flatten(123)",
        "zip(123,[])",
        "partition(123,1)",
        "flat_map(123,1)",
        "concat(123,[])",
    ] {
        check(source, Err(Type));
    }
    for input in [
        "date:parse('2024-03-15 14:30:00','%Y-%m-%d %H:%M:%S')",
        "x=>@x",
    ] {
        for (f, tail) in [
            ("join", ",','"),
            ("first", ""),
            ("last", ""),
            ("reverse", ""),
            ("sort", ""),
            ("unique", ""),
            ("nth", ",0"),
            ("slice", ",0,end=1"),
            ("replace_nth", ",0,99"),
        ] {
            check(&format!("{f}({input}{tail})"), Err(Type));
        }
        check(&format!("range(0,{input})"), Err(Type));
    }
    for f in ["map", "filter", "sort_by"] {
        check(
            &format!("{f}(date:parse('2024-03-15 14:30:00','%Y-%m-%d %H:%M:%S'),x=>@x)"),
            Err(Type),
        );
    }
    check(
        "reduce(date:parse('2024-03-15 14:30:00','%Y-%m-%d %H:%M:%S'),0,(a,x)=>@a+@x)",
        Err(Type),
    );
    for (source, expected) in [
        ("contains([1,2,3],2)", Ok(Bool(true))),
        ("contains([1,2,3],5)", Ok(Bool(false))),
        ("contains(['a','b'],'a')", Ok(Bool(true))),
        ("contains(['a','b'],'c')", Ok(Bool(false))),
        ("contains(null,1)", Err(Type)),
        ("str:contains(str(123),str(1))", Ok(Bool(true))),
        ("str:contains(str(1),str(2))", Ok(Bool(false))),
    ] {
        check(source, expected);
    }
    for (source, expected) in [
        ("take(null,2)", Null),
        ("drop(null,2)", Null),
        ("str:take(str(123),2)", Text("12".into())),
        ("str:drop(str(123),2)", Text("3".into())),
    ] {
        check(source, Ok(expected));
    }
    for source in ["zip([1,2],['a','b'])", "zip([1,2,3],['a','b'])"] {
        check(
            source,
            Ok(List(
                [
                    List([Int(1), Text("a".into())].into()),
                    List([Int(2), Text("b".into())].into()),
                ]
                .into(),
            )),
        );
    }
    check(
        "zip([1,2],[10,20],[100,200])",
        Ok(List([ints(&[1, 10, 100]), ints(&[2, 20, 200])].into())),
    );
    check(
        "partition([1,2,3,4],x=>@x==2)",
        Ok(List([ints(&[2]), ints(&[1, 3, 4])].into())),
    );
}

fn numeric_edges(check: &mut impl FnMut(&str, Result<Value, Kind>)) {
    let dt = "date:parse('2024-03-15 14:30:00','%Y-%m-%d %H:%M:%S')";
    for name in [
        "abs", "round", "int", "float", "ceil", "floor", "sqrt", "sin", "cos", "tan",
        "ln", "log10", "exp",
    ] {
        for input in ["[]", "[1]", dt, "x=>@x", "''"] {
            check(&format!("{name}({input})"), Err(Type));
        }
    }
    for input in ["[1]", dt, "x=>@x", "''"] {
        check(&format!("pow({input},2)"), Err(Type));
        check(&format!("pow(2,{input})"), Err(Type));
    }
    for name in ["min", "max"] {
        check(&format!("{name}()"), Err(Arity));
        check(&format!("{name}(null,null)"), Ok(Null));
        for args in ["'abc',1", "'',1"] {
            check(&format!("{name}({args})"), Err(Type));
        }
        check(
            &format!("{name}({dt},{dt})"),
            Ok(DateTime("2024-03-15T14:30:00Z".parse().unwrap())),
        );
        check(
            &format!("{name}([1,2],5)"),
            Ok(Int(if name == "min" { 1 } else { 5 })),
        );
        check(&format!("{name}([1],[])"), Ok(Int(1)));
        check(&format!("{name}(x=>@x,x=>@x)"), Err(Type));
        check(&format!("{name}({dt},5,x=>@x)"), Err(Type));
    }
    check("min(null,5,[],3)", Ok(Int(3)));
    for source in [
        "int('  ')",
        "int(' 42 ')",
        "float('  ')",
        "float('not-a-number')",
    ] {
        check(source, Err(Type));
    }
    for (src, x) in [
        ("float('inf')", f64::INFINITY),
        ("float('-inf')", f64::NEG_INFINITY),
        ("exp(1000.0)", f64::INFINITY),
        ("ln(0.0)", f64::NEG_INFINITY),
        ("log10(-1.0)", f64::NAN),
    ] {
        check(src, Ok(Float(x)));
    }
    check("max('10','5')", Err(Type)); // tva: Ok(Int(10))
    for (source, n) in [
        ("int(9007199254740992)", 9007199254740992),
        ("min(3,1,2)", 1),
        ("min(10,5)", 5),
        ("max(3,1,2)", 3),
        ("max(10,5)", 10),
        ("round(2.5)", 3),
        ("round(3.5)", 4),
        ("round(-2.5)", -3),
        ("round(-2.7)", -3),
        ("round(-2.3)", -2),
        ("round(0.0)", 0),
        ("round(-0.0)", 0),
        ("int('1e5')", 100000),
        ("int('1.5e2')", 150),
        ("int('-42')", -42),
        ("int('0')", 0),
        ("ceil(0.0)", 0),
        ("ceil(-0.0)", 0),
        ("floor(0.0)", 0),
        ("floor(-0.0)", 0),
        ("pow(5,1)", 5),
        ("pow(-2,4)", 16),
        ("pow(-2,3)", -8),
        ("pow(2,3)", 8),
    ] {
        check(source, Ok(Int(n)));
    }
    for source in [
        "abs('0')",
        "abs('-0')",
        "round('1.5e2')",
        "ceil('1.1e2')",
        "floor('1.9e2')",
        "pow('2','3')",
        "pow(true,true)",
        "abs('42.0')",
        "abs('-1.5e10')",
        "sqrt('1e4')",
        "pow('1e2',2)",
        "sin('0')",
        "exp('0')",
        "tan(false)",
        "log10('100')",
    ] {
        check(source, Err(Type));
    }
    for (source, x) in [
        ("sin(3.141592653589793)", 0.0),
        ("cos(3.141592653589793/2.0)", 0.0),
        ("exp(0.0)", 1.0),
        ("float('-3.14')", -3.14),
        ("float('1e10')", 1e10),
        ("pow(4.0,0.5)", 2.0),
        ("exp(-1.0)", 0.36787944117144233),
        ("exp(-1000.0)", 0.0),
        ("float('1e-5')", 1e-5),
        ("float('-1.5e10')", -1.5e10),
        ("float('0.0')", 0.0),
        ("float('-0.0')", -0.0),
        ("sqrt(1e-10)", 1e-5),
        ("sin(-3.141592653589793/2.0)", -1.0),
        ("cos(-3.141592653589793)", -1.0),
        ("ln(0.5)", -0.6931471805599453),
        ("log10(0.1)", -1.0),
    ] {
        check(source, Ok(Float(x)));
    }
}

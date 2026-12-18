// Adapted from tva 5cd509f, src/libs/expr. Trailing comments preserve
// differing expectations from the original unit tests.
#![allow(clippy::approx_constant)]
use helix_expr::{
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
    check("round(null)", Ok(Null));
    check("round(true)", Ok(Int(1)));
    check("round(false)", Ok(Int(0)));
    check("min(3, 1, 2)", Ok(Int(1)));
    check("min(3.5, 1.2, 2.8)", Ok(Float(1.2)));
    check("min(42)", Ok(Int(42)));
    check("min(null)", Err(Type)); // tva: Ok(Null)
    check("min(null, null)", Err(Type)); // tva: Ok(Null)
    check("min(true, false)", Err(Type)); // tva: Ok(Int(0))
    check("min(\"10\", \"5\")", Ok(Text("10".into()))); // tva: Ok(Int(5))
    check("min(3, 1.5, \"2\")", Err(Type)); // tva: Ok(Float(1.5))
    check("max(3, 5, 2)", Ok(Int(5)));
    check("max(3.5, 5.2, 2.8)", Ok(Float(5.2)));
    check("max(42)", Ok(Int(42)));
    check("max(null)", Err(Type)); // tva: Ok(Null)
    check("max(null, null)", Err(Type)); // tva: Ok(Null)
    check("max(true, false)", Err(Type)); // tva: Ok(Int(1))
    check("max(\"10\", \"5\")", Ok(Text("5".into()))); // tva: Ok(Int(10))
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
    check("ceil(null)", Ok(Null));
    check("ceil(true)", Ok(Int(1)));
    check("ceil(false)", Ok(Int(0)));
    check("floor(3.7)", Ok(Int(3)));
    check("floor(-3.2)", Ok(Int(-4)));
    check("floor(5)", Ok(Int(5)));
    check("floor(null)", Ok(Null));
    check("floor(true)", Ok(Int(1)));
    check("floor(false)", Ok(Int(0)));
    check("sqrt(16.0)", Ok(Float(4.0)));
    check("sqrt(9)", Ok(Float(3.0)));
    check("sqrt(16)", Ok(Float(4.0)));
    check("sqrt(0.0)", Ok(Float(0.0)));
    check("sqrt(1.0)", Ok(Float(1.0)));
    check("sqrt(true)", Err(Type)); // tva: Ok(Float(1.0))
    check("sqrt(false)", Err(Type)); // tva: Ok(Float(0.0))
    check("sqrt(null)", Err(Type)); // tva: Ok(Null)
    check("sqrt(-4.0)", Err(Domain));
    check("pow(2.0, 3.0)", Ok(Float(8.0)));
    check("pow(2, 10)", Ok(Float(1024.0)));
    check("pow(5, 0)", Ok(Float(1.0)));
    check("pow(0, 5)", Ok(Float(0.0)));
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
    check("trim(null)", Err(Type)); // tva: Ok(Null)
    check("upper(null)", Err(Type)); // tva: Ok(Null)
    check("lower(null)", Err(Type)); // tva: Ok(Null)
    check("trim(123)", Err(Type)); // tva: Ok(Text("123".into()))
    check("trim(true)", Err(Type)); // tva: Ok(Text("true".into()))
    check("upper(123)", Err(Type)); // tva: Ok(Text("123".into()))
    check("lower(123)", Err(Type)); // tva: Ok(Text("123".into()))
    check("contains(\"hello world\", \"foo\")", Ok(Bool(false)));
    check("starts_with(\"hello\", \"lo\")", Ok(Bool(false)));
    check("ends_with(\"hello\", \"he\")", Ok(Bool(false)));
    check("wordcount(\"hello\")", Ok(Int(1)));
    check("char_len(\"\")", Ok(Int(0)));
    check("trim(\"  hello  \")", Ok(Text("hello".into())));
    check("upper(\"hello\")", Ok(Text("HELLO".into())));
    check("lower(\"HELLO\")", Ok(Text("hello".into())));
    check("len(\"hello\")", Ok(Int(5)));
    check("is_empty(\"\")", Ok(Bool(true)));
    check("is_empty(\"hello\")", Ok(Bool(false)));
    check("is_empty(null)", Err(Type)); // tva: Ok(Bool(true))
    check("is_empty(123)", Err(Type)); // tva: Ok(Bool(false))
    check("is_empty(true)", Err(Type)); // tva: Ok(Bool(false))
    check("take(\"hello\", 2)", Ok(Text("he".into())));
    check("take(\"hello\", 10)", Ok(Text("hello".into())));
    check("take(\"hello\", 0)", Ok(Text("".into())));
    check("drop(\"hello\", 2)", Ok(Text("llo".into())));
    check("drop(\"hello\", 10)", Ok(Text("".into())));
    check("drop(\"hello\", 0)", Ok(Text("hello".into())));
    check(
        "concat(\"hello\", \"world\")",
        Ok(Text("helloworld".into())),
    );
    check("concat(\"a\", \"b\", \"c\")", Ok(Text("abc".into())));
    check("concat()", Err(Arity)); // tva function directly returned empty text
    check("concat(\"hello\")", Ok(Text("hello".into())));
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
    check("2 ** 10", Ok(Int(1024)));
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
    check("\"test\" eq \"test\"", Ok(Bool(true)));
    check("\"a\" ne \"b\"", Ok(Bool(true)));
    check("\"a\" lt \"b\"", Ok(Bool(true)));
    check("\"a\" le \"a\"", Ok(Bool(true)));
    check("\"b\" gt \"a\"", Ok(Bool(true)));
    check("\"b\" ge \"a\"", Ok(Bool(true)));
    check("1.5 + 2.5", Ok(Float(4.0)));
    check("5.0 - 3.0", Ok(Float(2.0)));
    check("2.5 * 4.0", Ok(Float(10.0)));
    check("10.0 / 2.0", Ok(Float(5.0)));
    check("2.0 ** 3.0", Ok(Float(8.0)));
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
    check("first(null)", Err(Type)); // tva: Ok(Null)
    check("first(42)", Err(Type));
    check("last([])", Ok(Null));
    check("last(null)", Err(Type)); // tva: Ok(Null)
    check("last(42)", Err(Type));
    check("sort([])", Ok(List(vec![])));
    check("sort(null)", Err(Type)); // tva: Ok(Null)
    check("sort(42)", Err(Type));
    check("unique([])", Ok(List(vec![])));
    check("unique(null)", Err(Type)); // tva: Ok(Null)
    check("unique(42)", Err(Type));
    check("slice([],0)", Ok(List(vec![])));
    check("slice(null,0)", Err(Type)); // tva: Ok(Null)
    check("slice(42,0)", Err(Type));
    check("reverse(null)", Err(Type)); // tva: Ok(Null)
    check("reverse(42)", Err(Type));
    check("join([],\",\")", Ok(Text("".into())));
    check("join([1],\",\")", Ok(Text("1".into())));
    check("join(null,\",\")", Err(Type)); // tva: Ok(Null)
    check("join(42,\",\")", Err(Type));
    check("range(0)", Ok(List(vec![])));
    check("range(-3)", Ok(List(vec![])));
    check("range(5,5)", Ok(List(vec![])));
    check("range(0,10,5)", Ok(List(vec![Int(0), Int(5)])));
    check("range(0,\"hello\")", Err(Type));
    check("range(\"hello\",10)", Err(Type));
    check("range(0,10,\"hello\")", Err(Type));
    check("map([1,2],42)", Err(Type));
    check("filter([1,2],42)", Err(Type));
    check("map([1,2],()=>42)", Err(Syntax));
    check("filter([1,2],()=>true)", Err(Syntax));
    check("sort_by([3,1,2],()=>1)", Err(Syntax));
    check(
        "take_while([1,2,3,4,5],x=>@x<4)",
        Ok(List(vec![Int(1), Int(2), Int(3)])),
    );
    check("take_while([1,2,3],x=>@x<0)", Ok(List(vec![])));
    check("is_empty([])", Ok(Bool(true)));
    check("is_empty([1])", Ok(Bool(false)));
    check("is_empty(null)", Err(Type)); // tva: Ok(Bool(true))
    check("take([1,2,3,4],2)", Ok(List(vec![Int(1), Int(2)])));
    check(
        "take([1,2,3,4],10)",
        Ok(List(vec![Int(1), Int(2), Int(3), Int(4)])),
    );
    check("take([1,2,3,4],0)", Ok(List(vec![])));
    check("drop([1,2,3,4],2)", Ok(List(vec![Int(3), Int(4)])));
    check("drop([1,2,3,4],10)", Ok(List(vec![])));
    check(
        "drop([1,2,3,4],0)",
        Ok(List(vec![Int(1), Int(2), Int(3), Int(4)])),
    );
}

// Use first([…]) to test placeholders inside binary expressions.
fn runtime(check: &mut impl FnMut(&str, Result<Value, Kind>)) {
    check("10 / 0", Err(DivisionByZero));
    check("10 % 0", Err(DivisionByZero));
    check("\"hello\" eq \"hello\"", Ok(Bool(true)));
    check("\"hello\" ne \"world\"", Ok(Bool(true)));
    check("\"apple\" lt \"banana\"", Ok(Bool(true)));
    check("\"apple\" le \"apple\"", Ok(Bool(true)));
    check("\"banana\" gt \"apple\"", Ok(Bool(true)));
    check("\"apple\" ge \"apple\"", Ok(Bool(true)));
    check("10 - 3", Ok(Int(7)));
    check("2 ** 3", Ok(Int(8))); // tva: Ok(Float(8.0))
    check("5 <= 5", Ok(Bool(true)));
    check("5 >= 5", Ok(Bool(true)));
    check("'  hello  ' | trim()", Ok(Text("hello".into())));
    check(
        "'hello world' | replace(_,'world','Rust')",
        Ok(Text("hello Rust".into())),
    );
    check("[1,2,3] | join(_,',')", Ok(Text("1,2,3".into())));
    check("'hello' | upper(_)", Ok(Text("HELLO".into())));
    check("'hello' | replace(_,'l','L')", Ok(Text("heLLo".into())));
    check("'hello' | substr(_,1,2)", Ok(Text("el".into())));
    check("'hello' | upper()", Ok(Text("HELLO".into())));
    check("'hello' as @s; @s | substr(_,1,2)", Ok(Text("el".into())));
    check("5 | first([_ + 10])", Ok(Int(15)));
    check("10 | first([_ - 3])", Ok(Int(7)));
    check("5 | first([_ * 4])", Ok(Int(20)));
    check("10 | first([_ / 2])", Ok(Float(5.0)));
    check("10 | first([_ % 3])", Ok(Int(1)));
    check("3 | first([_ ** 2])", Ok(Int(9))); // tva: Ok(Float(9.0))
    check("10 | first([_ - 3])", Ok(Int(7)));
    check("2 | first([_ ** 3])", Ok(Int(8))); // tva: Ok(Float(8.0))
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
    check("\"hello\" | first([_ eq \"hello\"])", Ok(Bool(true)));
    check("\"world\" | first([_ eq \"hello\"])", Ok(Bool(false)));
    check("\"world\" | first([_ ne \"hello\"])", Ok(Bool(true)));
    check("\"hello\" | first([_ ne \"hello\"])", Ok(Bool(false)));
    check("\"a\" | first([_ lt \"b\"])", Ok(Bool(true)));
    check("\"c\" | first([_ lt \"b\"])", Ok(Bool(false)));
    check("\"b\" | first([_ le \"b\"])", Ok(Bool(true)));
    check("\"c\" | first([_ le \"b\"])", Ok(Bool(false)));
    check("\"c\" | first([_ gt \"b\"])", Ok(Bool(true)));
    check("\"a\" | first([_ gt \"b\"])", Ok(Bool(false)));
    check("\"b\" | first([_ ge \"b\"])", Ok(Bool(true)));
    check("\"a\" | first([_ ge \"b\"])", Ok(Bool(false)));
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
    check("2 ** 3", Ok(Int(8))); // tva: Ok(Float(8.0))
    check("if(null,true,false)", Err(Type)); // tva: Ok(Bool(false))
    check("if(true,true,false)", Ok(Bool(true)));
    check("if(false,true,false)", Ok(Bool(false)));
    check("if(0,true,false)", Err(Type)); // tva: Ok(Bool(false))
    check("if(5,true,false)", Err(Type)); // tva: Ok(Bool(true))
    check("if(0.0,true,false)", Err(Type)); // tva: Ok(Bool(false))
    check("if(1.5,true,false)", Err(Type)); // tva: Ok(Bool(true))
    check("if(\"\",true,false)", Err(Type)); // tva: Ok(Bool(false))
    check("if(\"hello\",true,false)", Err(Type)); // tva: Ok(Bool(true))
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
    check("\"apple\" < \"banana\"", Ok(Bool(true)));
    check("\"zebra\" > \"apple\"", Ok(Bool(true)));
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
    check("fmt(\"%()\",null)", Ok(Text("null".into())));
    check("fmt(\"%()\",true)", Ok(Text("true".into())));
    check("fmt(\"%()\",false)", Ok(Text("false".into())));
    check("fmt(\"%()\",42)", Ok(Text("42".into())));
    check("fmt(\"%()\",3.14)", Ok(Text("3.14".into())));
    check("fmt(\"%()\",\"hello\")", Ok(Text("hello".into())));
    check("\"\" ++ \"hello\"", Ok(Text("hello".into())));
    check("\"\" ++ 42", Ok(Text("42".into())));
    check("\"\" ++ null", Err(Type)); // tva: Ok(Text("null".into()))
    check("\"\" ++ true", Ok(Text("true".into())));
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
    check("if([],true,false)", Err(Type)); // tva: Ok(Bool(false))
    check("if([1],true,false)", Err(Type)); // tva: Ok(Bool(true))
}

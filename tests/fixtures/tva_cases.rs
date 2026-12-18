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
    hashes(&mut check);
    regex(&mut check);
    dates(&mut check);
    logical(&mut check);
    conditions(&mut check);
}

fn numeric(check: &mut impl FnMut(&str, Result<Value, Kind>)) {
    check("abs(-5)", Ok(Int(5)));
    check("abs(5)", Ok(Int(5)));
    check("abs(0)", Ok(Int(0)));
    check("abs(-3.5)", Ok(Float(3.5)));
    check("abs(3.14)", Ok(Float(3.14)));
    check("abs(0.0)", Ok(Float(0.0)));
    check("abs(null)", Ok(Null));
    check("abs(true)", Ok(Int(1)));
    check("abs(false)", Ok(Int(0)));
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
    check("min(null)", Ok(Null));
    check("min(null, null)", Ok(Null));
    check("min(true, false)", Ok(Int(0)));
    check("min(\"10\", \"5\")", Ok(Int(5)));
    check("min(3, 1.5, \"2\")", Ok(Float(1.5)));
    check("max(3, 5, 2)", Ok(Int(5)));
    check("max(3.5, 5.2, 2.8)", Ok(Float(5.2)));
    check("max(42)", Ok(Int(42)));
    check("max(null)", Ok(Null));
    check("max(null, null)", Ok(Null));
    check("max(true, false)", Ok(Int(1)));
    check("max(\"10\", \"5\")", Ok(Int(10)));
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
    check("sqrt(true)", Ok(Float(1.0)));
    check("sqrt(false)", Ok(Float(0.0)));
    check("sqrt(null)", Ok(Null));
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
    check("abs(\"-42\")", Ok(Int(42)));
    check("abs(\"-3.14\")", Ok(Float(3.14)));
    check("abs(\"0\")", Ok(Int(0)));
    check("abs(\"abc\")", Err(Type));
    check("int(\"42\")", Ok(Int(42)));
    check("int(\"3.14\")", Ok(Int(3)));
    check("int(\"-42\")", Ok(Int(-42)));
    check("int(\"abc\")", Err(Type));
    check("float(\"3.14\")", Ok(Float(3.14)));
    check("float(\"-3.14\")", Ok(Float(-3.14)));
    check("float(\"abc\")", Err(Type));
    check("ceil(\"3.2\")", Ok(Int(4)));
    check("ceil(\"abc\")", Err(Type));
    check("floor(\"3.7\")", Ok(Int(3)));
    check("floor(\"abc\")", Err(Type));
    check("sqrt(\"16\")", Ok(Float(4.0)));
    check("sqrt(\"abc\")", Err(Type));
    check("round(\"3.7\")", Ok(Int(4)));
    check("round(\"3.2\")", Ok(Int(3)));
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
    check("if([],true,false)", Ok(Bool(false)));
    check("if([1],true,false)", Ok(Bool(true)));
}

fn hashes(check: &mut impl FnMut(&str, Result<Value, Kind>)) {
    for (source, output) in [
        ("md5('hello')", "5d41402abc4b2a76b9719d911017c592"),
        ("md5('')", "d41d8cd98f00b204e9800998ecf8427e"),
        (
            "md5('The quick brown fox jumps over the lazy dog')",
            "9e107d9d372bb6826bd81d3542a419d6",
        ),
        ("md5('你好世界')", "65396ee4aad0b4f17aacd1c6112ee364"),
        (
            "sha256('hello')",
            "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824",
        ),
        (
            "sha256('')",
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
        ),
        (
            "sha256('The quick brown fox jumps over the lazy dog')",
            "d7a8fbb307d7809469ca9abcb0082e4f8d5651e46d3cdb762d02d0bf37c9e592",
        ),
        ("base64('hello')", "aGVsbG8="),
        ("base64('')", ""),
        ("base64('Hello, World! @#$%')", "SGVsbG8sIFdvcmxkISBAIyQl"),
        ("base64('你好')", "5L2g5aW9"),
        (
            "unbase64(base64('Line 1\nLine 2\nLine 3'))",
            "Line 1\nLine 2\nLine 3",
        ),
        ("unbase64('aGVsbG8=')", "hello"),
        ("unbase64(base64('test 123'))", "test 123"),
        ("unbase64('')", ""),
    ] {
        check(source, Ok(Text(output.into())));
    }
    for input in ["not-valid-base64!!!", "aGVsbG8@", "/w=="] {
        check(&format!("unbase64('{input}')"), Err(Domain));
    }
    for source in [
        "md5('test') eq md5('test')",
        "sha256('test') eq sha256('test')",
        "md5('test1') ne md5('test2')",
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
            &format!("regex_match('{input}','{pattern}')"),
            Ok(Bool(expected)),
        );
    }
    for (source, output) in [
        (r"regex_extract('hello 123 world','\d+')", "123"),
        (r"regex_extract('hello 123 world','(\d+)',1)", "123"),
        (
            r"regex_extract('Call me at 123-456-7890','(\d{3}-\d{3}-\d{4})')",
            "123-456-7890",
        ),
        (
            r"regex_replace('hello 123 world 456','\d+','XXX')",
            "hello XXX world XXX",
        ),
        (
            "regex_replace('hello world','(world)','$1!')",
            "hello world!",
        ),
        (r"regex_replace('hello world','\d+','XXX')", "hello world"),
        ("regex_replace('ab','','-')", "-a-b-"),
        (
            r"regex_replace('hello 123 world 456','\d+','')",
            "hello  world ",
        ),
        (
            "regex_replace('hello world','(world)','[$1]')",
            "hello [world]",
        ),
        ("regex_replace('hello world','world','$$100')", "hello $100"),
        (
            "regex_replace('hello world','(?<name>world)','$name')",
            "hello world",
        ),
    ] {
        check(source, Ok(Text(output.into())));
    }
    let pattern = r"(\d{4})-(\d{2})-(\d{2})";
    for (i, output) in ["2024-03-15", "2024", "03", "15"].iter().enumerate() {
        check(
            &format!("regex_extract('Date: 2024-03-15','{pattern}',{i})"),
            Ok(Text(output.to_string())),
        );
    }
    for source in [
        r"regex_extract('hello world','\d+')",
        r"regex_extract('hello 123','(\d+)',5)",
        r"regex_extract('','\d+')",
    ] {
        check(source, Ok(Null));
    }
    for source in [
        "regex_match('hello','[invalid')",
        "regex_extract('hello','[invalid')",
        "regex_replace('hello','[invalid','replacement')",
    ] {
        check(source, Err(Domain));
    }
    check(r"regex_extract('hello 123','(\d+)','group')", Err(Type));
    check(r"regex_extract('hello 123 world','(\d+)',1.0)", Err(Type)); // tva: "123"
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
            &format!("strptime('{input}','{format}')"),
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
            &format!("strftime(strptime('{input}','%Y-%m-%d %H:%M:%S'),'{format}')"),
            Ok(Text(output.into())),
        );
    }
    for (format, output) in [
        ("%d-%m-%Y", "15-03-2024"),
        ("%Y-%m-%dT%H:%M:%SZ", "2024-03-15T14:30:00Z"),
        ("", ""),
    ] {
        check(
            &format!("strftime('2024-03-15T14:30:00Z','{format}')"),
            Ok(Text(output.into())),
        );
    }
    for source in [
        "strptime('2024-03-15','%Y-%m-%d')",
        "strptime('not-a-date','%Y-%m-%d')",
        "strptime('2024-03-15','%d/%m/%Y')",
        "strftime('not-a-datetime','%Y-%m-%d')",
    ] {
        check(source, Err(Domain));
    }
    for input in ["123", "3.14", "true", "null"] {
        check(&format!("strftime({input},'%Y-%m-%d')"), Err(Type));
    }
    check("strftime([1],'%Y')", Err(Type));
    check("strftime(x=>1,'%Y')", Err(Type));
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
    check("default(false,0)", Ok(Int(0)));
    check("default('value','fallback')", Ok(Text("value".into())));
    check("default(true,'fallback')", Ok(Bool(true)));
    check("default(42,0)", Ok(Int(42)));
    check("default(0,999)", Ok(Int(999)));
    check("default(3.14,0.0)", Ok(Float(3.14)));
    check("default(0.0,999.0)", Ok(Float(999.0)));
    check("default('hello','fallback')", Ok(Text("hello".into())));
    check("default('','fallback')", Ok(Text("fallback".into())));
    check("default([1,2],null)", Ok(List(vec![Int(1), Int(2)])));
    check("default([],'empty')", Ok(Text("empty".into())));
    check(
        "default(null,default(null,'final'))",
        Ok(Text("final".into())),
    );
    check("default(null,default(42,'final'))", Ok(Int(42)));
    check("default(10,20)", Ok(Int(10)));
    check("default(0,20)", Ok(Int(20)));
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
        "not strptime('2024-03-15 14:30:00','%Y-%m-%d %H:%M:%S')",
    ] {
        check(source, Ok(Bool(false)));
    }
    check("if(1,2,3)", Ok(Int(2)));
    check(
        "partition([1],x=>@x)",
        Ok(List(vec![List(vec![]), List(vec![Int(1)])])),
    );
    check(
        "partition([true,1,false],x=>@x)",
        Ok(List(vec![
            List(vec![Bool(true)]),
            List(vec![Int(1), Bool(false)]),
        ])),
    );
    check("take_while([1],x=>null)", Ok(List(vec![])));
    check(
        "take_while([1,2,0,3],x=>@x)",
        Ok(List(vec![Int(1), Int(2)])),
    );
    check("filter([0,1,null,2],x=>@x)", Ok(List(vec![Int(1), Int(2)])));
    check(
        "filter_index([0,1,null,2],x=>@x)",
        Ok(List(vec![Int(1), Int(3)])),
    );
}

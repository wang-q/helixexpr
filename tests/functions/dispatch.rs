//! Samples for every built-in. Keep arguments separate so that a pipe can
//! supply any position without having to split or parse the source in tests.
use crate::{
    errors::{
        Stage::{Check, Eval},
        fails_at, fails_on,
    },
    support::check,
};
use helixexpr::{Error, Kind, Value, Value::*, ast, builtin_arity, parse_with_registry};
use std::cell::Cell;
use test_case::test_case;

macro_rules! examples {
    ($($name:literal, [$($arg:literal),*], $expected:expr $(, $field:literal)?;)+) => {
        pub(super) const SAMPLES: &[(&str, &[&str])] = &[$(($name, &[$($arg),*])),+];

        $(#[test_case($name, &[$($arg),*], $expected, concat!($($field)?); $name)])+
        fn call_and_pipe_positions(name: &str, args: &[&str], expected: Value, field: &str) {
            let full = qualified(name);
            assert_eq!(builtin_arity(&full), builtin_arity(name));
            assert_eq!(
                helixexpr::builtin_named_arguments(&full),
                helixexpr::builtin_named_arguments(name)
            );
            let mut examples = calls(name, args);
            if full != name {
                examples.extend(calls(&full, args));
            }
            for source in examples {
                ast::parse(&source).expect(&source);
                check_result(&source, field, expected.clone());
            }
        }

        $(#[test_case($name, &[$($arg),*], $expected, concat!($($field)?); $name)])+
        fn qualified_value(name: &str, args: &[&str], expected: Value, field: &str) {
            let full = qualified(name);
            let arity = builtin_arity(name).unwrap();
            if arity.start() != arity.end() || matches!(name, "if" | "default" | "fmt") {
                fails_at(&full, Check, Kind::Type, 0..full.len());
                return;
            }
            let args = args.join(",");
            for source in [
                format!("{full} as @f; @f({args})"),
                format!("first([{full}])({args})"),
            ] {
                check_result(&source, field, expected.clone());
            }
        }

        $(#[test_case($name)])+
        fn arity_is_checked_in_unselected_branches(name: &str) {
            check_arity(name);
        }

        $(#[test_case($name)])+
        fn only_short_names_can_be_overridden(name: &str) {
            check_override(name);
        }
    };
}

#[test]
fn one_example_per_builtin() {
    // The library checks the index against the complete registry.
    let documented: Vec<_> = include_str!("../../docs/functions/README.md")
        .lines()
        .filter_map(|line| line.strip_prefix("| [`")?.split_once('(').map(|s| s.0))
        .filter(|name| builtin_arity(name).is_some())
        .collect();
    let mut expected: Vec<_> = SAMPLES.iter().map(|&(name, _)| name).collect();
    #[cfg(feature = "probability")]
    expected.extend(probability::SAMPLES.iter().map(|&(name, _)| name));
    expected.sort_unstable();
    assert_eq!(documented, expected);
}

#[test_case("null"; "missing")]
#[test_case("true"; "boolean")]
#[test_case("123"; "integer")]
#[test_case("-3.5"; "float")]
#[test_case("date:parse('2000-01-01 00:00:00','%F %T')"; "datetime")]
#[test_case("[1]"; "list")]
#[test_case("std:abs"; "function")]
fn string_functions_require_text(input: &str) {
    for &(name, args) in SAMPLES {
        if !name.starts_with("str:") {
            continue;
        }
        let mut args = args.to_vec();
        args[0] = input;
        for source in calls(name, &args) {
            fails_on(&format!("'中'; {source}"), Eval, Kind::Type, name);
        }
    }
}

fn check_result(source: &str, field: &str, expected: Value) {
    if field.is_empty() {
        check(source, expected)
    } else {
        check(&format!("{source} as @r; @r{field}"), expected)
    }
}

fn qualified(name: &str) -> String {
    if name.contains(':') {
        name.to_owned()
    } else {
        format!("std:{name}")
    }
}

fn calls(name: &str, args: &[&str]) -> Vec<String> {
    let mut result = vec![format!("{name}({})", args.join(","))];
    let Some((first, rest)) = args.split_first() else {
        return result;
    };
    result.push(format!("({first}) | {name}({})", rest.join(",")));
    for (i, arg) in args.iter().enumerate() {
        let mut explicit = args.to_vec();
        let placeholder;
        let input = if let Some((option, value)) = arg.split_once('=')
            && helixexpr::builtin_named_arguments(name)
                .is_some_and(|keys| keys.contains(&option))
        {
            placeholder = format!("{option}=_");
            explicit[i] = &placeholder;
            value
        } else {
            explicit[i] = "_";
            *arg
        };
        result.push(format!("({input}) | {name}({})", explicit.join(",")));
    }
    result
}

fn check_arity(name: &str) {
    let arity = builtin_arity(name).unwrap();
    let min = *arity.start();
    let max = *arity.end();
    let mut sizes = vec![min.saturating_sub(1), min];
    if max == usize::MAX {
        sizes.push(min + 8);
    } else {
        sizes.extend([max, max + 1]);
    }
    sizes.dedup();
    for count in sizes {
        let named = format!("'中'; true or {name}({}错=1)", "null,".repeat(count));
        if arity.contains(&count) {
            let at = named.find('错').unwrap();
            fails_at(&named, Check, Kind::UnknownName, at..at + '错'.len_utf8());
        } else {
            let at = named.find(name).unwrap();
            fails_at(&named, Check, Kind::Arity, at..at + name.len());
        }
        for call in calls(name, &vec!["null"; count]) {
            let source = format!("'中'; true or ({call})");
            if arity.contains(&count) {
                check(&source, Bool(true));
            } else {
                let at = source.find(name).unwrap();
                fails_at(&source, Check, Kind::Arity, at..at + name.len());
            }
        }
    }
}

fn check_override(name: &str) {
    let count = *builtin_arity(name).unwrap().start();
    for source in calls(&qualified(name), &vec!["null"; count]) {
        parse_with_registry(&source, |_| panic!("host lookup for {source}"))
            .expect(&source);
    }
    if name.contains(':') {
        return;
    }
    // An incompatible host signature suppresses even a valid short name.
    let required = count + 1;
    for source in calls(name, &vec!["null"; count]) {
        let at = source.find(name).unwrap();
        assert_eq!(
            parse_with_registry(&source, |_| Some(required..=required))
                .expect_err(&source),
            Error {
                kind: Kind::Arity,
                span: at..at + name.len()
            },
            "{source}"
        );
    }
    for source in calls(name, &["'中'", "2"]) {
        let lookups = Cell::new(0);
        let expr = parse_with_registry(&source, |query| {
            assert_eq!(query, name);
            lookups.set(lookups.get() + 1);
            Some(2..=2)
        })
        .expect(&source);
        assert_eq!(lookups.get(), 1, "{source}");
        let program = expr.bind(&[]).unwrap();
        let at = source.find(name).unwrap();
        for p in [&program, &program.optimized()] {
            assert_eq!(
                p.eval(&[]),
                Err(Error {
                    kind: Kind::UnknownName,
                    span: at..at + name.len()
                }),
                "{source}"
            );
            let mut calls = 0;
            let result = p.eval_with(&[], &mut |called, args| {
                assert_eq!(called, name);
                assert_eq!(args, [Text("中".into()), Int(2)], "{source}");
                calls += 1;
                Ok(Int(42))
            });
            assert_eq!(result, Ok(Some(Int(42))), "{source}");
            assert_eq!(calls, 1, "{source}");
        }
    }
}

fn ints(values: &[i64]) -> Value {
    List(values.iter().copied().map(Int).collect())
}

examples! {
    "abs", ["-17"], Int(17);
    "all", ["[1,2]", "x=>@x>1"], Bool(false);
    "any", ["[1,2]", "x=>@x>1"], Bool(true);
    "assoc", ["[['x',3],['x',4]]", "'x'"], List([Text("x".into()),Int(3)].into());
    "ceil", ["-1.2"], Int(-1);
    "chunk_by", ["[1,1,2,1]", "x=>@x"], List([ints(&[1,1]),ints(&[2]),ints(&[1])].into());
    "collect_by", ["[1,2,1]", "x=>@x"], List([
        List([Int(1), ints(&[1, 1])].into()),
        List([Int(2), ints(&[2])].into()),
    ].into());
    "concat", ["null","[1]","null","[2]"], ints(&[1,2]);
    "contains", ["[3,4]","4.0"], Bool(true);
    "cos", ["0"], Float(1.);
    "count", ["[1,null,3]"], Int(3);
    "date:add_seconds", ["date:from_rfc3339('2000-01-01T00:00:00Z')","1"], DateTime("2000-01-01T00:00:01Z".parse().unwrap());
    "date:day", ["date:make(2000,1,2)"], Int(2);
    "date:day_of_year", ["date:make(2000,2,29)"], Int(60);
    "date:days_in_month", ["2000","2"], Int(29);
    "date:floor", ["date:from_rfc3339('2000-01-02T16:00:00.999999999Z')","'day'"], DateTime("2000-01-02T00:00:00Z".parse().unwrap());
    "date:format", ["date:from_rfc3339('2000-01-02T00:00:00Z')","'%F'"], Text("2000-01-02".into());
    "date:from_rfc3339", ["'2000-01-02T00:00:00Z'"], DateTime("2000-01-02T00:00:00Z".parse().unwrap());
    "date:hour", ["date:from_rfc3339('2000-01-02T03:04:05Z')"], Int(3);
    "date:make", ["2000","1","2"], DateTime("2000-01-02T00:00:00Z".parse().unwrap());
    "date:minute", ["date:from_rfc3339('2000-01-02T03:04:05Z')"], Int(4);
    "date:month", ["date:make(2000,1,2)"], Int(1);
    "date:parse", ["'2000-01-02 00:00:00'","'%F %T'"], DateTime("2000-01-02T00:00:00Z".parse().unwrap());
    "date:second", ["date:from_rfc3339('2000-01-02T03:04:05Z')"], Int(5);
    "date:weekday", ["date:from_rfc3339('2000-01-02T00:00:00Z')"], Int(7);
    "date:year", ["date:make(2000,1,2)"], Int(2000);
    "default", ["0","5"], Int(0);
    "drop", ["[1,2,3]","-1"], ints(&[3]);
    "exp", ["0"], Float(1.);
    "filter", ["[3,1,2]","x=>@x>1"], ints(&[3,2]);
    "filter_index", ["[3,1,2]","x=>@x>1"], ints(&[0,2]);
    "first", ["[3,2]"], Int(3);
    "flat_map", ["[1,2]","x=>[@x,-@x]"], ints(&[1,-1,2,-2]);
    "flatten", ["[[1],[2,3]]"], ints(&[1,2,3]);
    "float", ["'2.5'"], Float(2.5);
    "floor", ["-1.2"], Int(-2);
    "fmt", ["'%(2)%%%(1)'","3","'四'"], Text("四%3".into());
    "frequency", ["[2,1,2]"], List([ints(&[2,2]),ints(&[1,1])].into());
    "group_by", ["[1,2]","x=>'a'"], List([List([Text("a".into()),ints(&[1,2])].into())].into());
    "grouped", ["[1,2,3]","2"], List([ints(&[1,2]),ints(&[3])].into());
    "if", ["false","1","2"], Int(2);
    "int", ["'3.9'"], Int(3);
    "is_bool", ["true"], Bool(true);
    "is_empty", ["[]"], Bool(true);
    "is_finite", ["2.5"], Bool(true);
    "is_float", ["3.0"], Bool(true);
    "is_inf", ["-Inf"], Bool(true);
    "is_int", ["3"], Bool(true);
    "is_list", ["[null]"], Bool(true);
    "is_nan", ["0/0"], Bool(true);
    "is_null", ["null"], Bool(true);
    "is_numeric", ["-Inf"], Bool(true);
    "is_string", ["'3'"], Bool(true);
    "item", ["[3,4]","-1"], Int(4);
    "join", ["[1,null,3]","'/'"], Text("1//3".into());
    "last", ["[3,2]"], Int(2);
    "len", ["[1,null]"], Int(2);
    "list", ["'中😀'"], List([Text("中😀".into())].into());
    "ln", ["1"], Float(0.);
    "log10", ["100"], Float(2.);
    "lookup", ["[['x',3],['x',4]]","'x'"], Int(3);
    "map", ["[2,1]","x=>@x*2"], ints(&[4,2]);
    "max", ["3","[7,4]","5"], Int(7);
    "mean", ["[1,null,4]"], Float(2.5);
    "min", ["3","[7,4]","5"], Int(3);
    "nth", ["[3,4]","8"], Null;
    "partition", ["[3,1,2]","x=>@x>1"], List([ints(&[3,2]),ints(&[1])].into());
    "pow", ["2","3"], Int(8);
    "range", ["4","-1","step=-2"], ints(&[4,2,0]);
    "reduce", ["[4,2]","9","(a,x)=>@a-@x"], Int(3);
    "replace_nth", ["[4,2,0]","1","9"], ints(&[4,9,0]);
    "reverse", ["[3,1,2]"], ints(&[2,1,3]);
    "round", ["-2.5"], Int(-3);
    "scan", ["[4,2]","9","(a,x)=>@a-@x"], ints(&[5,3]);
    "sin", ["1.5707963267948966"], Float(1.);
    "sin_deg", ["90"], Float(1.);
    "sin_rad", ["1.5707963267948966"], Float(1.);
    "slice", ["[5,6,7,8]","1","end=-1"], ints(&[6,7]);
    "sort", ["[3,1,2]"], ints(&[1,2,3]);
    "sort_by", ["[3,-1,2]","x=>abs(@x)"], ints(&[-1,2,3]);
    "sqrt", ["9"], Float(3.);
    "str", ["[1.0,'x']"], Text("[1.0,\"x\"]".into());
    "str:base64", ["'中'"], Text("5Lit".into());
    "str:byte_len", ["'中😀'"], Int(7);
    "str:concat", ["'a'","''","'中'","'b'"], Text("a中b".into());
    "str:contains", ["'上海'","'海'"], Bool(true);
    "str:drop", ["'甲乙丙'","-1"], Text("丙".into());
    "str:ends_with", ["'abc'","'bc'"], Bool(true);
    "str:eq", ["'上海'","'上海'"], Bool(true);
    "str:ge", ["'A'","'a'"], Bool(false);
    "str:gt", ["'中文'","'中'"], Bool(true);
    "str:is_empty", ["''"], Bool(true);
    "str:le", ["'中'","'中'"], Bool(true);
    "str:len", ["'中😀'"], Int(2);
    "str:lower", ["'Aa'"], Text("aa".into());
    "str:lt", ["'10'","'2'"], Bool(true);
    "str:max", ["'10'","'2'"], Text("2".into());
    "str:md5", ["''"], Text("d41d8cd98f00b204e9800998ecf8427e".into());
    "str:min", ["'10'","'2'"], Text("10".into());
    "str:ne", ["''","' '"], Bool(true);
    "str:regex_extract", ["'a10b'","'a([0-9]+)'","group=1"], Text("10".into());
    "str:regex_match", ["'甲'","'^.$'"], Bool(true);
    "str:regex_replace", ["'a10b'","'([0-9]+)'","'<$1>'"], Text("a<10>b".into());
    "str:replace", ["'a-b-a'","'a'","'x'"], Text("x-b-x".into());
    "str:reverse", ["'中😀'"], Text("😀中".into());
    "str:sha256", ["''"], Text("e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855".into());
    "str:split", ["'a,b'", "','"], List([Text("a".into()),Text("b".into())].into());
    "str:starts_with", ["'abc'","'ab'"], Bool(true);
    "str:substr", ["'a中b'","1","length=1"], Text("中".into());
    "str:take", ["'a中b'","-1"], Text("a中".into());
    "str:trim", ["'　abc '"], Text("abc".into());
    "str:truncate", ["'a中bc'","3","suffix='…'"], Text("a中…".into());
    "str:unbase64", ["'5Lit'"], Text("中".into());
    "str:upper", ["'ß'"], Text("SS".into());
    "str:wordcount", ["'x　中'"], Int(2);
    "sum", ["[1,null,4]"], Int(5);
    "take", ["[1,2,3]","-1"], ints(&[1,2]);
    "take_until", ["[3,0,2]","x=>not @x"], ints(&[3,0]);
    "take_while", ["[3,0,2]","x=>@x"], ints(&[3]);
    "tan", ["-0.0"], Float(-0.);
    "type", ["[1]"], Text("list".into());
    "unique", ["[2,1,2]"], ints(&[2,1]);
    "window", ["[3,1,4,1,5]", "2", "step=3"], List([ints(&[3,1]),ints(&[1,5])].into());
    "zip", ["[1,2]","[3]","[4,5]"], List([ints(&[1,3,4])].into());
}

#[cfg(feature = "probability")]
mod probability {
    use super::*;
    use test_case::test_case;

    examples! {
        "dist:beta_cdf", ["0.5", "2", "2", "upper_tail=true"], Float(0.5);
        "dist:beta_pdf", ["0", "2", "2"], Float(0.);
        "dist:beta_quantile", ["0.5", "2", "2"], Float(0.5);
        "dist:beta_sample", ["0", "42", "2", "2"], List([].into());
        "dist:binomial_cdf", ["1", "2", "0.5", "upper_tail=true"], Float(0.25);
        "dist:binomial_pmf", ["-1", "2", "0.5"], Float(0.);
        "dist:binomial_quantile", ["0.5", "2", "0.5"], Int(1);
        "dist:binomial_sample", ["0", "42", "2", "0.5"], List([].into());
        "dist:chi_square_cdf", ["-1", "2", "upper_tail=true"], Float(1.);
        "dist:chi_square_pdf", ["-1", "2"], Float(0.);
        "dist:chi_square_quantile", ["0", "2"], Float(0.);
        "dist:chi_square_sample", ["0", "42", "2"], List([].into());
        "dist:exponential_cdf", ["-1", "2", "upper_tail=true"], Float(1.);
        "dist:exponential_pdf", ["-1", "2"], Float(0.);
        "dist:exponential_quantile", ["0", "2"], Float(0.);
        "dist:exponential_sample", ["0", "42", "2"], List([].into());
        "dist:f_cdf", ["1", "4", "4", "upper_tail=true"], Float(0.5);
        "dist:f_pdf", ["-1", "4", "4"], Float(0.);
        "dist:f_quantile", ["0.5", "4", "4"], Float(1.);
        "dist:f_sample", ["0", "42", "4", "4"], List([].into());
        "dist:gamma_cdf", ["-1", "2", "2", "upper_tail=true"], Float(1.);
        "dist:gamma_pdf", ["-1", "2", "2"], Float(0.);
        "dist:gamma_quantile", ["0", "2", "2"], Float(0.);
        "dist:gamma_sample", ["0", "42", "2", "2"], List([].into());
        "dist:normal_cdf", ["0", "upper_tail=true", "sd=2", "mean=0"], Float(0.5);
        "dist:normal_pdf", ["Inf", "sd=2", "mean=0"], Float(0.);
        "dist:normal_quantile", ["0.5", "sd=2", "mean=0"], Float(0.);
        "dist:normal_sample", ["0", "42", "sd=2", "mean=0"], List([].into());
        "dist:poisson_cdf", ["1", "0", "upper_tail=true"], Float(0.);
        "dist:poisson_pmf", ["-1", "0"], Float(0.);
        "dist:poisson_quantile", ["0.25", "0"], Int(0);
        "dist:poisson_sample", ["0", "42", "0"], List([].into());
        "dist:t_cdf", ["0", "4", "upper_tail=true"], Float(0.5);
        "dist:t_pdf", ["Inf", "4"], Float(0.);
        "dist:t_quantile", ["0.5", "4"], Float(0.);
        "dist:t_sample", ["0", "42", "4"], List([].into());
        "dist:uniform_cdf", ["0.5", "upper_tail=true", "max=1", "min=0"], Float(0.5);
        "dist:uniform_pdf", ["-1", "max=1", "min=0"], Float(0.);
        "dist:uniform_quantile", ["0.5", "max=1", "min=0"], Float(0.5);
        "dist:uniform_sample", ["0", "42", "max=1", "min=0"], List([].into());
        "stat:adjust_p", ["[0.125,0.5]", "method='BH'"], List([Float(0.25),Float(0.5)].into());
        "stat:chi_square_independence_test", ["[[12,8],[3,17]]","correct=false"], Bool(false), ":corrected";
        "stat:cor", ["[1,2,3]","[2,4,6]"], Float(1.);
        "stat:cov", ["[1,2,3]","[2,4,6]"], Float(2.);
        "stat:exact_binomial_test", ["1","2","0.5","confidence=0.9","alternative='less'"], Float(0.5), ":estimate";
        "stat:median", ["[3,null,1]"], Float(2.);
        "stat:median_abs_dev", ["[1,2,3]"], Float(1.);
        "stat:one_sample_t_test", ["[1,2,3]","alternative='less'","confidence=0.9","mu=2"], Float(0.5), ":p_value";
        "stat:paired_t_test", ["[1,2,3]","[1,1,1]","mu=1"], Float(1.), ":estimate";
        "stat:pearson_cor_test", ["[1,2,3]","[3,2,1]","alternative='less'"], Float(-1.), ":estimate";
        "stat:quantile", ["[0,10,20,30]","0.25"], Float(7.5);
        "stat:rank", ["[2,1,2]"], List([Float(2.5),Float(1.),Float(2.5)].into());
        "stat:sd", ["[1,2,3]"], Float(1.);
        "stat:var", ["[1,3]"], Float(2.);
        "stat:welch_t_test", ["[1,2,3]","[3,4,5]","confidence=0.99"], Float(-2.), ":estimate";
    }
}

//! The same qualified names belong to the host when the feature is disabled.
use helixexpr::{
    Kind, Value::*, builtin_arity, builtin_named_arguments, parse_with_registry,
};
use test_case::test_case;

#[test_case("dist:normal_quantile", "0.5", Float(0.0))]
#[test_case("stat:median", "[1,3]", Float(2.0))]
fn namespace_ownership(name: &str, input: &str, expected: helixexpr::Value) {
    for source in [
        format!("{name}({input})"),
        format!("{input} | {name}()"),
        format!("{input} | {name}(_)"),
        format!("{name} as @f; @f({input})"),
    ] {
        if cfg!(feature = "probability") {
            assert_eq!(builtin_arity(name), Some(1..=1));
            let expr =
                parse_with_registry(&source, |_| panic!("reserved name")).unwrap();
            assert!(expr.references().is_empty());
            crate::support::check(&source, expected.clone());
        } else {
            assert_eq!(builtin_arity(name), None);
            assert_eq!(builtin_named_arguments(name), None);
            let start = source.find(name).unwrap();
            crate::errors::fails_at(
                &source,
                crate::errors::Stage::Check,
                Kind::UnknownName,
                start..start + name.len(),
            );
            let expr =
                parse_with_registry(&source, |key| (key == name).then_some(1..=1))
                    .unwrap();
            assert_eq!(expr.references().len(), 1);
            let p = expr.bind(&[]).unwrap();
            for p in [&p, &p.optimized()] {
                assert_eq!(
                    p.eval_with(&[], &mut |key, _| {
                        assert_eq!(key, name);
                        Ok(Int(99))
                    }),
                    Ok(Some(Int(99)))
                );
            }
        }
    }
}

#[cfg(feature = "probability")]
mod distributions;
#[cfg(feature = "probability")]
mod inference;
#[cfg(feature = "probability")]
mod statistics;
#[cfg(feature = "probability")]
mod upstream;

#[cfg(feature = "probability")]
mod enabled {
    use super::*;
    use crate::{
        errors::{Stage::*, fails_at, fails_at_call, fails_on},
        support::{both, check},
    };
    use helixexpr::{
        Error, LimitReason, Value, WorkBudget, parse, parse_with_functions,
    };
    use test_case::test_case;

    #[test]
    fn options_are_sparse_and_preserve_source_order() {
        assert_eq!(
            builtin_named_arguments("dist:normal_quantile").unwrap(),
            ["mean", "sd", "upper_tail"]
        );
        for mask in 0..8 {
            let mut pairs = Vec::new();
            let low = if mask & 1 != 0 {
                pairs.push("min=-2");
                -2.0
            } else {
                0.0
            };
            let high = if mask & 2 != 0 {
                pairs.push("max=6");
                6.0
            } else {
                1.0
            };
            let p = if mask & 4 != 0 {
                pairs.push("upper_tail=true");
                0.75
            } else {
                0.25
            };
            for _ in 0..2 {
                let args = std::iter::once("0.25")
                    .chain(pairs.iter().copied())
                    .collect::<Vec<_>>()
                    .join(",");
                for target in ["dist:uniform_quantile", "first([dist:uniform_quantile])"]
                {
                    check(&format!("{target}({args})"), Float(low + (high - low) * p));
                }
                pairs.reverse();
            }
        }
        check(
            "dist:normal_quantile as @q;
            [dist:normal_quantile(0.5,sd=2 as @s,mean=@s+8),
             0.5 | dist:normal_quantile(mean=10,sd=2),
             2 | @q(0.5,sd=_,mean=10),
             first([@q])(0.5,mean=10),map([0.5],@q), @s]",
            List(
                [
                    Float(10.0),
                    Float(10.0),
                    Float(10.0),
                    Float(10.0),
                    List([Float(0.0)].into()),
                    Int(2),
                ]
                .into(),
            ),
        );
        for target in ["dist:normal_quantile", "@q", "first([@q])"] {
            for fail in [false, true] {
                let source = format!(
                    "dist:normal_quantile as @q; {target}(tap(0.5),sd=tap(2),mean=tap(3))"
                );
                let expr = parse_with_functions(&source, &[("tap", 1)]).unwrap();
                let p = expr.bind(&[]).unwrap();
                for p in [&p, &p.optimized()] {
                    let mut calls = Vec::new();
                    let result = p.eval_with(&[], &mut |_, args| {
                        calls.push(args[0].clone());
                        if fail && args[0] == Int(2) {
                            Err(Kind::Domain)
                        } else {
                            Ok(args[0].clone())
                        }
                    });
                    if fail {
                        let at = source.find("tap(2)").unwrap();
                        assert_eq!(
                            result,
                            Err(Error {
                                kind: Kind::Domain,
                                span: at..at + 3
                            })
                        );
                        assert_eq!(calls, [Float(0.5), Int(2)]);
                    } else {
                        assert_eq!(calls, [Float(0.5), Int(2), Int(3)]);
                        assert_eq!(result, Ok(Some(Float(3.0))));
                    }
                }
            }
        }
    }

    #[test]
    fn names_and_first_errors() {
        for name in [
            "normal_quantile",
            "std:normal_quantile",
            "dist:qnorm",
            "dist:other",
            "stat:other",
        ] {
            fails_on(&format!("{name}(1)"), Check, Kind::UnknownName, name);
        }
        check(
            "[['uniform_quantile',x=>@x]] as @dist; @dist:uniform_quantile(0.25)",
            Float(0.25),
        );
        for prefix in ["", "'图'; "] {
            for (s, stage, kind, span) in [
                (
                    "dist:normal_quantile(0.5,sd=1,sd=2)",
                    Grammar,
                    Kind::Duplicate,
                    30..32,
                ),
                (
                    "if(false,dist:normal_sample(3),1)",
                    Check,
                    Kind::Arity,
                    9..27,
                ),
                (
                    "if(false,dist:normal_quantile(0.5,s=1),1)",
                    Check,
                    Kind::UnknownName,
                    34..35,
                ),
                ("map([],dist:t_quantile)", Check, Kind::Arity, 0..3),
                (
                    "map([0.5,-1,0.9],dist:normal_quantile)",
                    Eval,
                    Kind::Domain,
                    17..37,
                ),
            ] {
                fails_at(
                    &format!("{prefix}{s}"),
                    stage,
                    kind,
                    prefix.len() + span.start..prefix.len() + span.end,
                );
            }
        }
        check("if(false,dist:normal_quantile(-1),1)", Int(1));
        check(
            "if(false,dist:uniform_sample(9223372036854775807,42),1)",
            Int(1),
        );
    }

    #[test_case("dist:normal_cdf(null)", Kind::Type)]
    #[test_case("dist:normal_quantile([0.5])", Kind::Type)]
    #[test_case("dist:normal_quantile(0.5,mean=null)", Kind::Type)]
    #[test_case("dist:t_quantile(0.5,'4')", Kind::Type)]
    #[test_case("dist:t_cdf(0,4,upper_tail=1)", Kind::Type)]
    #[test_case("dist:normal_pdf(NaN)", Kind::Domain)]
    #[test_case("dist:uniform_quantile(1.1)", Kind::Domain)]
    #[test_case("dist:t_quantile(0,0)", Kind::Domain)]
    #[test_case("dist:uniform_cdf(3,min=6,max=2)", Kind::Domain)]
    #[test_case("dist:normal_sample(0,42,sd=0)", Kind::Domain)]
    #[test_case("dist:t_sample(-1,42,4)", Kind::Domain)]
    #[test_case("dist:uniform_sample(1.5,0)", Kind::Domain)]
    #[test_case("dist:normal_sample(2,0.5)", Kind::Domain)]
    #[test_case("dist:normal_sample(1,1e30)", Kind::Overflow)]
    #[test_case("dist:uniform_sample(9223372036854775807,42)", Kind::Limit)]
    fn invalid_arguments(source: &str, kind: Kind) {
        fails_at_call(source, Eval, kind);
    }

    fn close(value: &Value, expected: f64) {
        let Float(x) = *value else {
            panic!("{value:?}")
        };
        if expected.is_infinite() || expected == 0.0 {
            assert_eq!(x, expected);
        } else {
            assert!((x / expected - 1.0).abs() <= 1e-10, "{x} != {expected}");
        }
    }

    #[test_case("dist:normal_pdf(0)", 0.3989422804014327)]
    #[test_case("dist:normal_cdf(9,upper_tail=true)", 1.1285884059538408e-19)]
    #[test_case("dist:normal_quantile(0.975)", 1.9599639845400536)]
    #[test_case("dist:normal_quantile(0.975,mean=10,sd=2)", 13.919927969080106)]
    #[test_case("dist:normal_quantile(1e-20,upper_tail=true)", 9.262340089798405)]
    #[test_case("dist:t_cdf(2,4)", 0.9419417382415922)]
    #[test_case("dist:t_cdf(40,4,upper_tail=true)", 1.1670081613006347e-6)]
    #[test_case("dist:t_quantile(0.975,4)", 2.7764451051977934)]
    #[test_case("0.975 | dist:t_quantile(4)", 2.7764451051977934)]
    #[test_case("4 | dist:t_quantile(0.975,_)", 2.7764451051977934)]
    #[test_case("dist:t_quantile(0.975,8)", 2.306_004_135_204_166)]
    #[test_case("dist:t_quantile(0.975,2.5)", 3.574654842003692)]
    #[test_case("dist:t_quantile(1e-20,4,upper_tail=true)", 131607.40128258528)]
    #[test_case("dist:t_quantile(0.975,0.001)", f64::INFINITY)]
    #[test_case("dist:uniform_quantile(0.5,min=-1e308,max=1e308)", 0.0)]
    #[test_case("dist:uniform_cdf(0,min=-1e308,max=1e308)", 0.5)]
    fn reference(source: &str, expected: f64) {
        close(&both(source).unwrap(), expected);
    }

    #[test]
    fn qq_positions() {
        let expr = parse(
            "map(range(0,4000),i=>(@i+0.5)/4000) as @ps;
                map(@ps,dist:normal_quantile) as @qs;
                [count(@qs),first(@qs),last(@qs)]",
        )
        .unwrap();
        let p = expr.bind(&[]).unwrap();
        for p in [&p, &p.optimized()] {
            let mut work = WorkBudget::default();
            let Some(List(xs)) = p
                .eval_detailed_in(&[], &mut |_, _| unreachable!(), &mut work)
                .unwrap()
            else {
                panic!()
            };
            assert_eq!(xs[0], Int(4000));
            close(&xs[1], -3.6622599308877004);
            close(&xs[2], 3.662_259_930_887_615);
            assert_eq!(work.charged(), 304_016);
        }
    }

    #[test_case("uniform", "", 4964)]
    #[test_case("normal", "", 6836)]
    #[test_case("t", ",4", 6273)]
    fn samples(name: &str, parameters: &str, inside: usize) {
        let source = format!("dist:{name}_sample(10000,42{parameters})");
        let List(xs) = both(&source).unwrap() else {
            panic!()
        };
        assert_eq!(xs.len(), 10000);
        let within = xs
            .iter()
            .filter(|v| {
                let x = v.as_float().unwrap();
                if name == "uniform" {
                    assert!(x > 0. && x < 1.);
                    (0.25..=0.75).contains(&x)
                } else {
                    x.abs() <= 1.
                }
            })
            .count();
        assert_eq!(within, inside);
        let short = format!("dist:{name}_sample(3,@seed{parameters})");
        let expr = parse(&short).unwrap();
        let p = expr.bind(&["seed"]).unwrap();
        for p in [&p, &p.optimized()] {
            let sample = List(xs[..3].to_vec().into());
            for seed in [Int(42), Int(43), Float(42.)] {
                let result = p.eval(std::slice::from_ref(&seed)).unwrap().unwrap();
                assert_eq!(result == sample, seed != Int(43));
            }
        }
    }

    #[test_case("dist:uniform_sample(3,42)", &[0.08386297105988227,0.3789802506626686,0.6800434110281394])]
    #[test_case("dist:normal_sample(3,42)", &[-1.3795477253060313,-0.3081601135037895,0.4678201943365251])]
    #[test_case("dist:t_sample(3,42,4)", &[-1.6826838548562848,-0.3299981297005161,0.5053095646559251])]
    fn reference_samples(source: &str, expected: &[f64]) {
        let List(xs) = both(source).unwrap() else {
            panic!()
        };
        assert_eq!(xs.len(), expected.len());
        for (x, &y) in xs.iter().zip(expected) {
            if source.starts_with("dist:uniform") {
                assert_eq!(x, &Float(y));
            } else {
                close(x, y);
            }
        }
    }

    #[test]
    fn seeds_preserve_integer_bits_and_invocations_are_independent() {
        check("dist:normal_sample(8,42) as @a; dist:uniform_sample(3,7);
            [@a==dist:normal_sample(8,42),@a==take(dist:normal_sample(12,42),8),
            dist:uniform_sample(2,9007199254740992)==dist:uniform_sample(2,9007199254740993)]",
            List([Bool(true),Bool(true),Bool(false)].into()));
    }

    #[test_case("first")]
    #[test_case("count")]
    fn impossible_sample_capacity_is_rejected_before_allocation(outer: &str) {
        let source = format!("{outer}(dist:uniform_sample(9223372036854775807,42))");
        let p = parse(&source).unwrap().bind(&[]).unwrap();
        for p in [&p, &p.optimized()] {
            let err = p
                .eval_detailed_in(
                    &[],
                    &mut |_, _| unreachable!(),
                    &mut WorkBudget::new(usize::MAX),
                )
                .unwrap_err();
            assert_eq!(err.limit_reason, Some(LimitReason::Work));
            assert_eq!(
                err.error,
                Error {
                    kind: Kind::Limit,
                    span: 6..25
                }
            );
        }
    }

    #[test_case("dist:normal_sample(8,42)")]
    #[test_case("count(dist:normal_sample(8,42))")]
    #[test_case("first(dist:normal_sample(8,42))")]
    #[test_case("dist:normal_quantile(0.975)")]
    #[test_case("dist:normal_quantile(0.5,sd=2,mean=10)")]
    #[test_case("stat:median([1,3])")]
    #[test_case("stat:rank([2,null,1])")]
    #[test_case("stat:adjust_p([0.5,0.2],method=\"BH\")")]
    #[test_case("stat:paired_t_test([1,2,3],[1,2,4])")]
    #[test_case("stat:chi_square_independence_test([[1,2],[3,4]])")]
    #[test_case("stat:exact_binomial_test(2,5,0.3)")]
    fn budget_replay(s: &str) {
        let expr = parse(s).unwrap();
        let program = expr.bind(&[]).unwrap();
        let mut c = 0;
        for p in [&program, &program.optimized()] {
            let run = |budget: &mut WorkBudget| {
                p.eval_detailed_in(&[], &mut |_, _| unreachable!(), budget)
            };
            let mut b = WorkBudget::default();
            let expected = run(&mut b).unwrap();
            if c == 0 {
                c = b.charged();
            }
            assert_eq!(b.charged(), c);
            for n in [2 * c, 2 * c - 1] {
                let mut b = WorkBudget::new(n);
                assert_eq!(run(&mut b).unwrap(), expected);
                if n == 2 * c {
                    assert_eq!(run(&mut b).unwrap(), expected)
                } else {
                    let err = run(&mut b).unwrap_err();
                    assert_eq!(err.limit_reason, Some(LimitReason::Work));
                    assert_eq!(err.error.kind, Kind::Limit);
                    let start = s.find("dist:").or_else(|| s.find("stat:")).unwrap();
                    let end = start + s[start..].find('(').unwrap();
                    assert_eq!(err.error.span, start..end);
                }
            }
            assert_eq!(run(&mut WorkBudget::new(c)).unwrap(), expected);
        }
    }
}

// Replay fixed inputs at different work limits using the evaluator's test internals.
use crate::{
    Kind, Program, Value, Value::*, diagnostic::EvalState, parse_with_registry,
};
use std::{
    fs::File,
    io::{BufWriter, Write},
};

fn eval(p: &Program<'_>, limit: usize, inputs: &[Value], prefixes: &[usize]) -> String {
    let mut remaining = limit;
    let mut calls = Vec::new();
    let mut host = |name: &str, args: &[Value]| {
        calls.push(format!("{name} {args:?}"));
        match name {
            "event" => Ok(args[0].clone()),
            "fail" => Err(Kind::Domain),
            "split" | "concat" | "range" => Ok(List([Int(3), Int(4)].into())),
            "contains" => Ok(Text("custom".into())),
            "regex_extract" | "regex_replace" | "regex_match" => Ok(Bool(true)),
            _ => Err(Kind::UnknownName),
        }
    };
    let mut r = EvalState::detailed(&p.code, |state| {
        state.remaining = limit;
        let result = p.eval_in(inputs, &mut host, state);
        remaining = state.remaining;
        result
    });
    // Compare diagnostics at the byte offsets of the qualified scripts.
    // In older snapshots and host calls, only the prefix is missing.
    if let Err(detail) = &mut r {
        let widen = |span: &mut std::ops::Range<usize>| {
            for &pos in prefixes {
                if span.start > pos {
                    span.start += "str:".len();
                }
                if span.end > pos {
                    span.end += "str:".len();
                }
            }
        };
        widen(&mut detail.error.span);
        for frame in &mut detail.frames {
            widen(&mut frame.span);
        }
    }
    format!("{} {r:?} {calls:?}", limit - remaining)
}

#[test]
fn compare_work_and_host_events() {
    let open =
        |name| BufWriter::new(File::create(std::env::var_os(name).unwrap()).unwrap());
    let mut file = open("HELIXEXPR_PROBE_TRANSCRIPT");
    let mut input_file = open("HELIXEXPR_PROBE_INPUTS");
    let mut cases: Vec<String> = vec![];
    for op in ["len", "count", "is_empty", "first", "last"] {
        for (s, d) in [
            ("''", "''"),
            ("''", "','"),
            ("'a'", "''"),
            ("'a,'", "','"),
            ("'aaa'", "'aa'"),
            ("',aa,,,b,,,'", "','"),
            ("'甲乙乙甲乙乙丙'", "'乙乙'"),
            ("'é中🦊'", "''"),
            ("'ababa'", "'aba'"),
            ("'ab'", "'aba'"),
            ("'aaaa'", "'aa'"),
            ("null", "','"),
            ("1", "null"),
            ("[1]", "2"),
            ("null", "fail()"),
            ("event('a,b')", "event(',')"),
            ("fail()", "event(',')"),
            ("'a'", "fail()"),
            ("event('')", "event('')"),
            ("@pat", "@bad"),
            ("[x=>@x]", "1"),
            ("@a", "@b"),
        ] {
            cases.push(format!("{op}(str:split({s},{d}))"));
            cases.push(format!("str:split({s},{d}) | {op}()"));
            cases.push(format!("if(false,{op}(str:split({s},{d})),event(0))"));
        }
    }
    for op in ["sum", "mean", "min", "max"] {
        for r in [
            "0,0",
            "0,3",
            "0,-1",
            "7,-8,step=-3",
            "1,12,step=0",
            "0,1,step=-1",
            "1.0,1.0,step=0.5",
            "-1.0,1.8,step=0.1",
            "-9223372036854775808,-9223372036854775805,step=1",
            "9223372036854775802,9223372036854775807,step=1",
            "-9223372036854775808,9223372036854775807,step=9223372036854775807",
            "9223372036854775807,-9223372036854775808,step=-9223372036854775808",
            "9007199254740992.0,9007199254740996.0,step=1.0",
            "9007199254740992,9007199254740996,step=1",
            "0,event(8)",
            "event(1),event(-2),step=event(-1)",
            "event(1),fail(),step=event(2)",
            "0,@a",
            "0,null",
            "0,[]",
            "0,NaN",
            "0,@b",
            "0,499998",
            "0,499999",
            "0,1000000",
        ] {
            cases.push(format!("{op}(range({r}))"));
        }
    }
    for x in [
        "",
        "a",
        "a\\tb",
        "é🦊",
        "'\\n'",
        "\\r\\n",
        "\\\\",
        "\u{007f}",
        "\u{0085}",
        "\u{009f}",
        "\u{001f}",
        "\\\"",
        "x\\t中😀\\n",
        "\\n\\t\\r\\\\",
        "\\\"\\\"\\\\é",
    ] {
        for op in ["str", "event"] {
            let t = if x.contains('"') {
                format!("'{x}'")
            } else {
                format!(r#""{x}""#)
            };
            cases.push(format!("{op}([[{t}],[{t},null],false,-1,0.5])"));
        }
    }
    for s in [
        "concat([],[],[],[])",
        "concat(['txt'],@b,[],[null])",
        "concat([1],2,[],[3])",
        "concat(null,[1,2])",
        "concat([1],null,3)",
        "concat([1],[],null)",
        "concat(event([1]),event(2),fail())",
        "concat(event([1]),event([2]),event([3]))",
        "concat(['a',[],['abc']],event(@b))",
        "concat([1],@b,@b,@b)",
        "concat(['a'],[x=>@x]) | len()",
        "concat(@b,@b) as @c; [@c,@b]",
        "concat([1,2],[],[3]) as @c; [@c,concat(@c,@c)]",
        "scan(range(0,8),[],(a,i)=>concat(@a,[event(@i)]))",
        "reduce(range(0,8),[],(a,i)=>concat(@a,[event(@i)]))",
        "if(event(true),str:regex_match('a','a'),str:regex_match('a','a'))",
        "[str:regex_match('a','a'),str:regex_extract('a','a'),str:regex_replace('a','a','b')]",
        "if(false,str:regex_match('a','('),str:regex_extract('a','('))",
        "if(false,str:regex_match('a','('),str:regex_match('b','('))",
        "str:regex_match(event('a'),'('); str:regex_match(event('b'),'(')",
        "str:split('a,,b',',') as @s; [len(@s),@s]",
        "first(str:split(concat('',''),','))",
        "event('aaa') | str:split('aa') | last()",
        "len(str:split('a,b,c',',') as @s);@s",
        "len(str:split('a,b,c',',')) as @n; event(@n)",
        "event('中'); len(str:split('a,b,c',','))",
        "event('中'); min(range(1,7))",
        "map(['a','b','a,b',''],x=>event(last(str:split(@x,','))))",
        "len(str:split('abc' as @s, @s))",
        "map(['a','b','a,b',''],x=>len(str:split(event(@x),event(','))))",
    ] {
        cases.push(s.into());
    }
    for op in ["len", "count", "is_empty", "first", "last"] {
        for array in ["map", "filter", "filter_index", "take_while"] {
            for a in [
                "[],x=>fail()",
                "[1,2,3],x=>event(@x)",
                "null,event(1)",
                "null,fail()",
                "1,event(2)",
                "@b,x=>event(@x)",
                "range(0,3),x=>if(@x==2,fail(),event(true))",
                "range(0,3),if(true,x=>event(@x),x=>fail())",
                "range(0,3),x=>event([[@x]])",
                "range(0,4),x=>@x==1",
                "range(0,5),x=>@x<2",
                "range(0,4),x=>null",
                "[0,1,2],x=>if(@x==1,fail(),event(false))",
            ] {
                cases.push(format!("{op}({array}({a}))"));
            }
        }
        cases.push(format!(
            "reduce(range(0,96),null,(a,i)=>[@a]) as @d; {op}(map([1],x=>@d))"
        ));
        cases.push(format!("reduce(range(0,96),null,(a,i)=>[@a]) as @d; {op}(map([1,2],x=>if(@x==2,fail(),@d)))"));
    }
    let list = (0..32)
        .map(|k| format!("['{:02}',{k}]", k % 28))
        .collect::<Vec<_>>()
        .join(",");
    for expr in [
        "[@r:'01',@r:'01']",
        "[assoc(@r,'02'),lookup(@r,'02'),@r:'02']",
        "[lookup(@r,'missing'),lookup(@r,'missing')]",
        "[lookup(@r,'99'),lookup(@r,'99')]",
        "[@r:'16',assoc(@r,'16'),lookup(@r,'06')]",
        "[lookup(@r,'26'),event('中'),lookup(@r,'26')]",
        "map([@r,@r],x=>@x:'02')",
        "map(range(0,4),x=>@r:'02')",
        "[@r:'02',@r:'03',@r:'02']",
    ] {
        cases.push(format!("[{list}] as @r; {expr}"));
        cases.push(format!("[{list},1] as @r; {expr}"));
    }
    cases.push(format!(
        "[{list}] as @a; @a:'26'; concat([['26',999]],@a) as @b; @b:'26'"
    ));
    let positional_step = crate::builtin_arity("range").unwrap().contains(&3);
    let short_text = crate::builtin_arity("str:split").is_none();
    let mut count = 0usize;
    for (ix, src) in cases.iter().enumerate() {
        writeln!(input_file, "{src:?}").unwrap();
        for overridden in [false, true] {
            if overridden
                && !["range(", "str:split(", "concat(", "regex_"]
                    .iter()
                    .any(|s| src.contains(s))
            {
                continue;
            }
            // Positional host overrides and older snapshots do not accept step=.
            // Keep every operand at the same byte offset for error comparisons.
            let positional;
            let src = if (overridden || positional_step) && src.contains(",step=") {
                positional = src.replace(",step=", ",     ");
                &positional
            } else {
                src
            };
            // Reserved names always select a built-in. Exercise host calls
            // through their short names even when the built-in has moved.
            let mut prefixes = Vec::new();
            let short;
            let src = if overridden || short_text {
                prefixes.extend(src.match_indices("str:").map(|(pos, _)| pos));
                short = src.replace("str:", "");
                &short
            } else {
                src
            };
            let exp = parse_with_registry(src, |name| match name {
                "event" => Some(1..=1),
                "fail" => Some(0..=0),
                "range" if overridden => Some(1..=3),
                "split" if overridden => Some(2..=2),
                "concat" if overridden => Some(1..=usize::MAX),
                "regex_match" if overridden => Some(2..=2),
                "regex_extract" if overridden => Some(2..=3),
                "regex_replace" if overridden => Some(3..=3),
                _ => None,
            })
            .unwrap_or_else(|e| panic!("{src} {e:?}"))
            .with_source_id("original");
            let plain = exp.bind(&["a", "b", "pat", "bad"]).unwrap();
            let optimized = plain.optimized();
            let inputs = [
                Int(1),
                List([Int(1), Float(2.0), Int(3)].into()),
                Text("(A)".into()),
                Text("(".into()),
            ];
            let mut sample = vec![1_000_000];
            sample.extend(0..=220);
            sample.extend([
                221, 240, 259, 272, 298, 299, 305, 333, 420, 550, 990, 999, 1_000,
                999_990, 999_996, 999_997, 999_998, 999_999,
            ]);
            for limit in sample {
                let result = eval(&plain, limit, &inputs, &prefixes);
                let second = eval(&optimized, limit, &inputs, &prefixes);
                assert_eq!(result, second, "{src} with {limit}, override {overridden}");
                writeln!(file, "{ix} {overridden} {limit} {result}").unwrap();
                count += 1;
            }
        }
    }
    input_file.flush().unwrap();
    file.flush().unwrap();
    println!("{} scripts, {count} pairs", cases.len());
}

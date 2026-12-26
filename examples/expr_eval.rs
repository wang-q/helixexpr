//! Run with cargo run --locked --release --example expr_eval.
use helixexpr::{
    ParseCache, Session, Value::*, ast, builtin_arity, parse, parse_with_functions,
    parse_with_result_ast,
};
use std::{
    hint::black_box,
    time::{Duration, Instant},
};

#[path = "expr_eval/layout.rs"]
mod layout;
#[path = "expr_eval/missing.rs"]
mod missing;

fn report(name: &str, elapsed: Duration, count: usize) {
    println!(
        "{name:45} {:9.1} ns/op",
        elapsed.as_nanos() as f64 / count as f64
    );
}

fn measure<T>(name: &str, work: impl FnMut() -> T) {
    repeat(name, 10_000, work);
}

fn repeat<T>(name: &str, count: usize, mut work: impl FnMut() -> T) {
    for _ in 0..100 {
        black_box(work());
    }
    let start = Instant::now();
    for _ in 0..count {
        black_box(work());
    }
    report(name, start.elapsed(), count);
}

// Each sample has its own script and empty caches. Keep parsing and binding
// outside the timed section and amortize clock reads across one batch.
fn first_use<S, T>(name: &str, prepare: impl Fn() -> S, run: impl Fn(&mut S) -> T) {
    let mut elapsed = Duration::ZERO;
    for _ in 0..16 {
        let mut batch: Vec<_> = (0..64).map(|_| prepare()).collect();
        let start = Instant::now();
        for item in &mut batch {
            black_box(run(item));
        }
        elapsed += start.elapsed();
    }
    report(name, elapsed, 16 * 64);
}

fn preparation() {
    let src = "@n as @x; @x + str:len(str:upper('some fixed text')) as @total";
    let names = ["n"];
    let values = [Int(1)];
    let tree = parse(src).unwrap();
    let bind = || tree.bind(black_box(&names)).unwrap();
    let plain = bind();
    let (both, result) = parse_with_result_ast(src, |_| None).unwrap();
    assert_eq!(result.as_ref(), ast::parse(src).unwrap().result_expr());
    for p in [&plain, &plain.optimized(), &both.bind(&names).unwrap()] {
        assert_eq!(p.eval(&values), Ok(Some(Int(16))));
    }
    measure("prepare/parse", || parse(black_box(src)).unwrap());
    measure("prepare/parse_and_ast_separately", || {
        (
            parse(black_box(src)).unwrap(),
            ast::parse(black_box(src)).unwrap(),
        )
    });
    measure("prepare/parse_with_result_ast", || {
        parse_with_result_ast(black_box(src), |_| None).unwrap()
    });
    measure("prepare/bind", bind);
    first_use(
        "prepare/first_optimization",
        || parse(src).unwrap().bind(&names).unwrap(),
        |p| p.optimized(),
    );
    measure("prepare/bind_and_reuse_constants", || bind().optimized());
    let opt = plain.optimized();
    measure("constants/plain", || {
        plain.eval(black_box(&values)).unwrap()
    });
    measure("constants/optimized", || {
        opt.eval(black_box(&values)).unwrap()
    });
}

fn rows() {
    for width in [2, 64, 1024] {
        let fields = vec![b"7".as_slice(); width];
        for (label, src, expected) in [
            ("one", "@1+1", 8),
            ("whole", "str:len(@0)", 2 * width as i64 - 1),
        ] {
            let tree = parse(src).unwrap();
            let mut session = Session::new_with_width(&tree, &[], width, &[]).unwrap();
            let mut eval = || session.eval_fields(black_box(&fields), 1, "").unwrap();
            assert_eq!(eval(), Some(Int(expected)));
            measure(&format!("row/{label}/{width}"), eval);
        }
    }

    let src = "str:regex_match(@2,'^[a-z]+[0-9]+$')";
    let fields: &[&[u8]] = &[b"42", b"abc123", b"extra"];
    let tree = parse(src).unwrap();
    let mut session = Session::new_with_width(&tree, &[], 2, &[]).unwrap();
    let mut fixed = || session.eval_fields(black_box(&fields[..2]), 1, "").unwrap();
    assert_eq!(fixed(), Some(Bool(true)));
    first_use(
        "regex/first_eval",
        || Session::new_with_width(&parse(src).unwrap(), &[], 2, &[]).unwrap(),
        |s| s.eval_fields(black_box(&fields[..2]), 1, "").unwrap(),
    );
    measure("regex/fixed", fixed);
    let mut width = 2;
    let mut change = || {
        width = if width == 2 { 3 } else { 2 };
        session.rebind_with_width(&[], width).unwrap();
        session
            .eval_fields(black_box(&fields[..width]), 1, "")
            .unwrap()
    };
    assert_eq!(change(), Some(Bool(true)));
    assert_eq!(change(), Some(Bool(true)));
    measure("regex/rebind_then_eval", change);
}

fn callbacks() {
    let make = parse("map(range(0,@n),x=>y=>@y+@x)")
        .unwrap()
        .bind(&["n"])
        .unwrap();
    let invoke = parse("sum(map(@fs,f=>@f(1)))")
        .unwrap()
        .bind(&["fs"])
        .unwrap();
    for n in [1, 10, 100] {
        let total = n * (n + 1) / 2;
        let repeats = 10_000 / n as usize + 500;
        for (label, source, expected) in [
            ("direct", "sum(map(range(0,@n),x=>@x+1))", total),
            (
                "stored",
                "if(@n>0,x=>@x+1,x=>@x) as @f; sum(map(range(0,@n),@f))",
                total,
            ),
            ("capture", "len(map(range(0,@n),x=>y=>@y+@x))", n),
            (
                "capture_and_call",
                "sum(map(map(range(0,@n),x=>y=>@y+@x),f=>@f(1)))",
                total,
            ),
        ] {
            let p = parse(source).unwrap().bind(&["n"]).unwrap();
            let input = [Int(n)];
            let eval = || p.eval(black_box(&input)).unwrap();
            assert_eq!(eval(), Some(Int(expected)));
            repeat(&format!("callbacks/{label}/{n}"), repeats, eval);
        }
        let functions = [make.eval(&[Int(n)]).unwrap().unwrap()];
        let eval = || invoke.eval(black_box(&functions)).unwrap();
        assert_eq!(eval(), Some(Int(total)));
        repeat(&format!("callbacks/invoke_existing/{n}"), repeats, eval);
    }
}

fn membership() {
    for n in [3, 128, 1024] {
        let keys = (0..n)
            .map(|i| format!("'id{:04}'", i * 37 % n))
            .collect::<Vec<_>>()
            .join(",");
        let source = format!("contains([{keys}],@key)");
        let prepare = || parse(&source).unwrap().bind(&["key"]).unwrap();
        for (label, key, expected) in
            [("first", "id0000", true), ("miss", "missing", false)]
        {
            // Keep separate programs so warming the miss cannot affect a first hit.
            let p = prepare();
            let input = [Text(key.into())];
            let eval = || p.eval(black_box(&input)).unwrap();
            assert_eq!(eval(), Some(Bool(expected)));
            if !expected {
                first_use(&format!("members/first_eval/{n}"), prepare, |program| {
                    program.eval(black_box(&input)).unwrap()
                });
            }
            measure(&format!("members/{label}/{n}"), eval);
        }
    }
}

fn ranges() {
    for (name, source) in [
        ("first", "any(range(0,@n),x=>@x==0)"),
        ("last", "any(range(0,@n),x=>@x==999)"),
        ("saved", "range(0,@n) as @xs; any(@xs,x=>@x==0)"),
        ("length", "len(range(0,@n))==1000"),
    ] {
        let p = parse(source).unwrap().bind(&["n"]).unwrap();
        let eval = || p.eval(black_box(&[Int(1000)])).unwrap();
        assert_eq!(eval(), Some(Bool(true)));
        repeat(&format!("range/{name}"), 1000, eval);
    }
}

// Use a bound input to keep the producer in the measured evaluation.
fn sequences() {
    let numbers = Int(1000);
    let parts = Text("word,".repeat(127).into());
    let unicode = Text("中😄Ωa".repeat(2000).into());
    for (name, source, input, expected) in [
        ("range/sum", "sum(range(0,@x))", &numbers, 499500),
        (
            "range/materialized",
            "range(0,@x) as @a; len(@a)",
            &numbers,
            1000,
        ),
        (
            "callbacks/identity",
            "count(map(range(0,@x),i=>@i))",
            &numbers,
            1000,
        ),
        (
            "callbacks/all",
            "last(filter(range(0,@x),i=>true))",
            &numbers,
            999,
        ),
        (
            "callbacks/half",
            "count(filter(range(0,@x),i=>@i%2==0))",
            &numbers,
            500,
        ),
        (
            "concat/lists",
            "len(concat(range(0,@x),[1,2]))",
            &numbers,
            1002,
        ),
        ("split/direct", "len(str:split(@x,','))", &parts, 128),
        (
            "split/saved",
            "str:split(@x,',') as @a; len(@a)",
            &parts,
            128,
        ),
        ("split/scalars", "count(str:split(@x,''))", &unicode, 8000),
        (
            "text/middle",
            "str:len(str:substr(@x,1000,length=4700))",
            &unicode,
            4700,
        ),
    ] {
        let p = parse(source).unwrap().bind(&["x"]).unwrap();
        let values = std::slice::from_ref(input);
        let eval = || p.eval(black_box(values)).unwrap();
        assert_eq!(eval(), Some(Int(expected)));
        assert_eq!(p.optimized().eval(values), Ok(Some(Int(expected))));
        repeat(name, 500, eval);
    }
}

fn templates() {
    let template = "label=%(1) ".repeat(20);
    let expected = Text("label=42 ".repeat(20).into());
    let literal = format!("fmt('{template}',@n)");
    for (label, src, names, inputs) in [
        ("literal", literal.as_str(), vec!["n"], vec![Int(42)]),
        (
            "dynamic",
            "fmt(@t,@n)",
            vec!["t", "n"],
            vec![Text(template.into()), Int(42)],
        ),
    ] {
        let p = parse(src).unwrap().bind(&names).unwrap();
        let eval = || p.eval(black_box(&inputs)).unwrap();
        assert_eq!(eval(), Some(expected.clone()));
        measure(&format!("format/{label}"), eval);
    }
}

fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("layout") => return layout::run(),
        Some("missing") => return missing::compare(),
        _ => {}
    }
    let headers = ["id", "value", "name", "active", "count"];
    let row = ["100", "3.14", "hello world", "true", "42"];
    for (name, src, expected) in [
        ("col_access_by_index", "@1", Int(100)),
        ("col_access_by_name", "@id", Int(100)),
        ("arithmetic_simple", "@1 + @5 * 2", Int(184)),
        ("arithmetic_complex", "(@1 + @5) * 3 - @5 / 2", Float(405.)),
        (
            "string_concat",
            "str:concat(@3,' suffix')",
            Text("hello world suffix".into()),
        ),
        ("func_call_trim", "str:trim(@3)", Text("hello world".into())),
        ("func_call_len", "str:len(@3)", Int(11)),
        ("comparison", "@1 > @5", Bool(true)),
        ("logical_short_circuit", "@1 > 0 and @5 < 100", Bool(true)),
        ("pipe_simple", "@3 | str:trim() | str:len()", Int(11)),
        (
            "list_literal",
            "[@1,@2,@3]",
            List([Int(100), Float(314. / 100.), Text("hello world".into())].into()),
        ),
        ("pipe_trim", "@3 | str:trim()", Text("hello world".into())),
        ("variable_bind", "@1+@5 as @total; @total*2", Int(284)),
        ("constant_folded", "2+3*4-5", Int(9)),
        ("constant_folded_mixed", "@1+100*2", Int(300)),
    ] {
        let p = parse(src).unwrap().bind_row(&headers, &[]).unwrap();
        let p = if name.starts_with("constant_folded") {
            p.optimized()
        } else {
            p
        };
        assert_eq!(p.eval_row(&row).unwrap(), Some(expected));
        measure(&format!("expression_eval/{name}"), || {
            p.eval_row(black_box(&row)).unwrap()
        });
    }
    let src = "@1 + @5 * 2";
    let tree = parse(src).unwrap();
    let bound = tree.bind_row(&headers, &[]).unwrap();
    measure("expression_eval/parse_and_eval", || {
        parse(black_box(src))
            .unwrap()
            .bind_row(&headers, &[])
            .unwrap()
            .eval_row(&row)
            .unwrap()
    });
    measure("expression_eval/eval_only", || {
        bound.eval_row(black_box(&row)).unwrap()
    });
    let mut cache = ParseCache::default();
    cache.parse(src).unwrap();
    measure("expression_eval/parse_cached", || {
        cache
            .parse(black_box(src))
            .unwrap()
            .bind_row(&headers, &[])
            .unwrap()
            .eval_row(&row)
            .unwrap()
    });
    measure("function_registry/register_and_parse", || {
        parse_with_functions("scale(@1)", black_box(&[("scale", 1)])).unwrap()
    });
    measure("function_registry/registry_lookup", || {
        builtin_arity(black_box("str:trim")).unwrap()
    });
    let name = parse("@id").unwrap();
    let resolved = name.bind_row(&headers, &[]).unwrap();
    let index = parse("@1").unwrap().bind_row(&headers, &[]).unwrap();
    measure("column_resolution/by_index", || {
        index.eval_row(black_box(&row)).unwrap()
    });
    measure("column_resolution/by_name_rebind", || {
        name.bind_row(black_box(&headers), &[])
            .unwrap()
            .eval_row(&row)
            .unwrap()
    });
    measure("column_resolution/by_name_resolved", || {
        resolved.eval_row(black_box(&row)).unwrap()
    });
    preparation();
    rows();
    callbacks();
    membership();
    ranges();
    sequences();
    templates();
}

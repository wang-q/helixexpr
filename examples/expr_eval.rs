//! Run with cargo run --release --example expr_eval.
use helixexpr::{ParseCache, Value::*, builtin_arity, parse, parse_with_functions};
use std::{hint::black_box, time::Instant};

fn measure<T>(name: &str, mut work: impl FnMut() -> T) {
    for _ in 0..100 {
        black_box(work());
    }
    let start = Instant::now();
    for _ in 0..10000 {
        black_box(work());
    }
    println!(
        "{name:45} {:9.1} ns/op",
        start.elapsed().as_nanos() as f64 / 10000.
    );
}

fn main() {
    let headers = ["id", "value", "name", "active", "count"];
    let row = ["100", "3.14", "hello world", "true", "42"];
    for (name, src, expected) in [
        ("col_access_by_index", "@1", Int(100)),
        ("col_access_by_name", "@id", Int(100)),
        ("arithmetic_simple", "@1 + @5 * 2", Int(184)),
        ("arithmetic_complex", "(@1 + @5) * 3 - @5 / 2", Float(405.)),
        (
            "string_concat",
            "concat(@3,' suffix')",
            Text("hello world suffix".into()),
        ),
        ("func_call_trim", "trim(@3)", Text("hello world".into())),
        ("func_call_len", "len(@3)", Int(11)),
        ("comparison", "@1 > @5", Bool(true)),
        ("logical_short_circuit", "@1 > 0 and @5 < 100", Bool(true)),
        ("pipe_simple", "@3 | trim() | len()", Int(11)),
        (
            "list_literal",
            "[@1,@2,@3]",
            List(vec![
                Int(100),
                Float(314. / 100.),
                Text("hello world".into()),
            ]),
        ),
        ("method_call", "@3.trim()", Text("hello world".into())),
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
        builtin_arity(black_box("trim")).unwrap()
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
}

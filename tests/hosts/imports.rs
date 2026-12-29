use helixexpr::{
    Error, Kind, Value,
    Value::{Float, Int, List, Null},
    WorkBudget,
    embed::Source,
    imports::{Failure, Graph, Limits},
};
use test_case::test_case;

#[test]
fn declarations_keep_original_offsets_and_opaque_host_body() {
    let text = "// import('skip') as @x;\nimport('中\\t') as @中文; import(q(a\\)b)) as @_; import('c') as @import; draw @中文;";
    let header = Source::new(text).imports().unwrap();
    assert_eq!(&text[header.body], "draw @中文;");
    let imports = header.declarations;
    assert_eq!(imports.len(), 3);
    assert_eq!(imports[0].path, "中\t");
    assert_eq!(&text[imports[0].path_span.clone()], "'中\\t'");
    assert_eq!(&text[imports[0].alias_span.clone()], "@中文");
    assert_eq!(imports[1].path, "a)b");
    assert_eq!(imports[1].alias, "_");
    assert_eq!(imports[2].alias, "import");
    let text = "import('a') as @a; // only";
    assert_eq!(
        Source::new(text).imports().unwrap().body,
        text.len()..text.len()
    );
}

#[test_case("import('中') as @1;", "@1", Kind::Syntax; "numeric")]
#[test_case("import('a') as @'a b';", "@'a b'", Kind::Syntax; "quoted")]
#[test_case("import('a') as [@x,@y];", "[", Kind::Syntax; "pattern")]
#[test_case("import('a') as @__index;", "@__index", Kind::Syntax; "reserved")]
#[test_case("import('a') as @中; import('a') as @中;", "@中", Kind::Duplicate; "duplicate")]
#[test_case("import(@p) as @x;", "@p", Kind::Syntax; "dynamic")]
#[test_case("import('a' + 'b') as @x;", "+", Kind::Syntax; "computed")]
fn malformed_declarations(text: &str, token: &str, kind: Kind) {
    let start = text.rfind(token).unwrap();
    assert_eq!(
        Source::new(text).imports().unwrap_err(),
        Error {
            kind,
            span: start..start + token.len()
        }
    );
}

fn graph(entry: &str, files: &[(&str, &str)], limits: Limits) -> Result<Graph, Failure> {
    Graph::load(
        "main",
        entry,
        limits,
        |_, path| Ok(path.trim_start_matches("./").to_owned()),
        |id| {
            files
                .iter()
                .find(|(name, _)| *name == id)
                .map(|(_, s)| s.to_string())
                .ok_or_else(|| "missing".into())
        },
    )
}
const MAIN: &str = "import('a') as @a; import('b') as @b; [@a(4),@b(4)]";
const A: &str = "import('c') as @c; x => @c(3,@x)";
const B: &str = "import('./c') as @c; x => @c(6,@x)";

#[test]
fn diamond_initializes_once_and_calls_twice() {
    let mut reads = vec![];
    let g = Graph::load(
        "main",
        MAIN,
        Limits::default(),
        |_, p| Ok(p.trim_start_matches("./").into()),
        |id| {
            reads.push(id.to_owned());
            Ok(match id {
                "a" => A,
                "b" => B,
                "c" => "observe(0); (r,x)=>observe(@r*@x)",
                _ => panic!(),
            }
            .into())
        },
    )
    .unwrap();
    assert_eq!(reads, ["a", "c", "b"]);
    assert_eq!(g.parent("c").unwrap().0, "a");
    assert_eq!(g.edges().count(), 4);
    assert_eq!(g.order().collect::<Vec<_>>(), ["c", "a", "b", "main"]);
    let plan = g
        .check(|n| (n == "observe").then_some(1..=1), |_| None)
        .unwrap();
    let (entry, _) = g.entry_program(|_| None, |_| None).unwrap();
    let p = entry.bind(&g.aliases()).unwrap();
    for p in [&p, &p.optimized()] {
        let mut events = vec![];
        let mut host = |_: &str, v: &[Value]| {
            events.push(v[0].clone());
            Ok(v[0].clone())
        };
        let mut work = WorkBudget::profiled();
        let values = plan.initialize(&mut host, &mut work).unwrap();
        let after_init = work.remaining();
        assert!(after_init < WorkBudget::default().remaining());
        assert_eq!(
            p.eval_detailed_in(&values, &mut host, &mut work).unwrap(),
            Some(Value::List([Int(12), Int(24)].into()))
        );
        assert!(work.remaining() < after_init);
        assert!(
            work.sites()
                .any(|s| s.source_id.as_deref() == Some("c") && s.visits == 2)
        );
        assert_eq!(events, [Int(0), Int(12), Int(24)]);
    }
}

#[test_case(MAIN,"a"; "first A")]
#[test_case("import('b') as @b; import('a') as @a; 1","b"; "first B")]
fn first_path_survives_cache_hits(entry: &str, first: &str) {
    let g = graph(
        entry,
        &[("a", A), ("b", B), ("c", "'中';int('bad')")],
        Limits::default(),
    )
    .unwrap();
    let err = g
        .check(|_| None, |_| None)
        .unwrap()
        .initialize(&mut |_, _| panic!(), &mut WorkBudget::default())
        .unwrap_err();
    assert_eq!(err.chain, ["main", first, "c"]);
    assert_eq!(
        err.error,
        Error {
            kind: Kind::Type,
            span: 6..9
        }
    );
}

#[test]
fn cycle_reports_closing_edge() {
    let err = graph(
        MAIN,
        &[("a", A), ("c", "import('a') as @a;0")],
        Limits::default(),
    )
    .unwrap_err();
    assert_eq!(err.chain, ["main", "a", "c", "a"]);
    assert_eq!(err.error.span, 7..10);
}

#[test_case("if(false,import('x'),0)";"branch")]
#[test_case("1; import('x') as @x; @x";"late")]
#[test_case("'a' | import()";"pipe")]
fn reject_body_import(text: &str) {
    let g = graph(text, &[], Limits::default()).unwrap();
    let start = text.find("import").unwrap();
    assert_eq!(
        g.entry_program(|_| None, |_| None).unwrap_err().error,
        Error {
            kind: Kind::Syntax,
            span: start..start + 6
        }
    );
}

#[test]
fn ordinary_registry_is_unchanged() {
    let text = "import('a') as @a; @a";
    let registry = |n: &str| (n == "import").then_some(1..=1);
    assert_eq!(helixexpr::parse(text).unwrap_err().kind, Kind::UnknownName);
    let ordinary = helixexpr::parse_with_registry(text, registry)
        .unwrap()
        .bind(&[])
        .unwrap();
    assert_eq!(
        ordinary
            .eval_with(&[], &mut |_, a| Ok(a[0].clone()))
            .unwrap(),
        Some(Value::Text("a".into()))
    );
    let g = graph("1", &[], Limits::default()).unwrap();
    assert_eq!(
        g.check(registry, |_| None).unwrap_err().error.kind,
        Kind::Duplicate
    );
}

#[test]
fn limits_include_reused_subtrees_and_count_each_cached_result() {
    let f = "import('c') as @c; @c";
    let files = [("a", f), ("b", f), ("c", "[1,2]")];
    let exact = Limits {
        files: 4,
        edges: 4,
        bytes: MAIN.len() + 2 * f.len() + 5,
        depth: 2,
        retained: 9,
    };
    let init = |limits| {
        graph(MAIN, &files, limits)?
            .check(|_| None, |_| None)?
            .initialize(&mut |_, _| panic!(), &mut WorkBudget::default())
    };
    assert_eq!(init(exact).unwrap().len(), 2);
    for limits in [
        Limits { files: 3, ..exact },
        Limits { edges: 3, ..exact },
        Limits {
            bytes: exact.bytes - 1,
            ..exact
        },
        Limits { depth: 1, ..exact },
        Limits {
            retained: 8,
            ..exact
        },
    ] {
        let err = init(limits).unwrap_err();
        assert_eq!(err.error.kind, Kind::Limit);
        if limits.retained == 8 {
            assert_eq!(err.source, "b");
            assert_eq!(&f[err.error.span], "@c");
        }
    }
    let files = [("a", f), ("b", "import('a') as @a; @a"), ("c", "1")];
    let depth = |depth| {
        graph(
            MAIN,
            &files,
            Limits {
                depth,
                ..Limits::default()
            },
        )
    };
    assert!(depth(3).is_ok());
    let err = depth(2).unwrap_err();
    assert_eq!(err.source, "b");
    assert_eq!(err.error.span, 7..10);
}

#[test]
fn discovery_precedes_body_checks_and_initialization() {
    let err = graph(MAIN, &[("a", "(")], Limits::default()).unwrap_err();
    assert_eq!(err.error.kind, Kind::Io);
    let g = graph(MAIN, &[("a", "("), ("b", "0")], Limits::default()).unwrap();
    assert_eq!(g.check(|_| None, |_| None).unwrap_err().source, "a");
    let g = graph(
        MAIN,
        &[("a", "tap(1)"), ("b", "int('bad')")],
        Limits::default(),
    )
    .unwrap();
    let plan = g
        .check(|n| (n == "tap").then_some(1..=1), |_| None)
        .unwrap();
    let mut events = vec![];
    let err = plan
        .initialize(
            &mut |_, a| {
                events.push(a[0].clone());
                Ok(a[0].clone())
            },
            &mut WorkBudget::default(),
        )
        .unwrap_err();
    assert_eq!(events, [Int(1)]);
    assert_eq!(err.error.kind, Kind::Type);
}

#[test_case("1;",Kind::Syntax,2..2;"no return")]
#[test_case("//空",Kind::Syntax,5..5;"empty")]
#[test_case("x => @x * @r",Kind::UnknownName,10..12;"private input")]
fn library_scope(body: &str, kind: Kind, span: std::ops::Range<usize>) {
    let g = graph(
        "import('a') as @a; 3 as @r; @a",
        &[("a", body)],
        Limits::default(),
    )
    .unwrap();
    assert_eq!(
        g.check(|_| None, |_| None).unwrap_err().error,
        Error { kind, span }
    );
}

#[test]
fn aliases_are_lexical_and_null_is_a_result() {
    let text = "import('a') as @_; import('a') as @v; (x=>@v) as @f; 3 as @v; [@_,@f(1),@v,@\"v\"]";
    let g = graph(
        text,
        &[("a", "null")],
        Limits {
            retained: 1,
            ..Limits::default()
        },
    )
    .unwrap();
    let (expr, _) = g.entry_program(|_| None, |_| None).unwrap();
    let p = expr.bind_scoped(None, &[], &g.aliases()).unwrap();
    let values = g
        .check(|_| None, |_| None)
        .unwrap()
        .initialize(&mut |_, _| panic!(), &mut WorkBudget::default())
        .unwrap();
    assert_eq!(
        p.eval(&values).unwrap(),
        Some(Value::List(
            [Value::Null, Value::Null, Int(3), Int(3)].into()
        ))
    );
}

#[test]
fn forwarded_closure_keeps_definition_and_caller() {
    let entry = "import('a') as @a; @a('bad')";
    let g = graph(
        entry,
        &[("a", "import('c') as @c; @c"), ("c", "数=>int(@数)")],
        Limits::default(),
    )
    .unwrap();
    let mut work = WorkBudget::default();
    let values = g
        .check(|_| None, |_| None)
        .unwrap()
        .initialize(&mut |_, _| panic!(), &mut work)
        .unwrap();
    let (expr, _) = g.entry_program(|_| None, |_| None).unwrap();
    let err = expr
        .bind(&g.aliases())
        .unwrap()
        .eval_detailed_in(&values, &mut |_, _| panic!(), &mut work)
        .unwrap_err();
    assert_eq!(err.source_id.as_deref(), Some("c"));
    assert_eq!(
        err.error,
        Error {
            kind: Kind::Type,
            span: 5..8
        }
    );
    assert_eq!(err.frames.len(), 1);
    assert_eq!(err.frames[0].source_id.as_deref(), Some("main"));
    assert_eq!(&entry[err.frames[0].span.clone()], "@a");
}

#[test]
fn virtual_drawing_entry_shares_work_and_keeps_utf8_ranges() {
    let text = "import('units') as @a; @a as @宽; draw circle([0,0],1); str:len(fmt('%(:600000)',0))";
    let g = graph(
        text,
        &[("units", "str:len(fmt('%(:600000)',0))")],
        Limits::default(),
    )
    .unwrap();
    let ranges = [
        g.entry().body.start..text.find("draw").unwrap(),
        text.find("str:len").unwrap()..text.len(),
    ];
    let entry = Source::new(text)
        .sequence_with(&ranges, |_| None)
        .unwrap()
        .with_source_id("drawing")
        .bind_scoped(None, &[], &g.aliases())
        .unwrap();
    let mut work = WorkBudget::default();
    let inputs = g
        .check(|_| None, |_| None)
        .unwrap()
        .initialize(&mut |_, _| panic!(), &mut work)
        .unwrap();
    let mut parts = vec![];
    let err = entry
        .eval_segments_in(&inputs, &mut |_, _| panic!(), &mut work, |v| parts.push(v))
        .unwrap_err();
    assert_eq!(parts.len(), 1);
    assert_eq!(parts[0].bindings.get("宽"), Some(&Int(600000)));
    assert_eq!(err.source_id.as_deref(), Some("drawing"));
    assert_eq!(err.error.kind, Kind::Limit);
    assert_eq!(err.limit_reason, Some(helixexpr::LimitReason::Work));
    assert_eq!(&text[err.error.span], "fmt");
}

#[test]
fn host_shapes_are_values_but_library_statements_are_rejected() {
    let g = graph(
        "import('a') as @shape; draw @shape(3);",
        &[("a", "r=>circle(@r)")],
        Limits::default(),
    )
    .unwrap();
    let plan = g
        .check(|name| (name == "circle").then_some(1..=1), |_| None)
        .unwrap();
    let values = plan
        .initialize(&mut |_, _| panic!(), &mut WorkBudget::default())
        .unwrap();
    let mut calls = 0;
    let v = helixexpr::parse("@shape(3)")
        .unwrap()
        .bind(&g.aliases())
        .unwrap()
        .eval_with(&values, &mut |name, args| {
            calls += 1;
            assert_eq!(name, "circle");
            Ok(args[0].clone())
        })
        .unwrap();
    assert_eq!(v, Some(Int(3)));
    assert_eq!(calls, 1);
    let g = graph(
        "import('a') as @shape; 0",
        &[("a", "each [] as @row { draw @row; }")],
        Limits::default(),
    )
    .unwrap();
    let err = g.check(|_| None, |_| None).unwrap_err();
    assert_eq!(
        err.error,
        Error {
            kind: Kind::Syntax,
            span: 0..4
        }
    );
}

#[test]
fn session_keeps_imports_out_of_columns_and_updates() {
    let g = graph(
        "import('lib') as @f; [@0,@1,@\"__index\",@f(@__index)]",
        &[("lib", "x=>@x+1")],
        Limits::default(),
    )
    .unwrap();
    let (expr, _) = g.entry_program(|_| None, |_| None).unwrap();
    let plan = g.check(|_| None, |_| None).unwrap();
    let mut s = plan
        .session(
            &expr,
            &["__index"],
            1,
            &mut |_, _| panic!(),
            &mut WorkBudget::default(),
        )
        .unwrap();
    assert!(s.get("f").is_none());
    let err = s.rebind(&["f"]).unwrap_err();
    assert_eq!(
        err,
        Error {
            kind: Kind::Duplicate,
            span: 17..19
        }
    );
    s.reset();
    assert_eq!(
        s.eval("7", &[Int(7)], 1, "file").unwrap(),
        Some(Value::List(
            [Value::Text("7".into()), Int(7), Int(7), Int(2)].into()
        ))
    );
    s.rebind(&["x", "__index"]).unwrap();
    assert_eq!(
        s.eval("8\t9", &[Int(8), Int(9)], 2, "file").unwrap(),
        Some(Value::List(
            [Value::Text("8\t9".into()), Int(8), Int(9), Int(3)].into()
        ))
    );
}

#[test_case("(import => @import)(3)", 3; "parameter")]
#[test_case("1 as @import; @import", 1; "local")]
fn import_is_still_a_binding_name(text: &str, expected: i64) {
    let g = graph(text, &[], Limits::default()).unwrap();
    let (entry, _) = g.entry_program(|_| None, |_| None).unwrap();
    let ordinary =
        helixexpr::parse_with_registry(text, |n| (n == "import").then_some(1..=1))
            .unwrap();
    for expr in [helixexpr::parse(text).unwrap(), ordinary, entry] {
        assert_eq!(
            expr.bind(&[]).unwrap().eval(&[]).unwrap(),
            Some(Int(expected))
        );
    }
}

#[test_case("if(false, import('missing'), 1)", 10..16, Int(1), 0; "short circuit")]
#[test_case("'a' | import()", 6..12, Value::Text("a".into()), 1; "pipeline")]
fn ordinary_import_calls(
    text: &str,
    span: std::ops::Range<usize>,
    expected: Value,
    calls: usize,
) {
    assert_eq!(
        helixexpr::parse(text).unwrap_err(),
        Error {
            kind: Kind::UnknownName,
            span
        }
    );
    let expr =
        helixexpr::parse_with_registry(text, |n| (n == "import").then_some(1..=1))
            .unwrap();
    let p = expr.bind(&[]).unwrap();
    for program in [&p, &p.optimized()] {
        let mut count = 0;
        let result = program
            .eval_with(&[], &mut |_, args| {
                count += 1;
                Ok(args[0].clone())
            })
            .unwrap();
        assert_eq!(result.as_ref(), Some(&expected));
        assert_eq!(count, calls);
    }
}

#[test]
fn source_identity_distinguishes_same_named_external_functions() {
    use std::sync::Arc;
    let g = graph(
        "import('lib') as @f; @f(0)",
        &[("lib", "x => int('bad')")],
        Limits::default(),
    )
    .unwrap();
    let entry = g
        .entry_program(|_| None, |_| None)
        .unwrap()
        .0
        .bind(&g.aliases())
        .unwrap();
    let evaluate = || {
        g.check(|_| None, |_| None)
            .unwrap()
            .initialize(&mut |_, _| unreachable!(), &mut WorkBudget::default())
            .unwrap()
    };
    let err = entry.eval_detailed(&evaluate()).unwrap_err();
    let again = entry.eval_detailed(&evaluate()).unwrap_err();
    let origin = g.source_id("lib").unwrap();
    assert!(g.source_id("missing").is_none());
    assert!(Arc::ptr_eq(origin, err.source_id.as_ref().unwrap()));
    assert!(Arc::ptr_eq(
        g.source_id("main").unwrap(),
        err.frames[0].source_id.as_ref().unwrap()
    ));
    assert!(Arc::ptr_eq(origin, again.source_id.as_ref().unwrap()));
    let external = helixexpr::parse("x => int('xyz')")
        .unwrap()
        .with_source_id("lib")
        .bind(&[])
        .unwrap()
        .eval(&[])
        .unwrap()
        .unwrap();
    let foreign = entry.eval_detailed(&[external]).unwrap_err();
    assert_eq!(err, foreign);
    assert!(!Arc::ptr_eq(origin, foreign.source_id.as_ref().unwrap()));
}

#[test_case(false, 0; "unlabelled")]
#[test_case(true, 0; "same name")]
#[test_case(true, 2; "skip external frames")]
#[test_case(true, 17; "truncated before library")]
fn external_initializer_error(named: bool, depth: usize) {
    let lib = "getfn()(1)";
    let g = graph(
        "import('lib') as @x; @x",
        &[("lib", lib)],
        Limits::default(),
    )
    .unwrap();
    let plan = g
        .check(|n| (n == "getfn").then_some(0..=0), |_| None)
        .unwrap();
    let mut text = "x =>                  int('bad')".to_owned();
    for _ in 0..depth {
        text = format!("x => ({text})(0)");
    }
    let expr = helixexpr::parse(&text).unwrap();
    let expr = if named {
        expr.with_source_id("lib")
    } else {
        expr
    };
    let f = expr.bind(&[]).unwrap().eval(&[]).unwrap().unwrap();
    let failure = plan
        .initialize(&mut |_, _| Ok(f.clone()), &mut WorkBudget::default())
        .unwrap_err();
    assert_eq!(failure.source, "lib");
    assert_eq!(failure.chain, ["main", "lib"]);
    assert_eq!(failure.error.kind, Kind::Type);
    assert_eq!(
        failure.error.span,
        if depth >= 16 {
            lib.len()..lib.len()
        } else {
            7..8
        }
    );
    let rendered = failure.to_string();
    assert!(!rendered.contains("called from"), "{rendered}");
    let detail = failure.detail.unwrap();
    assert_eq!(detail.frames.len(), (depth + 1).min(16));
    assert_eq!(detail.source_id.as_deref(), named.then_some("lib"));
    assert_eq!(&text[detail.error.span], "int");
    assert_eq!(detail.truncated, depth >= 16);
}

#[test]
fn source_identity_is_scoped_to_one_load() {
    use std::sync::Arc;
    let load = || {
        graph(
            "import('lib') as @x; int('bad')",
            &[("lib", "1")],
            Limits::default(),
        )
        .unwrap()
    };
    let g = load();
    let other = load();
    for name in ["main", "lib"] {
        assert!(!Arc::ptr_eq(
            g.source_id(name).unwrap(),
            other.source_id(name).unwrap()
        ));
    }
    for _ in 0..2 {
        let (entry, _) = g.entry_program(|_| None, |_| None).unwrap();
        let err = entry.bind(&[]).unwrap().eval_detailed(&[]).unwrap_err();
        assert!(Arc::ptr_eq(
            g.source_id("main").unwrap(),
            err.source_id.as_ref().unwrap()
        ));
    }
}

#[test]
fn initializer_preserves_verified_dependency_location() {
    let g = graph(
        "import('a') as @a; @a",
        &[("a", "import('c') as @c; @c(1)"), ("c", "数 => int('bad')")],
        Limits::default(),
    )
    .unwrap();
    let failure = g
        .check(|_| None, |_| None)
        .unwrap()
        .initialize(&mut |_, _| panic!(), &mut WorkBudget::default())
        .unwrap_err();
    assert_eq!(failure.source, "c");
    assert_eq!(failure.chain, ["main", "a"]);
    assert_eq!(
        failure.error,
        Error {
            kind: Kind::Type,
            span: 7..10
        }
    );
    let rendered = failure.to_string();
    assert_eq!(
        rendered.lines().skip(1).collect::<Vec<_>>(),
        ["  called from a at bytes 19..21"]
    );
    assert_eq!(failure.detail.unwrap().error, failure.error);
}

#[test]
fn display_keeps_outer_library_caller_after_external_fallback() {
    let g = graph(
        "import('a') as @x; @x",
        &[
            ("a", "import('lib') as @f; @f(0)"),
            ("lib", "x => getfn()(@x) + 12345"),
        ],
        Limits::default(),
    )
    .unwrap();
    // The foreign frame fits inside the library text, but its identity differs.
    let foreign = helixexpr::parse("x=>(y=>int('bad'))(1)")
        .unwrap()
        .with_source_id("lib")
        .bind(&[])
        .unwrap()
        .eval(&[])
        .unwrap()
        .unwrap();
    let failure = g
        .check(|n| (n == "getfn").then_some(0..=0), |_| None)
        .unwrap()
        .initialize(&mut |_, _| Ok(foreign.clone()), &mut WorkBudget::default())
        .unwrap_err();
    assert_eq!(failure.source, "lib");
    assert_eq!(failure.error.span, 12..13);
    let rendered = failure.to_string();
    assert_eq!(
        rendered.lines().skip(1).collect::<Vec<_>>(),
        ["  called from a at bytes 21..23"]
    );
    assert_eq!(failure.detail.unwrap().frames.len(), 3);
}

#[test]
fn work_sites_separate_same_named_external_closures_in_either_order() {
    use std::sync::Arc;
    let g = graph(
        "import('lib') as @f; @f(2)",
        &[("lib", "x=>len([@x])")],
        Limits::default(),
    )
    .unwrap();
    let entry = g
        .entry_program(|_| None, |_| None)
        .unwrap()
        .0
        .bind(&g.aliases())
        .unwrap();
    let library = g.source_id("lib").unwrap();
    let foreign: Arc<str> = "lib".into();
    let external = [helixexpr::parse("x=>abs(-@x)")
        .unwrap()
        .with_source_id(foreign.clone())
        .bind(&[])
        .unwrap()
        .eval(&[])
        .unwrap()
        .unwrap()];
    let mut host = |_: &str, _: &[Value]| unreachable!();
    let imported = g
        .check(|_| None, |_| None)
        .unwrap()
        .initialize(&mut host, &mut WorkBudget::default())
        .unwrap();
    for order in [
        [&imported[..], &external[..]],
        [&external[..], &imported[..]],
    ] {
        let mut work = WorkBudget::profiled();
        for args in order {
            entry.eval_detailed_in(args, &mut host, &mut work).unwrap();
        }
        let calls: Vec<_> = work.sites().filter(|s| s.span == (3..6)).collect();
        assert_eq!(calls.len(), 2);
        for id in [library, &foreign] {
            let site = calls
                .iter()
                .find(|s| Arc::ptr_eq(s.source_id.as_ref().unwrap(), id))
                .unwrap();
            assert_eq!(site.visits, 1);
        }
    }
}

#[test]
fn session_profile_separates_initialization_from_entry_work() {
    use std::sync::Arc;
    let g = graph(
        "import('lib') as @n; len(range(0,@n))",
        &[("lib", "len(range(0,12))")],
        Limits::default(),
    )
    .unwrap();
    let (entry, _) = g.entry_program(|_| None, |_| None).unwrap();
    let plan = g.check(|_| None, |_| None).unwrap();
    let mut work = WorkBudget::profiled();
    let mut host = |_: &str, _: &[Value]| unreachable!();
    let charges = |work: &WorkBudget, id: &str| {
        work.sites()
            .filter(|s| {
                Arc::ptr_eq(s.source_id.as_ref().unwrap(), g.source_id(id).unwrap())
            })
            .map(|s| s.exclusive)
            .sum::<usize>()
    };
    let start = work.remaining();
    let session = plan.session(&entry, &[], 0, &mut host, &mut work).unwrap();
    let init = charges(&work, "lib");
    assert!(init > 0);
    assert_eq!(init, start - work.remaining());
    assert_eq!(charges(&work, "main"), 0);
    let before = work.remaining();
    assert_eq!(
        session.eval_once_with_budget(&mut host, &mut work).unwrap(),
        Some(Int(12))
    );
    assert_eq!(charges(&work, "lib"), init);
    let main = charges(&work, "main");
    assert!(main > 0 && main <= before - work.remaining());
}

const FIELD_PATH: &str = include_str!("../../examples/library/field_path.hxe");

fn path_visits(work: &WorkBudget, name: &str) -> usize {
    work.sites()
        .filter(|s| {
            s.source_id.as_deref() == Some("field_path.hxe")
                && &FIELD_PATH[s.span.clone()] == name
        })
        .map(|s| s.visits)
        .sum()
}

fn with_example(
    entry: &str,
    files: &[(&str, &str)],
    check: impl Fn(&helixexpr::Program<'_>, &[Value]),
) {
    let g = graph(entry, files, Limits::default()).unwrap();
    let values = g
        .check(|_| None, |_| None)
        .unwrap()
        .initialize(&mut |_, _| panic!(), &mut WorkBudget::default())
        .unwrap();
    let (expr, _) = g.entry_program(|_| None, |_| None).unwrap();
    let p = expr.bind(&g.aliases()).unwrap();
    for program in [&p, &p.optimized()] {
        check(program, &values);
    }
}

#[test]
fn imported_registered_callback_keeps_its_definition_and_call_site() {
    let entry = "import('lib') as @f; map(['京',3],@f)";
    let lib = "'中文'; str:len";
    with_example(entry, &[("lib", lib)], |program, values| {
        let error = program.eval_detailed(values).unwrap_err();
        assert_eq!(error.source_id.as_deref(), Some("lib"));
        assert_eq!(error.error.kind, Kind::Type);
        assert_eq!(error.error.span, lib.find("str").unwrap()..lib.len());
        let [caller] = &error.frames[..] else {
            panic!("{error:?}");
        };
        assert_eq!(caller.source_id.as_deref(), Some("main"));
        assert_eq!(&entry[caller.span.clone()], "map");
        let callback = caller.callback.as_ref().unwrap();
        assert_eq!(callback.name, "map");
        assert_eq!(callback.index, 1);
    });
}

#[test_case("is_null(@make(null))", "true"; "null path")]
#[test_case("is_null(@make('city'))", "true"; "scalar path")]
#[test_case("is_null(@make(['absent',1]))", "true"; "validate the tail before lookup")]
#[test_case("@make([])(null)", "[null]"; "empty path keeps null root")]
#[test_case("@make([])([])", "[[]]"; "empty path keeps empty root")]
#[test_case("@make([''])([['',false]])", "[false]"; "empty key")]
#[test_case("@make(['城市'])([['城市',null],['城市',1]])", "[null]"; "first duplicate wins")]
#[test_case("@make(['a','b','c'])([['a',[['b',[['c',[]]]]]]])", "[[]]"; "three levels")]
#[test_case("['a'] as @path; @make(@path) as @read; ['b'] as @path; @read([['a',0],['b',2]])", "[0]"; "capture before rebinding")]
#[test_case("@make(['a','b']) as @get; flat_map([[],[['a',null]],[['a',[]]],[['a',[['b',null]]]],[['a',[['b',[1,2]]]]]],@get)", "[null,[1,2]]"; "drop only misses")]
fn field_path_example(body: &str, expected: &str) {
    let entry = format!("import('field_path.hxe') as @make; str({{ {body} }})");
    with_example(
        &entry,
        &[("field_path.hxe", FIELD_PATH)],
        |program, values| {
            assert_eq!(program.eval(values), Ok(Some(Value::Text(expected.into()))));
        },
    );
}

#[test_case("[['a','bad']]"; "non record")]
#[test_case("[['a',[['b',1],[]]]]"; "malformed entry after match")]
fn field_path_errors_point_into_the_library(row: &str) {
    let entry = format!(
        "import('field_path.hxe') as @make; @make(['a','b']) as @get; @get({row})"
    );
    with_example(
        &entry,
        &[("field_path.hxe", FIELD_PATH)],
        |program, values| {
            let err = program.eval_detailed(values).unwrap_err();
            assert_eq!(err.source_id.as_deref(), Some("field_path.hxe"));
            assert_eq!(err.error.kind, Kind::Type);
            assert_eq!(&FIELD_PATH[err.error.span], "assoc");
            let caller = err.frames.last().unwrap();
            assert_eq!(caller.source_id.as_deref(), Some("main"));
            assert_eq!(&entry[caller.span.clone()], "@get");
        },
    );
}

#[test]
fn field_path_validates_once_and_stops_at_each_rows_first_miss() {
    let entry = "import('field_path.hxe') as @make; \
        map([[],[['a',[]]],[['a',[['b',[['c',0]]]]]]],@make(['a','b','c']))";
    with_example(
        entry,
        &[("field_path.hxe", FIELD_PATH)],
        |program, values| {
            let mut work = WorkBudget::profiled();
            let result = program
                .eval_detailed_in(values, &mut |_, _| unreachable!(), &mut work)
                .unwrap();
            let empty = Value::List([].into());
            assert_eq!(
                result,
                Some(Value::List(
                    [empty.clone(), empty, Value::List([Int(0)].into())].into()
                ))
            );
            assert_eq!(path_visits(&work, "is_string"), 3);
            assert_eq!(path_visits(&work, "assoc"), 1 + 2 + 3);
        },
    );
}

const PAIRS: (&str, &str) = (
    "paired.hxe",
    include_str!("../../examples/library/paired.hxe"),
);

#[test_case("@pair([],[],(x,y)=>1)", "[]"; "empty columns")]
#[test_case("is_null(@pair([1,2],[3],(x,y)=>int('bad')))", "true"; "unequal columns skip the callback")]
#[test_case("is_null(@pair([],[1],(x,y)=>0))", "true"; "longer right column")]
#[test_case("@pair([1,null,3],[null,2,5],(x,y)=>@y-@x)", "[[],[],[2]]"; "different gaps")]
#[test_case("@pair([null,0],[1,2],(x,y)=>null)", "[[],[null]]"; "null result is present")]
#[test_case("flatten(@pair([false,'',[]],[0,0,0],(x,y)=>@x))", "[false,\"\",[]]"; "false values and empty list")]
#[test_case("2 as @scale; @pair([1,2],[3,4],(x,y)=>[@x,@scale*@y]) | flatten()", "[[1,6],[2,8]]"; "preserve coordinates")]
fn paired_example(body: &str, expected: &str) {
    let entry = format!("import('paired.hxe') as @pair; str({{ {body} }})");
    with_example(&entry, &[PAIRS], |program, values| {
        assert_eq!(program.eval(values), Ok(Some(Value::Text(expected.into()))));
    });
}

#[test_case("null,[]"; "null column")]
#[test_case("[],'bad'"; "text column")]
fn paired_validates_columns(columns: &str) {
    let entry = format!("import('paired.hxe') as @pair; @pair({columns},(x,y)=>@x)");
    with_example(&entry, &[PAIRS], |program, values| {
        let err = program.eval_detailed(values).unwrap_err();
        assert_eq!(err.source_id.as_deref(), Some(PAIRS.0));
        assert_eq!(err.error.kind, Kind::Type);
        assert_eq!(&PAIRS.1[err.error.span], "count");
    });
}

#[test]
fn paired_callback_failure_points_back_to_the_entry() {
    let entry =
        "import('paired.hxe') as @pair; '中'; @pair([null,1],[2,'bad'],(x,y)=>int(@y))";
    with_example(entry, &[PAIRS], |program, values| {
        let err = program.eval_detailed(values).unwrap_err();
        assert_eq!(err.source_id.as_deref(), Some("main"));
        assert_eq!(err.error.kind, Kind::Type);
        let start = entry.find("int").unwrap();
        assert_eq!(err.error.span, start..start + 3);
        let caller = &err.frames[0];
        assert_eq!(caller.source_id.as_deref(), Some(PAIRS.0));
        assert_eq!(&PAIRS.1[caller.span.clone()], "@f");
    });
}

const UPDATE_IMPORTS: &str =
    "import('field_path.hxe') as @reader; import('paired.hxe') as @pair;
    @reader(['point']) as @get;";
const UPDATE_ROWS: &str = "zip(@old,@updates) | map([a,b]=>{
    @get(@b) as @hit; if(is_empty(@hit),@get(@a),@hit) })";
const UPDATE_COLUMNS: &str = "@pair(map(@old,@get),map(@updates,@get),
    (a,b)=>if(is_empty(@b),@a,@b)) | flatten()";

// Each input is a field value in source form, or an absent key.
const FIELD_STATES: [Option<&str>; 8] = [
    None,
    Some("null"),
    Some("[]"),
    Some("[1,2]"),
    Some("0"),
    Some("false"),
    Some("''"),
    Some("'上海'"),
];

fn record(value: Option<&str>) -> String {
    value.map_or_else(|| "[]".to_owned(), |v| format!("[['point',{v}]]"))
}

#[test]
fn field_updates_preserve_presence_across_both_libraries() {
    let mut old = Vec::new();
    let mut updates = Vec::new();
    let mut expected = Vec::new();
    for before in FIELD_STATES {
        for update in FIELD_STATES {
            old.push(record(before));
            updates.push(record(update));
            expected.push(format!("[{}]", update.or(before).unwrap_or("")));
        }
    }
    let entry = format!(
        "{UPDATE_IMPORTS} [{}] as @old; [{}] as @updates; [{}] as @expected;
        ({UPDATE_COLUMNS}) == @expected and ({UPDATE_ROWS}) == @expected",
        old.join(","),
        updates.join(","),
        expected.join(",")
    );
    with_example(
        &entry,
        &[("field_path.hxe", FIELD_PATH), PAIRS],
        |program, values| {
            assert_eq!(program.eval(values), Ok(Some(Value::Bool(true))));
        },
    );
}

#[test_case("[]", false; "missing update requires the malformed original")]
#[test_case("[['point',null]]", true; "explicit clear skips the malformed original")]
fn field_update_reads_the_original_only_when_needed(update: &str, replaces: bool) {
    let prefix = format!("{UPDATE_IMPORTS} ['坏'] as @old; [{update}] as @updates;");
    for (lazy, body) in [(true, UPDATE_ROWS), (false, UPDATE_COLUMNS)] {
        let entry = format!("{prefix} {body}");
        with_example(
            &entry,
            &[("field_path.hxe", FIELD_PATH), PAIRS],
            |program, values| {
                let result = program.eval_detailed(values);
                if lazy && replaces {
                    assert_eq!(
                        result.unwrap(),
                        Some(Value::List([Value::List([Value::Null].into())].into()))
                    );
                } else {
                    let err = result.unwrap_err();
                    assert_eq!(err.source_id.as_deref(), Some("field_path.hxe"));
                    assert_eq!(err.error.kind, Kind::Type);
                    assert_eq!(&FIELD_PATH[err.error.span], "assoc");
                    let caller = err.frames.last().unwrap();
                    assert_eq!(caller.source_id.as_deref(), Some("main"));
                    let start = entry.find("map").unwrap();
                    assert_eq!(caller.span, start..start + 3);
                }
            },
        );
    }
}

const HISTORY: &str = "import('field_path.hxe') as @reader; @reader(['point']) as @get;";
const LATEST: &str =
    "range(0,count(@rows)) | flat_map(i=>@get(item(@rows,-1-@i))) | take_until(x=>true)";

#[test_case("[]", "[]", 0; "empty history")]
#[test_case("[[],[],[]]", "[]", 3; "no updates")]
#[test_case("['坏',[['point',null]],[]]", "[null]", 2; "clear masks invalid old row")]
#[test_case("[[['point',null]],[['point',[]]]]", "[[]]", 1; "empty coordinate replaces clear")]
#[test_case("[[['point',[1,2]]],[],[]]", "[[1,2]]", 3; "skip missing keys")]
fn latest_field_stops_after_first_present_value(
    rows: &str,
    expected: &str,
    reads: usize,
) {
    for lookup in [
        LATEST,
        "reverse(@rows) | flat_map(@get) | take_until(x=>true)",
    ] {
        let entry = format!("{HISTORY} {rows} as @rows; {lookup} | str()");
        with_example(
            &entry,
            &[("field_path.hxe", FIELD_PATH)],
            |program, values| {
                let mut work = WorkBudget::profiled();
                let result = program
                    .eval_detailed_in(values, &mut |_, _| unreachable!(), &mut work)
                    .unwrap();
                assert_eq!(result, Some(Value::Text(expected.into())));
                let visits = path_visits(&work, "assoc");
                assert_eq!(visits, reads);
            },
        );
    }
}

#[test_case("reverse(@rows) | flat_map(@get) | take(1)"; "take reads all records")]
#[test_case("reverse(@rows) | flat_map(@get) as @all; @all | take_until(x=>true)"; "binding completes the lookup")]
#[test_case("reduce(@rows,[],(old,row)=>{ @get(@row) as @hit; if(is_empty(@hit),@old,@hit) })"; "forward fold validates the old record")]
fn full_history_reports_invalid_overwritten_record(body: &str) {
    let entry = format!("{HISTORY} ['坏',[['point',null]],[]] as @rows; {body}");
    with_example(
        &entry,
        &[("field_path.hxe", FIELD_PATH)],
        |program, values| {
            let err = program.eval_detailed(values).unwrap_err();
            assert_eq!(err.source_id.as_deref(), Some("field_path.hxe"));
            assert_eq!(err.error.kind, Kind::Type);
            let start = FIELD_PATH.find("assoc").unwrap();
            assert_eq!(err.error.span, start..start + 5);
        },
    );
}

#[test]
fn batching_field_updates_preserves_the_last_present_value() {
    for a in FIELD_STATES {
        let mut rows = Vec::new();
        let mut expected = Vec::new();
        for b in FIELD_STATES {
            for c in FIELD_STATES {
                rows.push(format!("[{},{},{}]", record(a), record(b), record(c)));
                expected.push(format!("[{}]", c.or(b).or(a).unwrap_or("")));
            }
        }
        let entry=format!("{HISTORY}
            ((old,hit)=>if(is_empty(@hit),@old,@hit)) as @merge;
            [{}] as @histories; [{}] as @expected;
            map(@histories,rows=>reduce(map(@rows,@get),[],@merge)) as @forward;
            map(@histories,rows=>{LATEST}) as @backward;
            map(@histories,[a,b,c]=>@merge(@get(@a),@merge(@get(@b),@get(@c)))) as @batched;
            [@forward == @expected,@backward == @expected,@batched == @expected]",
            rows.join(","),expected.join(","));
        with_example(
            &entry,
            &[("field_path.hxe", FIELD_PATH)],
            |program, values| {
                assert_eq!(
                    program.eval(values),
                    Ok(Some(Value::List(vec![Value::Bool(true); 3].into()))),
                    "initial field: {a:?}"
                );
            },
        );
    }
}

const FIELD_HISTORY: &str = include_str!("../../examples/library/field_history.hxe");
const HISTORY_LIBRARIES: &[(&str, &str)] = &[
    ("field_path.hxe", FIELD_PATH),
    ("field_history.hxe", FIELD_HISTORY),
];

#[test_case("is_null(@history([0]))", "true"; "bad path rejects the whole interface")]
#[test_case("@a:values(@rows)", "[null,[],[3,4]]"; "preserve every present value")]
#[test_case("@a:latest(@rows)", "[[3,4]]"; "latest value stays wrapped")]
#[test_case("@a:latest([])", "[]"; "empty history")]
#[test_case("@a:latest([[],[]])", "[]"; "missing throughout")]
#[test_case("@a:through(@rows,x=>is_null(@x))", "[null]"; "first explicit clear")]
#[test_case("@a:through(@rows,x=>is_list(@x))", "[null,[]]"; "first list even when empty")]
#[test_case("@a:values as @all; @rows | @all()", "[null,[],[3,4]]"; "bound pipe target")]
#[test_case("map([@rows,[]],@a:latest)", "[[[3,4]],[]]"; "callback supplied by a library")]
#[test_case("0 as @get; [@a:latest(@rows),@b:latest(@rows),@a:latest(@rows)]", "[[[3,4]],[false],[[3,4]]]"; "separate closures with a private reader")]
#[test_case("@rows | @a:values()", "[null,[],[3,4]]"; "field pipe")]
#[test_case("@rows | @a:through(x=>is_list(@x))", "[null,[]]"; "stop at first list in field pipe")]
#[test_case("(x=>is_null(@x)) | @a:through(@rows,_)", "[null]"; "pipe the predicate")]
#[test_case("[['city',@b]] as @ops; @rows | @ops:city:latest()", "[false]"; "nested interface")]
#[test_case("is_null(null | @a:through(0))", "true"; "null skips dynamic predicate checks")]
#[test_case("[[],[]] | @a:through(x=>int('bad'))", "[]"; "missing fields do not trigger predicate")]
#[test_case("[[['a',false]], [['a',0]], [['a',null]]] | @a:through(x=>is_null(@x))", "[false,0,null]"; "false and zero are values")]
fn field_history_interface(body: &str, expected: &str) {
    let entry = format!(
        "import('field_history.hxe') as @history;
        @history(['a']) as @a; @history(['b']) as @b;
        [[['a',null]], [], [['a',[]]], [['a',[3,4]]], [['b',false]]] as @rows;
        str({{ {body} }})"
    );
    with_example(&entry, HISTORY_LIBRARIES, |program, values| {
        assert_eq!(program.eval(values), Ok(Some(Value::Text(expected.into()))));
    });
}

#[test_case("@a:through(@rows,x=>true)", Some("[null]"); "stop inside library")]
#[test_case("flat_map(@rows,@get) | take_until(x=>true)", Some("[null]"); "stop inside caller")]
#[test_case("@a:values(@rows) | take_until(x=>true)", None; "returning all values reads the bad tail")]
#[test_case("@a:through(@rows,x=>false)", None; "no early match reads the bad tail")]
#[test_case("@rows | @a:through(x=>true)", Some("[null]"); "field pipe stops inside library")]
#[test_case("@rows | @a:values() | take_until(x=>true)", None; "field pipe cannot stop after returning")]
fn field_history_stop_location(body: &str, expected: Option<&str>) {
    let entry = format!(
        "import('field_history.hxe') as @history;
        import('field_path.hxe') as @reader;
        @history(['a']) as @a; @reader(['a']) as @get;
        [[],[['a',null]],'坏'] as @rows; str({body})"
    );
    with_example(&entry, HISTORY_LIBRARIES, |program, values| {
        let mut work = WorkBudget::profiled();
        let result =
            program.eval_detailed_in(values, &mut |_, _| unreachable!(), &mut work);
        let visits = path_visits(&work, "assoc");
        match expected {
            Some(value) => {
                assert_eq!(result.unwrap(), Some(Value::Text(value.into())));
                assert_eq!(visits, 2);
            }
            None => {
                let err = result.unwrap_err();
                assert_eq!(err.source_id.as_deref(), Some("field_path.hxe"));
                assert_eq!(err.error.kind, Kind::Type);
                assert_eq!(&FIELD_PATH[err.error.span], "assoc");
                assert_eq!(visits, 3);
                assert!(err.frames.iter().any(
                    |frame| frame.source_id.as_deref() == Some("field_history.hxe")
                ));
                let caller = err.frames.last().unwrap();
                assert_eq!(caller.source_id.as_deref(), Some("main"));
                assert_eq!(&entry[caller.span.clone()], "(");
            }
        }
    });
}

#[test_case("@a:through(@rows,x=>int(@x))"; "direct")]
#[test_case("@rows | @a:through(x=>int(@x))"; "field pipe")]
#[test_case("(x=>int(@x)) | @a:through(@rows,_)"; "predicate pipe")]
fn field_history_predicate_error_crosses_both_file_boundaries(body: &str) {
    let entry = format!(
        "import('field_history.hxe') as @history;
        @history(['a']) as @a; [[['a','坏']],'bad tail'] as @rows; {body}"
    );
    with_example(&entry, HISTORY_LIBRARIES, |program, values| {
        let err = program.eval_detailed(values).unwrap_err();
        assert_eq!(err.source_id.as_deref(), Some("main"));
        assert_eq!(err.error.kind, Kind::Type);
        let at = entry.find("int(").unwrap();
        assert_eq!(err.error.span, at..at + 3);
        let [stop, caller] = &err.frames[..] else {
            panic!("{err:?}")
        };
        assert_eq!(stop.source_id.as_deref(), Some("field_history.hxe"));
        let at = FIELD_HISTORY.find("take_until").unwrap();
        assert_eq!(stop.span, at..at + 10);
        assert_eq!(caller.source_id.as_deref(), Some("main"));
        let at = entry.find(":through(").unwrap() + 8;
        assert_eq!(caller.span, at..at + 1);
    });
}

#[test_case("[]","0", Kind::Type; "non callable on empty input")]
#[test_case("[]","(x,y)=>@x", Kind::Arity; "wrong arity on empty input")]
#[test_case("['坏']","0", Kind::Type; "prepare predicate before reading bad record")]
fn history_checks_the_dynamic_predicate_before_traversal(
    rows: &str,
    predicate: &str,
    kind: Kind,
) {
    let entry = format!(
        "import('field_history.hxe') as @history;
        @history(['a']) as @a; {rows} | @a:through({predicate})"
    );
    with_example(&entry, HISTORY_LIBRARIES, |p, inputs| {
        let mut work = WorkBudget::profiled();
        let err = p
            .eval_detailed_in(inputs, &mut |_, _| unreachable!(), &mut work)
            .unwrap_err();
        let at = FIELD_HISTORY.find("take_until").unwrap();
        assert_eq!(err.source_id.as_deref(), Some("field_history.hxe"));
        assert_eq!(
            err.error,
            Error {
                kind,
                span: at..at + 10
            }
        );
        assert_eq!(path_visits(&work, "assoc"), 0);
    });
}

const SAMPLE_STATS: &str = include_str!("../../examples/library/sample_stats.hxe");
const STATS_FILES: &[(&str, &str)] = &[("sample_stats.hxe", SAMPLE_STATS)];

fn sample(n: i64, mean: Value) -> Value {
    List([Int(n), mean].into())
}

#[test_case("@xs | window(2) | map(@stats:summary)",
    List([sample(1, Float(1.)), sample(0, Null), sample(1, Float(4.)), sample(2, Float(6.))].into());
    "missing values retain positions")]
#[test_case("@xs | window(2,step=2) | map(@stats:summary)",
    List([sample(1, Float(1.)), sample(1, Float(4.))].into()); "a short tail is dropped")]
#[test_case("@xs | @stats:observed() | window(2) | map(@stats:summary)",
    List([sample(2, Float(2.5)), sample(2, Float(6.))].into()); "dropping gaps before windowing changes neighbors")]
#[test_case("@xs | window(2) | map(@stats:summary) | filter([n,avg]=>@n==2)",
    List([sample(2, Float(6.))].into()); "require two observations")]
#[test_case("null | window(2) | map(@stats:summary)", Null; "missing series")]
#[test_case("[] | window(2) | map(@stats:summary)", List([].into()); "empty series")]
#[test_case("@stats:summary([])", sample(0, Null); "empty sample")]
#[test_case("0 as @observed; @stats:summary([null,0,0])", sample(2, Float(0.)); "zeroes with shadowing")]
#[test_case("@stats:summary([9223372036854775807,9223372036854775807])",
    sample(2, Float(2.0_f64.powi(63))); "integer sum beyond i64")]
fn sample_stats_over_windows(body: &str, expected: Value) {
    let entry = format!(
        "import('sample_stats.hxe') as @stats; [1,null,null,4,8] as @xs; {body}"
    );
    with_example(&entry, STATS_FILES, |p, values| {
        assert_eq!(p.eval(values), Ok(Some(expected.clone())));
    });
}

#[test_case("['坏',1] | window(2,step=0)", Kind::Domain, "main", "window"; "bad step precedes invalid data")]
#[test_case("['坏',1] | window(2,step=1)", Kind::Type, "sample_stats.hxe", "mean"; "invalid observation")]
fn sample_stats_error_location(series: &str, kind: Kind, file: &str, token: &str) {
    let entry = format!(
        "import('sample_stats.hxe') as @stats; {series} | map(@stats:summary) | take_until(x=>true)"
    );
    with_example(&entry, STATS_FILES, |p, values| {
        let err = p.eval_detailed(values).unwrap_err();
        let source = if file == "main" { &entry } else { SAMPLE_STATS };
        let start = source.find(token).unwrap();
        assert_eq!(err.source_id.as_deref(), Some(file));
        assert_eq!(
            err.error,
            Error {
                kind,
                span: start..start + token.len()
            }
        );
        if file != "main" {
            let caller = err.frames.last().unwrap();
            let start = entry.find("map(").unwrap();
            assert_eq!(caller.source_id.as_deref(), Some("main"));
            assert_eq!(caller.span, start..start + 3);
        }
    });
}

#[test]
fn sample_stats_stop_after_the_first_window() {
    let prefix = "import('sample_stats.hxe') as @stats; range(0,2000) as @xs;";
    let suffix = "| take_until(x=>true)";
    let direct = format!("{prefix} window(@xs,1000) | map(@stats:summary) {suffix}");
    let sliced = format!(
        "{prefix} @stats:summary as @summarize;
         range(0,count(@xs)-1000+1,step=1) | map(i=>@summarize(slice(@xs,@i,end=@i+1000))) {suffix}"
    );
    with_example(&direct, STATS_FILES, |p, values| {
        let err = p.eval_detailed(values).unwrap_err();
        let start = direct.find("window").unwrap();
        assert_eq!(err.limit_reason, Some(helixexpr::LimitReason::Work));
        assert_eq!(err.source_id.as_deref(), Some("main"));
        assert_eq!(
            err.error,
            Error {
                kind: Kind::Limit,
                span: start..start + 6
            }
        );
    });
    with_example(&sliced, STATS_FILES, |p, values| {
        assert_eq!(
            p.eval(values),
            Ok(Some(List([sample(1000, Float(499.5))].into())))
        );
    });
}

#[test_case("abs(0,错=2)", Kind::UnknownName, "错"; "positional builtin")]
#[test_case("shift(错=2)", Kind::Arity, "shift"; "missing host position")]
#[test_case("shift(0,错=abs())", Kind::Arity, "abs"; "inner call in host option")]
#[test_case("shift(0,错=1,错=2)", Kind::Duplicate, "错"; "duplicate host option")]
fn static_option_errors_belong_to_the_file_containing_the_call(
    call: &str,
    kind: Kind,
    token: &str,
) {
    let body = format!("'中'; if(false,{call},42)");
    let entry = format!("import('lib') as @lib; {body}");
    let g = graph(&entry, &[("lib", &body)], Limits::default()).unwrap();
    let arity = |n: &str| (n == "shift").then_some(1..=1);
    let options: helixexpr::embed::NamedArguments =
        |n| (n == "shift").then_some(&["offset"]);
    let library = g.check(arity, options).unwrap_err();
    let main = g.entry_program(arity, options).unwrap_err();
    assert_eq!(library.chain, ["main", "lib"]);
    assert_eq!(main.chain, ["main"]);
    for (failure, id, text) in [(library, "lib", &body), (main, "main", &entry)] {
        let start = text.rfind(token).unwrap();
        assert_eq!(failure.source, id);
        assert_eq!(
            failure.error,
            Error {
                kind,
                span: start..start + token.len()
            }
        );
    }
}

#[test_case("3 | @lib:scale(倍率=4)", None; "explicit value suppresses bad default")]
#[test_case("3 | @lib:scale()", Some(("lib",Kind::Type,"int")); "default belongs to definition")]
#[test_case("3 | @lib:scale(倍率=int('错'))", Some(("main",Kind::Type,"int")); "explicit argument belongs to caller")]
#[test_case("3 | @lib:scale(倍数=int('错'))", Some(("main",Kind::UnknownName,"倍数")); "key precedes explicit argument")]
fn imported_option_diagnostics(call: &str, error: Option<(&str, Kind, &str)>) {
    let entry = format!("import('lib') as @lib; '中'; {call}");
    let lib = "[['scale',(x,倍率=int('缺'))=>@x*@倍率]]";
    let g = graph(&entry, &[("lib", lib)], Limits::default()).unwrap();
    let mut work = WorkBudget::default();
    let values = g
        .check(|_| None, |_| None)
        .unwrap()
        .initialize(&mut |_, _| panic!(), &mut work)
        .unwrap();
    let (expression, _) = g.entry_program(|_| None, |_| None).unwrap();
    let p = expression.bind(&g.aliases()).unwrap();
    for p in [&p, &p.optimized()] {
        let actual = p.eval_detailed_in(&values, &mut |_, _| panic!(), &mut work);
        let Some((source, kind, token)) = error else {
            assert_eq!(actual, Ok(Some(Int(12))));
            continue;
        };
        let e = actual.unwrap_err();
        assert_eq!(e.source_id.as_deref(), Some(source));
        let text = if source == "lib" { lib } else { &entry };
        let at = text.find(token).unwrap();
        assert_eq!(
            e.error,
            Error {
                kind,
                span: at..at + token.len()
            }
        );
        if source == "lib" {
            let [frame] = &e.frames[..] else {
                panic!("{e:?}")
            };
            assert_eq!(frame.source_id.as_deref(), Some("main"));
            assert_eq!(&entry[frame.span.clone()], "(");
        } else {
            assert!(e.frames.is_empty());
        }
    }
}

#[test]
fn imported_closure_shares_the_custom_initialization_budget() {
    let source = "len(range(0,600000)) as @n; x => len(range(0,@n)) + @x";
    let g = graph(
        "import('lib') as @f; @f(1)",
        &[("lib", source)],
        Limits::default(),
    )
    .unwrap();
    let plan = g.check(|_| None, |_| None).unwrap();
    let (entry, _) = g.entry_program(|_| None, |_| None).unwrap();
    let p = entry.bind(&g.aliases()).unwrap();
    for program in [&p, &p.optimized()] {
        for limit in [1_100_000, 1_300_000] {
            let mut work = WorkBudget::new(limit).with_profile();
            let mut host = |_: &str, _: &[Value]| unreachable!();
            let inputs = plan.initialize(&mut host, &mut work).unwrap();
            assert!(work.charged() >= 600_000);
            let result = program.eval_detailed_in(&inputs, &mut host, &mut work);
            if limit == 1_100_000 {
                let err = result.unwrap_err();
                assert_eq!(err.error.kind, Kind::Limit);
                assert_eq!(err.limit_reason, Some(helixexpr::LimitReason::Work));
                assert_eq!(err.source_id.as_deref(), Some("lib"));
                let at = source.rfind("range").unwrap();
                assert_eq!(err.error.span, at..at + 5);
                assert_eq!(err.frames[0].source_id.as_deref(), Some("main"));
            } else {
                assert_eq!(result.unwrap(), Some(Int(600001)));
                assert!(work.charged() >= 1_200_000);
            }
            assert_eq!(work.charged() + work.remaining(), limit);
        }
    }
}

#[cfg(feature = "probability")]
#[test]
fn probability_libraries_export_functions_with_options() {
    let g = graph(
        "import('normal') as @q; [@q(0.5,sd=2),@q(0.5,sd=2,mean=10),map([0.5],@q)]",
        &[("normal", "dist:normal_quantile")],
        Limits::default(),
    )
    .unwrap();
    let plan = g.check(|_| None, |_| None).unwrap();
    let (entry, _) = g.entry_program(|_| None, |_| None).unwrap();
    let p = entry.bind(&g.aliases()).unwrap();
    for p in [&p, &p.optimized()] {
        let mut host = |_: &str, _: &[Value]| unreachable!();
        let mut work = WorkBudget::default();
        let values = plan.initialize(&mut host, &mut work).unwrap();
        assert_eq!(
            p.eval_detailed_in(&values, &mut host, &mut work).unwrap(),
            Some(List(
                [Float(0.), Float(10.), List([Float(0.)].into())].into()
            ))
        );
    }
}

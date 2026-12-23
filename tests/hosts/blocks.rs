use helixexpr::{
    Error, Kind, ReferenceKind::*, Session, Value::*, parse, parse_with_functions,
};
use test_case::test_case;

#[test_case("{ x=>@x+1 }", true; "single lambda")]
#[test_case("{ (x=>@x+1) as @f }", true; "ordinary alias")]
#[test_case("{ (x=>@x+1) as @__f }", false; "slot binding")]
#[test_case("{ 0; x=>@x+1 }", false; "computed lambda")]
#[test_case("x=>{ 0; @x+1 }", true; "compound body")]
fn eval_and_capture(source: &str, known: bool) {
    let p = parse(source).unwrap().bind(&[]).unwrap();
    for p in [&p, &p.optimized()] {
        let Some(Lambda(f)) = p.eval(&[]).unwrap() else {
            panic!()
        };
        assert_eq!(f.call(vec![Int(2)]), Ok(Int(3)));
        if known {
            assert_eq!(p.capture(&[]).unwrap().call(Int(2)), Ok(Int(3)));
        } else {
            let error = p.capture(&[]).err().unwrap();
            assert_eq!((error.kind, error.span), (Kind::Type, 0..1));
        }
    }
}

#[test_case("{ item([],0); x=>@x }", Kind::Type, 0..1; "do not enter a computed result")]
#[test_case("item([],0); { x=>@x }", Kind::Bounds, 0..4; "run top-level statements first")]
#[test_case("item([],0);", Kind::Type, 0..4; "no result")]
fn capture_error_order(source: &str, kind: Kind, span: std::ops::Range<usize>) {
    let p = parse(source).unwrap().bind(&[]).unwrap();
    let start = source.find("item").unwrap();
    for p in [&p, &p.optimized()] {
        assert_eq!(
            p.eval(&[]),
            Err(Error {
                kind: Kind::Bounds,
                span: start..start + 4
            })
        );
        let error = p.capture(&[]).err().unwrap();
        assert_eq!((error.kind, &error.span), (kind, &span));
    }
}

#[test_case("{ 1 as @__x }", false; "inner name")]
#[test_case("{ [1] as [@__x] }", false; "inner list")]
#[test_case("{ 1 as @__x; };", false; "inner statement")]
#[test_case("{{ [1] as [@__x] }};", false; "nested list")]
#[test_case("{ 1 } as @__x", true; "outer name")]
#[test_case("{ [1] } as [@__x];", true; "outer list statement")]
fn only_top_level_targets_are_reported_and_saved(source: &str, saved: bool) {
    let e = parse(source).unwrap();
    let kinds: Vec<_> = e.references().into_iter().map(|r| r.kind).collect();
    assert_eq!(
        kinds,
        if saved {
            vec![SessionTarget("__x")]
        } else {
            vec![]
        }
    );
    let session = || Session::new(&e, &[], &[]).unwrap();
    for mut s in [session(), session().optimized()] {
        s.eval_fields(&[], 1, "a").unwrap();
        assert_eq!(s.get("__x"), saved.then_some(&Int(1)));
    }
}

#[test_case("{ default(@__sum,0)+@1 as @__sum; @__sum }", "@__sum", Kind::UnknownName; "no implicit initial value")]
#[test_case("if(true,0,{ 1 as @__index })", "@__index", Kind::Duplicate; "read-only index in skipped block")]
#[test_case("if(true,0,{ [1] as [@__file] })", "@__file", Kind::Duplicate; "read-only file in skipped block")]
fn session_checks_inner_bindings(source: &str, token: &str, kind: Kind) {
    let e = parse(source).unwrap();
    let start = source.find(token).unwrap();
    let error = Session::new(&e, &["v"], &[]).err().unwrap();
    assert_eq!((error.kind, error.span), (kind, start..start + token.len()));
}

#[test]
fn failed_block_cannot_commit_the_row() {
    let source = "{ default(@__sum,0) + @1 } as @__sum; [{ 999 as @__sum; int(@2); @__sum }, @__sum]";
    let e = parse(source).unwrap();
    let session = || Session::new(&e, &["v", "check"], &[]).unwrap();
    for mut s in [session(), session().optimized()] {
        assert_eq!(
            s.eval_fields(&[b"10", b"0"], 1, "a"),
            Ok(Some(List([Int(999), Int(10)].into())))
        );
        let start = source.find("int").unwrap();
        assert_eq!(
            s.eval_fields(&[b"5", b"bad"], 2, "a"),
            Err(Error {
                kind: Kind::Type,
                span: start..start + 3
            })
        );
        assert_eq!(s.get("__sum"), Some(&Int(10)));
        assert_eq!(
            s.eval_fields(&[b"20", b"0"], 3, "a"),
            Ok(Some(List([Int(999), Int(30)].into())))
        );
    }
}

#[test]
fn a_saved_closure_keeps_the_first_rows_block_local() {
    let e = parse("if(is_null(@__f), { @1 as @y; () => @y }, @__f) as @__f; @__f()")
        .unwrap();
    let session = || Session::new(&e, &["v"], &[]).unwrap();
    for mut s in [session(), session().optimized()] {
        assert_eq!(s.eval_fields(&[b"10"], 1, "a"), Ok(Some(Int(10))));
        assert_eq!(s.eval_fields(&[b"20"], 2, "a"), Ok(Some(Int(10))));
    }
}

#[test]
fn a_host_if_evaluates_both_arguments_with_separate_explicit_blocks() {
    let source = "1 as @x; if(true, { 2 as @x }, { @x+2 })";
    let p = parse_with_functions(source, &[("if", 3)])
        .unwrap()
        .bind(&[])
        .unwrap();
    for p in [&p, &p.optimized()] {
        let result = p.eval_with(&[], &mut |name, args| {
            assert_eq!(name, "if");
            assert_eq!(args, [Bool(true), Int(2), Int(3)]);
            Ok(args[2].clone())
        });
        assert_eq!(result, Ok(Some(Int(3))));
    }
}

#[test]
fn quoted_column_delimiters_do_not_close_the_block() {
    let e = parse("{ 1; @'};{' }").unwrap();
    let p = e.bind(&["};{"]).unwrap();
    for p in [&p, &p.optimized()] {
        assert_eq!(p.eval(&[Int(7)]), Ok(Some(Int(7))));
    }
}

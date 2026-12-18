#[path = "fixtures/tva_cases.rs"]
mod cases;
use helix_expr::{Kind, Value::Float, parse};

#[test]
fn tva_regressions() {
    let mut count = 0;
    cases::run(|source, expected| {
        count += 1;
        let actual = parse(source).and_then(|p| p.bind(&[])).and_then(|p| {
            let result = p.eval(&[]);
            assert_eq!(result, p.optimized().eval(&[]), "{source}");
            result
        });
        if let Err(e) = &actual {
            let token = &source[e.span.clone()];
            match e.kind {
                Kind::Syntax => assert_eq!(token, ")", "{source}"),
                Kind::Arity if source == "concat()" => assert_eq!(token, "concat"),
                _ => assert!(!token.is_empty(), "{source}"),
            }
        }
        let result = actual.map_err(|e| e.kind);
        if let (Ok(Float(a)), Ok(Float(b))) = (&result, &expected) {
            assert!((a - b).abs() < 1e-10, "{source}: {a} vs {b}");
        } else {
            assert_eq!(result, expected, "{source}");
        }
    });
    assert_eq!(count, 388);
}

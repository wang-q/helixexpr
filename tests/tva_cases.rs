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
            let token = match (e.kind, source.split_once('(')) {
                (Kind::Syntax, _) => ")",
                (_, _) if source.starts_with("strftime(x=>") => "x",
                (_, Some((function, _))) => function,
                _ => source
                    .split_whitespace()
                    .find(|s| matches!(*s, "/" | "%" | "<" | ">" | "++"))
                    .unwrap(),
            };
            let start = source.find(token).unwrap();
            assert_eq!(e.span, start..start + token.len(), "{source}");
        }
        let result = actual.map_err(|e| e.kind);
        if let (Ok(Float(a)), Ok(Float(b))) = (&result, &expected) {
            assert!((a - b).abs() < 1e-10, "{source}: {a} vs {b}");
        } else {
            assert_eq!(result, expected, "{source}");
        }
    });
    assert_eq!(count, 543);
}

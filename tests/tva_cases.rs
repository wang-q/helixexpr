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
            let span = match (e.kind, source.split_once('(')) {
                (Kind::Syntax, _) => {
                    let end = source.find("()=>").unwrap() + 1;
                    end..end + 1
                }
                (_, Some((f, args)))
                    if args.starts_with("x=>")
                        || (matches!(f, "pow" | "min" | "max")
                            && args.contains(",x=>")) =>
                {
                    let start = source.find("x=>").unwrap();
                    start..start + 1
                }
                (_, Some((function, _))) => 0..function.len(),
                _ => {
                    let op = source
                        .split_whitespace()
                        .find(|s| matches!(*s, "/" | "%" | "<" | ">" | "++"))
                        .unwrap();
                    let start = source.find(op).unwrap();
                    start..start + op.len()
                }
            };
            assert_eq!(e.span, span, "{source}");
        }
        let result = actual.map_err(|e| e.kind);
        if let (Ok(Float(a)), Ok(Float(b))) = (&result, &expected) {
            assert!((a - b).abs() < 1e-10, "{source}: {a} vs {b}");
        } else {
            assert_eq!(result, expected, "{source}");
        }
    });
    assert_eq!(count, 895);
}

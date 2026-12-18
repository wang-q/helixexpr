#[path = "fixtures/tva_rows.rs"]
mod cases;

#[test]
fn row_regressions() {
    let mut count = 0;
    cases::run(|headers, inputs, expressions| {
        let blank = vec![""; inputs.len() - 1];
        let names = if headers.is_empty() { &blank } else { headers };
        assert_eq!(names.len() + 1, inputs.len());
        for (source, expected) in expressions {
            count += 1;
            let actual = helix_expr::parse(source)
                .and_then(|e| e.bind_row(names, &[]))
                .and_then(|p| {
                    let result = p.eval(inputs);
                    assert_eq!(result, p.optimized().eval(inputs), "{source}");
                    result
                })
                .map_err(|e| (e.kind, e.span));
            assert_eq!(&actual, expected, "{source} on {inputs:?}");
        }
    });
    assert_eq!(count, 487);
}

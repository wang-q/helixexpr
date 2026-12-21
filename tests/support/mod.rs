use helixexpr::{Error, Value, parse};
pub mod values;

#[track_caller]
pub fn both(source: &str) -> Result<Value, Error> {
    let program = parse(source)?.bind(&[])?;
    let result = program.eval(&[]);
    values::same(&program.optimized().eval(&[]), &result, source);
    result.map(|value| value.expect(source))
}

#[track_caller]
pub fn check(source: &str, expected: Value) {
    let actual = both(source).expect(source);
    assert!(
        values::equivalent(&actual, &expected),
        "{source}: got {actual:?}, expected {expected:?}"
    );
}

use helixexpr::{Error, Value, parse};
pub mod values;

#[track_caller]
pub fn both(source: &str) -> Result<Value, Error> {
    let program = parse(source)?.bind(&[])?;
    let result = program.eval(&[]);
    values::same(&program.optimized().eval(&[]), &result, source);
    result
}

#[track_caller]
pub fn check(source: &str, expected: Value) {
    values::same(&both(source), &Ok(expected), source);
}

// Data equivalence for optimization tests. Check functions through their calls.
use helixexpr::Value;

pub fn equivalent(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Float(x), Value::Float(y)) => {
            x.to_bits() == y.to_bits() || x.is_nan() && y.is_nan()
        }
        (Value::List(xs), Value::List(ys)) => {
            xs.len() == ys.len() && xs.iter().zip(ys).all(|(x, y)| equivalent(x, y))
        }
        _ => a == b,
    }
}

#[track_caller]
pub fn same<E: std::fmt::Debug + PartialEq>(
    actual: &Result<Option<Value>, E>,
    expected: &Result<Option<Value>, E>,
    source: &str,
) {
    let matches = match (actual, expected) {
        (Ok(Some(a)), Ok(Some(b))) => equivalent(a, b),
        (Ok(None), Ok(None)) => true,
        (Err(a), Err(b)) => a == b,
        _ => false,
    };
    assert!(matches, "{source}: got {actual:?}, expected {expected:?}");
}

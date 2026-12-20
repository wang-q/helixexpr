#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Eval,
    Filter,
    Extend,
    Mutate,
    SkipNull,
}

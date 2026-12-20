//! Pin the first failure to a public API, an error kind and a source range.
use helixexpr::{Error, Kind, ast, parse};
use std::ops::Range;

#[derive(Debug)]
pub enum Stage {
    Grammar,
    Check,
    Bind,
    Eval,
}

#[track_caller]
pub fn fails_at(source: &str, stage: Stage, kind: Kind, span: Range<usize>) {
    assert!(source.get(span.clone()).is_some(), "{source:?} at {span:?}");
    let expected = Error { kind, span };
    let actual = match stage {
        Stage::Grammar => {
            assert_eq!(ast::parse(source).expect_err(source), expected, "{source}");
            parse(source).expect_err(source)
        }
        Stage::Check => {
            ast::parse(source).expect(source);
            parse(source).expect_err(source)
        }
        Stage::Bind => parse(source).expect(source).bind(&[]).expect_err(source),
        Stage::Eval => {
            let program = parse(source).expect(source).bind(&[]).expect(source);
            let error = program.eval(&[]).expect_err(source);
            assert_eq!(
                program.optimized().eval(&[]).expect_err(source),
                error,
                "{source}"
            );
            error
        }
    };
    assert_eq!(actual, expected, "{stage:?}: {source}");
}

#[track_caller]
pub fn fails_on(source: &str, stage: Stage, kind: Kind, token: &str) {
    let start = source.find(token).expect(source);
    fails_at(source, stage, kind, start..start + token.len());
}

#[track_caller]
pub fn fails_at_call(source: &str, stage: Stage, kind: Kind) {
    let end = source.find('(').expect(source);
    fails_at(source, stage, kind, 0..end);
}

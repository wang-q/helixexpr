use crate::{
    errors::{Stage::Eval, fails_at_call},
    support::{both, check},
};
use helixexpr::{Kind, Value, Value::*};
use test_case::test_case;

#[test_case("stat:median([])", Null)]
#[test_case("stat:median([null])", Null)]
#[test_case("stat:median([3,1,null,2])", Float(2.))]
#[test_case("stat:median([1])", Float(1.))]
#[test_case("stat:median([5e-324,1e-323])", Float(1e-323))]
#[test_case("stat:quantile([30,0,10,20],0.25)", Float(7.5))]
#[test_case("stat:quantile([1,null,3],1)", Float(3.))]
#[test_case("stat:quantile([-1e308,1e308],0.5)", Float(0.))]
#[test_case("stat:median([-9223372036854775808,9223372036854775807])",Float(-0.5))]
#[test_case("stat:median_abs_dev([1,2,3])", Float(1.))]
#[test_case("stat:median_abs_dev([1,1,10])", Float(0.))]
#[test_case("stat:median_abs_dev([9007199254740992,9007199254740993])", Float(0.5))]
#[test_case("stat:var([9007199254740992,9007199254740993])", Float(0.5))]
#[test_case("stat:var([9007199254740992.0,9007199254740993])", Float(0.5))]
#[test_case("stat:var([1,null,3])", Float(2.))]
#[test_case("stat:var([1])", Null)]
#[test_case("stat:sd([])", Null)]
#[test_case("stat:sd([1,null,3])",Float(2f64.sqrt()))]
#[test_case("stat:sd([1,1,1])", Float(0.))]
#[test_case("stat:sd([0,0,0])", Float(0.))]
// The first column has zero mean. The covariance is half the
// difference between the first two entries of the second column.
#[test_case(
    "stat:cov([1,-1,0],[9223372036854775807,9223372036854775806,0])",
    Float(0.5)
)]
#[test_case("stat:cov([1000000000000,-1000000000000,1],[1,1,4])", Float(1.))]
#[test_case("stat:cov([1,2,3],[2,4,6])", Float(2.))]
#[test_case("stat:cov([1,null,7,3],[2,30,null,6])", Float(4.))]
#[test_case("stat:cov([1,null],[null,2])", Null)]
#[test_case("stat:cor([1,2,3],[2,4,6])", Float(1.))]
#[test_case("stat:cor([1,2,4],[-17,-34,-68])", Float(-1.))]
#[test_case("stat:cor([1,2],[3,3])", Null)]
#[test_case("stat:cor([1],[2])", Null)]
#[test_case("stat:cor([1,2,3],[3,2,1])",Float(-1.))]
#[test_case("stat:rank([])",List([].into()))]
#[test_case("stat:rank([2,null,1,2.0])",List([Float(2.5),Null,Float(1.),Float(2.5)].into()))]
#[test_case("stat:rank([9007199254740993,9007199254740992.0])",List([Float(2.),Float(1.)].into()))]
#[test_case("map([[1,3],[],[3,4,5]],stat:sd)",List([Float(2f64.sqrt()),Null,Float(1.)].into()))]
fn statistics(source: &str, expected: Value) {
    check(source, expected)
}

#[test_case("stat:rank(null)", Kind::Type)]
#[test_case("stat:var([true])", Kind::Type)]
#[test_case("stat:median([1,'3'])", Kind::Type)]
#[test_case("stat:cor([1],[1,2])", Kind::Domain)]
#[test_case("stat:cor([null],['3'])", Kind::Type)]
#[test_case("stat:sd([Inf])", Kind::Domain)]
#[test_case("stat:median([NaN])", Kind::Domain)]
#[test_case("stat:quantile([],1.1)", Kind::Domain)]
#[test_case("stat:quantile([1],null)", Kind::Type)]
#[test_case("stat:rank(range(0,100000))", Kind::Limit)]
fn invalid(source: &str, kind: Kind) {
    fails_at_call(source, Eval, kind)
}

#[test_case("stat:sd([-1e308,1e308])", 1.4142135623730951e308)]
#[test_case("stat:sd([0,1e-300])", 7.071067811865476e-301)]
#[test_case("stat:cov([0,1e-300],[0,1e300])", 0.5)]
#[test_case("stat:cor([1,2,3,4],[3,4,4,6])", 0.9233805168766387)]
#[test_case("stat:cov([-1.7e308,1.7e308],[-0.25,0.25])", 8.5e307)]
fn rescaled(source: &str, expected: f64) {
    let Float(actual) = both(source).unwrap() else {
        panic!()
    };
    assert!(
        (actual / expected - 1.0).abs() < 1e-14,
        "{actual} vs {expected}"
    );
}

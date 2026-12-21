use super::*;
use test_case::test_case;

#[test_case("reduce([[['x',2]],[['x',3]]],[['n',0]],(a,r)=>[['n',@a:n+@r:x]])",5; "association list accumulator")]
#[test_case("reduce([],[['n',7]],(a,r)=>[['n',@a:n+@r:x]])",7; "empty keeps seed")]
#[test_case("2 as @scale; reduce([[['x',2]],[['x',3]]],[['n',0]],(a,r)=>[['n',@a:n+@scale*@r:x]])",10; "capture in reducer")]
fn accumulate(src: &str, n: i64) {
    check(src, List([List([Text("n".into()), Int(n)].into())].into()));
}

#[test_case("[['rate',2]] as @r; (x=>@x*@r:rate) as @f; [['rate',9]] as @r; map([1,2],@f)",vec![2,4]; "list rebound")]
#[test_case("map([[['n',2]],[['n',3]]],r=>(x=>@r:n*@x)) as @fs; map(@fs,f=>@f(4))",vec![8,12]; "per row capture")]
#[test_case("(a=>(b=>(x=>@a*@x+@b))) as @make; map([1,2],@make(2)(3))",vec![5,7]; "factory as callback")]
#[test_case("(f=>(g=>(x=>@g(@f(@x))))) as @compose; map([1,2],@compose(x=>@x+1)(x=>@x*2))",vec![4,6]; "compose callbacks")]
fn callbacks(src: &str, want: Vec<i64>) {
    check(src, List(want.into_iter().map(Int).collect()));
}

// JSONata implementation-tests.js uses a permutation of 100,000 numbers.
// For repeated keys also check stability, as in Perl t/op/sort.t.
#[test_case("sort(@items)", false; "permutation")]
#[test_case("sort_by(@items,x=>@x)", false; "identity projection")]
#[test_case("@items | sort_by(x=>@x%31)", true; "equal keys preserve input order")]
fn large_sort(source: &str, ties: bool) {
    const N: i64 = 100_000;
    let items = || (0..N).map(|i| i * 7919 % N);
    let input = [List(items().map(Int).collect())];
    let expected: Vec<_> = if ties {
        (0..31)
            .flat_map(|k| items().filter(move |n| n % 31 == k))
            .collect()
    } else {
        (0..N).collect()
    };
    let p = parse(source).unwrap().bind(&["items"]).unwrap();
    for program in [&p, &p.optimized()] {
        let Some(List(actual)) = program.eval(&input).unwrap() else {
            panic!("{source} did not return a list");
        };
        assert_eq!(actual.len(), expected.len());
        for (i, (value, &n)) in actual.iter().zip(&expected).enumerate() {
            assert_eq!(value, &Int(n), "{source}, position {i}");
        }
    }
}

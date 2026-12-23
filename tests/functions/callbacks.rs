//! Callback execution paths and immutable accumulators. See CEL-Go's
//! comprehension_slots_test.go, comprehension_elision_test.go and mutability_test.go.
use crate::{
    errors::{Stage::*, fails_on},
    support::check,
};
use helixexpr::{Kind, Value, Value::*, parse_with_functions};
use test_case::test_case;

fn ints(items: &[i64]) -> Value {
    List(items.iter().copied().map(Int).collect())
}

// Include a repeated value and make the short-circuit calls stop in the middle.
#[test_case("all", "x=>visit(@x)", Bool(false), &[3,0]; "all")]
#[test_case("any", "x=>visit(@x)==0", Bool(true), &[3,0]; "any")]
#[test_case("collect_by", "x=>visit(@x)%2", List([
    List([Int(1),ints(&[3,3])].into()),
    List([Int(0),ints(&[0,2])].into()),
].into()), &[3,0,2,3]; "collect_by")]
#[test_case("chunk_by", "x=>visit(@x)%2", List([ints(&[3]),ints(&[0,2]),ints(&[3])].into()), &[3,0,2,3]; "chunk_by")]
#[test_case("take_until", "x=>not visit(@x)", ints(&[3,0]), &[3,0]; "take_until")]
#[test_case("take_while", "x=>visit(@x)", ints(&[3]), &[3,0]; "take_while")]
#[test_case("filter", "x=>visit(@x)", ints(&[3,2,3]), &[3,0,2,3]; "filter")]
#[test_case("filter_index", "x=>visit(@x)", ints(&[0,2,3]), &[3,0,2,3]; "filter_index")]
#[test_case("map", "x=>visit(@x)+1", ints(&[4,1,3,4]), &[3,0,2,3]; "map")]
#[test_case("flat_map", "x=>if(visit(@x),[@x,@x],[])", ints(&[3,3,2,2,3,3]), &[3,0,2,3]; "flat_map")]
#[test_case("sort_by", "x=>visit(@x)%2", ints(&[0,2,3,3]), &[3,0,2,3]; "sort_by")]
#[test_case("group_by", "x=>str(visit(@x)%2)", List([
    List([Text("1".into()),ints(&[3,3])].into()),
    List([Text("0".into()),ints(&[0,2])].into()),
].into()), &[3,0,2,3]; "group_by")]
#[test_case("partition", "x=>if(visit(@x)==3,true,@x)",
    List([ints(&[3,3]),ints(&[0,2])].into()), &[3,0,2,3]; "partition")]
#[test_case("reduce", "(a,x)=>@a*10+visit(@x)", Int(13023), &[3,0,2,3]; "reduce")]
#[test_case("scan", "(a,x)=>@a*10+visit(@x)", ints(&[13,130,1302,13023]), &[3,0,2,3]; "scan")]
fn visit_order_and_result(name: &str, callback: &str, expected: Value, visits: &[i64]) {
    let seed = if matches!(name, "reduce" | "scan") {
        "1,"
    } else {
        ""
    };
    let input = [ints(&[3, 0, 2, 3])];
    for source in [
        format!("{name}(@xs,{seed}{callback})"),
        format!("@xs | {name}({seed}first([{callback}]))"),
        format!("({callback}) | {name}(@xs,{seed}_)"),
    ] {
        let p = parse_with_functions(&source, &[("visit", 1)])
            .expect(&source)
            .bind(&["xs"])
            .unwrap();
        for program in [&p, &p.optimized()] {
            let mut seen = Vec::new();
            let result = program
                .eval_with(&input, &mut |called, args| {
                    assert_eq!(called, "visit");
                    let [Int(x)] = args else {
                        panic!("{source}: {args:?}")
                    };
                    seen.push(*x);
                    Ok(Int(*x))
                })
                .expect(&source)
                .unwrap();
            assert_eq!(seen, visits, "{source}");
            assert_eq!(result, expected, "{source}");
        }
    }
}

#[test_case("all")]
#[test_case("any")]
#[test_case("collect_by")]
#[test_case("chunk_by")]
#[test_case("filter")]
#[test_case("filter_index")]
#[test_case("flat_map")]
#[test_case("group_by")]
#[test_case("map")]
#[test_case("partition")]
#[test_case("reduce")]
#[test_case("scan")]
#[test_case("sort_by")]
#[test_case("take_until")]
#[test_case("take_while")]
fn callback_arity_depends_on_when_the_function_is_known(name: &str) {
    let (seed, wrong, missing) = match name {
        "reduce" => ("7,", "x=>@x", Int(7)),
        "scan" => ("7,", "x=>@x", Null),
        _ => ("", "(a,x)=>@x", Null),
    };
    fails_on(
        &format!("if(false,null | {name}({seed}{wrong}),0)"),
        Check,
        Kind::Arity,
        name,
    );
    let stored = format!("first([{wrong}])");
    check(&format!("null | {name}({seed}{stored})"), missing);
    fails_on(
        &format!("[] | {name}(_,{seed}{stored})"),
        Eval,
        Kind::Arity,
        name,
    );
}

#[test_case("[] as @s; [concat(@s,[1]),concat(@s,[2]),@s]",
    List([ints(&[1]),ints(&[2]),ints(&[])].into()); "independent branches of an empty seed")]
#[test_case("[3,1,2] as @s; [sort(@s),reverse(@s),replace_nth(@s,1,9),@s]",
    List([ints(&[1,2,3]),ints(&[2,1,3]),ints(&[3,9,2]),ints(&[3,1,2])].into());
    "reordering and replacement preserve other readers")]
#[test_case("[] as @s; filter([1,2,3],x=>len(concat(@s,[@x]))>1)",
    ints(&[]); "predicate starts with the original list")]
#[test_case("reduce([1,2],[],(a,x)=>concat(@a,[@a]))",
    List([ints(&[]),List([ints(&[])].into())].into()); "append the old accumulator to itself")]
#[test_case("scan([1,0,2],[],(a,x)=>if(@x,concat(@a,[@x]),@a))",
    List([ints(&[1]),ints(&[1]),ints(&[1,2])].into()); "unchanged intermediate version")]
#[test_case("[7] as @s; scan([1,2],@s,(a,x)=>concat(@a,[len(@a)])) as @h; [@s,first(@h),last(@h)]",
    List([ints(&[7]),ints(&[7,1]),ints(&[7,1,2])].into()); "nonempty seed and snapshots")]
#[test_case("map([1,2],i=>reduce([3,4],[@i],(a,x)=>concat(@a,[@x+@i])))",
    List([ints(&[1,4,5]),ints(&[2,5,6])].into()); "inner seed belongs to one outer item")]
#[test_case("reduce([1,2],[],(a,x)=>concat(@a,[reduce([3,4],@x,(a,x)=>@a+@x),@x]))",
    ints(&[8,1,9,2]); "inner names shadow both reducer parameters")]
#[test_case("10 as @x; map([1,2],x=>first(filter([3,4],x=>@x>3))+@x) as @r; concat(@r,[@x])",
    ints(&[5,6,10]); "outer names restored after nested traversal")]
#[test_case("map([1,2],x=>map([3,4],y=>z=>[@x,@y,@z])) as @fs; [last(first(@fs))(5),first(last(@fs))(6)]",
    List([ints(&[1,4,5]),ints(&[2,3,6])].into()); "closures outlive both iterations")]
fn immutable_snapshots_and_nested_scopes(source: &str, expected: Value) {
    check(source, expected);
}

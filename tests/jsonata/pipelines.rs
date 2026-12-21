use super::*;
use test_case::test_case;

#[test_case("map(zip([1,2],[3,4]),p=>first(@p)*last(@p))",vec![3,8]; "pairwise products")]
#[test_case("[['a',[1,2,3]],['b',[10,20]]] as @r; map(zip(@r:a,@r:b),p=>sum(@p))",vec![11,22]; "unequal field lengths")]
#[test_case("map(zip([],[1]),p=>sum(@p))",vec![]; "no pairs")]
fn zip_map(src: &str, want: Vec<i64>) {
    check(src, List(want.into_iter().map(Int).collect()));
}

#[test_case("map([[['v',[1]]], [['v',[]]]],r=>@r:v)",vec![List([Int(1)].into()),List([].into())]; "retain nested arrays")]
#[test_case("flat_map([[['v',[1]]], [['v',[]]]],r=>@r:v)",vec![Int(1)]; "explicit expansion")]
#[test_case("map(filter([[['n',1]],[['n',2]]],r=>@r:n>1),r=>@r:n)",vec![Int(2)]; "filtered singleton")]
fn shape(src: &str, want: Vec<Value>) {
    check(src, List(want.into()));
}

#[test_case("map(sort_by([[['k',1],['id',3]],[['k',1],['id',2]]],r=>[@r:k,@r:id]),r=>@r:id)",vec![2,3]; "secondary key")]
#[test_case("map(sort_by([[['k',1],['id',3]],[['k',1],['id',2]]],r=>@r:k),r=>@r:id)",vec![3,2]; "stable tie")]
#[test_case("sort_by([[['n',1]],[['n',3]],[['n',2]]],r=>-@r:n) | filter(r=>@r:n>1) | map(r=>@r:n)",vec![3,2]; "descending then filter")]
#[test_case("sort_by([[['k','b'],['n',1]],[['k','a'],['n',2]],[['k','a'],['n',3]]],r=>[@r:k,-@r:n]) | map(r=>@r:n)",vec![3,2,1]; "mixed directions")]
fn sorted_projection(src: &str, want: Vec<i64>) {
    check(src, List(want.into_iter().map(Int).collect()));
}

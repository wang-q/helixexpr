use helixexpr::{Error, Kind, Value, Value::*, parse, parse_with_functions};
use test_case::test_case;

#[test_case("{ emit(1); emit(2); }", Null, vec![1,2]; "block discards its last value")]
#[test_case("{ emit(1); { emit(2); emit(3) } as @x; emit(@x+1) }", Int(4), vec![1,2,3,4]; "nested block bound once")]
#[test_case("if({ emit(1); false }, { emit(2); 3 }, { emit(4); 5 })", Int(5), vec![1,4]; "selected block only")]
#[test_case("emit(1) | if(true, { emit(2); 3 }, { emit(_); 4 })", Int(3), vec![1,2]; "pipe precedes branches")]
#[test_case("false and { emit(1); true }", Bool(false), vec![]; "skip right block of and")]
#[test_case("true or { emit(1); false }", Bool(true), vec![]; "skip right block of or")]
#[test_case("map([],{ emit(1); x=>{ emit(2); @x } })", List([].into()), vec![1]; "evaluate callback block only")]
#[test_case("any([0,1,2],x=>{ emit(@x); @x==1 })", Bool(true), vec![0,1]; "short circuit callback blocks")]
#[test_case("[1,2,3] | map(x=>{ emit(@x*2); }) | sum()", Int(0), vec![2,4,6]; "discard each return value")]
#[test_case("[1,2,3] | map(x=>{ emit(@x*2) }) | sum()", Int(12), vec![2,4,6]; "sum each return value")]
#[test_case("[emit(1),emit(2)] as [@x,@y]; @x+@y", Int(3), vec![1,2]; "destructure evaluates input once")]
#[test_case("any([[2,5],[1]], [x,y]=>emit(@x)==2)", Bool(true), vec![2]; "stop before a malformed row")]
#[test_case("emit(1) | max(_,_,emit(2))", Int(2), vec![1,2]; "one left value")]
#[test_case("emit(1) | if(true,emit(2),_)", Int(2), vec![1,2]; "unused placeholder")]
#[test_case("emit(0) and emit(1)", Bool(false), vec![0]; "short circuit and")]
#[test_case("emit(1) or emit(0)", Bool(true), vec![1]; "short circuit or")]
#[test_case("default(emit(1),emit(2))", Int(1), vec![1]; "lazy default")]
#[test_case("default(null,emit(2))", Int(2), vec![2]; "selected fallback")]
#[test_case("emit(2) | default(0,_)", Int(0), vec![2]; "pipe evaluated before fallback")]
#[test_case("0 | default(emit(2))", Int(0), vec![]; "skip piped fallback")]
#[test_case("5 as @x; fmt('%(@x) %()',emit(7) as @x)", Text("5 7".into()), vec![7]; "format captures before argument rebinding")]
#[test_case("take(null,emit(2))", Null, vec![2]; "missing list still evaluates the cut point")]
#[test_case("null as @xs; nth(@xs,emit(2))", Null, vec![2]; "missing bound array still evaluates the index")]
#[test_case("if(is_null(null),null,nth(null,emit(2)+int('bad')))", Null, vec![]; "guard skips indexing and its arguments")]
#[test_case("not is_null(null) and str:contains(null,emit(1))", Bool(false), vec![]; "guard skips text search and its arguments")]
#[test_case("str:lt(str(emit(10)),str(emit(2)))", Bool(true), vec![10,2]; "text comparison evaluates both arguments in order")]
#[test_case("str(emit(2)) | str:lt(str(emit(10)),_)", Bool(true), vec![2,10]; "piped right operand runs first")]
#[test_case("false and str:eq(str(emit(1)),str(emit(2)))", Bool(false), vec![]; "skip both sides of a text comparison")]
#[test_case("if(emit(1),emit(2),emit(3))", Int(2), vec![1,2]; "lazy if")]
#[test_case("[['z',emit(1)],['a',emit(2)]]:a", Int(2), vec![1,2]; "source field order")]
#[test_case("[['x',emit(1)],['x',emit(2)]]:x", Int(1), vec![1,2]; "duplicate values are evaluated")]
#[test_case("lookup([[str(emit(1)),emit(2)]],str(emit(1)))", Int(2), vec![1,2,1]; "computed keys in order")]
#[test_case("[['1',emit(1)]] as @r; assoc(@r,str(emit(2)))", Null, vec![1,2]; "key evaluated on miss")]
#[test_case("map([[['qty',null],['qty',emit(3)]],[],[['qty',0]]], \
    r=>if(is_null(assoc(@r,'qty') as @hit),emit(1),last(@hit)))",
    List([Null,Int(1),Int(0)].into()), vec![3,1]; "only a missing key evaluates the fallback")]
#[test_case("map([[['qty',null],['qty',emit(3)]],[],[['qty',0]],[['qty',[]]],[['qty',[1,2]]]], \
    r=>assoc(@r,'qty') | if(is_null(_),emit(1),last(_)))",
    List([Null,Int(1),Int(0),List([].into()),List([Int(1),Int(2)].into())].into()),
    vec![3,1]; "piped pair keeps present values and fills only a missing key")]
#[test_case("filter([1,2],x=>emit(@x)>0) | map(x=>emit(10+@x))",
    List([Int(11),Int(12)].into()), vec![1,2,11,12]; "filter completes before map")]
#[test_case("flat_map([1,2],x=>if(emit(@x)>0,emit(10+@x),[]))",
    List([Int(11),Int(12)].into()), vec![1,11,2,12]; "flat map interleaves test and output")]
#[test_case("reduce([1,2],[[]],(xs,k)=>{emit(@k); flat_map(@xs, \
    x=>assoc(@x,str(emit(@k+10))) | list() | drop(1))})",
    List([].into()), vec![1,11,2]; "a miss skips later lookups but the fold continues")]
#[test_case("lookup(default(null,[]),str(emit(1))) | default(emit(2))",
    Int(2), vec![1,2]; "empty record still evaluates the key")]
#[test_case("null | if(is_null(_),null,lookup(_,str(emit(1)))) | default(emit(2))",
    Int(2), vec![2]; "guard skips the key but continues the pipe")]
#[test_case("if(false,lookup([1],'x'),emit(1))", Int(1), vec![1]; "skip malformed association list")]
#[test_case("first([(a,b)=>[@a,@b]]) as @f; emit(1) | @f(emit(2))", List([Int(1),Int(2)].into()), vec![1,2]; "dynamic implicit pipe")]
#[test_case("first([(a,b)=>[@a,@b]]) as @f; emit(1) | @f(emit(2),_)", List([Int(2),Int(1)].into()), vec![1,2]; "dynamic explicit pipe")]
#[test_case("sort_by([3,1,2],x=>emit(@x))", List([Int(1),Int(2),Int(3)].into()), vec![3,1,2]; "keys in original order")]
#[test_case("group_by([2,1,2],x=>str(emit(@x))) | map(g=>last(@g))", List([List([Int(2),Int(2)].into()),List([Int(1)].into())].into()), vec![2,1,2]; "one key per original item")]
#[test_case("collect_by(null,emit(1))", Null, vec![1]; "null input evaluates collect_by argument")]
#[test_case("group_by(null,emit(1))", Null, vec![1]; "null still evaluates key expression")]
#[test_case("chunk_by(null,emit(1))", Null, vec![1]; "null still evaluates chunk callback argument")]
#[test_case("window(null,emit(1)) | map(emit(2))", Null, vec![1,2]; "missing windows evaluate width then callback argument")]
#[test_case("window([emit(1),emit(2),emit(3)],emit(2)) | map(w=>emit(sum(@w)))", List([Int(3),Int(5)].into()), vec![1,2,3,2,3,5]; "windows evaluate input once before width and callbacks")]
#[test_case("[emit(5),emit(6),emit(7)] | window(emit(1),step=emit(2)) | map(w=>emit(first(@w)))", List([Int(5),Int(7)].into()), vec![5,6,7,1,2,5,7]; "step evaluated once after the entire input and width")]
#[test_case("null | window(emit(1),step=emit(2)) | map(emit(3))", Null, vec![1,2,3]; "missing input still evaluates step before callback")]
#[test_case("zip([emit(1),emit(2)],[emit(3)],[emit(4)]) | map(last([emit(5),p=>emit(sum(@p))]))", List([Int(8)].into()), vec![1,2,3,4,5,8]; "zip evaluates complete columns once before the callback")]
#[test_case("zip([emit(1),emit(2)],[emit(3),emit(4)]) | any(p=>emit(last(@p)))", Bool(true), vec![1,2,3,4,3]; "short circuit skips callbacks only")]
#[test_case("take_while([1,0,2],x=>emit(@x))", List([Int(1)].into()), vec![1,0]; "stop on first false")]
#[test_case("take_until([1,3,2],x=>emit(@x)>=3)", List([Int(1),Int(3)].into()), vec![1,3]; "retain first match")]
#[test_case("map(null,emit(8) as @x); @x", Int(8), vec![8]; "bind callback argument even on null")]
#[test_case("filter(null,emit(2))", Null, vec![2]; "filter on null")]
#[test_case("null | map(emit(2))", Null, vec![2]; "implicit pipe on null")]
#[test_case("null | map(_,emit(8) as @x); @x", Int(8), vec![8]; "explicit pipe keeps callback argument binding")]
#[test_case("null | map(emit(8) as @x); @x", Int(8), vec![8]; "implicit pipe keeps callback argument binding")]
#[test_case("emit(1) | reduce(null,emit(2),emit(_+2))", Int(2), vec![1,2,3]; "explicit pipe before initial value and callback")]
#[test_case("reduce(null,emit(1),last([emit(2),(a,x)=>emit(3)]))", Int(1), vec![1,2]; "null skips only the reducer body")]
#[test_case("map([],last([emit(1),x=>emit(2)]))", List([].into()), vec![1]; "empty array evaluates callback once")]
#[test_case("map([emit(1),emit(2)],last([emit(3),x=>emit(@x+3)]))", List([Int(4),Int(5)].into()), vec![1,2,3,4,5]; "callback once before elements")]
#[test_case("reduce([1,2],emit(3),last([emit(8),(a,x)=>emit(@a+@x)]))", Int(6), vec![3,8,4,6]; "reducer once before elements")]
#[test_case("if(true,null,map(null,emit(1)))", Null, vec![]; "if skips the whole call")]
#[test_case("if(is_list(1),map(1,emit(2)),null)", Null, vec![]; "guard skips invalid input")]
#[test_case("false and map(1,emit(2))", Bool(false), vec![]; "and skips invalid input")]
#[test_case("true or map(1,emit(2))", Bool(true), vec![]; "or skips invalid input")]
#[test_case("scan([1,2],emit(3),last([emit(8),(a,x)=>emit(@a+@x)]))", List([Int(4),Int(6)].into()), vec![3,8,4,6]; "scan seed callback and steps")]
#[test_case("scan(null,emit(1),last([emit(2),(a,x)=>emit(3)]))", Null, vec![1,2]; "null scan skips body after seed and callback")]
#[test_case("scan([],emit(1),last([emit(2),(a,x)=>emit(3)]))", List([].into()), vec![1,2]; "empty scan evaluates seed and callback")]
#[test_case("scan([emit(1),emit(2),emit(99)],emit(0),{ emit(8); (s,x)=>emit(@s+@x) }) \
    | take_until({ emit(9); x=>emit(-@x)<=-3 })", List([Int(1),Int(3)].into()),
    vec![1,2,99,0,8,9,1,-1,3,-3]; "prepare both calls once then interleave")]
#[test_case("take_while(scan([1,2,99],0,(s,x)=>emit(@s+@x)),s=>emit(-@s)>-3)",
    List([Int(1)].into()), vec![1,-1,3,-3]; "direct scan stops before tail")]
#[test_case("scan([1,2,99],0,(s,x)=>emit(@s+@x)) | take_until(_,s=>emit(-@s)<=-3)",
    List([Int(1),Int(3)].into()), vec![1,-1,3,-3]; "sole first argument placeholder can stop the scan")]
#[test_case("scan([1,2,99],0,(s,x)=>emit(@s+@x)) | take_while(_,s=>emit(-@s)>-count(_))",
    List([Int(1)].into()), vec![1,3,102,-1,-3]; "extra placeholder reads the complete scan")]
#[test_case("scan(null,emit(1),emit(2)) | take_until(emit(3))", Null,
    vec![1,2,3]; "missing scan still prepares the predicate once")]
#[test_case("scan([],emit(1),{ emit(2); (s,x)=>emit(8) }) | take_while({ emit(3); x=>emit(9) })",
    List([].into()), vec![1,2,3]; "empty scan only prepares callbacks")]
#[test_case("[emit(1),emit(2),emit(99)] \
    | map({ emit(10); x=>emit(@x) }) | filter(_, { emit(20); x=>emit(-@x)%2==0 }) \
    | scan(emit(0),{ emit(30); (s,x)=>emit(@s+@x) }) \
    | take_until(_, { emit(40); s=>emit(-10*@s)<=-20 })", List([Int(2)].into()),
    vec![1,2,99,10,20,0,30,40,1,-1,2,-2,2,-20]; "prepare linked callbacks then visit one item at a time")]
#[test_case("[1,2] | flat_map(x=>[emit(@x*10),emit(@x*10+1)]) \
    | flat_map(x=>[emit(@x*10),emit(@x*10+1)]) | take_until(x=>emit(-@x)<=-101)",
    List([Int(100),Int(101)].into()), vec![10,11,100,101,-100,-101]; "cutoff inside nested expansions")]
#[test_case("[1,2,3] | map(x=>emit(@x)) | filter(x=>emit(-@x))",
    List([Int(1),Int(2),Int(3)].into()), vec![1,2,3,-1,-2,-3]; "no cutoff means each step still finishes first")]
#[test_case("std:map as @m; std:take_until as @t; [1,2,3] | @m(x=>emit(@x)) | @t(x=>emit(-@x)<-1)",
    List([Int(1),Int(2)].into()), vec![1,-1,2,-2]; "aliases keep per-item callback order")]
#[test_case("std:map as @m; @m([1,2],x=>emit(@x)) | take_until(x=>true)",
    List([Int(1)].into()), vec![1]; "take_until stops after one aliased item")]
#[test_case("std:map as @m; @m([1],x=>emit(@x)) | take_until({emit(9); x=>false})",
    List([Int(1)].into()), vec![9,1]; "aliases prepare the downstream callback before traversal")]
#[test_case("[1,2,3] | map(x=>emit(@x)) | filter(_,x=>@x==count(_)) | take_until(x=>emit(@x))",
    List([Int(3)].into()), vec![1,2,3,3]; "a second placeholder forces a complete upstream value")]
#[test_case("[1,2,3] | map(x=>emit(@x)) | take(1)",
    List([Int(1)].into()), vec![1,2,3]; "an ordinary consumer keeps evaluating the full map")]
#[test_case("[1,2] | map(x=>emit(@x)) | take_until(x=>emit(-@x)>0)",
    List([Int(1),Int(2)].into()), vec![1,-1,2,-2]; "without a matching stop the stages still interleave")]
#[test_case("[1,2,3] | map(x=>emit(@x)) | take_until(x=>@x==2) \
    | map(x=>emit(-@x)) | take_while(x=>false)",
    List([].into()), vec![1,2,-1]; "the first cutoff returns its own array before the next")]
#[test_case("any([0,1,2],x=>emit(@x))", Bool(true),vec![0,1]; "any stops after the first true")]
#[test_case("all([1,0,2],first([x=>emit(@x)]))", Bool(false),vec![1,0]; "dynamic all stops after the first false")]
#[test_case("any([emit(1),emit(2)],last([emit(3),x=>emit(@x+3)]))", Bool(true),vec![1,2,3,4]; "any evaluates all arguments before the first callback")]
#[test_case("all(null,emit(1))", Null,vec![1]; "all with null input evaluates callback argument")]
#[test_case("window([emit(5),emit(6),emit(7)],emit(1),step=emit(2)) | map(w=>emit(first(@w)))", List([Int(5),Int(7)].into()), vec![5,6,7,1,2,5,7]; "named step evaluated once after input and width")]
#[test_case("window(null,emit(1),step=emit(2)) | map(emit(3))", Null, vec![1,2,3]; "missing input evaluates named step before callback")]
#[test_case("emit(2) | window([1,2,3,4,5], 3, step=_)", List([List([Int(1),Int(2),Int(3)].into()),List([Int(3),Int(4),Int(5)].into())].into()), vec![2]; "named step placeholder reuses the pipe input once")]
#[test_case("[['f',(x,y)=>emit(@x-@y)]] as @m; emit(1) | @m:f(emit(2))", Int(-1), vec![1,2,-1]; "field pipe implicit receiver")]
#[test_case("[['f',(x,y)=>emit(@x-@y)]] as @m; emit(1) | @m:f(emit(2),_)", Int(1), vec![1,2,1]; "field pipe explicit receiver")]
#[test_case("[['f',(x,y)=>emit(@x+@y)]] as @m; emit(1) | @m:f(_,_)", Int(2), vec![1,2]; "field pipe shared receiver")]
#[test_case("[['f',(x,y)=>@x-@y]] as @m; emit(7) | @m:f(emit(2) | @m:f(_,emit(1)))", Int(6), vec![7,2,1]; "inner field pipe owns its placeholder")]
#[test_case("[['f',(x,y)=>@x+@y]] as @m; [emit(1) | @m:f(emit(2) as @m),@m]", List([Int(3),Int(2)].into()), vec![1,2]; "field target precedes rebinding argument")]
#[test_case("[['f',x=>emit(@x)]] as @m; if(false,emit(1) | @m:f(),2)", Int(2), vec![]; "unselected field pipe")]
#[test_case("((x,a=emit(4),b=emit(@x+1),c=emit(6))=>emit(@b))(
    emit(1),c=emit(2),a=emit(3))", Int(2), vec![1,2,3,2,2]; "supplied values first then defaults then body")]
#[test_case("first([(x,a=emit(@x),b=emit(@a+1))=>@b]) as @f;
    [@f(1),2 | @f(a=emit(4))]", List([Int(2),Int(5)].into()), vec![1,2,4,5]; "stored callback defaults use current earlier arguments")]
#[test_case("((x,a=emit(1))=>emit(2)) as @f; if(false,@f(emit(3)),42)", Int(42), vec![]; "skipped arguments and defaults")]
#[test_case("first([(x,a=emit(1))=>@a]); 42", Int(42), vec![]; "forming a closure skips defaults")]
#[test_case("((x,a=emit(@x))=>@a+@a) as @f; @f(1)+@f(2,a=0)+@f(3)", Int(8), vec![1,3]; "evaluate each missing option once per call")]
#[test_case("map([1,2],(x,a=emit(@x))=>@x)", List([Int(1),Int(2)].into()), vec![1,2]; "identity callback evaluates defaults")]
#[test_case("map([1,2],(x,a=emit(@x))=>0)", List([Int(0),Int(0)].into()), vec![1,2]; "constant callback evaluates defaults")]
#[test_case("map([],(x,a=emit(@x))=>0)", List([].into()), vec![]; "empty traversal skips defaults")]
#[test_case("map([1,2,3],(x,a=emit(@x))=>@a) | take_until((x,b=emit(@x+3))=>@x==2)",
    List([Int(1),Int(2)].into()), vec![1,4,2,5]; "prefix stops defaults of both callbacks")]
fn events(source: &str, expected: Value, order: Vec<i64>) {
    check_events(source, Ok(Some(expected)), &order);
}

// Grouping determines what is skipped, but does not reverse operand visits
// for a right-associative operator. Check the written and explicit groups.
#[test_case("pow(emit(2),pow(emit(3),emit(0)))", "pow(emit(2), pow(emit(3), emit(0)))", Int(2), &[2,3,0]; "nested power calls")]
#[test_case("-pow(emit(3),emit(2))+emit(4)*emit(5)", "(-(pow(emit(3),emit(2))))+(emit(4)*emit(5))", Int(11), &[3,2,4,5]; "sign and product")]
#[test_case("-(-9223372036854775808 * emit(0))", "-((-9223372036854775808) * emit(0))", Int(0), &[0]; "multiply before negating minimum")]
#[test_case("emit(1) or emit(0) and emit(2)", "emit(1) or (emit(0) and emit(2))", Bool(true), &[1]; "skip entire conjunction")]
#[test_case("emit(0) and emit(1) or emit(2)", "(emit(0) and emit(1)) or emit(2)", Bool(true), &[0,2]; "continue after short circuit")]
#[test_case("not emit(2) < emit(3) and emit(4) or emit(5)", "((not (emit(2) < emit(3))) and emit(4)) or emit(5)", Bool(true), &[2,3,5]; "negated comparison")]
#[test_case("emit(0) and emit(1) | if(emit(2),emit(3))", "(emit(0) and emit(1)) | if(emit(2),emit(3))", Int(3), &[0,3]; "pipe outside short circuit")]
#[test_case("emit(2)+emit(3) | max(_*emit(4),_+emit(1))", "(emit(2)+emit(3)) | max((_*emit(4)),(_+emit(1)))", Int(20), &[2,3,4,1]; "computed pipe input once")]
#[test_case("emit(0) or emit(1) and emit(2) as @ok; if(@ok,emit(3),emit(4))", "(emit(0) or (emit(1) and emit(2))) as @ok; if(@ok,emit(3),emit(4))", Int(3), &[0,1,2,3]; "bind after disjunction")]
fn grouping_and_order(plain: &str, explicit: &str, expected: Value, order: &[i64]) {
    for source in [plain, explicit] {
        check_events(source, Ok(Some(expected.clone())), order);
    }
}

// Multiplication may preserve a sign numerically while changing which
// operation fails and whether the right operand has even been evaluated.
#[test_case("map([1], 值 => {emit(@值); @值 + '坏'; emit(7)})", Kind::Type, "+", &[1]; "block stops before tail")]
#[test_case("map([],{ emit(9); (x,y)=>@x })", Kind::Arity, "map", &[9]; "check computed callback after effects")]
#[test_case("first([std:map])([emit(1)],std:pow)", Kind::Arity, "std:map", &[1]; "dynamic target keeps execution order")]
#[test_case("std:map as @m; @m([emit(1)],first([std:pow]))", Kind::Arity, "std:map", &[1]; "dynamic callback reaches the forwarding body")]
#[test_case("+null * emit(2)", Kind::Type, "+", &[]; "unary plus before product")]
#[test_case("+(null * emit(2))", Kind::Type, "*", &[2]; "product before unary plus")]
#[test_case("- -9223372036854775808 * emit(0)", Kind::Overflow, "-", &[]; "negation before product")]
#[test_case("emit(1) - (emit(2) == -1)", Kind::Type, "-", &[1,2]; "comparison as subtrahend")]
#[test_case("'🧭'; pow(emit(2), [emit(3)]:键)", Kind::Type, "键", &[2,3]; "field before power call")]
#[test_case("(emit(0) and emit(1)) + emit(2)", Kind::Type, "+", &[0,2]; "short circuit inside arithmetic")]
#[test_case("'中'; emit(1) + int('bad') * pow(emit(3),emit(2))", Kind::Type, "int", &[1]; "first failing operand")]
#[test_case("[['数量',emit(2)],['数量']] as @r; \
    if(is_null(assoc(@r,'数量') as @hit),emit(1),emit(last(@hit)))",
    Kind::Type, "assoc", &[2]; "invalid pair after a hit prevents both branches")]
#[test_case("(([x,y],n)=>emit(3))([emit(1)],emit(2))", Kind::Type, "[x,y]", &[1,2]; "evaluate both arguments before destructuring")]
#[test_case("first([([x,y],n)=>emit(3)])([emit(1)],emit(2))", Kind::Type, "[x,y]", &[1,2]; "stored function checks arguments before body")]
#[test_case("(([x,y],n)=>emit(3)) as @f; [emit(1)] | @f(emit(2))", Kind::Type, "[x,y]", &[1,2]; "implicit pipeline checks after written arguments")]
#[test_case("(([a,b],scale=emit(2))=>emit(3))([emit(1)])", Kind::Type, "[a,b]", &[1]; "destructuring precedes omitted defaults")]
#[test_case("first([([a,b],scale=emit(4))=>emit(3)])([emit(1)],scale=emit(2))",
    Kind::Type, "[a,b]", &[1,2]; "explicit options precede destructuring")]
#[test_case("((x,a=emit(2),b=int('坏'),c=emit(3))=>emit(4))(emit(1))",
    Kind::Type, "int", &[1,2]; "failing default stops later defaults and body")]
#[test_case("first([(x,a=emit(3))=>@a])(emit(1),错=emit(2))",
    Kind::UnknownName, "错", &[]; "dynamic option name checked before written arguments")]
#[test_case("first([(x,a=emit(3))=>@a]) as @f; emit(1) | @f(错=emit(2))",
    Kind::UnknownName, "错", &[1]; "implicit receiver precedes dynamic option check")]
#[test_case("[emit(1)] as [@x,@y]; emit(2)", Kind::Type, "[@x,@y]", &[1]; "failed destructuring stops statements")]
#[test_case("map([[2,5],[3],[4,6]],[x,y]=>emit(@x))", Kind::Type, "[x,y]", &[2]; "only complete rows enter the callback")]
#[test_case("'中'; scan([1,'bad'],0,(s,x)=>emit(@s+int(@x))) | take_while(s=>emit(-@s)>-3)",
    Kind::Type, "int", &[1,-1]; "step fails before next predicate")]
#[test_case("'中'; scan([1,2,'bad'],0,(s,x)=>emit(@s+@x)) | take_until(s=>emit(@s)+int('bad'))",
    Kind::Type, "int", &[1,1]; "predicate fails before the next step")]
#[test_case("scan([1],0,(s,x)=>emit(@x)) | take_until({ emit(8); int('bad') })",
    Kind::Type, "int", &[8]; "predicate preparation can fail before any step")]
#[test_case("'中'; [1,2,3] | map(x=>emit(@x)) | filter(x=>emit(-@x)>-2 or int('坏')) \
    | take_while(x=>emit(@x))", Kind::Type, "int", &[1,-1,1,2,-2]; "first reached upstream error follows earlier downstream visits")]
#[test_case("[1,2] | map(x=>emit(@x)) | take_until(x=>emit(-@x)+int('bad'))",
    Kind::Type, "int", &[1,-1]; "predicate failure leaves the upstream tail alone")]
#[test_case("[1,2] | map(x=>emit(@x)) | filter({ emit(8); int('bad') }) \
    | take_until({ emit(9); x=>true })", Kind::Type, "int", &[8]; "invalid preparation skips traversals and later arguments")]
fn grouping_and_first_error(source: &str, kind: Kind, token: &str, order: &[i64]) {
    check_event_error(source, kind, token, order);
}

// CEL-Go's folding_test.go checks whether optimization preserves calls with
// side effects. Check each leaf succeeding or failing, with HelixExpr's
// left-to-right short-circuit rules and one visit per reached leaf.
type Leaf<'a> = dyn FnMut(usize) -> Result<bool, Error> + 'a;

#[test_case("visit(0) and visit(1) or visit(2)", |f| Ok((f(0)? && f(1)?) || f(2)?); "conjunction then disjunction")]
#[test_case("visit(0) or visit(1) and visit(2)", |f| Ok(f(0)? || (f(1)? && f(2)?)); "disjunction skips the whole conjunction")]
#[test_case("not visit(0) and (visit(1) or visit(2))", |f| Ok(!f(0)? && (f(1)? || f(2)?)); "negated guard")]
#[test_case("if(visit(0),visit(1),visit(2))", |f| if f(0)? { f(1) } else { f(2) }; "ordinary conditional")]
#[test_case("visit(0) | if(_,visit(1),visit(2))", |f| if f(0)? { f(1) } else { f(2) }; "piped conditional")]
#[test_case("if(abs(-2) == 2,visit(0),visit(1)) or visit(2)", |f| Ok(f(0)? || f(2)?); "constant folded guard")]
fn short_circuit_combinations(
    expression: &str,
    expected: fn(&mut Leaf<'_>) -> Result<bool, Error>,
) {
    let source = format!("// 🧭\n[{expression},visit(3)]");
    let positions: Vec<_> = source.match_indices("visit(").map(|(i, _)| i).collect();
    let p = parse_with_functions(&source, &[("visit", 1)])
        .unwrap()
        .bind(&[])
        .unwrap();
    let optimized = p.optimized();
    let repeated = optimized.optimized();
    let states = [Ok(false), Ok(true), Err(Kind::Io)];
    for a in states {
        for b in states {
            for c in states {
                let leaves = [a, b, c, Ok(true)];
                let mut visits = vec![];
                let result = expected(&mut |i| {
                    visits.push(i);
                    leaves[i].map_err(|kind| Error {
                        kind,
                        span: positions[i]..positions[i] + "visit".len(),
                    })
                })
                .map(|ok| {
                    visits.push(3);
                    Some(List([Bool(ok), Bool(true)].into()))
                });
                for program in [&p, &optimized, &repeated] {
                    let mut actual_visits = vec![];
                    let actual = program.eval_with(&[], &mut |name, args| {
                        let ("visit", [Int(i)]) = (name, args) else {
                            panic!("{name}: {args:?}");
                        };
                        let i = *i as usize;
                        actual_visits.push(i);
                        leaves[i].map(Bool)
                    });
                    assert_eq!(actual, result, "{expression}: {leaves:?}");
                    assert_eq!(actual_visits, visits, "{expression}: {leaves:?}");
                }
            }
        }
    }
}

// CEL-Rust's even_unary_operators_visit_child_once stresses nested pairs.
// The sign tokens need a space here, and 'not not' produces a boolean.
#[test_case("- -", Int(7); "negation")]
#[test_case("not not", Bool(true); "truth conversion")]
fn nested_prefix_pairs_visit_the_operand_once(pair: &str, expected: Value) {
    let source = format!(
        "{}emit(7){}",
        format!("{pair} (").repeat(30),
        ")".repeat(30)
    );
    check_events(&source, Ok(Some(expected)), &[7]);
}

#[test_case("emit(1); emit(2);", &[1,2]; "execute every statement once")]
#[test_case("emit(3) as @x; if(true,emit(@x+1),emit(5));", &[3,4]; "discarded conditional remains lazy")]
#[test_case("emit(6) as @x;", &[6]; "discarded binding still runs")]
fn statements_without_a_result(source: &str, order: &[i64]) {
    check_events(source, Ok(None), order);
}

#[test_case("", None; "no result")]
#[test_case("null", Some(Null); "explicit null")]
#[test_case("@x", Some(Int(2)); "read the new binding")]
fn statements_run_the_same_with_or_without_a_result(tail: &str, result: Option<Value>) {
    let source = format!("emit(1) as @x; emit(@x+1) as @x; // 🧭\n{tail}");
    check_events(&source, Ok(result), &[1, 2]);
}

fn check_event_error(source: &str, kind: Kind, token: &str, order: &[i64]) {
    let start = source.find(token).expect(source);
    check_events(
        source,
        Err(Error {
            kind,
            span: start..start + token.len(),
        }),
        order,
    );
}

fn check_events(source: &str, expected: Result<Option<Value>, Error>, order: &[i64]) {
    let p = parse_with_functions(source, &[("emit", 1), ("unreached", 3)])
        .unwrap()
        .bind(&[])
        .unwrap();
    for program in [&p, &p.optimized()] {
        for detailed in [false, true] {
            let mut events = vec![];
            let mut emit = |name: &str, args: &[Value]| {
                assert_eq!(name, "emit");
                let [Int(x)] = args else { panic!("{args:?}") };
                events.push(*x);
                Ok(Int(*x))
            };
            let result = if detailed {
                program
                    .eval_detailed_with(&[], &mut emit)
                    .map_err(|d| d.error)
            } else {
                program.eval_with(&[], &mut emit)
            };
            assert_eq!(result, expected, "{source} detailed={detailed}");
            assert_eq!(events, order, "{source} detailed={detailed}");
        }
    }
}

#[test_case("max(emit(1),int('bad'),emit(3))"; "ordinary built-in")]
#[test_case("'中'; str:lt(str(emit(1)+int('bad')),str(emit(2)))"; "first text argument fails before the second runs")]
#[test_case("'中'; emit(1); int('bad');"; "discarded last expression can fail")]
#[test_case("emit(1); int('bad'); emit(3);"; "failure stops later statements")]
#[test_case("unreached(emit(1),int('bad'),emit(3))"; "host function")]
#[test_case("[emit(1),int('bad'),emit(3)]"; "array literal")]
#[test_case("fmt('%()',emit(1),int('bad'),emit(3))"; "format arguments")]
#[test_case("'中' as @x; fmt('%(@x)',emit(1),int('bad'),emit(3))"; "format with capture")]
#[test_case("((a,b,c)=>emit(4)) as @f; @f(emit(1),int('bad'),emit(3))"; "known lambda")]
#[test_case("((x,a=emit(4),b=emit(5))=>emit(6))(emit(1),b=int('坏'),a=emit(3))"; "out of order option expressions")]
fn eager_arguments_stop_at_the_first_error(source: &str) {
    check_event_error(source, Kind::Type, "int", &[1]);
}

#[test_case("str:contains(last([emit(1),null]),emit(2))", 0..12; "missing text still evaluates both arguments")]
#[test_case("str:contains(last([emit(1),'null']),last([emit(2),null]))", 0..12; "missing pattern still evaluates both arguments")]
#[test_case("'中'; str:contains(last([emit(1),null]),emit(2)+int('bad'))", 49..52; "error in the second argument comes first")]
fn contains_checks_types_after_argument_evaluation(
    source: &str,
    span: std::ops::Range<usize>,
) {
    check_events(
        source,
        Err(Error {
            kind: Kind::Type,
            span,
        }),
        &[1, 2],
    );
}

#[test_case("join(last([emit(1),null]),emit(2))", "join", &[1,2]; "missing array still evaluates the separator")]
#[test_case("replace_nth(last([emit(1),null]),last([emit(2),'bad']),emit(3))", "replace_nth", &[1,2,3]; "evaluate the replacement before rejecting the index")]
#[test_case("'中'; slice(null,last([emit(1),'bad']),end=emit(2)+int('bad'))", "int", &[1,2]; "end expression fails before validating the start value")]
#[test_case("'中'; null as @xs; nth(@xs,emit(1)+int('bad'))", "int", &[1]; "error in the index expression for a missing bound array")]
fn array_parameters_are_validated_after_argument_evaluation(
    source: &str,
    token: &str,
    order: &[i64],
) {
    check_event_error(source, Kind::Type, token, order);
}

#[test_case("str:lt(emit(1),emit(2))", "str:lt", &[1,2]; "text comparison validates both arguments after evaluation")]
#[test_case("'中'; str:eq(emit(1),emit(2)+int('bad'))", "int", &[1,2]; "second argument error precedes text equality check")]
#[test_case("min(emit(1),x=>emit(2),emit(3))", "min", &[1,3]; "reject function after evaluating arguments")]
#[test_case("min('2',emit(1),emit(2))", "min", &[1,2]; "reject numeric text after evaluating arguments")]
#[test_case("str:max(emit(1),emit(2))", "str:max", &[1,2]; "validate both texts after evaluation")]
#[test_case("'中'; str:min(emit(1),emit(2)+int('bad'))", "int", &[1,2]; "second argument error precedes text check")]
#[test_case("max(x=>emit(1),emit(2)+int('bad'),emit(3))", "int", &[2]; "first argument error precedes extrema type check")]
fn comparisons_check_types_after_argument_evaluation(
    source: &str,
    token: &str,
    order: &[i64],
) {
    check_event_error(source, Kind::Type, token, order);
}

#[test_case("map")]
#[test_case("filter")]
#[test_case("filter_index")]
#[test_case("flat_map")]
#[test_case("partition")]
#[test_case("take_while")]
#[test_case("take_until")]
#[test_case("sort_by")]
#[test_case("group_by")]
#[test_case("collect_by")]
#[test_case("chunk_by")]
#[test_case("reduce")]
#[test_case("scan")]
#[test_case("any")]
#[test_case("all")]
fn null_input_rebinds_the_closure_on_each_iteration(name: &str) {
    let (initial, params, args) = if matches!(name, "reduce" | "scan") {
        ("0,", "(a,x)", "0,0")
    } else {
        ("", "x", "0")
    };
    let source = format!(
        "map([[],null],xs=>last([\
            {name}(@xs,{initial}first([{params}=>is_null(@xs)]) as @f),\
            @f({args})\
        ]))"
    );
    let p = parse(&source).unwrap().bind(&[]).unwrap();
    for program in [&p, &p.optimized()] {
        assert_eq!(
            program.eval(&[]),
            Ok(Some(List([Bool(false), Bool(true)].into()))),
            "{source}"
        );
    }
}

#[test_case("map(int('bad'),emit(2))", Kind::Type, "int", vec![]; "input fails before callback")]
#[test_case("reduce(null,int('bad'),emit(2))", Kind::Type, "int", vec![]; "initial value fails before callback")]
#[test_case("'中'; null | reduce(emit(1),int('bad')); emit(2)", Kind::Type, "int", vec![1]; "callback failure after initial value")]
#[test_case("map(null,range(0,1000001))", Kind::Limit, "range", vec![]; "callback construction exceeds budget")]
#[test_case("any(window(range(0,2000),1000),emit(1))", Kind::Limit, "window", vec![]; "all windows must fit before callback construction")]
#[test_case("any(window(null,emit(1),step=emit(0)),emit(2))", Kind::Domain, "window", vec![1,0]; "invalid step before callback construction")]
#[test_case("window([],emit(0),step=int('bad')) | map(emit(3))", Kind::Type, "int", vec![0]; "step expression fails before width validation")]
#[test_case("'中'; any(zip([],1,[emit(2)]),emit(3))", Kind::Type, "zip", vec![2]; "validate all columns before callback construction")]
#[test_case("map(zip([emit(1)],null,[emit(2)]),emit(3))", Kind::Type, "map", vec![1,2,3]; "missing column still checks the callback")]
#[test_case("reduce(zip(emit(1),int('bad')),emit(2),emit(3))", Kind::Type, "int", vec![1]; "evaluate columns before type checks and seed")]
#[test_case("any(zip(range(0,200000),range(0,200000)),emit(1))", Kind::Limit, "zip", vec![]; "all pairs must fit before callback construction")]
#[test_case("null | map(emit(1)+int('坏')); emit(2)", Kind::Type, "int", vec![1]; "pipe reports failure inside callback argument")]
#[test_case("group_by([1,2,3],x=>if(emit(@x)==2,null,'key'))", Kind::Type,"group_by",vec![1,2]; "stop at a nontext key")]
#[test_case("map([1,2,3],x=>if(emit(@x)==2,[y=>@y],@x)) | sort_by(k=>@k)",
    Kind::Type, "sort_by", vec![1,2,3]; "precomputed keys finish before sorting checks them")]
#[test_case("group_by([1,2,3],first([x=>if(emit(@x)==2,int('bad'),'key')]))", Kind::Type,"int",vec![1,2]; "preserve dynamic callback error")]
#[test_case("chunk_by([1,2,3],x=>if(emit(@x)==2,[y=>@y],1))", Kind::Type,"chunk_by",vec![1,2]; "stop at first invalid chunk key")]
#[test_case("collect_by([1,2,3],first([x=>if(emit(@x)==2,int('bad'),1)]))", Kind::Type, "int", vec![1,2]; "stop at grouping callback error")]
#[test_case("chunk_by([1,2,3],first([x=>if(emit(@x)==2,int('bad'),1)]))", Kind::Type,"int",vec![1,2]; "stop at chunk callback error")]
#[test_case("map([],emit(1))", Kind::Type, "map", vec![1]; "empty array validates callback after evaluating it")]
#[test_case("reduce([],emit(1),last([emit(2),x=>@x]))", Kind::Arity, "reduce", vec![1,2]; "empty array validates reducer arity")]
#[test_case("map(emit(1),emit(2))", Kind::Type, "map", vec![1,2]; "evaluate callback before input type check")]
#[test_case("emit(1) | filter(last([emit(2),x=>emit(3)]))", Kind::Type, "filter", vec![1,2]; "pipe constructs but never invokes callback")]
#[test_case("emit(1) | filter_index(emit(2))", Kind::Type, "filter_index", vec![1,2]; "invalid input from implicit pipe")]
#[test_case("emit(1) | flat_map(_,emit(2))", Kind::Type, "flat_map", vec![1,2]; "invalid input from explicit pipe")]
#[test_case("partition(emit(1) as @n,emit(@n+1))", Kind::Type, "partition", vec![1,2]; "callback reads input binding")]
#[test_case("take_while(emit(1),emit(2)+int('bad'))", Kind::Type, "int", vec![1,2]; "callback failure precedes input type check")]
#[test_case("sort_by(emit(1),last([emit(2),(x,y)=>emit(3)]))", Kind::Type, "sort_by", vec![1,2]; "input type precedes dynamic arity check")]
#[test_case("reduce(emit(1),emit(2) as @a,emit(@a+1)); emit(4)", Kind::Type, "reduce", vec![1,2,3]; "initial binding visible before input rejection")]
#[test_case("reduce(emit(1),int('bad'),emit(3))", Kind::Type, "int", vec![1]; "initial failure stops before callback on invalid input")]
#[test_case("'中😀'; emit(1) | reduce(emit(2),int('bad'))", Kind::Type, "int", vec![1,2]; "reducer error after multibyte prefix")]
#[test_case("reduce(emit(1),emit(2),(a,x)=>emit(3))", Kind::Type, "reduce", vec![1,2]; "invalid input skips reducer body")]
#[test_case("emit(1) | reduce(emit(2),emit(3),emit(_+3))", Kind::Type, "reduce", vec![1,2,3,4]; "pipe left precedes invalid input and both later arguments")]
#[test_case("map(emit(1),filter(emit(2),emit(3))); emit(4)", Kind::Type, "filter", vec![1,2,3]; "inner call rejects input first")]
#[test_case("'中'; collect_by([1,2,3],x=>if(emit(@x)==2,[[y=>@y]],@x))", Kind::Type, "collect_by", vec![1,2]; "stop on invalid key")]
#[test_case("map(1,range(0,1000001))", Kind::Limit, "range", vec![]; "callback budget precedes input type check")]
#[test_case("scan(emit(1),emit(2),emit(3))", Kind::Type,"scan",vec![1,2,3]; "scan input type after all arguments")]
#[test_case("scan(null,int('bad'),emit(3))", Kind::Type,"int",vec![]; "scan seed fails before callback")]
#[test_case("scan([1,2,3],0,(a,x)=>if(emit(@x)==2,int('bad'),@a))", Kind::Type,"int",vec![1,2]; "scan stops at first callback failure")]
#[test_case("any([0,1,2],x=>if(emit(@x)==1,int('bad'),@x))", Kind::Type,"int",vec![0,1]; "any stops at error before a true value")]
#[test_case("all([2,1,0],x=>if(emit(@x)==1,int('bad'),@x))", Kind::Type,"int",vec![2,1]; "all stops at error before a false value")]
#[test_case("all([emit(0),int('bad')],x=>emit(1))", Kind::Type,"int",vec![0]; "all cannot skip construction of the input array")]
#[test_case("any(emit(1),emit(2))", Kind::Type,"any",vec![1,2]; "any checks input type after arguments")]
#[test_case("filter([1,2],x=>if(emit(@x)==2,item([],0),true)) | map(x=>int('bad'))",
    Kind::Bounds, "item", vec![1,2]; "later predicate fails before any mapping")]
#[test_case("flat_map([1,2],x=>if(if(emit(@x)==2,item([],0),true),int('bad'),[]))",
    Kind::Type, "int", vec![1]; "first mapping fails before later predicate")]
#[test_case("std:map as @m; @m([emit(1)],first([std:pow])) | take_until(x=>true)",
    Kind::Arity, "std:map", vec![1]; "alias reaches the forwarding body before prefix traversal")]
fn higher_order_call_stops_at_first_error(
    source: &str,
    kind: Kind,
    token: &str,
    order: Vec<i64>,
) {
    check_event_error(source, kind, token, &order);
}

#[test_case("1 as @f; emit(1) | @f()", Kind::Type; "noncallable implicit")]
#[test_case("1 as @f; emit(1) | @f(_)", Kind::Type; "noncallable explicit")]
#[test_case("first([()=>0]) as @f; emit(1) | @f()", Kind::Arity; "dynamic arity implicit")]
#[test_case("first([()=>0]) as @f; emit(1) | @f(_)", Kind::Arity; "dynamic arity explicit")]
#[test_case("1 as @f; emit(1) | @f(emit(2))", Kind::Type; "reject target before other arguments")]
fn pipe_evaluates_left_before_checking_dynamic_target(source: &str, kind: Kind) {
    let p = parse_with_functions(source, &[("emit", 1)])
        .unwrap()
        .bind(&[])
        .unwrap();
    for program in [&p, &p.optimized()] {
        let mut events = vec![];
        let err = program
            .eval_with(&[], &mut |_, args| {
                events.push(args[0].clone());
                Ok(args[0].clone())
            })
            .unwrap_err();
        assert_eq!(events, [Int(1)]);
        let at = source.rfind("@f").unwrap();
        assert_eq!(
            err,
            Error {
                kind,
                span: at..at + 2
            }
        );
    }
}

#[test_case("1 as @f; int('bad') | @f()"; "implicit argument")]
#[test_case("1 as @f; int('bad') | @f(_)"; "explicit argument")]
fn pipe_reports_the_first_error(source: &str) {
    let p = parse(source).unwrap().bind(&[]).unwrap();
    for program in [&p, &p.optimized()] {
        assert_eq!(
            program.eval(&[]),
            Err(Error {
                kind: Kind::Type,
                span: 9..12
            })
        );
    }
}

// The dynamically obtained function and its caller each fit the parse
// depth limit. The actual call stack includes both depths.
#[test_case(47, Ok(Int(-49)); "last valid level")]
#[test_case(48, Err(Error {kind: Kind::Limit, span: 11..12}); "first excess leaf")]
#[test_case(49, Err(Error {kind: Kind::Limit, span: 12..13}); "first excess operation")]
fn folded_calls_obey_runtime_depth(outer: usize, expected: Result<Value, Error>) {
    let source = format!(
        "first([()=>{}1]) as @f; {}@f()",
        "1+".repeat(48),
        "- ".repeat(outer)
    );
    let p = parse(&source).unwrap().bind(&[]).unwrap();
    let expected = expected.map(Some);
    for program in [&p, &p.optimized()] {
        assert_eq!(program.eval(&[]), expected);
    }
}

#[test_case(usize::MAX as u128, Kind::Arity; "missing format argument")]
#[test_case(usize::MAX as u128 + 1, Kind::Bounds; "format position too large")]
fn format_position_is_checked_at_evaluation(position: u128, kind: Kind) {
    let source = format!("fmt(\"%({position})\",1)");
    let p = parse(&source).unwrap().bind(&[]).unwrap();
    for program in [&p, &p.optimized()] {
        assert_eq!(program.eval(&[]), Err(Error { kind, span: 0..3 }));
    }
}

// Use the same dynamically selected field for every call. A bad target
// must fail before explicit arguments, even when a pipe supplies one.
#[test_case("@m:f(emit(2),emit(3))", "(emit(2)", &[]; "direct field")]
#[test_case("emit(1) | @m:f(emit(2))", "(emit(2)", &[1]; "implicit field pipe")]
#[test_case("emit(1) | @m:f(emit(2),_)", "(emit(2)", &[1]; "explicit field pipe")]
#[test_case("@m:f as @f; @f(emit(2),emit(3))", "@f", &[]; "bound field")]
#[test_case("@m:f as @f; emit(1) | @f(emit(2))", "@f", &[1]; "implicit pipe")]
#[test_case("@m:f as @f; emit(1) | @f(emit(2),_)", "@f", &[1]; "explicit pipe")]
#[test_case("map([emit(1)],@m:f)", "map", &[1]; "callback after array")]
#[test_case("map([emit(1)],x=>@m:f(@x))", "(@x)", &[1]; "forwarding fails in callback body")]
#[test_case("map([],@m:f)", "map", &[]; "empty array still validates callback")]
fn invalid_field_call_order(body: &str, marker: &str, events: &[i64]) {
    for (field, kind) in [("0", Kind::Type), ("()=>0", Kind::Arity)] {
        let prefix = format!("[['名','中'],['f',{field}]] as @m; ");
        let start = prefix.len() + body.rfind(marker).unwrap();
        let width = if marker.starts_with('(') {
            1
        } else {
            marker.len()
        };
        check_events(
            &format!("{prefix}{body}"),
            Err(Error {
                kind,
                span: start..start + width,
            }),
            events,
        );
    }
}

#[test_case("map(null,x=>{emit(7); @m:f}(@x))", Null, &[]; "missing input never enters wrapper")]
#[test_case("map(null,{emit(7); @m:f})", Null, &[7]; "missing input skips dynamic validation")]
#[test_case("map([],x=>@m:f(@x))", List([].into()), &[]; "forwarding defers validation")]
#[test_case("map([1,2],{emit(7); @m:g})", List([Int(1),Int(2)].into()), &[7,1,2]; "select once")]
#[test_case("map([1,2],x=>{emit(7); @m:g}(@x))", List([Int(1),Int(2)].into()), &[7,1,7,2]; "select on every call")]
fn callback_selection_is_observable(body: &str, expected: Value, order: &[i64]) {
    let source = format!("[['f',0],['g',x=>emit(@x)]] as @m; {body}");
    check_events(&source, Ok(Some(expected)), order);
}

#[test_case("1 as @m; int('坏') | @m:键(emit(2))",Kind::Type,"int",&[]; "receiver fails first")]
#[test_case("1 as @m; emit(1) | @m:键(emit(2))",Kind::Type,"键",&[1]; "field fails after receiver")]
#[test_case("[] as @m; emit(1) | @m:外:内(emit(2),_)",Kind::Type,"内",&[1]; "missing intermediate record")]
#[test_case("[['f',(x,y)=>emit(3)]] as @m; emit(1) | @m:f(item([],0))",Kind::Bounds,"item",&[1]; "argument fails before body")]
fn field_pipe_first_error(source: &str, kind: Kind, token: &str, order: &[i64]) {
    check_event_error(source, kind, token, order);
}

// The first closure returns the whole list. The second keeps the stop
// condition inside the same expression as the producer.
const PROJECTION: &str = "
    [['all', (xs,f)=>map(@xs,@f)],
     ['through', (xs,f,stop)=>map(@xs,@f) | take_until(@stop)]] as @ops;
    (x=>emit(int(@x))) as @read;
    (n=>emit(-@n)==-2) as @stop;";

#[test_case("@xs | map(@read) | take_until(@stop)", &[1,-1,2,-2]; "connected callbacks")]
#[test_case("@xs | @ops:through(@read,@stop)", &[1,-1,2,-2]; "stop in function")]
#[test_case("@stop | @ops:through(@xs,@read,_)", &[1,-1,2,-2]; "pipe predicate into function")]
#[test_case("@xs | @ops:all(@read) | take_until(@stop)", &[1,2,3,-1,-2]; "complete function result")]
#[test_case("@xs | map(@read) | take(2)", &[1,2,3]; "take reads the complete array")]
#[test_case("@xs | @ops:through(@read,{emit(9); @stop})", &[9,1,-1,2,-2]; "prepare predicate before traversal")]
fn callback_order_across_a_function_boundary(body: &str, order: &[i64]) {
    let source = format!("{PROJECTION} [1,2,3] as @xs; {body}");
    check_events(&source, Ok(Some(List([Int(1), Int(2)].into()))), order);
}

#[test_case("@xs | map(@read) | take_until(@stop)",true,&[1,-1,2,-2]; "stop before bad tail")]
#[test_case("@xs | @ops:through(@read,@stop)",true,&[1,-1,2,-2]; "stop inside wrapper")]
#[test_case("@xs | @ops:all(@read) | take_until(@stop)",false,&[1,2]; "bad tail before predicate")]
#[test_case("@xs | map(@read) | take(2)",false,&[1,2]; "bad tail before take")]
fn bad_tail_across_a_function_boundary(body: &str, success: bool, order: &[i64]) {
    let source = format!("{PROJECTION} [1,2,'坏'] as @xs; {body}");
    if success {
        check_events(&source, Ok(Some(List([Int(1), Int(2)].into()))), order);
    } else {
        check_event_error(&source, Kind::Type, "int", order);
    }
}

#[test_case("[] | map(0) | take_until({emit(9); x=>true})", &[]; "producer rejected before predicate")]
#[test_case("((xs,f,p)=>map(@xs,@f) | take_until(@p)) as @through; [] | @through(0,{emit(9); x=>true})", &[9]; "all arguments before wrapper body")]
#[test_case("((xs,f,p)=>map(@xs,@f) | take_until(@p())) as @through; [] | @through(0,()=>{emit(9); x=>true})", &[]; "defer predicate preparation with a closure")]
fn extracting_a_pipeline_can_move_argument_effects(source: &str, order: &[i64]) {
    check_event_error(source, Kind::Type, "map", order);
}

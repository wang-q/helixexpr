# 语言规范核验用例

[规范目录](README.md) · [如何判定一致](README.md#如何判定一致) · [运行一致性测试](../maintenance/README.md#复核命令)

每一行都是独立的程序。运行时只提供内置函数，不给命名输入、表格、会话或标准环境。
例如在这里检查 `version()` 会报 `UnknownName`，[hxe](../functions/environment.md) 已经注册了它，运行同一条表达式会得到版本号。
[静态导入](libraries.md)需要宿主提供多份源码。相关用例见 `tests/hosts/imports.rs` 和 `cli/tests/command/imports.rs`。

- **结果**行列出 `type` 返回的类型名和预期值。文本用双引号标明内容，浮点数区分正负零。
  程序没有返回值时用“无返回值”和 `—` 标记，此时没有可供 `type` 检查的值。
- **错误**行列出首次失败的阶段、错误类别和原始源码的 UTF-8 字节范围。从 0 开始，右端不计入。
  例如 `'中' + 1` 中的 `+` 占 `6..7`，汉字占三个字节。
- 读取 Markdown 源文件时，把表格内的 `\|` 还原为 `|`。这条规则同时适用于源码和预期文本。

[一致性测试](../../tests/conformance/main.rs)直接读取各组的表格。组号对应测试名中的 `ch01` 至 `ch15`。
嵌入宿主选择启用的[命名参数](../../tests/hosts/named_arguments.rs)另行核对，覆盖参数顺序、管道和错误位置。
需要观察语法树、调用次序或多次输入时，另见[语法](../../tests/conformance/syntax.rs)、[求值](../../tests/conformance/evaluation.rs)和[宿主](../../tests/conformance/hosts.rs)测试。

[01 词法](#01-词法) · [02 文法](#02-文法) · [03 值与类型](#03-值与类型) · [04 名称与绑定](#04-名称与绑定) · [05 求值](#05-求值) · [06 运算符](#06-运算符) · [07 函数](#07-函数) · [08 错误](#08-错误) · [09 资源限制](#09-资源限制) · [10 宿主与扩展](#10-宿主与扩展) · [11 定长数组解构](#11-定长数组解构) · [12 复合语句](#12-复合语句) · [13 字段函数管道](#13-字段函数管道) · [14 命名选项](#14-命名选项) · [15 函数全名与计数](#15-函数全名与计数)

## 01 词法

[源码与分词](syntax.md#源码与分词) · [名字和引用](syntax.md#名字和引用) · [数字](syntax.md#数字与正负号) · [文本](syntax.md#文本)

| 源码 | 阶段 | 类型或错误 | 值或范围 |
| --- | --- | --- | --- |
| `q({})` | 结果 | string | `"{}"` |
| `0012` | 结果 | int | `12` |
| `1.25E+02` | 结果 | float | `125.0` |
| `-1.abs()` | 语法 | Syntax | `2..3` |
| `str:len(q(\n))` | 结果 | int | `2` |
| `q(1+\(2\))` | 结果 | string | `"1+(2)"` |
| `q(左\|右)` | 结果 | string | `"左\|右"` |
| `(q=>@q(3))(x=>@x+1)` | 结果 | int | `4` |
| `seq(3)` | 检查 | UnknownName | `0..3` |
| `q(1+(2))` | 语法 | Syntax | `4..5` |
| `@01` | 语法 | Syntax | `0..3` |
| `@1and true` | 语法 | Syntax | `2..5` |
| `(价格2=>@价格2)(7)` | 结果 | int | `7` |

## 02 文法

[程序文法](syntax.md#程序) · [分组](operators.md#分组规则) · [乘方和前缀](operators.md#乘方和前缀) · [管道和绑定](syntax.md#管道和绑定)

| 源码 | 阶段 | 类型或错误 | 值或范围 |
| --- | --- | --- | --- |
| `2**3` | 语法 | Syntax | `2..3` |
| `2*3` | 结果 | int | `6` |
| `pow(2,3)` | 结果 | int | `8` |
| `pow(2,-2)` | 结果 | float | `0.25` |
| `pow(-9223372036854775808,0)` | 结果 | int | `1` |
| `-pow(9223372036854775808,0)` | 语法 | Overflow | `5..24` |
| `1==2==3` | 语法 | Syntax | `4..6` |
| `not 1 == 1 == true` | 语法 | Syntax | `11..13` |
| `1 == not 0 == 0` | 结果 | bool | `false` |
| `x=>@x as @a as @b` | 语法 | Syntax | `12..14` |
| `[1,]` | 语法 | Syntax | `3..4` |
| `(a,a)=>1` | 语法 | Duplicate | `3..4` |
| `{}` | 语法 | Syntax | `1..2` |
| `{中:1,中:2}` | 语法 | Syntax | `1..4` |
| `@r:@key` | 语法 | Syntax | `3..7` |
| `[["null",1]]:"null"` | 结果 | int | `1` |
| `[1,2] \| sum() as @n; @n` | 结果 | int | `3` |
| `1 as @z \| abs() as @a` | 语法 | Syntax | `16..18` |
| `1 \| abs() + 1` | 语法 | Syntax | `10..11` |

## 03 值与类型

[类型](values.md#值的集合) · [真假](operators.md#真假) · [数字文本](values.md#输入和数值转换) · [数值转换](../functions/numbers.md#int-和-float) · [文本表示](values.md#文本表示)

| 源码 | 阶段 | 类型或错误 | 值或范围 |
| --- | --- | --- | --- |
| `type(null)` | 结果 | string | `"null"` |
| `type([["id","001"]])` | 结果 | string | `"list"` |
| `[["x",null]]:x` | 结果 | null | `null` |
| `not []` | 结果 | bool | `true` |
| `not [["x",null]]` | 结果 | bool | `false` |
| `not NaN` | 结果 | bool | `false` |
| `not -0.0` | 结果 | bool | `true` |
| `type(1e0)` | 结果 | string | `"float"` |
| `str([true,null,-0.0,"中"])` | 结果 | string | `"[true,null,-0.0,\"中\"]"` |
| `type(date:parse("2000-01-01 00:00:00","%F %T"))` | 结果 | string | `"datetime"` |
| `type(x=>@x)` | 结果 | string | `"lambda"` |
| `round("9007199254740993")` | 求值 | Type | `0..5` |
| `abs("-3")` | 求值 | Type | `0..3` |
| `ceil("3.2")` | 求值 | Type | `0..4` |
| `sqrt(true)` | 求值 | Type | `0..4` |
| `pow("2",true)` | 求值 | Type | `0..3` |
| `abs(null)` | 求值 | Type | `0..3` |
| `pow(2,null)` | 求值 | Type | `0..3` |
| `pow(null,[])` | 求值 | Type | `0..3` |
| `pow([],null)` | 求值 | Type | `0..3` |
| `int("9007199254740993")` | 结果 | int | `9007199254740993` |
| `sqrt("9223372036854775808")` | 求值 | Type | `0..4` |
| `round(-1.5)` | 结果 | int | `-2` |
| `int("9223372036854775808")` | 求值 | Overflow | `0..3` |
| `int("9223372036854775808x")` | 求值 | Type | `0..3` |
| `sqrt("-9223372036854775809元")` | 求值 | Type | `0..4` |
| `round("+9223372036854775808 ")` | 求值 | Type | `0..5` |
| `int("9223372036854775808e-1")` | 结果 | int | `922337203685477632` |
| `int(NaN)` | 求值 | Domain | `0..3` |
| `int(Inf)` | 求值 | Overflow | `0..3` |
| `"2"+1` | 求值 | Type | `3..4` |

## 04 名称与绑定

[名字空间](evaluation.md#名字空间) · [引入绑定](evaluation.md#引入绑定) · [闭包](functions.md#闭包) · [模板引用](../functions/fmt.md#模板引用)

| 源码 | 阶段 | 类型或错误 | 值或范围 |
| --- | --- | --- | --- |
| `"y" as @x; [["x",1],[@x,2]] as @r; @r:x + lookup(@r,@x)` | 结果 | int | `3` |
| `10 as @x; (n=>@n+@x) as @f; 20 as @x; @f(1)` | 结果 | int | `11` |
| `3 as @x; @"x"` | 结果 | int | `3` |
| `1 as @true; @true` | 结果 | int | `1` |
| `(x=>@x) as @f; @f(2 as @x); @x` | 结果 | int | `2` |
| `map(null,(x=>@x) as @f); @f(3)` | 结果 | int | `3` |
| `map(null,first([x=>@x]) as @f); @f(3)` | 结果 | int | `3` |
| `1 as @x; map(null,@x+1 as @x); @x` | 结果 | int | `2` |
| `map(null,x=>(@x as @y)); @y` | 绑定 | UnknownName | `25..27` |
| `(x=>@x) as @f; @f(2,3)` | 检查 | Arity | `15..17` |
| `1 as @x; fmt("%(@x)",2 as @x)` | 结果 | string | `"1"` |
| `fmt("%(@x)",1 as @x)` | 绑定 | UnknownName | `7..9` |
| `map([1],x=>@x); @x` | 绑定 | UnknownName | `16..18` |
| `true and (1 as @x); @x` | 绑定 | UnknownName | `20..22` |
| `if(true,1 as @x,0); @x` | 绑定 | UnknownName | `20..22` |
| `@1` | 绑定 | Bounds | `0..2` |
| `1 as @f; @f(1)` | 求值 | Type | `9..11` |

## 05 求值

[求值顺序](evaluation.md#一次求值) · [条件选择与短路](operators.md#条件选择与短路) · [管道](functions.md#管道) · [高阶函数](../functions/higher-order.md#实参和回调何时执行)

| 源码 | 阶段 | 类型或错误 | 值或范围 |
| --- | --- | --- | --- |
| `if(true,1,missing())` | 检查 | UnknownName | `10..17` |
| `if(true,1,@missing)` | 绑定 | UnknownName | `10..18` |
| `if(true,1,int("bad"))` | 结果 | int | `1` |
| `false and int("bad")` | 结果 | bool | `false` |
| `int("bad") and false` | 求值 | Type | `0..3` |
| `[["x",1],["x",int("bad")]]:x` | 求值 | Type | `14..17` |
| `lookup(1,int("bad"))` | 求值 | Type | `9..12` |
| `default(1,int("bad"))` | 结果 | int | `1` |
| `map(null,int("bad"))` | 求值 | Type | `9..12` |
| `map(null,x=>int("bad"))` | 结果 | null | `null` |
| `map(1,int("bad"))` | 求值 | Type | `6..9` |
| `map(1,x=>int("bad"))` | 求值 | Type | `0..3` |
| `reduce(1,int("bad"),range(0,1,step=0))` | 求值 | Type | `9..12` |
| `reduce(1,0,range(0,1,step=0))` | 求值 | Domain | `11..16` |
| `if(true,null,map(null,int("bad")))` | 结果 | null | `null` |
| `reduce(null,4 as @n,@n+1 as @m); @m` | 结果 | int | `5` |
| `int("bad") \| if(true,1,_)` | 求值 | Type | `0..3` |
| `2 \| pow(3,_)` | 结果 | int | `9` |
| `std:pow \| if(false,_(1),0)` | 检查 | Arity | `20..21` |
| `std:abs \| if(false,_(1,bad=2),0)` | 检查 | UnknownName | `23..26` |
| `std:map \| if(true,_(null,std:pow),0)` | 检查 | Arity | `19..20` |
| `(std:window \| if(true,_([1,2,3],1,step=2),null))==[[1],[3]]` | 结果 | bool | `true` |
| `((std:map)([1,"bad"],std:int) \| take_until(x=>true))==[1]` | 结果 | bool | `true` |
| `((std:take_until)(map([1,"bad"],std:int),x=>true))==[1]` | 结果 | bool | `true` |
| `std:map as @m; ((@m([1,"bad"],std:int) \| take_until(x=>true))==[1])` | 结果 | bool | `true` |
| `std:take_until as @t; ((map([1,"bad"],std:int) \| @t(x=>true))==[1])` | 结果 | bool | `true` |
| `std:map as @m; std:take_while as @t; (([1,"bad"] \| @m(std:int) \| @t(x=>false))==[])` | 结果 | bool | `true` |
| `first([std:map])([1,"bad"],std:int) \| take_until(x=>true)` | 求值 | Type | `27..34` |
| `map([1,"bad"],std:int) as @ys; @ys \| take_until(x=>true)` | 求值 | Type | `14..21` |
| `10 \| max(2 \| pow(_,_))` | 结果 | int | `10` |
| `[1,2] \| map(_,x=>@x+count(_)) == [3,4]` | 语法 | Syntax | `30..32` |
| `([1,2] \| map(_,x=>@x+count(_))) == [3,4]` | 结果 | bool | `true` |
| `[1,2] \| map(x=>@x+count(_))` | 检查 | Arity | `8..11` |
| `(scan([1,2,"bad"],0,(a,x)=>@a+int(@x)) \| take_while(x=>@x<3))==[1]` | 结果 | bool | `true` |
| `([1,2,"bad"] \| scan(_,0,(a,x)=>@a+int(@x)) \| take_until(_,x=>@x>=3))==[1,3]` | 结果 | bool | `true` |
| `"中"; scan([1,2,"bad"],0,(a,x)=>@a+int(@x)) as @states; @states \| take_while(x=>@x<3)` | 求值 | Type | `36..39` |
| `([1,2,3,"bad"] \| map(x=>int(@x)) \| filter(_,x=>@x%2!=0) \| scan(0,(s,x)=>@s+@x) \| take_until(s=>@s>=4))==[1,4]` | 结果 | bool | `true` |
| `take_while(flat_map([1,"bad"],x=>[int(@x),@x*10]),x=>@x<10)==[1]` | 结果 | bool | `true` |
| `"中"; [1,2,"bad"] \| map(x=>int(@x)) as @values; @values \| take_until(x=>@x==2)` | 求值 | Type | `28..31` |
| `0 \| default(int("bad"))` | 结果 | int | `0` |
| `default(false,9)` | 结果 | bool | `false` |
| `default(null,int("bad"))` | 求值 | Type | `13..16` |
| `default(0,@missing)` | 绑定 | UnknownName | `10..18` |
| `default(null,2 as @x); @x` | 绑定 | UnknownName | `23..25` |
| `default(null,[]):city \| default("NA")` | 结果 | string | `"NA"` |
| `default([["city",""]],[]):city \| default("NA")` | 结果 | string | `""` |
| `default("oops",[]):city \| default("NA")` | 求值 | Type | `19..23` |

## 06 运算符

[算术](operators.md#算术) · [比较](operators.md#比较) · [逻辑和组合](operators.md#条件选择与短路)

| 源码 | 阶段 | 类型或错误 | 值或范围 |
| --- | --- | --- | --- |
| `1++2` | 语法 | Syntax | `1..3` |
| `1 + +2` | 结果 | int | `3` |
| `1--2` | 语法 | Syntax | `1..3` |
| `1 - -2` | 结果 | int | `3` |
| `(-9223372036854775808)%(-1)` | 结果 | int | `0` |
| `1%0` | 结果 | float | `NaN` |
| `1/(-0.0)` | 结果 | float | `-Inf` |
| `pow(-0.0,3)` | 结果 | float | `-0.0` |
| `pow(-2,63)` | 结果 | int | `-9223372036854775808` |
| `pow(2.0,3)` | 结果 | float | `8.0` |
| `pow(9007199254740993,1)` | 结果 | int | `9007199254740993` |
| `pow(3,34)==16677181699666569` | 结果 | bool | `true` |
| `pow(-1,9007199254740993)` | 结果 | int | `-1` |
| `pow(2,62)*2` | 求值 | Overflow | `9..10` |
| `-pow(-2,63)` | 求值 | Overflow | `0..1` |
| `str([pow(2,3),pow(2.0,3)])` | 结果 | string | `"[8,8.0]"` |
| `9223372036854775807+1` | 求值 | Overflow | `19..20` |
| `9007199254740993 > 9007199254740992.0` | 结果 | bool | `true` |
| `[["x",NaN]]==[["x",NaN]]` | 结果 | bool | `false` |
| `[["x",1],["y",2]]==[["y",2],["x",1]]` | 结果 | bool | `false` |
| `"10" lt "2"` | 语法 | Syntax | `5..7` |
| `"10" < "2"` | 求值 | Type | `5..6` |

## 07 函数

[数值](../functions/numbers.md) · [文本](../functions/text.md#文本参数的类型) · [截取与拼接](../functions/sequences.md) · [数组操作](../functions/collections.md) · [关联列表](values.md#关联列表) · [集合比较](operators.md#集合比较) · [高阶函数](../functions/higher-order.md#实参和回调何时执行) · [格式模板](../functions/fmt.md#格式模板) · [正则](../functions/regex.md) · [编码](../functions/text.md#编码和摘要) · [日期](../functions/datetime.md)

| 源码 | 阶段 | 类型或错误 | 值或范围 |
| --- | --- | --- | --- |
| `sum([1e16,1,-1e16])` | 结果 | float | `1.0` |
| `mean([1e308,1e308])` | 结果 | float | `1e308` |
| `str:substr("甲乙丙",-2.9,length=1)` | 求值 | Domain | `0..10` |
| `nth([1],3)` | 结果 | null | `null` |
| `count(str:split("中😀",""))` | 结果 | int | `2` |
| `len(range(0,0.3,step=0.1))` | 结果 | int | `3` |
| `contains([NaN],NaN)` | 结果 | bool | `true` |
| `assoc([["x",null],["x",1]],"x")==["x",null]` | 结果 | bool | `true` |
| `[["x",1],["x",2]]:x` | 结果 | int | `1` |
| `lookup([["x",1]],str:lower("X"))` | 结果 | int | `1` |
| `[["x",1]]:X` | 结果 | null | `null` |
| `assoc([],"x")` | 结果 | null | `null` |
| `lookup([["x",null]],"x")` | 结果 | null | `null` |
| `lookup([["x",1],[]],"x")` | 求值 | Type | `0..6` |
| `assoc([[1,2]],"1")` | 求值 | Type | `0..5` |
| `lookup([],1)` | 求值 | Type | `0..6` |
| `lookup(null,"x")` | 求值 | Type | `0..6` |
| `[["a",[["b",3]]]]:a:b` | 结果 | int | `3` |
| `sort([[["x",2]],[["x",1]]])==[[["x",1]],[["x",2]]]` | 结果 | bool | `true` |
| `sort([[["x",v=>@v]]])` | 求值 | Type | `0..4` |
| `map([],()=>1)` | 检查 | Arity | `0..3` |
| `map(null,(x,y)=>@x)` | 检查 | Arity | `0..3` |
| `map(null,first([(x,y)=>@x]))` | 结果 | null | `null` |
| `map([],first([(x,y)=>@x]))` | 求值 | Arity | `0..3` |
| `map(1,(x,y)=>@x)` | 检查 | Arity | `0..3` |
| `map(1,first([(x,y)=>@x]))` | 求值 | Type | `0..3` |
| `map(null,1)` | 结果 | null | `null` |
| `map([],1)` | 求值 | Type | `0..3` |
| `partition([],x=>int("bad"))==[[],[]]` | 结果 | bool | `true` |
| `partition([0,1,true],x=>@x)==[[1,true],[0]]` | 结果 | bool | `true` |
| `reduce(null,4,(x,y)=>@x+@y)` | 结果 | int | `4` |
| `reduce(null,42,1)` | 结果 | int | `42` |
| `reduce([],42,1)` | 求值 | Type | `0..6` |
| `reduce(null,42,int("bad"))` | 求值 | Type | `15..18` |
| `fmt("%(2)-%()",2,3)` | 结果 | string | `"3-2"` |
| `fmt("%(01)",1.5)` | 结果 | string | `"1.5"` |
| `fmt("%(:)",1.5)` | 结果 | string | `"1.500000"` |
| `fmt("%(:x)",-1)` | 结果 | string | `"ffffffffffffffff"` |
| `fmt("%(:.4x)",42)` | 结果 | string | `"002a"` |
| `fmt("%(:x)",1.5)` | 求值 | Syntax | `0..3` |
| `fmt("%(:x)","42")` | 求值 | Type | `0..3` |
| `fmt("%(:)",date:parse("2024-01-01 00:00:00","%F %T"))` | 求值 | Type | `0..3` |
| `"%(@x)" as @s; fmt(@s,1)` | 求值 | Syntax | `15..18` |
| `str:unbase64(str:base64("甲😀"))` | 结果 | string | `"甲😀"` |
| `str:regex_extract("b","(a)?b",group=1)` | 结果 | null | `null` |
| `str:regex_extract("ab","(a)(b)",group=2/2)` | 结果 | string | `"a"` |
| `str:regex_extract("ab","(a)(b)",group=-0.0)` | 结果 | string | `"ab"` |
| `str:regex_extract("ab","(a)(b)",group=1.7)` | 求值 | Domain | `0..17` |
| `"中"; str:regex_extract("ab","(a)(b)",group=-0.5)` | 求值 | Domain | `7..24` |
| `str:regex_extract("ab","(a)(b)",group=-1.0)` | 求值 | Bounds | `0..17` |
| `date:parse("2000-01-01","%F")` | 求值 | Domain | `0..10` |
| `date:parse("2024-02-29 01:02:03","%F %T")` | 结果 | datetime | `2024-02-29T01:02:03Z` |
| `date:from_rfc3339("2024-03-01T01:00:00+08:00")` | 结果 | datetime | `2024-02-29T17:00:00Z` |
| `date:format(date:from_rfc3339("2024-03-01T01:00:00+08:00"),"%F")` | 结果 | string | `"2024-02-29"` |
| `date:format("2024-03-01T01:00:00+08:00","%F")` | 求值 | Type | `0..11` |
| `date:from_rfc3339(null)` | 求值 | Type | `0..17` |
| `date:parse("0")` | 检查 | Arity | `0..10` |
| `date:parse("0","%s",x=1)` | 检查 | UnknownName | `20..21` |
| `map([],date:parse)` | 检查 | Arity | `0..3` |
| `date:format(date:from_rfc3339("2024-01-01T00:00:00Z"),"%Q")` | 求值 | Domain | `0..11` |
| `date:parse("2024-02-29","%F")` | 求值 | Domain | `0..10` |
| `date:from_rfc3339("2024-01-01T00:00:00+08:00") \| date:format("%F")` | 结果 | string | `"2023-12-31"` |
| `date:parse(date:format(date:from_rfc3339("1969-12-31T23:59:59Z"),"%s"),"%s")` | 结果 | datetime | `1969-12-31T23:59:59Z` |
| `"-1.250" \| date:parse("%s%.f")` | 结果 | datetime | `1969-12-31T23:59:59.250Z` |
| `date:make(2024,2,29)` | 结果 | datetime | `2024-02-29T00:00:00Z` |
| `date:make(1900,2,29)` | 求值 | Domain | `0..9` |
| `date:make(2024,2.5,29)` | 求值 | Domain | `0..9` |
| `date:make(2024,[2],29)` | 求值 | Type | `0..9` |
| `date:make(2024,2,29,1)` | 检查 | Arity | `0..9` |
| `date:days_in_month(1900,2)` | 结果 | int | `28` |
| `date:days_in_month(2000,2)` | 结果 | int | `29` |
| `date:days_in_month(2024,0)` | 求值 | Domain | `0..18` |
| `map([date:make(2021,1,3),date:make(2021,1,4)],date:weekday)==[7,1]` | 结果 | bool | `true` |
| `date:weekday(date:make(2024,2,29))` | 结果 | int | `4` |
| `date:weekday(null)` | 求值 | Type | `0..12` |
| `date:add_seconds(date:from_rfc3339("1969-12-31T23:59:59.250Z"),1)` | 结果 | datetime | `1970-01-01T00:00:00.250Z` |
| `date:add_seconds(date:from_rfc3339("2016-12-31T23:59:60.250Z"),-1)` | 结果 | datetime | `2016-12-31T23:59:59.250Z` |
| `date:add_seconds(date:from_rfc3339("2016-12-31T23:59:60.250Z"),1)` | 结果 | datetime | `2017-01-01T00:00:00.250Z` |
| `date:add_seconds(date:make(1970,1,1),1e20)` | 求值 | Overflow | `0..16` |
| `(date:from_rfc3339("2021-01-03T22:12:34Z") \| date:floor("week")) == date:make(2020,12,28)` | 结果 | bool | `true` |
| `date:floor(date:from_rfc3339("2024-03-01T01:04:05+08:00"),"hour")` | 结果 | datetime | `2024-02-29T17:00:00Z` |
| `date:floor(date:from_rfc3339("2021-01-03T22:12:34Z"),"quarter")` | 求值 | Domain | `0..10` |
| `date:floor(date:make(2024,1,1),"day")` | 结果 | datetime | `2024-01-01T00:00:00Z` |
| `group_by(["b","a","b"],x=>@x)==[["b",["b","b"]],["a",["a"]]]` | 结果 | bool | `true` |
| `group_by([],x=>1)==[]` | 结果 | bool | `true` |
| `group_by(null,x=>@x)` | 结果 | null | `null` |
| `group_by([1],x=>null)` | 求值 | Type | `0..8` |
| `group_by(["a"],(x,y)=>@x)` | 检查 | Arity | `0..8` |
| `scan([10,20,30],0,(a,x)=>@a+@x)==[10,30,60]` | 结果 | bool | `true` |
| `scan([],5,(a,x)=>int("bad"))==[]` | 结果 | bool | `true` |
| `scan(null,5,1)` | 结果 | null | `null` |
| `last(scan([1e16,1,-1e16],0,(a,x)=>@a+@x))` | 结果 | float | `0.0` |
| `scan([1,null],0,(a,x)=>@a+@x)` | 求值 | Type | `25..26` |
| `scan(null,5,x=>@x)` | 检查 | Arity | `0..4` |
| `any([1,"bad"],x=>int(@x)>0)` | 结果 | bool | `true` |
| `all([0,"bad"],x=>int(@x)>0)` | 结果 | bool | `false` |
| `any([],x=>@x)` | 结果 | bool | `false` |
| `all([],x=>@x)` | 结果 | bool | `true` |
| `any(null,x=>@x)` | 结果 | null | `null` |
| `all(null,x=>@x)` | 结果 | null | `null` |
| `any(["bad",1],x=>int(@x)>0)` | 求值 | Type | `17..20` |
| `any([1,int("bad")],x=>@x)` | 求值 | Type | `7..10` |
| `all([],(x,y)=>@x)` | 检查 | Arity | `0..3` |
| `min([null,2],[],3)` | 结果 | int | `2` |
| `max([null],[])` | 结果 | null | `null` |
| `min(x=>1,2)` | 求值 | Type | `0..3` |
| `max([2,x=>1])` | 求值 | Type | `0..3` |
| `min([date:parse("2024-02-29 18:00 +0000","%F %R %z"),null,date:parse("2024-03-01 01:00 +0800","%F %R %z")])` | 结果 | datetime | `2024-02-29T17:00:00Z` |
| `max(date:parse("2024-03-01 01:00 +0800","%F %R %z"),date:parse("2024-02-29 18:00 +0000","%F %R %z"))` | 结果 | datetime | `2024-02-29T18:00:00Z` |
| `min(date:parse("2000-01-01 00:00:00","%F %T"),5)` | 求值 | Type | `0..3` |
| `max(NaN,[date:parse("2000-01-01 00:00:00","%F %T")])` | 求值 | Type | `0..3` |
| `take(null,2)` | 结果 | null | `null` |
| `take(null,-1)` | 结果 | null | `null` |
| `drop(null,2)` | 结果 | null | `null` |
| `str:take("null",-1)` | 结果 | string | `"nul"` |
| `drop(null,NaN)` | 求值 | Domain | `0..4` |
| `str:contains(null,"ul")` | 求值 | Type | `0..12` |
| `str:contains("null",null)` | 求值 | Type | `0..12` |
| `str:contains(null,"")` | 求值 | Type | `0..12` |
| `not is_null(null) and not str:contains(null,"ul")` | 结果 | bool | `false` |
| `str:contains("","")` | 结果 | bool | `true` |
| `contains([null],null)` | 结果 | bool | `true` |
| `nth(null,2)` | 结果 | null | `null` |
| `null as @xs; nth(@xs,null)` | 求值 | Type | `13..16` |
| `nth(null,int("bad"))` | 求值 | Type | `9..12` |
| `replace_nth(null,999,42)` | 结果 | null | `null` |
| `replace_nth(null,"2",42)` | 求值 | Type | `0..11` |
| `slice(null,0,end=1e30)` | 求值 | Overflow | `0..5` |
| `grouped(null,0)` | 求值 | Domain | `0..7` |
| `join(null,1)` | 求值 | Type | `0..4` |
| `str:substr("甲乙丙",-2.0,length=1.0)` | 结果 | string | `"乙"` |
| `nth([10,20,30],2/2)` | 结果 | int | `20` |
| `"中"; nth([10,20,30],-0.9)` | 求值 | Domain | `7..10` |
| `[10,20,30] \| slice(0,end=1.7)` | 求值 | Domain | `13..18` |
| `grouped(null,1.7)` | 求值 | Domain | `0..7` |
| `chunk_by([1,1,2,1],x=>@x)==[[1,1],[2],[1]]` | 结果 | bool | `true` |
| `chunk_by([1,1.0,true,null,null],x=>@x)==[[1,1.0],[true],[null,null]]` | 结果 | bool | `true` |
| `chunk_by([],x=>int("bad"))==[]` | 结果 | bool | `true` |
| `chunk_by(null,x=>@x)` | 结果 | null | `null` |
| `chunk_by([1],x=>[y=>@y])` | 求值 | Type | `0..8` |
| `chunk_by([1],(x,y)=>@x)` | 检查 | Arity | `0..8` |
| `window([1,2,3,4],3)==[[1,2,3],[2,3,4]]` | 结果 | bool | `true` |
| `window([null],1.0)==[[null]]` | 结果 | bool | `true` |
| `window([1],2)==[]` | 结果 | bool | `true` |
| `window(null,2)` | 结果 | null | `null` |
| `window(null,0)` | 求值 | Domain | `0..6` |
| `window([],1.5)` | 求值 | Domain | `0..6` |
| `window([1,2,3,4,5,6],3,step=2)==[[1,2,3],[3,4,5]]` | 结果 | bool | `true` |
| `window([1,2,3,4,5],2,step=2)==[[1,2],[3,4]]` | 结果 | bool | `true` |
| `last(window([1,2,3,4,5],2,step=3.0))==[4,5]` | 结果 | bool | `true` |
| `window(null,2,step=0)` | 求值 | Domain | `0..6` |
| `"中"; window([],1,step=-1)` | 求值 | Domain | `7..13` |
| `window([1],1,step=1.5)` | 求值 | Domain | `0..6` |
| `window([1],1,step=null)` | 求值 | Type | `0..6` |
| `window([1,2,3,4,5],3,step=2)==[[1,2,3],[3,4,5]]` | 结果 | bool | `true` |
| `([1,2,3,4,5] \| window(3,step=2))==[[1,2,3],[3,4,5]]` | 结果 | bool | `true` |
| `window([1,2,3],1,step=0)` | 求值 | Domain | `0..6` |
| `[1,2,3] \| window(1,step=null)` | 求值 | Type | `10..16` |
| `window([1,2],1,1,step=2)` | 检查 | Arity | `0..6` |
| `window([1,2],1,size=2)` | 检查 | UnknownName | `15..19` |
| `window([1,2],step=2)` | 检查 | Arity | `0..6` |
| `frequency(["b","a","b"])==[["b",2],["a",1]]` | 结果 | bool | `true` |
| `frequency([1.0,1,true,null,null])==[[1.0,2],[true,1],[null,2]]` | 结果 | bool | `true` |
| `is_float(first(first(frequency([1.0,1]))))` | 结果 | bool | `true` |
| `last(first(frequency([NaN,NaN])))` | 结果 | int | `2` |
| `frequency([])==[]` | 结果 | bool | `true` |
| `frequency(null)` | 结果 | null | `null` |
| `frequency([[x=>@x]])` | 求值 | Type | `0..9` |
| `zip([1,2],[3],[null,4])==[[1,3,null]]` | 结果 | bool | `true` |
| `count(zip(null,[1]))` | 结果 | int | `0` |
| `"中"; first(zip(null,[],1))` | 求值 | Type | `13..16` |
| `(zip([1,2],[3,4]) \| map(p=>sum(@p)))==[4,6]` | 结果 | bool | `true` |
| `collect_by([1,2,1.0],x=>@x)==[[1,[1,1.0]],[2,[2]]]` | 结果 | bool | `true` |
| `type(first(first(collect_by([1.0,1],x=>@x))))` | 结果 | string | `"float"` |
| `(collect_by([[1,null],["1",null],[1.0,null]],x=>@x) \| map(g=>count(last(@g)))) == [2,1]` | 结果 | bool | `true` |
| `((x=>@x%2) \| collect_by([3,2,1,0],_)) == [[1,[3,1]],[0,[2,0]]]` | 结果 | bool | `true` |
| `count(collect_by([null,"",null],x=>@x))` | 结果 | int | `2` |
| `count(collect_by([float("NaN"),float("NaN")],x=>[@x]))` | 结果 | int | `1` |
| `count(collect_by([9007199254740993,9007199254740992.0],x=>@x))` | 结果 | int | `2` |
| `collect_by([],x=>int("bad"))==[]` | 结果 | bool | `true` |
| `collect_by(null,1)` | 结果 | null | `null` |
| `if(false,collect_by([],(x,y)=>@x),1)` | 检查 | Arity | `9..19` |
| `"中"; collect_by([0,1],x=>if(@x,[y=>@y],0))` | 求值 | Type | `7..17` |
| `collect_by([1,2],x=>if(@x==2,int("bad"),0))` | 求值 | Type | `29..32` |
| `lookup(collect_by(["a",1],x=>@x),"a")` | 求值 | Type | `0..6` |
| `take_until([3,1],x=>@x>=3)==[3]` | 结果 | bool | `true` |
| `take_until([1,2],x=>@x>=3)==[1,2]` | 结果 | bool | `true` |
| `take_until([1,null,2],x=>is_null(@x))==[1,null]` | 结果 | bool | `true` |
| `take_until(null,1)` | 结果 | null | `null` |
| `take_until([],1)` | 求值 | Type | `0..10` |
| `list(null)==[]` | 结果 | bool | `true` |
| `list("中😀")==["中😀"]` | 结果 | bool | `true` |
| `list(list([null,[1]]))==[null,[1]]` | 结果 | bool | `true` |
| `list(int("中"))` | 求值 | Type | `5..8` |
| `first("中😀")` | 求值 | Type | `0..5` |
| `last("中😀")` | 求值 | Type | `0..4` |
| `str:reverse("中😀")` | 结果 | string | `"😀中"` |
| `first("")` | 求值 | Type | `0..5` |
| `last("")` | 求值 | Type | `0..4` |
| `str:reverse("")` | 结果 | string | `""` |
| `date:year(date:make(2024,2,29))` | 结果 | int | `2024` |
| `date:month(date:make(2024,2,29))` | 结果 | int | `2` |
| `date:day(date:make(2024,2,29))` | 结果 | int | `29` |
| `date:day_of_year(date:make(2024,2,29))` | 结果 | int | `60` |
| `date:hour(date:make(2024,2,29))` | 结果 | int | `0` |
| `date:minute(date:from_rfc3339("2024-03-01T01:04:05.250+08:00"))` | 结果 | int | `4` |
| `date:second(date:from_rfc3339("2016-12-31T23:59:60.250Z"))` | 结果 | int | `60` |
| `date:second(date:from_rfc3339("2016-12-31T23:59:59.999999999Z"))` | 结果 | int | `59` |
| `map([date:make(2023,12,31),date:make(2024,1,1)],date:year)==[2023,2024]` | 结果 | bool | `true` |
| `"中"; date:day_of_year(null)` | 求值 | Type | `7..23` |
| `map([date:make(2024,2,29),null],date:day)` | 求值 | Type | `32..40` |
| `date:year(date:from_rfc3339("bad"))` | 求值 | Domain | `10..27` |
| `date:year(date:make(2024,2,29),zone=1)` | 检查 | UnknownName | `31..35` |
| `if(false,date:year(),42)` | 检查 | Arity | `9..18` |
| `if(false,date:year(null),42)` | 结果 | int | `42` |

## 08 错误

[失败阶段](diagnostics.md#失败阶段) · [错误类别](diagnostics.md#错误类别) · [源码位置](diagnostics.md#位置)

| 源码 | 阶段 | 类型或错误 | 值或范围 |
| --- | --- | --- | --- |
| `@订单:` | 语法 | Syntax | `8..8` |
| `@订单:价格` | 绑定 | UnknownName | `0..7` |
| `'中' + 1` | 求值 | Type | `6..7` |
| `[["x",1]]:a` | 结果 | null | `null` |
| `[1]:价格` | 求值 | Type | `4..10` |
| `[]:a:b` | 求值 | Type | `5..6` |
| `1 \| abs(3)` | 检查 | Arity | `4..7` |
| `(x=>@x)()` | 检查 | Arity | `7..8` |
| `(1)(3)` | 求值 | Type | `3..4` |
| `fmt("%(@01)")` | 检查 | Syntax | `7..10` |
| `fmt("%(0)",1)` | 求值 | Bounds | `0..3` |
| `map([1],x=>int("bad"))` | 求值 | Type | `11..14` |
| `1 / 0` | 结果 | float | `Inf` |
| `(x=>@x) as @f; if(true,1,@f())` | 检查 | Arity | `25..27` |
| `(x=>@x) as @__f; if(true,1,@__f())` | 结果 | int | `1` |
| `(x=>@x) as @__f; if(false,1,@__f())` | 求值 | Arity | `28..32` |
| `if(true,1,str:regex_match("x","["))` | 结果 | int | `1` |
| `if(false,1,str:regex_match("x","["))` | 求值 | Domain | `11..26` |

## 09 资源限制

[深度](diagnostics.md#深度) · [工作量和容量](diagnostics.md#工作量和容量) · [范围生成](../functions/collections.md#范围生成)

| 源码 | 阶段 | 类型或错误 | 值或范围 |
| --- | --- | --- | --- |
| `range(0,1000001)` | 求值 | Limit | `0..5` |
| `len(range(0,1000000))` | 求值 | Limit | `4..9` |
| `if(true,1,range(0,1000001))` | 结果 | int | `1` |
| `fmt("%(:.65536)",1.0)` | 求值 | Limit | `0..3` |
| `range(2,2,step=0)` | 求值 | Domain | `0..5` |
| `(f=>@f(@f)) as @loop; @loop(@loop)` | 求值 | Limit | `4..6` |
| `((self,n)=>if(@n==0,0,@self(@self,@n-1))) as @down; @down(@down,5)` | 结果 | int | `0` |
| `((self,n)=>if(@n==0,0,@self(@self,@n-1))) as @down; @down(@down,100)` | 求值 | Limit | `14..16` |
| `(x=>@x) as @f; count(map(range(0,97),i=>@f(@f)))` | 结果 | int | `97` |
| `str:len(fmt("%(:999996)中中",0))` | 求值 | Limit | `8..11` |
| `str:len(fmt("%(:.999996)","a"))` | 求值 | Limit | `8..11` |
| `str:len(fmt("%(:.999997)","a"))` | 求值 | Limit | `8..11` |
| `fmt("%(:999990)",0);str:regex_replace("a","a","$0")` | 求值 | Limit | `0..3` |
| `fmt("%(:999991)",0);str:regex_replace("a","a","$0")` | 求值 | Limit | `0..3` |
| `str:len(fmt("%(:999974)中中",0))` | 结果 | int | `999976` |
| `str:len(fmt("%(:999975)中中",0))` | 求值 | Limit | `8..11` |
| `str:len(fmt("%(:.999985)","a"))` | 结果 | int | `1` |
| `str:len(fmt("%(:.999986)","a"))` | 求值 | Limit | `8..11` |
| `fmt("%(:999974)",0);str:regex_replace("a","a","$0")` | 结果 | string | `"a"` |
| `fmt("%(:999975)",0);str:regex_replace("a","a","$0")` | 求值 | Limit | `20..37` |
| `fmt("%(:500001)",0) as @s; len(map([1,2,3],i=>@s))` | 结果 | int | `3` |
| `fmt("%(:500001)",0) as @s; str:len(@s)` | 结果 | int | `500001` |
| `fmt("%(:500001)",0) as @s; str:wordcount(@s)` | 求值 | Limit | `27..40` |
| `range(0,600000) as @a; len(@a)` | 结果 | int | `600000` |
| `len(reverse(range(0,600000)))` | 求值 | Limit | `4..11` |
| `len(reduce(range(0,96),null,(a,x)=>[@a]))` | 结果 | int | `1` |
| `len(reduce(range(0,97),null,(a,x)=>[@a]))` | 求值 | Limit | `35..36` |
| `len(scan(range(0,96),null,(a,x)=>[@a]))` | 求值 | Limit | `4..8` |
| `first(window(range(0,2000),1000))` | 求值 | Limit | `6..12` |
| `count(zip(range(0,199998),range(0,199998)))` | 结果 | int | `199998` |
| `first(zip(range(0,199999),range(0,199999)))` | 求值 | Limit | `6..9` |
| `len(range(0,999987)); date:floor(date:make(2024,1,1),"day")` | 结果 | datetime | `2024-01-01T00:00:00Z` |
| `len(range(0,999988)); date:floor(date:make(2024,1,1),"day")` | 求值 | Limit | `22..32` |
| `len(range(0,999987)); date:floor(date:make(2024,1,1),"天")` | 求值 | Domain | `22..32` |
| `len(range(0,999988)); date:floor(date:make(2024,1,1),"天")` | 求值 | Limit | `22..32` |

## 10 宿主与扩展

[注册表](functions.md#核心和注册表) · [标准环境](../functions/environment.md) · [表格输入](rows.md#表格输入) · [会话](rows.md#会话) · [有宿主输入和回调的专项测试](../../tests/conformance/hosts.rs)

| 源码 | 阶段 | 类型或错误 | 值或范围 |
| --- | --- | --- | --- |
| `version()` | 检查 | UnknownName | `0..7` |
| `date:now()` | 检查 | UnknownName | `0..8` |
| `now()` | 检查 | UnknownName | `0..3` |
| `if(true,1,print(2))` | 检查 | UnknownName | `10..15` |
| `q(1+2)` | 结果 | string | `"1+2"` |
| `q (1+2)` | 检查 | UnknownName | `0..1` |
| `@__index` | 绑定 | UnknownName | `0..8` |
| `default(@__x,0) as @__x` | 绑定 | UnknownName | `8..12` |
| `1 as @__x; @__x` | 结果 | int | `1` |
| `null` | 结果 | null | `null` |
| `null;` | 结果 | 无返回值 | `—` |
| `1 as @__x; @__x;` | 结果 | 无返回值 | `—` |
| `1 as @__x; @__x; null` | 结果 | null | `null` |
| `abs();` | 检查 | Arity | `0..3` |
| `@missing;` | 绑定 | UnknownName | `0..8` |
| `int("bad");` | 求值 | Type | `0..3` |
| `if(true,2 as @x,@x); @x` | 绑定 | UnknownName | `16..18` |

## 11 定长数组解构

[形参与绑定目标](syntax.md#名字形参和调用) · [定长数组解构](evaluation.md#定长数组解构) · [Lambda 参数](functions.md#lambda-参数)

| 源码 | 阶段 | 类型或错误 | 值或范围 |
| --- | --- | --- | --- |
| `map([[2,5]], [x,y]=>@x*@y) == [10]` | 结果 | bool | `true` |
| `[2,5] as [@x,@y]; @x*@y` | 结果 | int | `10` |
| `[null,2] as [@x,@y]; is_null(@x) and @y==2` | 结果 | bool | `true` |
| `[2,5] as [@x,@y] \| sum()` | 结果 | int | `7` |
| `if(true,1,[3] as [@x,@y])` | 结果 | int | `1` |
| `any([[2,5],[1]], [x,y]=>@x==2)` | 结果 | bool | `true` |
| `[]=>0` | 语法 | Syntax | `1..2` |
| `[1] as [@x,]` | 语法 | Syntax | `11..12` |
| `[1] as [@1]` | 语法 | Syntax | `8..10` |
| `((n,[x,n])=>0)(1,[2,3])` | 语法 | Duplicate | `7..8` |
| `if(true,1,[1,2] as [@x,@x])` | 语法 | Duplicate | `23..25` |
| `map([[2,5]], (x,y)=>@x*@y)` | 检查 | Arity | `0..3` |
| `if(true,1,([x,y]=>@missing)([3]))` | 绑定 | UnknownName | `18..26` |
| `map([[2]], [价,量]=>0)` | 求值 | Type | `11..20` |
| `["茶"] as [@品名,@数量]` | 求值 | Type | `11..28` |
| `[2,5,8] as [@x,@y]` | 求值 | Type | `11..18` |
| `null as [@x,@y]` | 求值 | Type | `8..15` |
| `([x,y]=>0)(3)` | 求值 | Type | `1..6` |
| `([x,y]=>@x*@y)([null,2])` | 求值 | Type | `10..11` |
| `(([x,y],n)=>0)([1],int("bad"))` | 求值 | Type | `19..22` |

## 12 复合语句

[文法](syntax.md#程序) · [复合语句](evaluation.md#复合语句) · [闭包](functions.md#闭包)

| 源码 | 阶段 | 类型或错误 | 值或范围 |
| --- | --- | --- | --- |
| `{1}` | 结果 | int | `1` |
| `{ 1; 2 }` | 结果 | int | `2` |
| `{ 1; 2; }` | 结果 | null | `null` |
| `{ 1; 2 };` | 结果 | 无返回值 | `—` |
| `1 + { 2; 3 } * 4` | 结果 | int | `13` |
| `[1,{ 2; },3] == [1,null,3]` | 结果 | bool | `true` |
| `{ 1; } \| is_null()` | 结果 | bool | `true` |
| `{ [["id",7]] }:id` | 结果 | int | `7` |
| `10 as @x; { @x+1 as @x; @x } + @x` | 结果 | int | `21` |
| `{ 2 as @x; [@x,@x+1] } as [@a,@b]; @a*@b` | 结果 | int | `6` |
| `{ 2 as @a; x => @x + @a }(3)` | 结果 | int | `5` |
| `map([2],x=>{ @x+1 as @y; @y*@y }) == [9]` | 结果 | bool | `true` |
| `if(true,7,{"x":"y"})` | 结果 | int | `7` |
| `2 as @x; fmt({ "%(@x)" })` | 结果 | string | `"2"` |
| `{ ; }` | 语法 | Syntax | `2..3` |
| `{ 1;; 2 }` | 语法 | Syntax | `4..5` |
| `{ 1` | 语法 | Syntax | `3..3` |
| `if(true,1,{})` | 语法 | Syntax | `11..12` |
| `if(true,3,{ abs() })` | 检查 | Arity | `12..15` |
| `if(false,map([],{ (x,y) => @x }),42)` | 检查 | Arity | `9..12` |
| `{ 1 as @x; }; @x` | 绑定 | UnknownName | `14..16` |
| `if(true,3,{ @missing })` | 绑定 | UnknownName | `12..20` |
| `fmt({ 2 as @x; "%(@x)" })` | 求值 | Syntax | `0..3` |
| `{"x":"y"}` | 求值 | Type | `5..8` |
| `{ "中"; 1+"坏"; 7 }` | 求值 | Type | `10..11` |
| `1 as @x; [(2 as @x),@x] == [2,2]` | 结果 | bool | `true` |
| `1 as @x; [{2 as @x},@x] == [2,1]` | 结果 | bool | `true` |
| `(x => { @x } + 1)(2)` | 结果 | int | `3` |
| `(x => { @x }) as @f; @f(2)` | 结果 | int | `2` |
| `x=>{@x} as @f; @f(2)` | 绑定 | UnknownName | `15..17` |
| `true \| if({ 1; 2 },3)` | 结果 | int | `2` |
| `0 \| if(true,{ _+1 },3)` | 结果 | int | `1` |
| `1 \| if({ _; 1 },2)` | 检查 | Arity | `4..6` |
| `map([1,2,"bad"],x=>int(@x)) \| take_until({_},x=>@x==2) == [1,2]` | 语法 | Syntax | `55..57` |
| `(map([1,2,"bad"],x=>int(@x)) \| take_until({_},x=>@x==2)) == [1,2]` | 结果 | bool | `true` |
| `map([1,2,"bad"],x=>int(@x)) \| take_until({0; _},x=>@x==2)` | 求值 | Type | `19..22` |

## 13 字段函数管道

[管道和绑定](syntax.md#管道和绑定) · [调用字段中的函数](functions.md#调用字段中的函数) · [错误位置](diagnostics.md#位置)

| 源码 | 阶段 | 类型或错误 | 值或范围 |
| --- | --- | --- | --- |
| `[["f",x=>@x+1]] as @m; 2 \| @m:f()` | 结果 | int | `3` |
| `[["f",(x,y)=>@x-@y]] as @m; 7 \| @m:f(2)` | 结果 | int | `5` |
| `[["f",(x,y)=>@x-@y]] as @m; 7 \| @m:f(2,_)` | 结果 | int | `-5` |
| `[["+",(x,y)=>@x+@y]] as @m; 3 \| @m:"+"(_,_)` | 结果 | int | `6` |
| `[["列",[["取 首",x=>first(@x)]]]] as @库; [null] \| @库:列:"取 首"()` | 结果 | null | `null` |
| `[["abs",x=>@x]] as @m; -2 \| @m:abs() \| str()` | 结果 | string | `"-2"` |
| `[["f",x=>y=>@x-@y]] as @m; (7 \| @m:f())(2)` | 结果 | int | `5` |
| `(m=>2 \| @m:f())([["f",x=>@x*2]])` | 结果 | int | `4` |
| `1 \| @库:转换` | 语法 | Syntax | `15..15` |
| `1 \| @m:f()()` | 语法 | Syntax | `10..11` |
| `1 \| @m:f():x` | 语法 | Syntax | `10..11` |
| `if(false,1 \| @m:f(abs()),2)` | 检查 | Arity | `18..21` |
| `if(false,1 \| @m:f(),2)` | 绑定 | UnknownName | `13..15` |
| `[] as @m; 1 \| @m:缺()` | 求值 | Type | `20..21` |
| `1 as @m; 1 \| @m:键(2)` | 求值 | Type | `16..19` |
| `[["f",x=>@x]] as @m; 1 \| @m:f(2)` | 求值 | Arity | `29..30` |

## 14 命名选项

[调用约定](functions.md#调用约定) · [声明命名选项](functions.md#声明命名选项) · [函数签名](../functions/README.md)

| 源码 | 阶段 | 类型或错误 | 值或范围 |
| --- | --- | --- | --- |
| `range(0,6,step=2)==[0,2,4]` | 结果 | bool | `true` |
| `(4 \| range(0,_))==[0,1,2,3]` | 结果 | bool | `true` |
| `(2 \| slice([1,2,3],0,end=_))==[1,2]` | 结果 | bool | `true` |
| `str:substr("上海",1,length=1)` | 结果 | string | `"海"` |
| `str:truncate("abcd",3,suffix="…")` | 结果 | string | `"ab…"` |
| `str:truncate("abc",2)` | 结果 | string | `".."` |
| `str:truncate("上海",0)` | 结果 | string | `""` |
| `str:truncate("上海",1)` | 结果 | string | `"."` |
| `str:truncate("上海",1,suffix="甲乙")` | 结果 | string | `"甲"` |
| `str:truncate("上海",2)` | 结果 | string | `"上海"` |
| `str:truncate("a",2,suffix=1)` | 求值 | Type | `0..12` |
| `str:truncate("a",-1,suffix=1)` | 求值 | Type | `0..12` |
| `str:truncate("a",-1)` | 求值 | Bounds | `0..12` |
| `str:regex_extract("x42","x([0-9]+)",group=1)` | 结果 | string | `"42"` |
| `((x,factor=2)=>@x*@factor)(3)` | 结果 | int | `6` |
| `((x,factor=2)=>@x*@factor) as @f; 3 \| @f(factor=4)` | 结果 | int | `12` |
| `((a=2,b=@a+1)=>@b)(a=7)` | 结果 | int | `8` |
| `((a=int("错"))=>@a)(a=null)` | 结果 | null | `null` |
| `((a=2,b=3)=>@a-@b)(b=5,a=6)` | 结果 | int | `1` |
| `(([x,y],n=@x+@y)=>@n)([2,3])` | 结果 | int | `5` |
| `7 as @a; ((a=@a)=>@a) as @f; 9 as @a; @f()` | 结果 | int | `7` |
| `map([1,2],(x,n=@x+1)=>@n)==[2,3]` | 结果 | bool | `true` |
| `[["f",(x,n=1)=>@x+@n]] as @m; 3 \| @m:f(4,n=_)` | 结果 | int | `7` |
| `first([(x,n=1)=>@x+@n])(3,n=4)` | 结果 | int | `7` |
| `if(false,0(1,bad=2),42)` | 结果 | int | `42` |
| `range(4)` | 检查 | Arity | `0..5` |
| `range(0,6,2)` | 检查 | Arity | `0..5` |
| `window([1,2],1,2)` | 检查 | Arity | `0..6` |
| `slice([],0,1)` | 检查 | Arity | `0..5` |
| `str:substr("甲",0,1)` | 检查 | Arity | `0..10` |
| `str:truncate("abc",2,"")` | 检查 | Arity | `0..12` |
| `str:regex_extract("a","a",0)` | 检查 | Arity | `0..17` |
| `slice([1,2],0,end=null)` | 求值 | Type | `0..5` |
| `str:substr("ab",1,length=null)` | 求值 | Type | `0..10` |
| `((x,y=2)=>@x) as @f; @f(1,2)` | 检查 | Arity | `21..23` |
| `((x,y=2)=>@x) as @f; @f(1,x=2)` | 检查 | UnknownName | `26..27` |
| `if(false,((x=1)=>1)(错=2),42)` | 检查 | UnknownName | `20..23` |
| `(x=1,y)=>0` | 语法 | Syntax | `5..6` |
| `([x,y],x=1)=>0` | 语法 | Duplicate | `7..8` |
| `if(false,@f(甲=1,甲=2),0)` | 语法 | Duplicate | `18..21` |
| `@f(甲=2,3)` | 语法 | Syntax | `9..10` |
| `((a=abs())=>0)(a=1)` | 检查 | Arity | `4..7` |
| `((a=@外)=>0)(a=1)` | 绑定 | UnknownName | `4..8` |
| `((a=2 as @t,b=@t)=>0)()` | 绑定 | UnknownName | `14..16` |
| `first([(a=1)=>@a])(错=2)` | 求值 | UnknownName | `19..22` |
| `((a=int("错"))=>0)()` | 求值 | Type | `4..7` |
| `((a=1)=>0)(a=int("错"))` | 求值 | Type | `13..16` |
| `abs(-2,x=1)` | 检查 | UnknownName | `7..8` |
| `window([1,2],size=2)` | 检查 | Arity | `0..6` |
| `window([],1,bad=abs())` | 检查 | Arity | `16..19` |
| `missing(错=1)` | 检查 | UnknownName | `0..7` |
| `missing(错=1,错=2)` | 语法 | Duplicate | `14..17` |
| `1 \| abs(错=_)` | 检查 | Arity | `4..7` |
| `first([x=>@x])(错=1)` | 求值 | Arity | `14..15` |
| `((x,a=1,b=2,c=3)=>@x+@a*100+@b*10+@c) as @f; @f(0,c=7)` | 结果 | int | `127` |
| `((x,a=1,b=2,c=3)=>@a+@b+@c)(0,c=4 as @z,a=@z+1)` | 结果 | int | `11` |
| `((x,a=1,b=2,c=3)=>@x+@a+@b+@c) as @f; 7 \| @f(0,c=_,a=2)` | 结果 | int | `11` |
| `first([(x,a=1,b=2,c=3)=>@c])(0,c=null)` | 结果 | null | `null` |

## 15 函数全名与计数

[注册函数的全名](functions.md#注册函数的全名) · [名字空间](evaluation.md#名字空间) · [长度和空值](../functions/sequences.md#长度和空值) · [UTF-8 字节数](../functions/text.md#strbyte_len) · [查找、截取和拼接](../functions/sequences.md#contains) · [反转](../functions/collections.md#flatten-和-reverse) · [回调检查](../functions/higher-order.md#实参和回调何时执行)

[数值与日期时间极值](../functions/numbers.md#min-和-max) · [文本比较](../functions/text.md#文本比较) · [文本极值](../functions/text.md#strmin-和-strmax) · [逐项处理与截取](functions.md#逐项处理与截取)

| 源码 | 阶段 | 类型或错误 | 值或范围 |
| --- | --- | --- | --- |
| `std:abs(-2)` | 结果 | int | `2` |
| `map([-2,3],std:abs)==[2,3]` | 结果 | bool | `true` |
| `(std:abs)(-2)` | 结果 | int | `2` |
| `std:range as @f; @f(0,5,step=2)==[0,2,4]` | 结果 | bool | `true` |
| `first([std:slice])([1,2,3],1,end=2)==[2]` | 结果 | bool | `true` |
| `std:if(true,42,item([],0))` | 结果 | int | `42` |
| `0 \| std:default(int("错"))` | 结果 | int | `0` |
| `"上海" \| str:len()` | 结果 | int | `2` |
| `"👩‍💻" \| str:len(_)` | 结果 | int | `3` |
| `[["len",x=>9]] as @str; @str:len("上海")+str:len("上海")` | 结果 | int | `11` |
| `len(null)` | 结果 | int | `0` |
| `std:len([])` | 结果 | int | `0` |
| `len([null])` | 结果 | int | `1` |
| `len([[1,2]])` | 结果 | int | `1` |
| `len("")` | 结果 | int | `1` |
| `std:len("上海")` | 结果 | int | `1` |
| `len(123)` | 结果 | int | `1` |
| `len(true)` | 结果 | int | `1` |
| `len(x=>int("错"))` | 结果 | int | `1` |
| `len(str:len)` | 结果 | int | `1` |
| `map([null,[],[null],"上海",123,[1,2]],std:len)==[0,0,1,1,1,2]` | 结果 | bool | `true` |
| `map(["上海",""],str:len)==[2,0]` | 结果 | bool | `true` |
| `map([-2],abs)` | 语法 | Syntax | `9..12` |
| `1 \| std:abs` | 语法 | Syntax | `11..11` |
| `true or str:missing` | 检查 | UnknownName | `8..19` |
| `str:len()` | 检查 | Arity | `0..7` |
| `map([],std:pow)` | 检查 | Arity | `0..3` |
| `std:if` | 检查 | Type | `0..6` |
| `std:concat` | 检查 | Type | `0..10` |
| `str:len(null)` | 求值 | Type | `0..7` |
| `count("上海")` | 求值 | Type | `0..5` |
| `is_empty(null)` | 结果 | bool | `true` |
| `is_empty([])` | 结果 | bool | `true` |
| `is_empty([null])` | 结果 | bool | `false` |
| `std:is_empty("")` | 结果 | bool | `false` |
| `is_empty(std:abs)` | 结果 | bool | `false` |
| `str:is_empty("")` | 结果 | bool | `true` |
| `str:is_empty(null)` | 求值 | Type | `0..12` |
| `take(["上海","北京"],1)==["上海"]` | 结果 | bool | `true` |
| `take("上海",1)` | 求值 | Type | `0..4` |
| `"中😀文" \| str:take(-1)` | 结果 | string | `"中😀"` |
| `str:take(123,1)` | 求值 | Type | `0..8` |
| `"中😀文" \| str:drop(_,-2)` | 结果 | string | `"😀文"` |
| `drop("上海",1)` | 求值 | Type | `0..4` |
| `str:drop(null,1)` | 求值 | Type | `0..8` |
| `map(["上海","北京"],str:reverse)==["海上","京北"]` | 结果 | bool | `true` |
| `reverse("上海")` | 求值 | Type | `0..7` |
| `str:reverse(["上海"])` | 求值 | Type | `0..11` |
| `contains(["上海"],"上")` | 结果 | bool | `false` |
| `str:contains("上海","上")` | 结果 | bool | `true` |
| `contains("上海","上")` | 求值 | Type | `0..8` |
| `contains(null,1)` | 求值 | Type | `0..8` |
| `str:contains("123",1)` | 求值 | Type | `0..12` |
| `concat(null,[1],null,[2])==[1,2]` | 结果 | bool | `true` |
| `concat(null,null)==[]` | 结果 | bool | `true` |
| `concat("上","海")` | 求值 | Type | `0..6` |
| `str:concat("上","海",str(1))` | 结果 | string | `"上海1"` |
| `str:concat("上",null)` | 求值 | Type | `0..10` |
| `str:concat` | 检查 | Type | `0..10` |
| `(std:map)(null,std:pow)` | 检查 | Arity | `9..10` |
| `if(false,(std:map)([],std:pow),7)` | 检查 | Arity | `18..19` |
| `std:map as @筛; "中"; [] \| @筛(std:pow)` | 检查 | Arity | `29..33` |
| `std:pow \| map(null,_)` | 检查 | Arity | `10..13` |
| `(std:reduce)(null,9,std:abs)` | 检查 | Arity | `12..13` |
| `first([std:map])(null,std:pow)` | 结果 | null | `null` |
| `(std:map)(null,first([std:pow]))` | 结果 | null | `null` |
| `partition(["","上海","a"],str:len)==[["上海","a"],[""]]` | 结果 | bool | `true` |
| `upper(true)` | 检查 | UnknownName | `0..5` |
| `map(["a"],std:upper)` | 检查 | UnknownName | `10..19` |
| `char_len("中")` | 检查 | UnknownName | `0..8` |
| `str:upper(true)` | 求值 | Type | `0..9` |
| `str:trim(123)` | 求值 | Type | `0..8` |
| `"中"; str:lower(null)` | 求值 | Type | `7..16` |
| `str:upper(str(true))` | 结果 | string | `"TRUE"` |
| `map(["ß","中"],str:upper)==["SS","中"]` | 结果 | bool | `true` |
| `" a,b " \| str:trim() \| str:split(",") \| join("-")` | 结果 | string | `"a-b"` |
| `std:join([true,null,3],",")` | 结果 | string | `"true,,3"` |
| `str:byte_len("上海")` | 结果 | int | `6` |
| `"中😀" \| str:byte_len(_)` | 结果 | int | `7` |
| `map(["","abc","👩‍💻"],str:byte_len)==[0,3,11]` | 结果 | bool | `true` |
| `"中"; str:byte_len(null)` | 求值 | Type | `7..19` |
| `min("10","2")` | 求值 | Type | `0..3` |
| `"中"; std:max(true,false)` | 求值 | Type | `7..14` |
| `min(int("10"),int("2"))` | 结果 | int | `2` |
| `str:min("10","2")` | 结果 | string | `"10"` |
| `"10" \| str:max("2",_)` | 结果 | string | `"2"` |
| `str:min("中文","中")` | 结果 | string | `"中"` |
| `str:min("a","")` | 结果 | string | `""` |
| `str:max("a",2)` | 求值 | Type | `0..7` |
| `"中"; str:max("x",null)` | 求值 | Type | `7..14` |
| `if(false,str:min("a"),0)` | 检查 | Arity | `9..16` |
| `reduce(["S03","S01","S04"],"S05",str:min)` | 结果 | string | `"S01"` |
| `scan(["10","2","12"],"",str:max)==["10","2","2"]` | 结果 | bool | `true` |
| `reduce(["中",null],"文",str:min)` | 求值 | Type | `26..33` |
| `str:lt("10","2")` | 结果 | bool | `true` |
| `str:le("中","中")` | 结果 | bool | `true` |
| `"文" \| str:gt("文字")` | 结果 | bool | `false` |
| `"a" \| str:ge("b",_)` | 结果 | bool | `true` |
| `str:ne("A","a")` | 结果 | bool | `true` |
| `str:eq(str(10),"10")` | 结果 | bool | `true` |
| `10 == "10"` | 结果 | bool | `false` |
| `str:eq(10,"10")` | 求值 | Type | `0..6` |
| `"中"; str:ne("a",null)` | 求值 | Type | `7..13` |
| `str:lt as @cmp; @cmp("10","2")` | 结果 | bool | `true` |
| `"中"; str:ge as @cmp; @cmp(true,"a")` | 求值 | Type | `7..13` |
| `if(false,str:eq("a"),0)` | 检查 | Arity | `9..15` |
| `len(range(0,999991)); std:map as @映; map([],x=>0) \| @映(_,x=>0) \| take_until(x=>true)` | 求值 | Limit | `54..58` |
| `std:take_until as @t; map([0],x=>reduce(range(0,96),null,(a,i)=>[@a])) \| @t(x=>true)` | 求值 | Limit | `0..14` |
| `std:take_while as @t; map([0],x=>reduce(range(0,96),null,(a,i)=>[@a])) \| @t(x=>false) \| count()` | 结果 | int | `0` |

# HelixExpr 表达式速查

[规范目录](README.md) · [读懂一条管道](README.md#读懂一条管道) · [函数索引](../functions/README.md) · [完整示例](../examples/README.md#按主题选示例)

点小节标题查规则。在[在线速查](https://wang-q.github.io/helixexpr/library.html#reference)中可以按函数名或表达式搜索，点击结果即可试算。
类型列沿用浏览器显示的名称。例如 `type(null)` 的结果是文本 `"null"`，所以类型写 `Text`。
hxe 显示文本时省略引号，数组还可能分成多列，详见[输出规则](../cli/output.md#输出文本和各模式)。

[值和类型](#值和类型) · [名字和函数](#名字和函数) · [运算符和条件](#运算符和条件) · [调用和管道](#调用和管道) · [数值与统计](#数值与统计) · [文本与时间](#文本与时间) · [格式化](#格式化) · [数组和排序](#数组和排序)

## 值和类型

[数字与布尔值](#数字与布尔值) · [文本和引号](#文本和引号) · [数组与空值](#数组与空值) · [类型判断](#类型判断)

### [数字与布尔值](values.md#整数和浮点数)

| 表达式 | 类型 | 结果 |
| --- | --- | --- |
| `0` | Int | `0` |
| `42` | Int | `42` |
| `1e6` | Float | `1000000.0` |
| `-10` | Int | `-10` |
| `3.14` | Float | `3.14` |
| `-0.5` | Float | `-0.5` |
| `10.0` | Float | `10.0` |
| `1e10` | Float | `10000000000.0` |
| `2.5e-3` | Float | `0.0025` |
| `-1.5E+6` | Float | `-1500000.0` |
| `true` | Bool | `true` |
| `false` | Bool | `false` |

### [文本和引号](syntax.md#文本)

| 表达式 | 类型 | 结果 |
| --- | --- | --- |
| `"hello"` | Text | `"hello"` |
| `'hello'` | Text | `"hello"` |
| `q(He said "It is ok!")` | Text | `"He said \"It is ok!\""` |
| `q(it's a 'test')` | Text | `"it's a 'test'"` |
| `q(say "hello")` | Text | `"say \"hello\""` |
| `q(it's ok)` | Text | `"it's ok"` |

### [数组与空值](values.md#空值空文本和空数组)

| 表达式 | 类型 | 结果 |
| --- | --- | --- |
| `[1, 2, 3]` | List | `[1, 2, 3]` |
| `["a", "b", "c"]` | List | `["a", "b", "c"]` |
| `[1, "two", true, null]` | List | `[1, "two", true, null]` |
| `[[1, 2], [3, 4]]` | List | `[[1, 2], [3, 4]]` |
| `[]` | List | `[]` |
| `list(null)` | List | `[]` |
| `list([null])` | List | `[null]` |
| `list("")` | List | `[""]` |
| `list("上海")` | List | `["上海"]` |
| `str:split("上海","")` | List | `["上", "海"]` |

### [类型判断](values.md#类型判断)

| 表达式 | 类型 | 结果 |
| --- | --- | --- |
| `is_empty([])` | Bool | `true` |
| `is_empty("")` | Bool | `false` |
| `str:is_empty("")` | Bool | `true` |
| `type(null)` | Text | `"null"` |
| `type([["x",1]])` | Text | `"list"` |
| `is_null(nth([],0))` | Bool | `true` |
| `is_int(1.0)` | Bool | `false` |
| `is_float(1.0)` | Bool | `true` |
| `is_numeric("001")` | Bool | `false` |
| `is_bool(false)` | Bool | `true` |
| `is_string("001")` | Bool | `true` |
| `is_list([])` | Bool | `true` |

## 名字和函数

`as @x` 给值取名，`@x` 读取这个值。要试用 [`@1`、`@0`](rows.md#表格输入) 读取表格，或观察[跨行变量](rows.md#跨行变量)怎样更新，可以[在网页里模拟几行输入](troubleshooting.md#模拟逐行输入)。

### [取名与遮蔽](evaluation.md#引入绑定)

| 表达式 | 类型 | 结果 |
| --- | --- | --- |
| `3 as @x; @x * 2` | Int | `6` |
| `3 as @x; @x + 1 as @x; @x` | Int | `4` |
| `[1,2,3] as @xs; [first(@xs),last(@xs)]` | List | `[1, 3]` |

### [复合语句](evaluation.md#复合语句)

| 表达式 | 类型 | 结果 |
| --- | --- | --- |
| `1 as @x; [{ 2 as @x; @x * 3 }, @x]` | List | `[6, 1]` |
| `{ 1; 2; }` | Null | `null` |
| `[2,3] \| map(x => { @x + 1 as @n; @n * @n })` | List | `[9, 16]` |

### [定长数组解构](evaluation.md#定长数组解构)

| 表达式 | 类型 | 结果 |
| --- | --- | --- |
| `[2,5] as [@x,@y]; @x * @y` | Int | `10` |
| `[[2,5],[3,7]] \| map([x,y] => @x * @y)` | List | `[10, 21]` |
| `[[2,5],[3,7]] \| reduce(0,(n,[x,y]) => @n + @x * @y)` | Int | `31` |

### [调用匿名函数](functions.md#lambda-参数)

| 表达式 | 类型 | 结果 |
| --- | --- | --- |
| `(x => @x + 1)(3)` | Int | `4` |
| `(x => @x * 2) as @f; @f(3)` | Int | `6` |
| `(x => @x * 2) as @f; 3 \| @f()` | Int | `6` |

### [闭包捕获](functions.md#闭包)

| 表达式 | 类型 | 结果 |
| --- | --- | --- |
| `10 as @x; (() => @x) as @f; 20 as @x; [@f(),@x]` | List | `[10, 20]` |
| `(a => (b => @a + @b)) as @add; @add(2)(3)` | Int | `5` |

## 运算符和条件

[算术与分组](#算术与分组) · [比较运算](#比较运算) · [逻辑与条件](#逻辑与条件)

### [算术与分组](operators.md#分组规则)

| 表达式 | 类型 | 结果 |
| --- | --- | --- |
| `42 + 3.14` | Float | `45.14` |
| `1 + +2` | Int | `3` |
| `1 - -2` | Int | `3` |
| `10 + 20` | Int | `30` |
| `10 / 4` | Float | `2.5` |
| `10 + 5` | Int | `15` |
| `10 - 5` | Int | `5` |
| `10 * 5` | Int | `50` |
| `10 / 3` | Float | `3.3333333333333335` |
| `10 % 3` | Int | `1` |
| `pow(2, 10)` | Int | `1024` |
| `pow(3, 2)` | Int | `9` |
| `pow(2, 3) + 1` | Int | `9` |
| `pow(2, 3 + 1)` | Int | `16` |
| `3 + -5` | Int | `-2` |
| `-5 + 3` | Int | `-2` |
| `2 + 3 * 4` | Int | `14` |
| `(2 + 3) * 4` | Int | `20` |

### [比较运算](operators.md#比较)

| 表达式 | 类型 | 结果 |
| --- | --- | --- |
| `5 == 5` | Bool | `true` |
| `10 > 5` | Bool | `true` |
| `5 == 5.0` | Bool | `true` |
| `str:lt("apple","banana")` | Bool | `true` |
| `str:eq("hello","hello")` | Bool | `true` |
| `str:lt("10","2")` | Bool | `true` |
| `[1] == [1.0]` | Bool | `true` |

### [逻辑与条件](operators.md#条件选择与短路)

| 表达式 | 类型 | 结果 |
| --- | --- | --- |
| `not false` | Bool | `true` |
| `true and true` | Bool | `true` |
| `5 > 3 and 10 < 20` | Bool | `true` |
| `false or false` | Bool | `false` |
| `5 > 10 or 3 < 5` | Bool | `true` |
| `true and false` | Bool | `false` |
| `true or false` | Bool | `true` |
| `not true` | Bool | `false` |
| `default(0,9)` | Int | `0` |
| `if(true, "yes", "no")` | Text | `"yes"` |
| `if(false, "yes", "no")` | Text | `"no"` |
| `if(true,1,int("bad"))` | Int | `1` |

## 调用和管道

`_` 代表左边传来的值。看[阶乘](../examples/stepwise-algorithms.md#factorial)怎样把初值补到结果前面，再把 `concat([1], _)` 改成 `concat([1])`。管道默认把数组传给第一个参数，补上的 1 就移到了末尾。

### [注册函数的全名](functions.md#注册函数的全名)

| 表达式 | 类型 | 结果 |
| --- | --- | --- |
| `std:abs(-2)` | Int | `2` |
| `map([-2,3],std:abs)` | List | `[2, 3]` |
| `map([null,[],[null],"上海",123],std:len)` | List | `[0, 0, 1, 1, 1]` |
| `map(["","上海","洛杉矶"],str:len)` | List | `[0, 2, 3]` |

### [管道和占位符](functions.md#管道)

| 表达式 | 类型 | 结果 |
| --- | --- | --- |
| `"hello" \| str:upper()` | Text | `"HELLO"` |
| `"  hello  " \| str:trim() \| str:upper()` | Text | `"HELLO"` |
| `2 \| pow(3,_)` | Int | `9` |
| `2 \| max(_+1,_*3)` | Int | `6` |
| `"abc" \| first([str:upper(_)])` | Text | `"ABC"` |
| `10 \| max(2 \| pow(_,_))` | Int | `10` |
| `"中😀" \| str:reverse()` | Text | `"😀中"` |
| `[1, 2, 3] \| reverse()` | List | `[3, 2, 1]` |

## 数值与统计

[转换与取整](#转换与取整) · [三角函数与对数](#三角函数与对数) · [汇总](#汇总)

### [转换与取整](../functions/numbers.md#int-和-float)

| 表达式 | 类型 | 结果 |
| --- | --- | --- |
| `int("-3.8")` | Int | `-3` |
| `float("1e3")` | Float | `1000.0` |
| `ceil(-2.7)` | Int | `-2` |
| `floor(-2.7)` | Int | `-3` |
| `round(-2.5)` | Int | `-3` |
| `abs(-42)` | Int | `42` |
| `sqrt(16)` | Float | `4.0` |

### [三角函数与对数](../functions/numbers.md#幂和对数)

| 表达式 | 类型 | 结果 |
| --- | --- | --- |
| `sin(0)` | Float | `0.0` |
| `cos(0)` | Float | `1.0` |
| `tan(0)` | Float | `0.0` |
| `pow(2,3)` | Int | `8` |
| `pow(2.0,3)` | Float | `8.0` |
| `ln(1)` | Float | `0.0` |
| `log10(100)` | Float | `2.0` |
| `exp(0)` | Float | `1.0` |

### [汇总](../functions/numbers.md#数值与缺省值)

| 表达式 | 类型 | 结果 |
| --- | --- | --- |
| `min(5,1,3)` | Int | `1` |
| `max(5,1,3)` | Int | `5` |
| `min([1,2],5)` | Int | `1` |
| `mean([1,null,3])` | Float | `2.0` |

## 文本与时间

[大小写和查找](#大小写和查找) · [截取和拆分](#截取和拆分) · [连接](#连接) · [正则表达式](#正则表达式) · [编码与摘要](#编码与摘要) · [日期与时区](#日期与时区)

### [大小写和查找](../functions/text.md#文本处理)

| 表达式 | 类型 | 结果 |
| --- | --- | --- |
| `str:trim("  hello  ")` | Text | `"hello"` |
| `str:upper("hello")` | Text | `"HELLO"` |
| `str:lower("WORLD")` | Text | `"world"` |
| `str:len("hello")` | Int | `5` |
| `str:len("中文")` | Int | `2` |
| `str:byte_len("中文")` | Int | `6` |
| `str:min("10","2")` | Text | `"10"` |
| `str:max("10","2")` | Text | `"2"` |
| `str:contains("中文","文")` | Bool | `true` |
| `str:starts_with("sample.tsv","sample")` | Bool | `true` |
| `str:ends_with("sample.tsv",".tsv")` | Bool | `true` |
| `str:replace("a,b,c",",","/")` | Text | `"a/b/c"` |
| `str:wordcount("中文　English")` | Int | `2` |
| `str:len("中😀")` | Int | `2` |

### [截取和拆分](../functions/sequences.md#位置与数量)

| 表达式 | 类型 | 结果 |
| --- | --- | --- |
| `str:substr("a中😀b",1,length=2)` | Text | `"中😀"` |
| `str:substr("abcdef",-3)` | Text | `"def"` |
| `str:substr("a中😀b",-3.0,length=-1.0)` | Text | `"中😀"` |
| `str:truncate("中文示例",3,suffix="…")` | Text | `"中文…"` |
| `str:take("中😀文",-2)` | Text | `"中"` |
| `str:drop("中😀文",-2)` | Text | `"😀文"` |
| `str:split("1,2,3", ",")` | List | `["1", "2", "3"]` |
| `str:split("1,2,3", ",") \| join("-")` | Text | `"1-2-3"` |
| `len(str:split("a,b,c", ","))` | Int | `3` |

### [连接](../functions/sequences.md#拆分和拼接)

| 表达式 | 类型 | 结果 |
| --- | --- | --- |
| `str:concat("count: ",str(42))` | Text | `"count: 42"` |
| `join([1,2,3],"")` | Text | `"123"` |
| `str:concat("hello"," ","world")` | Text | `"hello world"` |
| `str:concat("a",str(null))` | Text | `"a"` |
| `join(["a",null,"b"],"")` | Text | `"ab"` |
| `join([1,null,3],",")` | Text | `"1,,3"` |
| `join(["a", "b", "c"], "-")` | Text | `"a-b-c"` |

### [正则表达式](../functions/regex.md#正则表达式)

| 表达式 | 类型 | 结果 |
| --- | --- | --- |
| `str:regex_match("id42","^id[0-9]+$")` | Bool | `true` |
| `str:regex_extract("id42","id([0-9]+)",group=1)` | Text | `"42"` |
| `str:regex_extract("id","[0-9]+")` | Null | `null` |
| `str:regex_replace("r12","([0-9]+)","<$1>")` | Text | `"r<12>"` |

### [编码与摘要](../functions/text.md#编码和摘要)

| 表达式 | 类型 | 结果 |
| --- | --- | --- |
| `str:base64("中文")` | Text | `"5Lit5paH"` |
| `str:unbase64("5Lit5paH")` | Text | `"中文"` |
| `str:md5("abc")` | Text | `"900150983cd24fb0d6963f7d28e17f72"` |
| `str:sha256("abc")` | Text | `"ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"` |

### [日期与时区](../functions/datetime.md#日期时间)

| 表达式 | 类型 | 结果 |
| --- | --- | --- |
| `date:parse("2024-02-29T01:02:03","%FT%T")` | DateTime | `"2024-02-29T01:02:03+00:00"` |
| `date:format(date:parse("2024-01-01 00:30:00 +08:00","%F %T %z"),"%F %T %z")` | Text | `"2023-12-31 16:30:00 +0000"` |
| `date:format(date:from_rfc3339("2020-01-01T00:01:00+02:00"),"%F")` | Text | `"2019-12-31"` |

## 格式化

[参数与占位符](#参数与占位符) · [宽度精度和进制](#宽度精度和进制) · [显式转成文本](#显式转成文本)

### [参数与占位符](../functions/fmt.md#占位符)

| 表达式 | 类型 | 结果 |
| --- | --- | --- |
| `fmt("Hello, %()!", "world")` | Text | `"Hello, world!"` |
| `fmt("%() + %() = %()", 1, 2, 3)` | Text | `"1 + 2 = 3"` |
| `fmt("%(2) %(1)", "world", "Hello")` | Text | `"Hello world"` |
| `fmt(q(The "value" is %[1]), 42)` | Text | `"The \"value\" is 42"` |
| `12.345 as @price; fmt("%(@price:.2)")` | Text | `"12.35"` |
| `map([1,2],x=>fmt("N%(@x:03)"))` | List | `["N001", "N002"]` |
| `fmt("100%% complete")` | Text | `"100% complete"` |
| `fmt("Hello %()!", "World")` | Text | `"Hello World!"` |
| `fmt("%(1) has %(2) points", "Alice", 100)` | Text | `"Alice has 100 points"` |
| `fmt("[%()]",null)` | Text | `"[]"` |

### [宽度精度和进制](../functions/fmt.md#格式说明符)

| 表达式 | 类型 | 结果 |
| --- | --- | --- |
| `fmt("[%(:5)] [%(:05)]",42,-42)` | Text | `"[   42] [-0042]"` |
| `fmt("%(1:08b)",42)` | Text | `"00101010"` |
| `fmt("%(:.2)",3.14159)` | Text | `"3.14"` |
| `fmt("%(:*^6.2)","中文文本")` | Text | `"**中文**"` |
| `fmt("%(:#x)",255)` | Text | `"0xff"` |

### [显式转成文本](values.md#文本表示)

| 表达式 | 类型 | 结果 |
| --- | --- | --- |
| `str(null)` | Text | `""` |
| `str([1,1.0,"1",null,NaN])` | Text | `"[1,1.0,\"1\",null,NaN]"` |
| `str([["y",2],["x",1]])` | Text | `"[[\"y\",2],[\"x\",1]]"` |
| `[[1,2],[3]] \| map(x=>str(@x)) \| join(";")` | Text | `"[1,2];[3]"` |

## 数组和排序

想看不同的分组操作用在什么地方，可以对照[统计词频](../examples/text-and-groups.md#word-frequency)、[按字母分组](../examples/text-and-groups.md#anagrams)和[按连续段编码](../examples/text-and-groups.md#run-length-encoding)。

[生成序列](#生成序列) · [下标与切片](#下标与切片) · [组合与分组](#组合与分组) · [查找和去重](#查找和去重) · [按键取值](#按键取值) · [映射与筛选](#映射与筛选) · [稳定排序](#稳定排序)

### [生成序列](../functions/collections.md#范围生成)

| 表达式 | 类型 | 结果 |
| --- | --- | --- |
| `range(0,4) \| join(", ")` | Text | `"0, 1, 2, 3"` |
| `range(2, 5) \| join(", ")` | Text | `"2, 3, 4"` |
| `range(0, 10, step=3) \| join(", ")` | Text | `"0, 3, 6, 9"` |
| `range(0, -5, step=-1) \| join(", ")` | Text | `"0, -1, -2, -3, -4"` |
| `range(0,1,step=0.25)` | List | `[0.0, 0.25, 0.5, 0.75]` |

### [下标与切片](../functions/collections.md#数组操作)

| 表达式 | 类型 | 结果 |
| --- | --- | --- |
| `first([1, 2, 3])` | Int | `1` |
| `last([1, 2, 3])` | Int | `3` |
| `item([1, 2, 3], 1)` | Int | `2` |
| `len([1, 2, 3, 4, 5])` | Int | `5` |
| `item([10, 20, 30], 1)` | Int | `20` |
| `len([1, 2, 3])` | Int | `3` |
| `nth([1],2)` | Null | `null` |
| `item([10,20,30],-1)` | Int | `30` |
| `nth([10,20,30],2/2)` | Int | `20` |
| `replace_nth([1],0,4)` | List | `[4]` |
| `replace_nth([1,2,3],-2,9)` | List | `[1, 9, 3]` |
| `slice([10,20,30],-3,end=-1)` | List | `[10, 20]` |
| `take([1,2,3],2)` | List | `[1, 2]` |
| `drop([1,2,3],1)` | List | `[2, 3]` |
| `take([1,2,3],int(1.9))` | List | `[1]` |

### [组合与分组](../functions/collections.md#修改和组合数组)

| 表达式 | 类型 | 结果 |
| --- | --- | --- |
| `concat([1],[2])` | List | `[1, 2]` |
| `concat(null,[null],[2])` | List | `[null, 2]` |
| `flatten([[1],2])` | List | `[1, 2]` |
| `zip([1,2],[3])` | List | `[[1, 3]]` |
| `grouped([1,2,3],2)` | List | `[[1, 2], [3]]` |

### [滑动窗口](../functions/collections.md#window)

| 表达式 | 类型 | 结果 |
| --- | --- | --- |
| `window([1,2,3],2)` | List | `[[1, 2], [2, 3]]` |
| `[1,2,3,4,5,6] \| window(3,step=2)` | List | `[[1, 2, 3], [3, 4, 5]]` |
| `window([1,2,3,4,5,6],3,step=2)` | List | `[[1, 2, 3], [3, 4, 5]]` |

### [查找和去重](../functions/collections.md#去重和查找)

| 表达式 | 类型 | 结果 |
| --- | --- | --- |
| `unique([1,1.0,"1",1])` | List | `[1, "1"]` |
| `frequency(["b","a","b"])` | List | `[["b", 2], ["a", 1]]` |
| `contains([1,2],2)` | Bool | `true` |
| `contains([NaN],NaN)` | Bool | `true` |
| `unique([1,"1",1.0,true,null,"null",NaN,NaN])` | List | `[1, "1", true, null, "null", NaN]` |

### [按键取值](values.md#关联列表)

| 表达式 | 类型 | 结果 |
| --- | --- | --- |
| `[["x",1],["x",2]]:x` | Int | `1` |
| `assoc([["x",null]],"x")` | List | `["x", null]` |
| `assoc([["x",null]],"y")` | Null | `null` |
| `lookup([["x",2]],str:lower("X"))` | Int | `2` |

### [映射与筛选](../functions/higher-order.md#高阶函数)

| 表达式 | 类型 | 结果 |
| --- | --- | --- |
| `map([1, 2, 3], x => @x * 2)` | List | `[2, 4, 6]` |
| `map([1, 2, 3], x => @x + 1)` | List | `[2, 3, 4]` |
| `filter([1, 2, 3, 4], x => @x > 2)` | List | `[3, 4]` |
| `map([1, 2, 3], x => @x * 2) \| join(", ")` | Text | `"2, 4, 6"` |
| `filter([1, 2, 3, 4], x => @x > 2) \| join(", ")` | Text | `"3, 4"` |
| `partition([1,2,3],x=>@x>1)` | List | `[[2, 3], [1]]` |
| `filter(["","上海","a"],str:len)` | List | `["上海", "a"]` |
| `partition(["","上海","a"],str:len)` | List | `[["上海", "a"], [""]]` |
| `flat_map([1,2],x=>[@x,@x])` | List | `[1, 1, 2, 2]` |
| `take_until([1,2,1],x=>@x>=2)` | List | `[1, 2]` |
| `take_while([1,2,1],x=>@x<2)` | List | `[1]` |
| `any([1,"bad"],x=>int(@x)>0)` | Bool | `true` |
| `all([0,"bad"],x=>int(@x)>0)` | Bool | `false` |
| `group_by(["b","a","b"],x=>@x)` | List | `[["b", ["b", "b"]], ["a", ["a"]]]` |
| `collect_by([1,"1",1],x=>@x)` | List | `[[1, [1, 1]], ["1", ["1"]]]` |
| `chunk_by(["b","b","a","b"],x=>@x)` | List | `[["b", "b"], ["a"], ["b"]]` |
| `scan([2,3,4],1,(a,x)=>@a*@x)` | List | `[2, 6, 24]` |
| `filter_index([1,2,3],x=>@x>1)` | List | `[1, 2]` |

### [稳定排序](../functions/higher-order.md#稳定排序)

| 表达式 | 类型 | 结果 |
| --- | --- | --- |
| `sort(["10",2,"1",null,true])` | List | `[null, true, 2, "1", "10"]` |
| `sort([[1,10],[],[1,2],[1]])` | List | `[[], [1], [1, 2], [1, 10]]` |
| `sort_by([[3, "c"], [1, "a"], [2, "b"]], r => first(@r))` | List | `[[1, "a"], [2, "b"], [3, "c"]]` |
| `sort_by(["Banana", "apple", "Cherry"], s => str:lower(@s))` | List | `["apple", "Banana", "Cherry"]` |

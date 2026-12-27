# 兼容性复测用例

[文档目录](../README.md) · [从 TVA 换到 hxe](#从-tva-换到-hxe) · [升级早期 HelixExpr](#升级早期-helixexpr-脚本) · [维护与验证](README.md)

本页供开发者复测[已确认的差异](tva.md#已确认)，保留历史输入和等价写法。先留一份原始输入和输出。改写后用同一批数据试算，特别留意编号里的前导零、空字段和不输出的行。

## 从 TVA 换到 hxe

把 `tva expr` 换成 `hxe`，原有的 `--mode` 可以保留。`tva extend` 换成 `hxe -a`，`tva mutate` 换成 `hxe -u`。见[五种模式的输出对照](../cli/README.md#用同一张表比较五种模式)。

从管道读数据时把 `-` 换成 `stdin`，省略数据源只计算一次。旧版的 `-o -` 会写入名为 `-` 的文件，保留这个文件名用 `-o ./-`，写到标准输出则省略 `-o`。
省略 `-E` 和 `-F` 时，[第一个位置参数是脚本文件](../cli/options.md#源码和路径)。

### 改写表达式

如果报错位置是函数名前的点号，先按[点号调用](#点号调用)一节改写。再核对[中缀文本比较](#把文本比较改为函数调用)和[六个内置函数的签名](#固定位置参数和命名选项)。

先查 `=>`。声明参数仍写 `x`，读取参数改用 `@x`。下面把两列分别平方，第一条命令沿用旧写法，第二条已改好。

```console
$ hxe -r 2,3 -r 4,5 -E 'map([@1,@2], x => x * x)'
hxe: Syntax at bytes 18..19
$ hxe -r 2,3 -r 4,5 -E 'map([@1,@2], x => @x * @x)'
4	9
16	25
```

再查[管道](../spec/functions.md#管道)。省略 `_` 会把左值放在首位，旧版忽略左值的 `1 | pow(2,3)` 现在会多传一个参数。要算 2 的三次方，写 `pow(2,3)` 或 `2 | pow(3)`。
右侧实参中的普通绑定也能在后文读到。下例在旧版打印 8 后报缺列，现在第二个 8 是 `@x` 的值。

```console
$ hxe -E 'null | map(_,print(8) as @x); @x'
8
8
```

### 核对计算结果

先搜 `++`。TVA 的 `1++2` 得到文本 `"12"`，hxe 在两个加号处报 `Syntax`。按原来的分组拼接文本，例如 `1 ++ 2 + 3` 改成 `join([1,2 + 3],"")`。两个操作数都是文本时可直接用 `str:concat`。
早期 HelixExpr 曾把 `1++2` 算作整数加法。保留这个算术结果时，写 `1 + +2` 或 `1 + (+2)`。
TVA 和早期 HelixExpr 的 `1--2` 都得到 3。现版在 `--` 处报 `Syntax`，保留原结果时写 `1 - -2` 或 `1 - (-2)`。

```console
$ hxe -E '1++2'
hxe: Syntax at bytes 1..3
$ hxe -E '1--2'
hxe: Syntax at bytes 1..3
$ hxe -E '[1 + +2,1 - -2,join([1,2],""),type(join([1,2],""))]'
3	3	12	string
```

| 旧写法 | 结果和改法 |
| --- | --- |
| `1/0`、`1%0` | 现在分别得到 `Inf`、`NaN`。需要拦截时检查除数，或用 [is_finite](../spec/values.md#非有限浮点数) 检查结果 |
| `5 == 5.0` | 从假变为真。[数值比较](../spec/operators.md#比较)保留大整数的低位，复查筛选条件 |
| `len("中文")`、`char_len("中文")` | 保留 TVA 的 UTF-8 字节数用 [`str:byte_len("中文")`](../functions/text.md#strbyte_len)，得 6。保留字符数用 [`str:len("中文")`](../functions/sequences.md#lencount-和-strlen)，得 2。现版 `len("中文")` 把整段文本算作 1 项 |
| `nth([10,20,30],1.7)` | 从 30 改为报 `Domain`。为保留第 3 项，写 `nth([10,20,30],round(1.7))`。其他操作见[原版对照](tva.md#位置与数量要求整数值) |
| `nth(null,null)`、`grouped(null,0)`、`join(null,1)` | [数组缺失时仍检查其他参数](../functions/collections.md#数组与空值)。修正参数，或在允许缺失时用 `if(is_null(@xs),null,nth(@xs,@i))` 跳过整个调用 |
| `unique([1,"1",1.0])` | 从 `[1]` 变为 `[1,"1"]`。[去重和查找](../functions/collections.md#去重和查找)区分文本与数值 |
| `partition([true,1,false],x=>@x)` | 从 `[[true],[1,false]]` 变为 `[[true,1],[false]]`。要保留原来的分组，用 `x=>is_bool(@x) and @x`。一般谓词见[回调实参](#高阶函数的回调实参) |
| `min`、`max` 的参数含函数，或同时有日期时间和数值 | 现在报 `Type`。如果本来只需统计数组中的数字，可先筛选，例如 `@xs \| filter(x=>is_numeric(@x)) \| min()`。整组都是日期时间时，[极值](../functions/numbers.md#min-和-max)返回最早或最晚的 `datetime` |
| `min("10","2")`、`max(true,false)` | 都报 `Type`。保留原结果时先[显式转为数值](#区分数值极值和文本极值) |
| `fmt` | [首个参数](../functions/fmt.md#占位符)从 `%(0)` 改为 `%(1)`。要在文本中嵌入数组，先用 `str` 转成文本 |
| `concat`、`join` | [连接数组](../functions/sequences.md#concat)用 `concat`，跳过任意位置的 `null`。拼接文本用 `str:concat`。`join` 将 `null` 元素写成空串，要保留标记可写 `default(@x,"null")` |
| `take`、`drop` 或文本版 `contains` 收到 `null` | [截取文本](../functions/sequences.md#take-和-drop)和[查找子串](../functions/sequences.md#contains)都用 `str:` 全名，缺失时报 `Type`。筛选可先检查 `is_null`。需要查找四个字符 `"null"` 时，在对应的实参位置写 `default(@x,"null")` |
| 带时区的日期 | 数字偏移量参与 [UTC 换算](../functions/datetime.md#从文本读出时刻)，按当地日期分组时先保留原日期 |

`fmt("%(@1)")` 现在读转换后的第一列。下例依次输出转换值、补足三位的编号和[保留原始位数的编号](../examples/fields.md#保留编号开头的零)。`@0` 取整行。

```console
$ hxe -r 007,3 -r 0007,4 -E '[fmt("%(@1)"),fmt("%(@1:03)"),first(str:split(@0,"\t"))]'
7	007	007
7	007	0007
```

### 条件和跨行累计

`if` 只执行选中的分支，分支内的绑定只在该分支有效。第一条命令在旧版得到 3，现得到 1。要留下选中的值，把 `as` 移到条件外。

```console
$ hxe -E '1 as @x; if(true,2 as @x,3 as @x); @x'
1
$ hxe -E 'if(true,2,3) as @x; @x'
2
```

旧版把未定义的 `@__` 名字当作 `null`。现在只有[顶层跨行绑定](../spec/rows.md#跨行变量)自动补初值。遇到 `UnknownName`，先核对读写两处的拼写。

```console
$ hxe -r 10 -r 20 -r 30 -E 'default(@__smu,0)+@1 as @__sum'
hxe: <inline>:1: UnknownName at bytes 8..14
$ hxe -r 10 -r 20 -r 30 -E 'default(@__sum,0)+@1 as @__sum'
10
30
60
```

[会话](../spec/rows.md#会话)在整行成功后提交，筛掉的行也计入累计值。下例第一行的 10 使第二行达到 30。只累计达标行时，[先判断再相加](../examples/totals.md#只累计达标行)。

```console
$ hxe -r 10 -r 20 -r 30 -fE 'default(@__sum,0)+@1 as @__sum; @__sum >= 30'
20
30
```

## 升级早期 HelixExpr 脚本

**已有示例中哪些改动影响最大？** 下表按每次迁移前的提交统计当时的在线程序。用原示例的输入逐条复测，分别比较同一运行环境中改写前后的结果。

| 基线 | 程序数 | 改写范围和复测结果 |
| --- | ---: | --- |
| `c93e3ef` | 347 | [六个内置函数的签名](#固定位置参数和命名选项)涉及 35 个程序的 49 处改写，其中 22 个程序的 29 处单参 `range` 需补起点。原生演示的退出状态和输出保持一致 |
| `ec6ab4a` | 348 | [两种长度](#区分项数和字符数)涉及 30 处 `len`，22 处数列表，6 个程序的 8 处数文本。按用途试换成 `count` 和当时的 `char_len` 后，原生和 WASI 的类型及输出分别保持一致 |
| `0c3109b` | 353 | [六个数组与文本操作](#区分数组操作和文本操作)共 69 处，49 处操作数组，19 个程序中的 20 处操作文本。改写后原生和 WASI 的结果分别保持一致 |
| `93c970e` | 359 | 52 个程序用到[旧文本函数名](#字符串库的全名和文本参数)。仅改名后，原生和 WASI 的输出分别保持一致 |
| `012269e` | 360 | [数值极值](#区分数值极值和文本极值)收紧类型后，原生和 WASI 的既有结果均未改变 |
| `94895da` | 362 | 10 个程序需要[改写中缀文本比较](#把文本比较改为函数调用)。改写后原生和 WASI 的结果分别保持一致 |

**default 只给 null 补值**

| 输入 | 旧版 | 开发版 |
| --- | --- | --- |
| `default(0,9)` | `9` | `0` |
| `default(false,9)` | `9` | `false` |
| `default(1,int("bad"))` | `Type` | `1` |
| `default(null,2 as @x); @x`（无外部 `x`） | `2` | 绑定时报 `UnknownName` |

空文本和空数组也会保留。需要按真假回退时写 `@x | if(_,_,9)`。若备用计算必须每次执行，按原顺序先绑定两项，例如 `@x as @v; print(9) as @alt; if(@v,@v,@alt)`。若后续要使用选中的结果，把绑定移到调用外，如 `default(@x,2) as @result`。

**绑定与调用**

把 `3 as @a as @b` 拆成两次绑定。调用保存在变量里的函数写 `@f(3)`，裸写 `f(3)` 可能调用同名的内置或宿主函数。

```console
$ hxe -E '3 as @a; @a as @b; [@a,@b]'
3	3
$ hxe -E '(x=>@x*2) as @f; @f(3)'
6
```

### 区分项数和字符数

`len` 和 `std:len` 按 `list(x)` 计项。原来数数组的脚本可以保留。`null` 和 `[]` 仍得 0，`[null]` 仍得 1。依赖拒绝非数组输入时用 `count`。

| 旧写法 | `ec6ab4a` | 现版 | 保留原来要算的量 |
| --- | --- | --- | --- |
| `len("上海")`、`len("")` | 2、0 | 1、1 | 数字符用 `str:len(@s)` |
| `len(123)`、`len(true)` | 3、4 | 1、1 | 数显示字符用 `str:len(str(@x))` |
| `len(x=>@x)` | `Type` | 1 | 若只允许文本，用 `str:len(@s)` 拒绝函数 |

特别检查用于排序的 `len`。例如 `sort_by(@words,std:len)` 给每个单词的键都是 1，[稳定排序](../functions/higher-order.md#稳定排序)会保留原顺序。要按字符数排序，改用 `sort_by(@words,str:len)`。

允许缺失的文本写 `str:len(default(@s,""))`。表格中若要保留编号开头的零，读取时指定文本列。改写会改变自动表头，需要固定列名时写 `as @width`。

```sh
printf 'code\n003\n上海\n' | hxe -H --text-column @code -E '[len(@code),str:len(@code)]' stdin
# len(@code)	str:len(@code)
# 1	3
# 1	2
```

注册函数作为值传递时写全名，例如 `map(@xs,std:abs)`。宿主若覆盖短名 `abs`，原先 `x=>abs(@x)` 会调用宿主，替换前先确认目标。Rust 端穷举匹配 `ast::Expr` 时补上 `FunctionRef(name)`，它是没有子表达式的叶节点。直接调用和管道的名字也可能带名字空间。见[注册函数的全名](../spec/functions.md#注册函数的全名)。

### 区分数组操作和文本操作

检查短名、`std:` 全名和作为回调传入的函数。下表以开发版 `0c3109b` 为对照。数组调用保留原名，文本调用使用 `str:` 全名。

| 旧输入 | `0c3109b` | 现版 | 保留原结果的写法 |
| --- | --- | --- | --- |
| `take("上海",1)` | `"上"` | `Type` | `str:take("上海",1)` |
| `drop("上海",1)` | `"海"` | `Type` | `str:drop("上海",1)` |
| `reverse("上海")` | `"海上"` | `Type` | `str:reverse("上海")` |
| `contains("上海","上")` | `true` | `Type` | `str:contains("上海","上")` |
| `concat("id=",42)` | `"id=42"` | `Type` | `str:concat("id=",str(42))` 或 `join(["id=",42],"")` |
| `is_empty("")` | `true` | `false` | `str:is_empty("")` |

**先查判空。** `is_empty(@x)` 仍能运行，只有 `null` 和 `[]` 为真。它对函数也返回假，原来会报 `Type`。例如清理单词列表时，`filter(w=>not is_empty(@w))` 现在会留下空单词。字段可能缺失时，用 `str:is_empty(default(@v,""))` 同时识别缺列和空文本。见[字段清洗](../examples/fields.md#区分缺列空字段和缺失标记)。

在 `79f8c66` 原样运行上面 19 个涉及文本的程序，16 个报错，另 3 个继续运行却改变了结果。后三个都涉及判空，见[词频统计](../examples/text-and-groups.md#word-frequency)、[自动换行](../examples/text-and-groups.md#word-wrap)和[金额校验](../examples/fields.md#逐列核对整数金额)。试验中若一律先用 `list` 包装输入，只有 3 个报错，16 个会算出不同结果。例如 `take(list("上海"),1)` 得 `["上海"]`，原意是取出 `"上"`。

**再查缺失值。** `take(null,1)`、`drop(null,1)` 和 `reverse(null)` 保留 `null`。文本操作要求原文为文本，需要传递缺失时写 `if(is_null(@s),null,str:take(@s,1))`。
`concat(null,[1])` 从 `Type` 变为 `[1]`，`concat(null,null)` 从 `""` 变为 `[]`。原来要拼文本并略过缺失值时用 `join([@a,@b],"")`。

HelixExpr 0.1.7 的 `reverse("上海")` 也报 `Type`。原来的 `join(reverse(split(@s,"")),"")` 可简写为 `str:reverse(@s)`。
Rust 的 `Value::concat` 同步改为连接数组，略过任一侧的 `Value::Null`。原来的文本拼接和数值拼接都会返回 `Kind::Type`。宿主可用 `format!` 组装文本。

### 字符串库的全名和文本参数

从 `93c970e` 升级时，先换函数名，再检查实参类型。下表中每个短名和原来的 `std:` 全名都要换。未自行注册同名函数时，旧名在检查阶段报 `UnknownName`，即使调用在未选分支中也是如此。

| 原来的名字 | 现行写法 |
| --- | --- |
| `trim`、`upper`、`lower`、`wordcount` | 加 `str:`，如 `@s \| str:trim() \| str:upper()` |
| `starts_with`、`ends_with`、`replace`、`split` | 加 `str:`，如 `str:split(@s,",")` |
| `substr`、`truncate` | 加 `str:`，保留 `length=` 和 `suffix=` |
| `regex_match`、`regex_extract`、`regex_replace` | 加 `str:`，保留 `group=` |
| `base64`、`unbase64`、`md5`、`sha256` | 加 `str:`，如 `str:sha256(@s)` |
| `char_len` | 合入 `str:len`，例如 `map(@xs,str:len)`。没有 `str:char_len` |

函数值 `map(@xs,std:upper)` 改为 `map(@xs,str:upper)`。宿主按同一全名查询[签名](../host/functions.md#调用函数值)。用 `as @clean` 等显式名字固定[输出列名](../cli/output.md#表头怎样生成)，自动生成的列名会包含 `str:`。
`str(x)`、`join` 和 `fmt` 仍在 `std`，调用和参数规则不变。日期函数后来[迁入 `date:`](#将日期函数迁入-date)。

`str:upper`、`str:lower` 和 `str:trim` 对所有非文本值都报 `Type`，包括 `null`。逐列检查字段推断。要保留编号的前导零，使用 [`--text-column`](../cli/input.md#字段转换) 在读入时[保留文本](../examples/fields.md#保留编号开头的零)。

| 原输入 | 原结果 | 只换名字 | 保留原结果的写法 |
| --- | --- | --- | --- |
| `upper(true)` | `"TRUE"` | `Type` | `str:upper(str(true))` |
| `trim(123)` | `"123"` | `Type` | `str:trim(str(123))` |
| `lower(null)` | `null` | `Type` | `if(is_null(@s),null,str:lower(@s))`，这里 `@s` 为 `null` |

如果空字段应显示为空文本，可先转成 `str(null)`。若需要检查数据类型，直接调用对应的文本函数，让不符合预期的输入在调用处报错。

```console
$ hxe -E 'str:upper(true)'
hxe: Type at bytes 0..9
$ hxe -E 'str:upper(str(true))'
TRUE
$ hxe -E 'null as @s; is_null(if(is_null(@s),null,str:lower(@s)))'
true
```

### 将日期函数迁入 date

以 `f78e613` 为基线，核对调用、管道和函数值。原来的短名和 `std:` 全名都要更新。完整解析也检查未选分支里的旧名字。表头依赖表达式写法时，用 `as @utc` 等显式名字固定列名。

| 旧写法 | 现行写法 |
| --- | --- |
| `strptime(@s,"%F %R %z")` | `date:parse(@s,"%F %R %z")` |
| `strftime(@t,"%F")`，`@t` 是时间值 | `date:format(@t,"%F")` |
| `strftime(@s,"%F")`，`@s` 是 RFC 3339 文本 | `date:format(date:from_rfc3339(@s),"%F")` |
| `std:strftime as @show`，只传时间值 | `date:format as @show` |
| `now()` | `date:now()`，宿主须注册新全名 |

旧 `strftime` 解析文本时使用 `date:from_rfc3339` 对应的读取规则。若换成 `date:parse(@s,"%+")`，末尾的 `+0800` 和 `UTC` 会从 `Domain` 变成成功。见[两种读取方式接受的时区写法](../functions/datetime.md#读取-rfc-3339-文本)。

升级前先迁出宿主自有的 `date:` 名字，注册表和脚本可一起换成 `app:`。例如 `date:parse` 会改用内置实现，`date:custom` 会报 `UnknownName`。只有 [`date:now`](../host/functions.md#注册可传递的函数) 仍按宿主签名启用。旧短名若已由宿主注册，调用仍会交给宿主。

#### 作为函数值传递时怎样保留首个错误

旧 `strftime` 先从左到右求出两个实参，再检查格式类型，最后才按需解析日期文本。输入混用时间值和文本、格式来自数据列或实参会产生输出时，可把 `std:strftime as @show;` 换成下面的绑定。写全 `std:if` 和 `std:is_string`，可以避开宿主对短名的覆盖。

```text
((v,f) => date:format(
    std:if(std:is_string(@f) and std:is_string(@v),
        date:from_rfc3339(@v),
        @v),
    @f
)) as @show;
@show("2024-03-01T01:00:00+08:00","%F")
```

上例得到 `"2024-02-29"`。第二列把最后一行换成表中的调用。第三列只运行嵌套表达式，例如第一行用 `date:format(date:from_rfc3339("bad"),1)`。错误位置按各自整段源码的 UTF-8 字节计算。

| 调用 | 用上面的绑定 | 直接嵌套调用 |
| --- | --- | --- |
| `@show("bad",1)` | `Type 10..21`，格式类型不符 | 先解析 `"bad"`，报 `Domain 12..29` |
| `@show("bad","%F")` | `Domain 83..100`，指向 `date:from_rfc3339` | `Domain 12..29`，同样指向 `date:from_rfc3339` |
| `@show("broken",print("%Y"))` | 先打印 `%Y` 和换行，再报 `Domain 83..100` | 报 `Domain 12..29`，没有输出 |
| `@show("broken",int("bad"))` | 在 `int` 报 `Type 154..157` | 在日期解析处报 `Domain 12..29` |

[回调测试](../../tests/functions/datetime.rs)用 10 种输入和 7 种格式核对值或首个错误类别。只检查 `@v` 会让其中 8 组从 `Type` 变成 `Domain`。同时检查 `@f` 后，70 组都与基线一致。改写会改变错误范围和求值工作量。

另用 `python3 tools/check_eval.py dates --baseline f78e613 --candidate HEAD` 对照 `strptime` 与 `date:parse`。从 `f78e613` 到 `c909816`，[探针](../../tools/probes/dates.rs)的 63,896 组输入中有 616 组成功。普通与优化程序的返回值或错误类别逐项一致，错误范围在各自源码上单独核对。

### 把文本比较改为函数调用

`eq`、`ne`、`lt`、`le`、`gt`、`ge` 的中缀写法都在原运算符处报 `Syntax`。按原来的分组，把左右两侧作为同名 [`str:` 函数](../functions/text.md#文本比较)的两个实参。保留两边的求值次序，例如 `@a lt @b and @b le @c` 改为 `str:lt(@a,@b) and str:le(@b,@c)`。

| 早期 HelixExpr | 现在的写法 | 结果 |
| --- | --- | --- |
| `"10" lt "2"` | `str:lt("10","2")` | `true` |
| `10 eq "10"` | `str:eq(str(10),"10")` | `true` |
| `true ne "true"` | `str:ne(str(true),"true")` | `false` |
| `null eq ""` | `str:eq(null,"")` | `Type` |

只对确实需要比较写法的数字、布尔值和日期时间加 `str()`。`str(null)` 会变成空文本，数组和函数也有[显式文本表示](../spec/values.md#文本表示)，统一转换会掩盖原来的类型错误。需要比较值本身时仍用 `==` 和 `!=`，例如 `10 == "10"` 得 `false`。

```console
$ hxe -E '"10" lt "2"'
hxe: Syntax at bytes 5..7
$ hxe -E 'str:eq(10,"10")'
hxe: Type at bytes 0..6
$ hxe -E '[str:lt("10","2"),str:eq(str(10),"10")]'
true	true
```

表格里的编号用 [`--text-column`](../cli/input.md#指定文本列) 保留原文。需要保持下游列名时用 `as @name`，自动列名会随函数写法改变。Rust 宿主把 `Expr::binary(BinaryOp::StrLt, a, b)` 改为 `Expr::call("str:lt", vec![a, b])`，并更新[语法树遍历](../host/README.md#不执行脚本也能取得列名)。

### 区分数值极值和文本极值

检查传给 `min`、`max` 及其 `std:` 全名的每个参数。数字文本和布尔值现在与数组中的同类值一样报 `Type`，即使这一项不会胜出。按原列的含义选择 `int` 或 `float`，整数编号超过 2⁵³ 时用 `int` 保留低位。

| 旧输入 | `012269e` | 现版 | 保留原数值或错误类别 |
| --- | --- | --- | --- |
| `min("10","2")` | `2` | `Type` | `min(int("10"),int("2"))` |
| `max(true,false)` | `1` | `Type` | `max(int(true),int(false))` |
| `min(3,1.5,"2")` | `1.5` | `Type` | `min(3,1.5,int("2"))` |
| `max("NaN",1)` | `NaN` | `Type` | `max(float("NaN"),1)` |
| `min("9223372036854775808",1)` | `Overflow` | `Type` | `min(int("9223372036854775808"),1)`，溢出位置移到 `int` |

如果要选出原编号，读入时用 [`--text-column`](../cli/input.md#字段转换) 保留前导零，再用 [`str:min` 和 `str:max`](../functions/text.md#strmin-和-strmax) 按字典序比较。下例还显示了按数值比较的结果。

```console
$ hxe --text-column @1 --text-column @2 -r 007,02 -E 'str([str:min(@1,@2),str:max(@1,@2),min(int(@1),int(@2))])'
["007","02",2]
```

### 固定位置参数和命名选项

以下六个内置函数都需要两个位置参数。按现名调用时，只传一个或传入第三个位置参数都会在函数名处报 `Arity`。原有的两个位置参数调用只需核对[文本函数的全名](#字符串库的全名和文本参数)。

| 旧调用 | `c93e3ef` 的结果 | 现版保留该结果的写法 |
| --- | --- | --- |
| `range(4)`、`4 \| range()` | `[0,1,2,3]` | `range(0,4)`、`4 \| range(0,_)` |
| `range(0,6,2)`、`0 \| range(6,2)` | `[0,2,4]` | `range(0,6,step=2)`、`0 \| range(6,step=2)` |
| `window([1,2,3],2,2)` | `[[1,2]]` | `window([1,2,3],2,step=2)` |
| `slice([1,2,3],0,2)` | `[1,2]` | `slice([1,2,3],0,end=2)` |
| `substr("abc",1,1)` | `"b"` | `str:substr("abc",1,length=1)` |
| `truncate("abcd",3,"…")` | `"ab…"` | `str:truncate("abcd",3,suffix="…")` |
| `regex_extract("x42","x([0-9]+)",1)` | `"42"` | `str:regex_extract("x42","x([0-9]+)",group=1)` |

保留实参的求值顺序。例如 `range(2 as @lo,@lo+5,2)` 的终点读取了起点引入的名字，改写为 `range(2 as @lo,@lo+5,step=2)`。省略 `end` 或 `length` 仍表示取到末尾。

单参 `range` 补起点后，每次求值多读一个字面量。贴近额度时核对[工作量](../spec/diagnostics.md#工作量和容量)。改写也会改变自动列名，需要稳定列名时用 `as @name`。既有 `step=` 调用仍有效。混用第三个位置参数和 `step=` 以前报 `Duplicate`，现在报 `Arity`。

原有位置形参仍然必传。要允许省略步长，显式改成 `((xs,n,step=1)=>window(@xs,@n,step=@step)) as @roll;`，随后写 `@roll(@xs,3,step=2)`。动态调用只在执行时检查选项名，若希望未选分支也检查签名，直接绑定定义。见[声明命名选项](../spec/functions.md#声明命名选项)。

Rust 宿主构造 `ast::Expr::Lambda` 时补 `options: vec![]`。模式匹配可以加 `..`，遍历表达式时应访问每个默认表达式及函数体。`builtin_arity` 只返回位置数量，另用 `builtin_named_arguments` 查询可用选项。见[宿主指南](../host/functions.md#调用函数值)。

仅用 `ast::parse` 校验调用的宿主，改用 `parse` 或携带实际注册表的 [`Source::program_with_registry`](../host/functions.md#宿主的命名参数)。需要同时取得结果语法树时用 `Source::program_with_result_ast`。`ast::parse` 现在也能保留未登记的选项名。已有正确调用无需改写，依赖报错的测试要核对[检查顺序和位置](../spec/diagnostics.md#失败阶段)。

| 完整解析的输入 | `ed7ffd6` 的首个错误 | 现版的首个错误 |
| --- | --- | --- |
| `abs(-2,x=1)` | `x` 处 `Syntax` | `x` 处 `UnknownName` |
| `window([1,2],size=2)` | `size` 处 `UnknownName` | `window` 处 `Arity`，宽度应按位置传入 |
| `window([],1,bad=abs())` | `bad` 处 `UnknownName` | `abs` 处 `Arity`，先检查内层调用 |

### 点号调用

TVA 和早期 HelixExpr 允许 `@x.pow(2)`。现在应写 `pow(@x,2)` 或 `@x | pow(2)`。连续处理可以把 `@name.trim().upper()` 写成 `@name | str:trim() | str:upper()`。

改写前先看原来传给函数的是哪一段。旧版 `-1.abs()` 先对 1 取绝对值，再取负。要保留 −1，写 `-abs(1)`。旧版 `(-1).abs()` 对负数取绝对值，改为 `abs(-1)` 或 `-1 | abs()`。

```console
$ hxe -E '-1.abs()'
hxe: Syntax at bytes 2..3
$ hxe -E '[-abs(1),abs(-1),-1 | abs()]'
-1	1	1
```

管道的[优先级](../spec/operators.md#分组规则)低于算术和比较。`@x - @y.abs()` 原先只对 `@y` 取绝对值，应写 `@x - abs(@y)`。若写成 `@x - @y | abs()`，取的是差的绝对值。

启用 `-H` 时，改写表达式可能改变[自动生成的列名](../cli/output.md#表头怎样生成)。下游依赖列名时，两种写法都可以加 `as @magnitude` 来固定列名。
Rust 宿主可以删除对 `ast::Expr::MethodCall` 的匹配，普通命名调用和管道分别由 `Expr::Call` 和 `Expr::Pipe` 表示。

### 程序的返回值

末尾不带分号的表达式仍然给出返回值。若只想打印或更新跨行状态，可以[用分号结束最后一步](../spec/syntax.md#多步计算和注释)。
Rust 宿主调用 `eval_row` 或 `Program`、`Session` 的求值方法时，把成功分支 `Ok(value)` 分成 `Ok(Some(value))` 和 `Ok(None)`。
需要值的宿主可[在执行前检查](../host/README.md#判断程序有没有返回值)。穷举匹配语法树时补上 `Expr::Statements`。函数和闭包的调用接口保持不变。

[复合语句](../spec/evaluation.md#复合语句)使用 `Expr::Compound(body)`。穷举匹配 `Expr` 的宿主要处理这个分支，按[程序结构](../host/README.md#不执行脚本也能取得列名)递归访问 `body`。`{ 1; }` 在外层有值，求值得到 `Ok(Some(Value::Null))`。只有块外也加分号，整个程序才没有返回值。

[字段函数管道](../spec/functions.md#调用字段中的函数)新增 `ast::PipeRight::Apply`，穷举匹配的宿主需遍历[目标字段和实参](../host/README.md#不执行脚本也能取得列名)。在旧版上可把 `a | @m:f(b)` 写成 `{ a as @v; @m:f(@v,b) }`，其中 `@v` 选用不与已有引用冲突的新名字。若 `a` 会引入块外还要使用的绑定，将两步直接写在外层。

### 位置与数量要求整数值

数组下标、切片两端、文本长度和分组大小遇到小数部分都报 `Domain`。保留早期 HelixExpr 的向零截断时，在对应实参上显式调用 `int`，例如把 `take(@xs,@n)` 改成 `take(@xs,int(@n))`。
如果本来希望四舍五入，就用 `round`。`1.0` 和 `2/2` 这类整数值仍可直接传入，负整数的倒数规则不变。具体规则见[位置与数量](../functions/sequences.md#位置与数量)。

### 从早期记录改用关联列表

把 `{x:1}` 改成 `[["x",1]]`，保留 `@r:x`。现在[重名键取第一项，缺键返回空值](../spec/values.md#重名键和缺键)。用 `assoc` 区分缺键与值为 `null` 的键。
花括号现在包围一段计算。`{"x":"y"}` 会被读成对文本取键，求值时报 `Type`。要保留这对键值，写 `[["x","y"]]`。
空记录原来为真，空数组为假。键值对的顺序会影响比较。hxe 展开最外层数组，整行要写进一列时用 `str`。

```console
$ hxe -E '[["x",1],["x",2]] as @r; str([@r:x,assoc(@r,"missing"),@r])'
[1,null,[["x",1],["x",2]]]
```

### 高阶函数的回调实参

**检查已知回调。** 从 `79f8c66` 升级时，查找传给高阶函数的已知回调，尤其是通过局部别名调用或用 `_` 传入回调的地方。下列写法现在都在执行前报 `Arity`，即使用 `if` 跳过调用也会检查。

| 旧写法 | 旧版行为 | 改写示例 |
| --- | --- | --- |
| `(std:map)(print([1]),std:pow)` | 打印 `[1]` 后报错 | 要逐项求平方，写 `(std:map)(print([1]),x=>pow(@x,2))` |
| `std:pow \| map(null,_)` | 得 `null` | 固定指数，写 `(x=>pow(@x,2)) \| map(null,_)` |
| `(std:reduce)(null,9,std:abs)` | 得初值 9 | 明确怎样累计，例如 `(std:reduce)(null,9,(s,x)=>@s+abs(@x))` |

**按真假分组。** `partition` 的第一组现在接受所有真值。返回布尔值的谓词无须修改。要只接收布尔值 `true`，可先保存原谓词的返回值，保证每项只调用一次。

```console
$ hxe -E '(x=>@x) as @p; partition([true,1,false],x=>{ @p(@x) as @v; is_bool(@v) and @v })'
[true]	[1,false]
```

**动态回调的求值顺序。** 以下是更早版本的变化。

`map(null,int("bad"))` 以前返回 `null`，`map(1,int("bad"))` 以前在 `map` 报错。现在两者都先计算[回调实参](../functions/higher-order.md#实参和回调何时执行)，在 `int` 报错。
要跳过空值，写 `if(is_null(@xs),null,map(@xs,first(@fs)))`。

```console
$ hxe -E 'map(null,int("bad"))'
hxe: Type at bytes 9..12 (Cannot convert the text argument to an integer)
$ hxe -E 'map(1,int("bad"))'
hxe: Type at bytes 6..9 (Cannot convert the text argument to an integer)
```

### 先扫描整个数组再截取

内置 `scan` 直接接内置 `take_while` 时，现在每步更新后立即检查保留条件。已有脚本若依赖停止项之后的输出或错误，先用 `as` 保存整个扫描结果，再截取该数组。下面第二条命令保留了早期 hxe 的输出顺序。

```console
$ hxe -E '[1,2,99] | scan(0,(s,x)=>print(@s+@x)) | take_while(s=>@s<3) | str()'
1
3
[1]
$ hxe -E '[1,2,99] | scan(0,(s,x)=>print(@s+@x)) as @states; @states | take_while(s=>@s<3) | str()'
1
3
102
[1]
```

### 先完成整个映射或筛选再截取

直接接到截取函数的 `map`、`filter` 和 `flat_map` 会和 `scan` 一起逐项执行。截取后的数组仍可正常使用。若早期 HelixExpr 脚本依赖完整处理的输出或错误，可在相应调用后用 `as` 保存整个结果。多步之间都需要保持旧有的执行顺序时，在每步后分别绑定。下面第二条命令先打印 99，再返回前缀。

```console
$ hxe -E '[1,2,99] | map(x=>print(@x)) | take_until(x=>@x==2) | str()'
1
2
[1,2]
$ hxe -E '[1,2,99] | map(x=>print(@x)) as @values; @values | take_until(x=>@x==2) | str()'
1
2
99
[1,2]
```

### 负号和 q 文本

[乘方先于负号](../spec/operators.md#乘方和前缀)。要对最小整数本身乘方，给负数加括号。

```console
$ hxe -E '-9223372036854775808**0'
hxe: Overflow at bytes 1..20
$ hxe -E '(-9223372036854775808)**0'
1
```

紧邻的 `q(` 引出[文本](../spec/syntax.md#文本)，内部括号需要转义。调用宿主函数 `q` 时留空格，写 `q (1+(2))`。

```console
$ hxe -E 'q(1+(2))'
hxe: Syntax at bytes 4..5
$ hxe -E 'q(1+\(2\))'
1+(2)
```

### 接近求值上限的调用

把文本或数组先绑定再读取，不再为相同内容反复付出复制成本。现在每次扫描、构造或重排都会计入[工作量](../spec/diagnostics.md#工作量和容量)。

- 回调反复对同一文本分词时，把 `map(@xs,i=>str:wordcount(@s))` 改成 `str:wordcount(@s) as @n; map(@xs,i=>@n)`。先确认输入非空，或允许提前执行分词。
- 要按降序生成序列，直接指定起点、终点和负步长，省去一次重排。
- 循环中不断给累计值套一层数组，会在构造第 97 层时超限。若只需收集各步结果，改用 `map` 或 `scan` 保存并列的项。

```console
$ hxe -E 'len(reverse(range(0,600000)))'
hxe: Limit at bytes 4..11 (Evaluation work budget exceeded)
$ hxe -E 'len(range(599999,-1,step=-1))'
600000
```

早期版本的 `fmt` 只计入替换字段。现在[扫描模板和写出结果](../functions/fmt.md#格式说明符)都按 UTF-8 字节计量。
下例第一条命令在旧版用 `len` 计算字符数，曾返回 999998。两次调用和两个字面量占 4 单位，扫描模板占 16 单位，输出中的两个汉字占 6 单位。字段宽度最多为 999974。也可以把输出拆到多次求值中。

```console
$ hxe -E 'str:len(fmt("%(:999996)中中",0))'
hxe: Limit at bytes 8..11 (Evaluation work budget exceeded)
$ hxe -E 'str:len(fmt("%(:999974)中中",0))'
999976
```

Rust 的 [`optimized()`](../host/README.md#预先计算常量) 现在也会在调用处检查格式精度和[正则替换的展开上界](../functions/regex.md#替换模板)。
原来只有优化后才成功的调用可能报 `Limit`。可以降低不必要的精度，或把大文本的生成和替换分开求值。

Rust 的 [`Closure` 和 `Function`](../host/functions.md#调用函数值) 在创建时都计入 Lambda 节点，调用时都检查完整实参。
若只用到大数组中的一项，可以在捕获或传参前先取出它。
Rust 的文本和数组改用[只读共享类型](../host/README.md#构造和共享文本与数组)。传入已有的 `String` 或 `Vec<Value>` 时，用 `Value::Text(s.into())` 或 `Value::List(items.into())`。

## 核对输出和错误

使用 `-H` 或 `--header-hash1` 时，先核对[自动生成的结果列名](../cli/output.md#表头怎样生成)。例如 `(-@x)**2` 的列名从 `-@x ** 2` 改为 `(-@x) ** 2`，`type(1.0)` 的列名从 `type(1)` 改为 `type(1.0)`。文本的引号、反斜杠和控制字符的写法也有变化，详见[新旧表头对照](tva.md#自动生成的结果列名)。
若后续步骤依赖列名，可写 `(-@x)**2 as @square`，下游用 `@square` 读取。
引号键包含字面反斜杠时，原脚本 `@r:"\n"` 仍按反斜杠和字母 `n` 查键。下游读取它的自动列名时，把 `@'@r:"\n"'` 改成 `@'@r:"\\n"'`，或在上游用 `as @slash` 固定列名。
直接投影输入列时保留字段内部的回车。若下游依赖旧版把它显示成字面 `\r` 的行为，也可显式指定列名。

hxe [把结果字段里的 `null` 写成空字段](../cli/output.md#空结果和替换目标)。第二列的计算结果为空值时，原来写成 `A\tnull\n` 的行现在写成 `A\t\n`。文本 `"null"` 和嵌套数组里的空值表示保持原样。如果接收端仍需四个字母作为缺失标记，在对应结果位置写 `if(is_null(@x),"null",@x)`。

用 `hxe -c script.hxe` [检查脚本](../cli/options.md#位置脚本与静态检查)，再带数据核对列名、行数和累计值。用 `type` 区分显示结果相同的整数和浮点数。
最后加一条错误记录，核对[退出码和已写出的内容](../cli/output.md#结果文件和退出码)。诊断文案可能变化，Rust 程序可检查[错误类别与字节范围](../host/README.md#定位输入错误)。

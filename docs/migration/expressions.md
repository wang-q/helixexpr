# 改写 TVA 表达式

[迁移命令](README.md) · [调用与参数](#改写表达式) · [文本连接](#文本连接与连续加号) · [下标和范围](#下标数量与范围) · [数值和模板](#数值模板和文本处理) · [跨行状态](#跨行变量的初值)

先在旧脚本里搜 `=>`、`|`、`++` 和 `fmt(`，再核对涉及数字、条件和累计值的结果。这里以 TVA `5cd509f` 为基线。只升级独立仓库时，见[早期 HelixExpr](helixexpr.md)。

## 改写表达式

下表只列表达式源码。命令行外层的引号由 Shell 处理。

| TVA | HelixExpr |
| --- | --- |
| `@price * @qty as @total; @total` | 宿主提供输入时写法相同 |
| `map([1,2], x => x * 2)` | `map([1,2], x => @x * 2)` |
| `nth([10,20],1)` | 写法相同，越界返回 `null` |
| `range(4) \| join(_, ", ")` | 原写法仍可用。也可以写 `range(4) \| join(", ")`，管道把左值放在首位 |
| `1 \| pow(2,3)` | 旧版忽略了左值，取 2 的三次方可直接写 `pow(2,3)`。原写法现在传入三个参数，报 `Arity` |
| `fmt("%(@name)")` | 原先只查变量，现可直接读同名输入列。动态模板改用显式传参，如 `fmt(@template,@name)` 配合模板 `"%()"` |
| `@1`、`@0`、`@__file` | hxe 提供列、整行和文件名。Rust 用 [bind_row](../host/rows.md#表格输入) 绑定列和整行，用 [Session](../host/rows.md#连续求值环境) 传入文件名。网页里可[模拟逐行输入](../examples/troubleshooting.md#模拟逐行输入) |

检查[管道调用](../spec/functions.md#管道)时，要把自动传入的首参也算进去。原来传入多余参数的
`truncate`、`slice` 和 `regex_extract` 也可能报 `Arity`，按[签名](../functions/README.md#内置函数)删去多余实参。

还有一种管道会改变变量可见范围。在 TVA 里，管道右侧的普通绑定只在管道副本内有效。下面的程序会打印 8，随后报缺列。
hxe 中后面的 `@x` 可以读到 8。去掉 `_,` 也得到相同结果。

```console
$ hxe -E 'null | map(_,print(8) as @x); @x'
8
8
```

要核对原输入，见[管道差异 S06 和 S10](../maintenance/tva/differences.md#调用管道和匿名函数)。

## 函数和数据

逐行脚本先核对[跨行变量的初值](#跨行变量的初值)，再看[何时保存累计值](#连续求值)。
如果只知道旧函数名，可以查[原函数与差异编号](../maintenance/tva/README.md#按原函数名查阅)。

### 文本连接与连续加号

升级前检查旧脚本中的连接运算符，包括没有空格的写法。文本操作数参与加法会报 `Type`，
两个数值参与时则可能正常执行并得到不同结果。按原来的操作数分组改写，不能只替换字符。

| TVA | HelixExpr | 预期文本 |
| --- | --- | --- |
| `1 ++ 2 + 3` | `concat(1,2 + 3)` | `"15"` |
| `"chr" ++ 7` | `concat("chr",7)` | `"chr7"` |
| `@first ++ " " ++ @last` | `fmt("%(@first) %(@last)")` | 两个名字间保留空格 |

例如 `1++2` 在 TVA 中产生文本 `"12"`，在 hxe 中读作 `1 + (+2)`。用 `type` 可以同时核对值和类型。

```console
$ hxe -E '[1++2,type(1++2),concat(1,2),type(concat(1,2))]'
3	int	12	string
```

`concat("a",null)` 从 `"anull"` 变成 `"a"`，`join([1,null],",")` 从 `"1,null"` 变成 `"1,"`。
要保留原来的标记，可以先用 `if(is_null(@x),"null",@x)` 区分空值和空文本。
Rust 调用方构造语法树时将 `BinaryOp::Concat` 改为 `Expr::call("concat", args)`。
HelixLang 路径中的相对坐标、引号内的字面文本和原版 tva 中的历史示例不需要改写。

### 下标、数量与范围

`item`、`nth`、`replace_nth` 和 `slice` 的下标向零截断，负下标从末尾倒数。
`nth([10,20,30],1.7)` 从 30 改为 20，`slice([1,2,3,4],1.2,3.7)` 从 `[2,3,4]` 改为 `[2,3]`。
要保留原来的浮点取整结果，可显式调用 `round`。
`take`、`drop`、`truncate`、`grouped` 的数量向零截断。前两个函数以负数从末尾倒数切分，
旧脚本若要把负数当零，可写 `max(0,round(@n))`。分组大小至少为 1。
`range` 保留浮点参数，步长须有限且非零。旧脚本需要整数序列时先对各参数调用 `round`。

对文本使用 [take 和 drop](../functions/sequences.md#take-和-drop) 时，计数单位从字节改成了 Unicode 标量。
`take(null,2)` 在两个命令行入口都得到 `"nu"`。TVA 内部的数组版对空值返回空值，公开入口却把 `null` 交给了文本版。
[`replace_nth`](../functions/collections.md#itemnth-和-replace_nth) 越界报 `Bounds`，TVA 旧实现报类型错误。

### 数组与文本

| 要检查的操作 | 影响和改写方法 |
| --- | --- |
| 计数和截取 | `len("中文")` 从 6 变为 2。[`substr`](../functions/sequences.md#substr) 的负起点从末尾倒数，负长度从末尾排除相应数量的字符。[`truncate`](../functions/sequences.md#truncate) 的后缀长于上限时仍完整保留。三者都按 Unicode 标量计数 |
| 拆分和拼接 | `split("中文","")` 得 `["中","文"]`，TVA 在首尾各多一个空字符串。文本拼接 `concat(123,[])` 报 `Type`，可写 `concat(123,str([]))` |
| 查找和去重 | TVA 的 `unique` 和数组版 `contains` 按显示文本比较。现在区分数字与文本，整数和浮点数按数值比较，数组逐层比较。例如 `unique([1,"1",1.0])` 从 `[1]` 变成 `[1,"1"]` |
| 取首尾 | 空数组取首尾得到 `null`，见[首尾元素](../functions/collections.md#first-和-last) |
| 比较和排序 | 文本比较沿用 `lt`、`le`、`gt`、`ge`，`"apple" < "banana"` 在两边都报错。混合类型[排序](../functions/higher-order.md#稳定排序)统一按 TVA 的 `sort_by` 规则，`sort(["10",2,"1"])` 得 `[2,"1","10"]`。排序键必须可比较，同键保留原顺序 |

### 类型判断

`type` 和七个类型判断函数沿用 tva 对共同值类型的命名和判据。另有 `is_finite`、`is_inf`、`is_nan` 检查数值的有限性，见[类型判断](../spec/values.md#值的集合)。
关联列表的类型名为 `"list"`。日期时间的类型名为 `"datetime"`。Lambda 可绑定、调用、捕获和返回，也可存入数组。

### 数值、模板和文本处理

| 旧脚本用法 | 现在的结果 | 需要核对什么 |
| --- | --- | --- |
| `2**3` 输出 8，类型为浮点 | 仍输出 8，类型为整数 | 需要浮点结果时用 [pow](../functions/numbers.md#幂和对数)。除乘方外，整数结果越界报 `Overflow` |
| `9007199254740993 > 9007199254740992.0` 为假 | 为真 | [大整数比较](../spec/operators.md#比较)保留低位，复查筛选边界 |
| `1/0` 和 `1%0` 使计算停止 | 分别得到 `Inf` 和 `NaN` | 先检查除数，或用 [is_finite](../spec/values.md#非有限浮点数) 检查结果 |
| `min([1,2],5)` 得 5 | 展开一层数组后得到 1 | [四个聚合函数](../functions/numbers.md#数值与缺省值)都跳过空值，只有 `min`、`max` 还跳过函数 |
| 模板里的 `%(0)` 取第一个参数 | 报 `Bounds` | 改成 `%(1)`。整数补零写 `%(:05)`，浮点左对齐写 `%(:<5.2)`，见[格式说明符](../functions/fmt.md#格式说明符) |
| `fmt("%()",[1,2,3])` 输出 `[list]` | 报 `Type` | 用 `fmt("%()",str([1,2,3]))` 写出数组内容 |
| 解析时间时忽略数字偏移量 | 换算到 UTC，同一时刻可能跨日 | 按原始日期分组时先保留日期字段，见[日期时间](../functions/datetime.md#日期时间) |

例如第一列编号为 `007` 时，旧版的 `fmt("%(@1)")` 和 `fmt("%(@0)")` 都取到原文 `007`。
现在 `@1` 读到整数 7，`@0` 读到整行。下例分别演示直接取值、补足三位和[保留原始位数](../examples/fields.md#保留编号开头的零)。

```console
$ hxe -r 007,3 -r 0007,4 -E '[fmt("%(@1)"),fmt("%(@1:03)"),first(split(@0,"\t"))]'
7	007	007
7	007	0007
```

算术运算符要求数值。取整、绝对值、平方根和标量极值沿用 TVA 的[数字文本转换](../functions/numbers.md)。
三角函数默认按弧度计算。迁移[旧 HXS 图稿](../design/hosts.md#符号设计与宿主语言兼容性)时，将按度计算的 `sin(90)` 改写为 `sin_deg(90)`。
正则、摘要与 Base64 的输入为文本。无效模式、日期、编码及格式的例子见[回归测试](../../tests/functions.rs)。
在 Rust 应用里调用 `now`、`env`、`cwd`、`version`、`platform`、`print` 和 `eprint` 时，先[注册标准环境](../host/functions.md#注册标准环境)。

### 条件分支中的绑定和输出

`if`、`and`、`or` 和 `default` 沿用 TVA 的[真假判据](../spec/operators.md#真假)。
旧版 `if` 会计算三个实参，hxe 只计算条件和选中的分支。因此 `if(true,1,int("bad"))` 从报错变为返回 1，
`if(true,1,print("bad"))` 也不再打印 `bad`。[`default`](../spec/operators.md#条件选择与短路) 仍然计算两个实参。

下面第一条命令在 TVA 中最后读到 3。在 hxe 中，分支内的绑定只在分支内有效，最后仍读到最初的 1。
要继续使用选中的值，把绑定放到 `if` 外面，像第二条那样写。

```console
$ hxe -E '1 as @x; if(true,2 as @x,3 as @x); @x'
1
$ hxe -E 'if(true,2,3) as @x; @x'
2
```

### 跨行变量的初值

旧版读取任意未定义的 `@__` 名字都会得到 `null`。现在 hxe 会为[顶层跨行绑定](../spec/rows.md#跨行变量)补初值。
旧脚本若把 `@__sum` 拼成了 `@__smu`，会从逐行输出 10、20、30 变成在绑定时报告 `UnknownName`。先核对读写两处的拼写。

```console
$ hxe -r 10 -r 20 -r 30 -E 'default(@__smu,0)+@1 as @__sum'
hxe: <inline>:1: UnknownName at bytes 8..14
$ hxe -r 10 -r 20 -r 30 -E 'default(@__sum,0)+@1 as @__sum'
10
30
60
```

如果原来只在数组、函数或条件内部写 `as @__sum`，把更新移到最外层，再在下一步取值。`@__index` 和 `@__file` 由宿主提供，只能读取。
在 Rust 中需要[建立会话](../host/rows.md#连续求值环境)。没有启用会话时，公共库和 HXS 都不会按前缀创建变量。

### 连续求值

旧版每次绑定就写入共享表。迁移后，[同一行的更新一起提交](../spec/rows.md#会话)，失败行保留上次成功的累计值。
已经发生的外部输出仍可见。返回 `false`、`null`、`Inf` 或 `NaN` 都算求值成功。

例如筛选累计值达到 30 的记录时，第一行 10 没有写出，却使第二行的累计值正好达到 30。

```console
$ hxe -r 10 -r 20 -r 30 -fE 'default(@__sum,0)+@1 as @__sum; @__sum >= 30'
20
30
```

`skip-null` 也保留不输出的行对累计值的影响。只想累计符合条件的值时，[把条件放在更新之前](../examples/totals.md#只累计达标行)。
一条 hxe 命令中的多个文件会[接着累计](../cli/input.md#顺序执行与多文件)，需要各自从零开始时[分别运行](../examples/files.md#每份表从零开始)。

改写后按[兼容性审核清单](README.md#兼容性审核清单)检查值、类型、列名和错误。

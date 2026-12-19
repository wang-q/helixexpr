# 从 TVA 和早期 HelixExpr 迁移脚本

[文档目录](README.md) · [换命令](#tva-的迁移范围) · [改表达式](#改写表达式) · [核对结果](#兼容性审核清单) · [升级早期 HelixExpr](#早期版本的语法和求值变化)

把 TVA 脚本迁到 hxe 时，先换命令，再检查表达式。本页以 [TVA `5cd509f`](maintenance/tva/README.md) 为基线。
只升级 HelixExpr 时，可以直接查[记录、回调和语法的变化](#早期版本的语法和求值变化)。

## TVA 的迁移范围

TVA 的 `expr`、`extend` 和 `mutate` 在 hxe 中共用一个入口。下表给出对应的模式，[命令行手册](cli/README.md#用同一张表比较五种模式)用同一份输入展示输出。

| TVA 入口 | hxe 参数 | 输出示例 |
| --- | --- | --- |
| `expr` | 默认或 `--mode eval` | [每行输出求值结果](cli/README.md#eval-计算新行) |
| `expr --mode skip-null` | `-s` 或 `--mode skip-null` | [跳过空值](cli/README.md#skip-null-跳过空结果)，保留 `0`、`false` 和空文本 |
| `expr --mode filter` | `-f` 或 `--mode filter` | [按条件保留原行](cli/README.md#filter-保留原行) |
| `extend` 或 `expr --mode extend` | `-a` 或 `--mode extend` | [在原字段后追加结果](cli/README.md#extend-追加一列或多列) |
| `mutate` 或 `expr --mode mutate` | `-u` 或 `--mode mutate` | [按末尾绑定替换已有列](cli/README.md#mutate-替换已有列) |

从管道读入要在数据源位置写 `stdin`。省略数据源时只求值一次，见[命令参数与输入](cli/input.md#命令参数与输入)。

TVA 的全局 `--help-expr` 对应 `hxe --help-expr`。旧帮助中的 `@__row` 没有对应的内置输入。取整行写 `@0`，取记录序号写 `@__index`。原生 filter、select 等命令继续由 TVA 管理。

### 先迁移一条命令

假设原命令是 `tva expr -r 2,3 -r 4,5 -E 'map([@1,@2], x => x * x)'`，要把每行的两列分别平方。
只把 `tva expr` 换成 `hxe` 会在箭头右边的第一个 `x` 报 `Syntax at bytes 18..19`。
保留列引用和箭头左侧的参数声明，在读取参数的两处各加一个 `@`。[构建 hxe](cli/README.md#运行第一条命令) 后试算。

```console
$ hxe -r 2,3 -r 4,5 -E 'map([@1,@2], x => @x * @x)'
4	9
16	25
```

两行的输出都和原命令相同。接下来要检查那些仍能运行、结果却变了的表达式。

## 改写表达式

先检查参数引用、管道和[连续加号](#文本连接与连续加号)。下表只列表达式源码，命令行外层的引号由 Shell 处理。

| TVA | HelixExpr |
| --- | --- |
| `@price * @qty as @total; @total` | 宿主提供输入时写法相同 |
| `map([1,2], x => x * 2)` | `map([1,2], x => @x * 2)` |
| `1 ++ 2 + 3` | `concat(1,2 + 3)` 保留文本结果 `"15"` |
| `nth([10,20],1)` | 写法相同，越界返回 `null` |
| `range(4) \| join(_, ", ")` | 原写法仍可用。也可以写 `range(4) \| join(", ")`，管道把左值放在首位 |
| `1 \| pow(2,3)` | 旧版忽略了左值，取 2 的三次方可直接写 `pow(2,3)`。原写法现在传入三个参数，报 `Arity` |
| `fmt("%(@name)")` | 原先只查变量，现可直接读同名输入列。动态模板改用显式传参，如 `fmt(@template,@name)` 配合模板 `"%()"` |
| `@1`、`@0`、`@__file` | hxe 提供列、整行和文件名。Rust 接入时用 [bind_row](host/rows.md#表格输入)，网页里可[模拟逐行输入](examples/playground.md#模拟逐行输入) |

检查[管道调用](spec/functions.md#管道)时，要把自动传入的首参也算进去。原来传入多余参数的
`truncate`、`slice` 和 `regex_extract` 也可能报 `Arity`，按[签名](functions/README.md#内置函数)删去多余实参。

## 函数和数据

逐行脚本先核对[跨行变量的初值](#跨行变量的初值)，再看[何时保存累计值](#连续求值)。
如果只知道旧函数名，可以查[原函数与差异编号](maintenance/tva/README.md#按原函数名查阅)。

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

对文本使用 [take 和 drop](functions/sequences.md#take-和-drop) 时，计数单位从字节改成了 Unicode 标量。
`take(null,2)` 在两个命令行入口都得到 `"nu"`。TVA 内部的数组版对空值返回空值，公开入口却把 `null` 交给了文本版。
[`replace_nth`](functions/collections.md#itemnth-和-replace_nth) 越界报 `Bounds`，TVA 旧实现报类型错误。

### 数组与文本

| 要检查的操作 | 影响和改写方法 |
| --- | --- |
| 计数和截取 | `len("中文")` 从 6 变为 2。[`substr`](functions/sequences.md#substr) 的负起点从末尾倒数，负长度从末尾排除相应数量的字符。[`truncate`](functions/sequences.md#truncate) 的后缀长于上限时仍完整保留。三者都按 Unicode 标量计数 |
| 拆分和拼接 | `split("中文","")` 得 `["中","文"]`，TVA 在首尾各多一个空字符串。文本拼接 `concat(123,[])` 报 `Type`，可写 `concat(123,str([]))` |
| 查找和去重 | TVA 的 `unique` 和数组版 `contains` 按显示文本比较。现在区分数字与文本，整数和浮点数按数值比较，数组逐层比较。例如 `unique([1,"1",1.0])` 从 `[1]` 变成 `[1,"1"]` |
| 取首尾 | 空数组取首尾得到 `null`，见[首尾元素](functions/collections.md#first-和-last) |
| 比较和排序 | 文本比较沿用 `lt`、`le`、`gt`、`ge`，`"apple" < "banana"` 在两边都报错。混合类型[排序](functions/higher-order.md#稳定排序)统一按 TVA 的 `sort_by` 规则，`sort(["10",2,"1"])` 得 `[2,"1","10"]`。排序键必须可比较，同键保留原顺序 |

### 类型判断

`type` 和七个类型判断函数沿用 tva 对共同值类型的命名和判据。另有 `is_finite`、`is_inf`、`is_nan` 检查数值的有限性，见[类型判断](spec/values.md#值的集合)。
关联列表的类型名为 `"list"`。日期时间的类型名为 `"datetime"`。Lambda 可绑定、调用、捕获和返回，也可存入数组。

### 数值、模板和文本处理

| 旧脚本用法 | 现在的结果 | 需要核对什么 |
| --- | --- | --- |
| `2**3` 输出 8，类型为浮点 | 仍输出 8，类型为整数 | 需要浮点结果时用 [pow](functions/numbers.md#幂和对数)。除乘方外，整数结果越界报 `Overflow` |
| `9007199254740993 > 9007199254740992.0` 为假 | 为真 | [大整数比较](spec/values.md#比较)保留低位，复查筛选边界 |
| `1/0` 和 `1%0` 使计算停止 | 分别得到 `Inf` 和 `NaN` | 先检查除数，或用 [is_finite](spec/values.md#非有限浮点数) 检查结果 |
| `min([1,2],5)` 得 5 | 展开一层数组后得到 1 | [四个聚合函数](functions/numbers.md#数值与缺省值)都跳过空值，只有 `min`、`max` 还跳过函数 |
| 模板里的 `%(0)` 取第一个参数 | 报 `Bounds` | 改成 `%(1)`。整数补零写 `%(:05)`，浮点左对齐写 `%(:<5.2)`，见[格式说明符](functions/fmt.md#格式说明符) |
| `fmt("%()",[1,2,3])` 输出 `[list]` | 报 `Type` | 用 `fmt("%()",str([1,2,3]))` 写出数组内容 |
| 解析时间时忽略数字偏移量 | 换算到 UTC，同一时刻可能跨日 | 按原始日期分组时先保留日期字段，见[日期时间](functions/datetime.md#日期时间) |

例如第一列编号为 `007` 时，旧版的 `fmt("%(@1)")` 和 `fmt("%(@0)")` 都取到原文 `007`。
现在 `@1` 读到整数 7，`@0` 读到整行。下例分别演示直接取值、补足三位和[保留原始位数](examples/fields.md#保留编号开头的零)。

```console
$ hxe -r 007,3 -r 0007,4 -E '[fmt("%(@1)"),fmt("%(@1:03)"),first(split(@0,"\t"))]'
7	007	007
7	007	0007
```

算术运算符要求数值。取整、绝对值、平方根和标量极值沿用 TVA 的[数字文本转换](functions/numbers.md)。
三角函数默认按弧度计算。迁移[旧 HXS 图稿](design/hosts.md#符号设计与宿主语言兼容性)时，将按度计算的 `sin(90)` 改写为 `sin_deg(90)`。
正则、摘要与 Base64 的输入为文本。无效模式、日期、编码及格式的例子见[回归测试](../tests/functions.rs)。
在 Rust 应用里调用 `now`、`env`、`cwd`、`version`、`platform`、`print` 和 `eprint` 时，先[注册标准环境](host/functions.md#注册标准环境)。

### 条件分支中的绑定和输出

`if`、`and`、`or` 和 `default` 沿用 TVA 的[真假判据](spec/values.md#真假)。
旧版 `if` 会计算三个实参，hxe 只计算条件和选中的分支。因此 `if(true,1,int("bad"))` 从报错变为返回 1，
`if(true,1,print("bad"))` 也不再打印 `bad`。[`default`](spec/evaluation.md#条件选择与短路) 仍然计算两个实参。

下面第一条命令在 TVA 中最后读到 3。在 hxe 中，分支内的绑定只在分支内有效，最后仍读到最初的 1。
要继续使用选中的值，把绑定放到 `if` 外面，像第二条那样写。

```console
$ hxe -E '1 as @x; if(true,2 as @x,3 as @x); @x'
1
$ hxe -E 'if(true,2,3) as @x; @x'
2
```

### 跨行变量的初值

旧 tva 读取任意未定义的 `@__` 名字都会得到 `null`。迁移后，hxe 启用 `Session`，由它在绑定输入前检查单条表达式或分号序列中每条表达式的顶层 `as @__名字`。
同名目标只初始化一次，已有的宿主值保持不变。Lambda、条件分支和数组内部的绑定不声明跨行输入。
未启用会话时，公共库和 HXS 都不根据前缀自动创建变量。

例如输入依次为 10、20、30 时，`default(@__sum,0) + @value as @__sum` 的首行读到 `null`，
沿用逐行累计的结果为 10、30、60。若误写为 `default(@__smu,0) + @value as @__sum`，
旧版输出 10、20、30，迁移后绑定输入时在 `@__smu` 报 `UnknownName`。
只读的 `@__index` 等名字由宿主提供。

### 连续求值

旧 tva 在执行每个跨行绑定时立即写入共享表。迁移后，每次命令创建一个 [Session](host/rows.md#连续求值环境)，
按输入顺序求值。切换文件时保留累计值，按新表头重新绑定列。宿主按整个输入流从 1 开始编号，
更新文件名。命令结束释放环境，新命令从初值开始。`@__index` 和 `@__file` 只读。

同一行中，后续表达式读到最近一次绑定的值。整行成功后，每个名字最后一次顶层绑定一起生效。
例如 `default(@__sum,0)+@1 as @__sum; @__sum >= 30` 依次处理 10、20、30 时，
第一行虽被 `filter` 丢弃，第二行仍读到前一行累计的 10。`skip-null` 同理。
返回 `false`、`null`、`Inf` 或 `NaN` 均属成功。求值报错保留之前的全部累计值。
已发生的外部输出无法撤销，求值成功后写文件失败也不撤销状态。

## 早期版本的语法和求值变化

升级早期 HelixExpr 时，先检查绑定和函数调用。把 `3 as @a as @b` 改成 `3 as @a; @a as @b`。
用 `as @f` 给函数取名后，调用从 `f(3)` 改为 `@f(3)`。裸调用只查内置和宿主函数，遇到同名函数可能得到不同结果。

### 从早期记录改用关联列表

本项修订独立仓库早期版本的扩充。TVA `5cd509f` 不接受 `{}` 或 `{x:1}`，也没有 `record` 类型。
HelixExpr `f7c7ea4` 及此前的记录写法按下表迁移。设计理由见[用数组表示关联列表](design/README.md#用数组表示关联列表)。

| 早期 HelixExpr | 现在的写法或结果 |
| --- | --- |
| `{id:"001",x:2} as @r` | `[["id","001"],["x",2]] as @r`。旧字面量在左花括号处报 `Syntax`，字符串和格式模板中的花括号不变 |
| `type({})` 为 `"record"`，空记录为真 | `type([])` 为 `"list"`，空数组为假。检查 `if`、`default` 和筛选条件 |
| `{x:1,x:2}` 报 `Duplicate` | `[["x",1],["x",2]]` 两项都保留，按键取第一项 |
| `@r:x`、`@r:"unit price"` | 固定键写法不变。动态键写 `lookup(@r,@key)` |
| 缺键报 `UnknownName` | 缺键返回 `null`。用 `is_null(assoc(@r,"x"))` 判断键是否缺失。未绑定的 `@r` 仍报 `UnknownName` |
| 比较和去重忽略字段顺序，记录不能作排序键 | 按数组顺序逐项比较，换序后可以不相等。按指定字段排序仍写 `sort_by(@rows,r=>@r:x)` |
| `str` 按字段名排序，hxe 把记录写入一列 | 保留键值对的顺序，hxe 会展开最外层数组。要把一行写入一列，用 `str(@r)` |
| Rust 的 `Value::Record`、`ast::Expr::Record` | 改用嵌套的 `Value::List` 和数组语法树。`Expr::Field` 保留，见[宿主接入](host/README.md#传入关联列表) |

### 高阶函数的回调实参

[差异 S15](maintenance/tva/differences.md#调用管道和匿名函数) 已恢复 TVA 的求值顺序。HelixExpr `daec3ca` 在输入为 `null`
时会跳过动态回调实参，直接写出的 Lambda 却能留下绑定。现在 `map(null,print(8) as @x); @x` 会打印并返回 8，
`map(null,int("bad"))` 会在 `int` 报 `Type`。这也修复了嵌套遍历读到上一次迭代闭包的问题。

[差异 S16](maintenance/tva/differences.md#调用管道和匿名函数) 同样恢复 TVA 的顺序。HelixExpr `fd12bdc` 遇到非数组且非 `null` 的首参时立即报错。
现在 `reduce(1,print(2),print(3))` 依次打印 2、3，随后 `reduce` 报 `Type`。
`map(1,int("bad"))` 的错误位置从 `map` 移到 `int`。已经产生的输出不会撤回，失败行仍不提交会话状态。
若业务上只处理数组，其他输入一律返回空值，可写 `if(is_list(@xs),map(@xs,first(@fs)),null)`。

只想跳过 `null` 输入时写 `if(is_null(@xs),null,map(@xs,first(@fs)))`。
归约时可先把初值绑定为 `@init`，再写 `if(is_null(@xs),@init,reduce(@xs,@init,first(@fs)))`。
要在条件外继续引用回调，应在条件之前绑定它。只想延后逐项转换时，把转换写进 Lambda 体即可。
仍要核对回调的参数个数。静态已知的回调和空数组的动态检查分别见 [S14、S26](maintenance/tva/differences.md#调用管道和匿名函数)，
现行规则见[高阶函数](functions/higher-order.md#实参和回调何时执行)。

管道继续按 HelixExpr 的传参和绑定规则处理。TVA 的多参数函数需要显式写 `_`（S06），
管道右侧的普通绑定也只在管道副本内有效（S10）。例如 `null | map(_,print(8) as @x); @x`
在 TVA 打印 8 后报缺列，HelixExpr 打印并返回 8。去掉 `_,` 在 HelixExpr 得到相同结果。

### 两处语法边界的决定

以下现象在 TVA `5cd509f` 和 HelixExpr `76be236` 上初次对照，在编写语言规范时以 HelixExpr `6f498b3` 复核。
两项决定均已确认。[语法一致性测试](../tests/conformance/syntax.rs)检查原始分组、字节范围、显式改写和宿主注册前后。

1. **最小整数与负号的优先级**。`-9223372036854775807**0` 在两边都得 −1。
   TVA 无法直接写出最小整数。早期 HelixExpr 为了表示 `i64::MIN`，提前把负号和数字合并，
   使 `-9223372036854775808**0` 和 `(-9223372036854775808)**0` 都得 1。
   显式写成 `-(9223372036854775808**0)` 则在正整数处报 `Overflow`。方法调用也有同样的分组差别。
   现在按[统一优先级](spec/syntax.md#乘方和前缀)先读取底数或接收者。
   `-9223372036854775808**0` 在 `1..20` 报 `Overflow`。要得到整数 1，写 `(-9223372036854775808)**0`。
   单独写 `-9223372036854775808`、用它参与加减或取余仍然有效。
2. **`q(` 与同名宿主函数**。`q(1+2)` 和 `q(1+\(2\))` 在两边都得到文本。
   `q(1+(2))` 中的内层括号未转义，TVA 报解析错误，早期 HelixExpr 会回退到普通调用，默认报 `UnknownName`。
   用 `parse_with_functions` 注册一元函数 `q` 后，优化前后宿主都收到整数 3。
   现在按[文本分词](spec/syntax.md#文本)在 `4..5` 报 `Syntax`。文本写成 `q(1+\(2\))`，同名宿主函数调用写成 `q (1+(2))`。
   完整的 `q(key)` 也是文本，不能再占用字段标识符、形参或方法名的位置。要读取名为 `q(key)` 的键可写 `@r:"q(key)"`。

## 兼容性审核清单

用旧脚本的一小份真实输入保存预期结果，按下面的顺序核对。

1. 运行 `hxe -c 脚本文件` 检查[语法和参数个数](cli/input.md#位置脚本与静态检查)。再用一条记录验证列名，补一条含空字段的记录检查备用值。
2. 核对表达式的值和类型。整数和浮点数写到终端时可能相同，用 `type` 区分。嵌套数组和文本编号用 `str` 查看。
3. 核对实际写出的列名、顺序、前导零和行数。脚本有累计值时，加入一行不输出的数据，再检查[下一行的结果](examples/totals.md#只累计达标行)。
4. 用一条错误记录检查脚本在哪一行停止，并核对[退出码、标准错误和已写出的结果](cli/output.md#结果文件和退出码)。

### 第 32 项的诊断对照

公共库用 `Error.kind` 和 `Error.span` 标识错误。调用方据此判断错误原因和位置。
hxe 根据这两个字段生成命令行诊断，逐行处理时还会附加文件名和输入行号。与 TVA 对照时不要求诊断文本逐字一致。

旧版 tva 将 `"abc" / 2` 报为除零，将零步长和替换下标越界都报为类型错误。
下表列出公共库对这三种错误和非法符号的分类与定位。
每条输入前面的 `"中"; ` 占 7 个 UTF-8 字节，范围可以直接用于截取原文。

| 输入 | 类别 | 字节范围 | 对应原文 |
| --- | --- | --- | --- |
| `"中"; !true` | `Syntax` | `7..8` | `!` |
| `"中"; "abc" / 2` | `Type` | `13..14` | `/` |
| `"中"; range(0,3,0)` | `Domain` | `7..12` | `range` |
| `"中"; replace_nth([1],2,3)` | `Bounds` | `7..18` | `replace_nth` |

独立的 `!` 曾把错误标在下一个字符或输入末尾。迁移编辑器的高亮测试时，`!true` 的预期范围从 `1..2` 改为 `0..1`。
嵌入 HXS 时，宿主将表达式内的范围映射回图稿原文。

### 已确认

[32 项兼容性决定](maintenance/tva/decisions.md#已确认)按当初审议的编号保存规则与影响。它们和[逐项差异](maintenance/tva/differences.md)的编号不同。
例如本页的诊断对照属于第 32 项，相关的实测输入可从[嵌入接口和错误](maintenance/tva/differences.md#嵌入接口和错误)查到。

# tva 表达式迁移

[文档目录](README.md) · [命令迁移](#tva-的迁移范围) · [兼容性决定](#已确认) · [函数迁移](#函数迁移范围) · [测试与复核](#测试与复核)

把 TVA 脚本迁到 hxe 时，先换命令，再检查表达式。尤其要留意能运行却改变结果的写法。
例如 `1++2` 在旧版得到文本 `"12"`，在 hxe 得到整数 3。要保留原结果，写成 `concat(1,2)`。

## TVA 的迁移范围

TVA 的 `expr`、`extend` 和 `mutate` 在 hxe 中共用一个入口。下表给出对应的模式，[命令行手册](CLI.md#用同一张表比较五种模式)用同一份输入展示输出。

| TVA 入口 | hxe 参数 | 输出示例 |
| --- | --- | --- |
| `expr` | 默认或 `--mode eval` | [每行输出求值结果](CLI.md#eval-计算新行) |
| `expr --mode skip-null` | `-s` 或 `--mode skip-null` | [跳过空值](CLI.md#skip-null-跳过空结果)，保留 `0`、`false` 和空文本 |
| `expr --mode filter` | `-f` 或 `--mode filter` | [按条件保留原行](CLI.md#filter-保留原行) |
| `extend` 或 `expr --mode extend` | `-a` 或 `--mode extend` | [在原字段后追加结果](CLI.md#extend-追加一列或多列) |
| `mutate` 或 `expr --mode mutate` | `-u` 或 `--mode mutate` | [按末尾绑定替换已有列](CLI.md#mutate-替换已有列) |

从管道读入要在数据源位置写 `stdin`。省略数据源时只求值一次，见[命令参数与输入](CLI.md#命令参数与输入)。

TVA 的全局 `--help-expr` 对应 `hxe --help-expr`。旧帮助中的 `@__row` 没有对应的内置输入。取整行写 `@0`，取记录序号写 `@__index`。原生 filter、select 等命令继续由 TVA 管理。

## 改写表达式

- 常用写法见[语法迁移示例](LANGUAGE.md#从-tva-迁移)。检查匿名函数的参数引用、管道的传参位置和[连续加号](#文本连接与连续加号)。
- 逐行脚本先核对[跨行变量的初值](#跨行变量的初值)，再看[何时保存累计值](#连续求值)。应用程序按错误位置做提示时，核对[诊断变化](#第-32-项的诊断对照)。
- 早期 HelixExpr 脚本还要核对[关联列表](#从早期记录改用关联列表)、[高阶函数实参](#高阶函数的回调实参)和[两处语法边界](#两处语法边界的决定)。

## 兼容性审核清单

对照 tva `5cd509f` 和本版 helixexpr。编号 1–14 沿用首轮决策表，15 起补充其余差异。
32 项兼容性决策均已确认，包括第 9 项的四个子项。
现行行为见[语言规范](SPEC.md)，按主题的例子见[语言手册](LANGUAGE.md)。
逐项复核两版的行为、手册改写和原书命令的实测结果，见[TVA 原版与 HelixExpr 逐项差异](DIFFERENCES.md)。核对之后的试验和取舍见[首轮审核与验证](DIFFERENCES.md#首轮审核与验证)。

[双引擎联测](#原测试与公共接口的对应关系)中的 62 条差异按输入计数。这里按需要决定的规则分组，
也收入了联测表外的边界用例和宿主接口问题。例如多条整数乘方用例共用第 15 项决策。

### 已确认

| 编号 | 规则 | 示例和迁移影响 |
| --- | --- | --- |
| 1 | 继承 tva 的非有限输入和传播，浮点异常采用 R 风格，比较沿用 Perl 风格 | `1/0` 得 `Inf`，`0/0`、`1%0` 和 `sqrt(-1)` 得 `NaN`。旧脚本依赖中止时应改用 `is_finite`、`is_inf`、`is_nan` 检查。详见[非有限浮点数](expr/operators.md#非有限浮点数) |
| 2 | 字符串大小比较沿用 tva 的 Perl 风格运算符 | `"10" lt "2"` 得 `true`，`"10" < "2"` 报 `Type`。文本用 `lt le gt ge`，数值用 `< <= > >=`。本项不改变相等判断 |
| 3 | 空分隔符沿用 helixexpr 的拆分方式 | `split("中文","")` 在 tva 得 `["","中","文",""]`，在公共库得 `["中","文"]`。空文本得 `[]`。依赖首尾空项的脚本需调整下标，非空分隔符的行为不变 |
| 4 | 数组和文本下标向零截断，负下标从末尾倒数。`substr` 按 Unicode 标量计数，长度也向零截断，负长度排除末尾字符 | `substr("abc",1.5,2)` 沿用 tva 的 `"bc"`。`substr("abc",-1,1)` 从空串改为 `"c"`。可省略长度，`substr("abc",0,-1)` 得 `"ab"` |
| 5 | 文本版 `concat`、`join` 的元素和普通 `fmt` 占位符把空值写成空文本 | `concat("a",null)` 从 tva 的 `"anull"` 改为 `"a"`，`join([1,null],",")` 从 `"1,null"` 改为 `"1,"`。输出中空值和空串相同。需要区分时用 `if(is_null(@x),"null",@x)` 显式标记。类型名仍是 `"null"` |
| 6 | `unique` 和数组版 `contains` 按值比较，查找和去重时所有 NaN 视作同一值 | `unique([1,"1",1.0])` 从 tva 的 `[1]` 改为 `[1,"1"]`，`contains([1],"1")` 从真改为假。保留首次出现的值和类型 |
| 7 | `sort` 与 `sort_by` 统一采用稳定排序，混合键按类型排列，数组逐项比较。按字段排序可用冒号取键 | `sort([null,1])` 从 tva 的 `[1,null]` 改为 `[null,1]`，`sort([[],[1]])` 从 `[[1],[]]` 改为 `[[],[1]]`。取首尾项时需留意顺序 |
| 8 | 数组用 `str` 显式转为紧凑文本，普通拼接和格式化不自动转换集合 | tva 的 `fmt("%()",[1,2,3])` 输出 `[list]`。改用 `fmt("%()",str([1,2,3]))` 得 `[1,2,3]`。原来的 `concat(123,[])` 写成 `concat(123,str([]))` |
| 9.1 | 匿名函数是一等值，可传参、返回、存入数组 | `map([1,2],first([x=>@x*2]))` 恢复旧 tva 的结果 `[2,4]`。从集合取出后可先绑定到变量再调用 |
| 9.2 | 函数值可直接后缀调用 | `first(@fs)(3)` 与先绑定再调用等价，调用目标只求值一次 |
| 9.3 | [函数值](expr/syntax.md#匿名函数值)在条件中为真，显式显示为 `<lambda>`，集合内部相同 | 旧 tva 比较内部结构，去重会合并不同函数。公共库拒绝比较函数，排序可指定可比较的键 |
| 9.4 | [会话保存闭包](expr/syntax.md#跨行保存闭包) | 沿用 tva 的跨行调用。捕获定义时的值，超限时整行不提交 |
| 10 | hxe 按顶层跨行绑定目标补齐初值 | 首次求值前只为缺失的目标提供 `null`。未提供且没有对应目标的名字报 `UnknownName`。见[跨行变量的初值](#跨行变量的初值) |
| 11 | 管道省略 `_` 时一律传入首参 | `[1,2] \| join(",")` 得 `"1,2"`。原来忽略左值的 `1 \| pow(2,3)` 报 `Arity`，只需乘方时写 `pow(2,3)` |
| 12 | 字面量模板可直接引用变量、列和 Lambda 参数 | 用 `%(@x)` 引用参数，未知名字报 `UnknownName`。动态模板改用显式实参 |
| 13 | 显式位置从 1 起，不推进顺序计数 | `%(0)` 改成 `%(1)`，整行引用仍为 `%(@0)` |
| 14 | 公共库实现七个[标准环境函数](expr/functions.md#标准环境)，宿主注册并提供版本和输出目标 | 网页可用全部七个名字，`env` 和 `cwd` 返回空值。输出按 `str` 转换，保留最后一个参数的类型 |
| 15 | 整数乘方优先保留精度，越界转浮点 | tva 的 `2**3` 为浮点数，公共库返回整数 8。`2**64` 两边均为浮点数。需要浮点数时用 `pow` |
| 16 | 整数与浮点数按数值相等，数组逐层比较 | `5 == 5.0` 和 `[1] == [1.0]` 从 tva 的假改为真。比较大整数时保留低位。`NaN == NaN` 仍为假 |
| 17 | 大整数比较和整数文本取整保持精度 | `9007199254740993 > 9007199254740992.0` 为真，`round("9007199254740993")` 保留末位，旧筛选条件应复核 |
| 18 | 支持完整 `i64` 范围，越界转换和普通整数运算报错 | `int(1e20)` 报 `Overflow`。全整数求和只检查最终总和，极值保留选中数值的类型，见[数值规则](expr/functions.md#数值与缺省值) |
| 19 | 常量折叠与运行时一致 | 旧版带表头入口曾将 `10 / 3 * 3` 算成 9。当前 tva 和公共库均得 10 |
| 20 | 条件分支惰性求值，语法、调用和名字提前检查。逐行求值前先[转换引用的字段](CLI.md#字段转换) | `if(true,1,int("bad"))` 得 1，未选分支的 `print` 不产生输出。`false and @1` 仍会报告第一列的整数溢出 |
| 21 | 时间按 UTC 存储和输出，数字偏移量参与换算 | 旧版忽略偏移量。按原始日期分组时先保留日期字段，见[日期时间](expr/functions.md#日期时间) |
| 22 | 文本长度和截取都按 Unicode 标量计数 | `len("中文")` 从 6 改为 2。`take("中文",3)` 得 `"中文"`。数量和序列的变化见下文 |
| 23 | 极值展开一层数组，四种数值聚合都跳过空值。仅 `min`、`max` 也跳过函数参数和数组内的函数 | `min([1,2],5)` 从 5 改为 1。`mean([1,null,3])` 得 2.0。嵌套数组报 `Type` |
| 24 | 数值右对齐，文本和布尔值左对齐，显式对齐优先 | 保留旧整数补零效果时把 `%(:5)` 改为 `%(:05)`，保留浮点左对齐时写 `%(:<5.2)` |
| 25 | 按函数签名检查参数数量 | `truncate("abc",1,"!","?")` 报 `Arity`。删除旧版忽略的多余参数，`slice`、`regex_extract` 同理 |
| 26 | 保留一元正号，连续加号按算术解析 | `1++2` 从文本 `"12"` 变为整数 3。旧文本连接改用 [concat 或 fmt](#文本连接与连续加号) |
| 27 | 列号无前导零，名字完整匹配且区分大小写 | 第一列写 `@1`，整行写 `@0`。`@01` 和 `@1abc` 报 `Syntax`，同名表头写 `@"01"` 和 `@"1abc"`。关键字前缀可用于普通名字 |
| 28 | [闭包](expr/syntax.md#闭包捕获)按词法作用域捕获定义时引用的外部值 | 第一列为 10 时，`map([1],x=>@x+@1)` 得 `[11]`，修复旧 tva 的列越界。先用 `as` 保存列值的写法仍有效 |
| 29 | Lambda 保持匿名，变量调用显式写 `@` | 旧 tva 的 `x=>x+1` 改为 `x=>@x+1`。早期公共库的 `(x=>@x*2) as @f; f(3)` 改为 `(x=>@x*2) as @f; @f(3)`。裸调用只查宿主和内置函数，注意同名调用可能仍成功但结果不同 |
| 30 | 可选的 `Session` 按行提交状态，hxe 管理生命周期 | 同一命令跨文件累计，失败行不更新。见[连续求值](#连续求值) |
| 31 | 占位符可重复和嵌套，归属最近的管道，左值只计算一次 | `"abc" \| first([_.upper()])` 得 `"ABC"`。内层占位符不改变外层传参 |
| 32 | 保留细分错误类别和 UTF-8 字节范围，宿主组织诊断文本 | hxe 不保证沿用旧报错原文。按错误文本判断结果的脚本需复核，见[诊断对照](#第-32-项的诊断对照) |

### 从早期记录改用关联列表

本项修订独立仓库早期版本的扩充。TVA `5cd509f` 不接受 `{}` 或 `{x:1}`，也没有 `record` 类型。
HelixExpr `f7c7ea4` 及此前的记录写法按下表迁移。设计理由见[用数组表示关联列表](DESIGN.md#用数组表示关联列表)。

| 早期 HelixExpr | 现在的写法或结果 |
| --- | --- |
| `{id:"001",x:2} as @r` | `[["id","001"],["x",2]] as @r`。旧字面量在左花括号处报 `Syntax`，字符串和格式模板中的花括号不变 |
| `type({})` 为 `"record"`，空记录为真 | `type([])` 为 `"list"`，空数组为假。检查 `if`、`default` 和筛选条件 |
| `{x:1,x:2}` 报 `Duplicate` | `[["x",1],["x",2]]` 两项都保留，按键取第一项 |
| `@r:x`、`@r:"unit price"` | 固定键写法不变。动态键写 `lookup(@r,@key)` |
| 缺键报 `UnknownName` | 缺键返回 `null`。用 `is_null(assoc(@r,"x"))` 判断键是否缺失。未绑定的 `@r` 仍报 `UnknownName` |
| 比较和去重忽略字段顺序，记录不能作排序键 | 按数组顺序逐项比较，换序后可以不相等。按指定字段排序仍写 `sort_by(@rows,r=>@r:x)` |
| `str` 按字段名排序，hxe 把记录写入一列 | 保留键值对的顺序，hxe 会展开最外层数组。要把一行写入一列，用 `str(@r)` |
| Rust 的 `Value::Record`、`ast::Expr::Record` | 改用嵌套的 `Value::List` 和数组语法树。`Expr::Field` 保留，见[宿主接入](HOST.md#传入关联列表) |

### 高阶函数的回调实参

[差异 S15](DIFFERENCES.md#调用管道和匿名函数) 已恢复 TVA 的求值顺序。HelixExpr `daec3ca` 在输入为 `null`
时会跳过动态回调实参，直接写出的 Lambda 却能留下绑定。现在 `map(null,print(8) as @x); @x` 会打印并返回 8，
`map(null,int("bad"))` 会在 `int` 报 `Type`。这也修复了嵌套遍历读到上一次迭代闭包的问题。

[差异 S16](DIFFERENCES.md#调用管道和匿名函数) 同样恢复 TVA 的顺序。HelixExpr `fd12bdc` 遇到非数组且非 `null` 的首参时立即报错。
现在 `reduce(1,print(2),print(3))` 依次打印 2、3，随后 `reduce` 报 `Type`。
`map(1,int("bad"))` 的错误位置从 `map` 移到 `int`。已经产生的输出不会撤回，失败行仍不提交会话状态。
若业务上只处理数组，其他输入一律返回空值，可写 `if(is_list(@xs),map(@xs,first(@fs)),null)`。

只想跳过 `null` 输入时写 `if(is_null(@xs),null,map(@xs,first(@fs)))`。
归约时可先把初值绑定为 `@init`，再写 `if(is_null(@xs),@init,reduce(@xs,@init,first(@fs)))`。
要在条件外继续引用回调，应在条件之前绑定它。只想延后逐项转换时，把转换写进 Lambda 体即可。
保留第 25 项的参数数量检查。静态已知的回调和空数组的动态检查分别见 S14、S26，
现行规则见[高阶函数](spec/07-functions.md#高阶函数)。

管道继续按 HelixExpr 的传参和绑定规则处理。TVA 的多参数函数需要显式写 `_`（S06），
管道右侧的普通绑定也只在管道副本内有效（S10）。例如 `null | map(_,print(8) as @x); @x`
在 TVA 打印 8 后报缺列，HelixExpr 打印并返回 8。去掉 `_,` 在 HelixExpr 得到相同结果。

### 跨行变量的初值

旧 tva 读取任意未定义的 `@__` 名字都会得到 `null`。迁移后，hxe 启用 `Session`，由它在绑定输入前检查单条表达式或分号序列中每条表达式的顶层 `as @__名字`。
同名目标只初始化一次，已有的宿主值保持不变。Lambda、条件分支和数组内部的绑定不声明跨行输入。
未启用会话时，公共库和 HXS 都不根据前缀自动创建变量。

例如输入依次为 10、20、30 时，`default(@__sum,0) + @value as @__sum` 的首行读到 `null`，
沿用逐行累计的结果为 10、30、60。若误写为 `default(@__smu,0) + @value as @__sum`，
旧版输出 10、20、30，迁移后绑定输入时在 `@__smu` 报 `UnknownName`。
只读的 `@__index` 等名字由宿主提供。

### 连续求值

旧 tva 在执行每个跨行绑定时立即写入共享表。迁移后，每次命令创建一个 [Session](HOST.md#连续求值环境)，
按输入顺序求值。切换文件时保留累计值，按新表头重新绑定列。宿主按整个输入流从 1 开始编号，
更新文件名。命令结束释放环境，新命令从初值开始。`@__index` 和 `@__file` 只读。

同一行中，后续表达式读到最近一次绑定的值。整行成功后，每个名字最后一次顶层绑定一起生效。
例如 `default(@__sum,0)+@1 as @__sum; @__sum >= 30` 依次处理 10、20、30 时，
第一行虽被 `filter` 丢弃，第二行仍读到前一行累计的 10。`skip-null` 同理。
返回 `false`、`null`、`Inf` 或 `NaN` 均属成功。求值报错保留之前的全部累计值。
已发生的外部输出无法撤销，求值成功后写文件失败也不撤销状态。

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

### 两处语法边界的决定

以下现象在 TVA `5cd509f` 和 HelixExpr `76be236` 上初次对照，在编写语言规范时以 HelixExpr `6f498b3` 复核。
两项决定均已确认。[语法一致性测试](../tests/conformance/syntax.rs)检查原始分组、字节范围、显式改写和宿主注册前后。

1. **最小整数与负号的优先级**。`-9223372036854775807**0` 在两边都得 −1。
   TVA 无法直接写出最小整数。早期 HelixExpr 为了表示 `i64::MIN`，提前把负号和数字合并，
   使 `-9223372036854775808**0` 和 `(-9223372036854775808)**0` 都得 1。
   显式写成 `-(9223372036854775808**0)` 则在正整数处报 `Overflow`。方法调用也有同样的分组差别。
   现在按[统一优先级](spec/02-grammar.md#乘方和前缀)先读取底数或接收者。
   `-9223372036854775808**0` 在 `1..20` 报 `Overflow`。要得到整数 1，写 `(-9223372036854775808)**0`。
   单独写 `-9223372036854775808`、用它参与加减或取余仍然有效。
2. **`q(` 与同名宿主函数**。`q(1+2)` 和 `q(1+\(2\))` 在两边都得到文本。
   `q(1+(2))` 中的内层括号未转义，TVA 报解析错误，早期 HelixExpr 会回退到普通调用，默认报 `UnknownName`。
   用 `parse_with_functions` 注册一元函数 `q` 后，优化前后宿主都收到整数 3。
   现在按[文本分词](spec/01-lexical.md#文本)在 `4..5` 报 `Syntax`。文本写成 `q(1+\(2\))`，同名宿主函数调用写成 `q (1+(2))`。
   完整的 `q(key)` 也是文本，不能再占用字段标识符、形参或方法名的位置。要读取名为 `q(key)` 的键可写 `@r:"q(key)"`。

## 函数迁移范围

`assoc` 和 `lookup` 是 HelixExpr 增加的[关联列表函数](expr/functions.md#关联列表)，不计入下表的 TVA 注册函数。

基线为 tva `5cd509f` 的 `src/libs/expr/functions/mod.rs`。P4.5 从 81 个注册名开始核对。
74 个通用函数均在 HelixLang 的 `tools/check_expr_hosts.py` 中用 tva 和公共库对照。
每个名字至少覆盖一个共同输入，核对值、类型与优化前后的一致性。不同输入的兼容边界见下文。
其余 7 个函数由标准环境提供，普通求值入口不读取进程状态。
以上是迁移基线。当前[函数手册](expr/functions.md)列出 86 个内置函数和 7 个标准环境函数。旧文档的去向见[章节对照](TVA.md#文档来源与章节对照)。

| tva 函数 | 归属或对照批次 |
| --- | --- |
| `abs` | 早期实现 |
| `base64` | 编码与摘要 |
| `ceil` | 数值与缺省值 |
| `char_len` | 数组与文本 |
| `concat` | 数组第一批 |
| `contains` | 数组与文本 |
| `cos` | 数值与缺省值 |
| `cwd` | 标准环境 |
| `default` | 数值与缺省值 |
| `drop` | 数组第一批 |
| `ends_with` | 数组与文本 |
| `env` | 标准环境 |
| `eprint` | 标准环境 |
| `exp` | 数值与缺省值 |
| `filter` | 早期实现 |
| `filter_index` | 数组第一批 |
| `first` | 早期实现 |
| `flat_map` | 数组第一批 |
| `flatten` | 数组第一批 |
| `float` | 数值与缺省值 |
| `floor` | 数值与缺省值 |
| `fmt` | 早期实现 |
| `grouped` | 数组第一批 |
| `if` | 早期实现 |
| `int` | 数值与缺省值 |
| `is_bool` | 类型判断 |
| `is_empty` | 数组第一批 |
| `is_float` | 类型判断 |
| `is_int` | 类型判断 |
| `is_list` | 类型判断 |
| `is_null` | 类型判断 |
| `is_numeric` | 类型判断 |
| `is_string` | 类型判断 |
| `join` | 早期实现 |
| `last` | 早期实现 |
| `len` | 早期实现 |
| `ln` | 数值与缺省值 |
| `log10` | 数值与缺省值 |
| `lower` | 早期实现 |
| `map` | 早期实现 |
| `max` | 早期实现 |
| `md5` | 编码与摘要 |
| `min` | 早期实现 |
| `now` | 标准环境 |
| `nth` | 数组第一批 |
| `partition` | 数组第一批 |
| `platform` | 标准环境 |
| `pow` | 数值与缺省值 |
| `print` | 标准环境 |
| `range` | 早期实现 |
| `reduce` | 早期实现 |
| `regex_extract` | 正则 |
| `regex_match` | 正则 |
| `regex_replace` | 正则 |
| `replace` | 数组与文本 |
| `replace_nth` | 数组第一批 |
| `reverse` | 早期实现 |
| `round` | 数值与缺省值 |
| `sha256` | 编码与摘要 |
| `sin` | 数值与缺省值 |
| `slice` | 早期实现 |
| `sort` | 早期实现 |
| `sort_by` | 早期实现 |
| `split` | 早期实现 |
| `sqrt` | 早期实现 |
| `starts_with` | 数组与文本 |
| `strftime` | 日期时间 |
| `strptime` | 日期时间 |
| `substr` | 数组与文本 |
| `take` | 数组第一批 |
| `take_while` | 数组第一批 |
| `tan` | 数值与缺省值 |
| `trim` | 早期实现 |
| `truncate` | 数组与文本 |
| `type` | 类型判断 |
| `unbase64` | 编码与摘要 |
| `unique` | 数组与文本 |
| `upper` | 早期实现 |
| `version` | 标准环境 |
| `wordcount` | 数组与文本 |
| `zip` | 数组第一批 |

### 数组第一批

[速查表](QUICK.md#functions)前 13 例分别用 tva CLI 和网页求值器核对过。tva 的
Lambda 参数引用去掉 `@`，比较数组时按元素核对，忽略 CLI 的制表符和调试格式。
[原生测试](../tests/tva.rs)还核对短路、外层变量捕获、空数组和错误位置。

第 4 项的下标规则也适用于 `item`、`nth`、`replace_nth` 和 `slice`。负下标从末尾倒数。
`nth([10,20,30],1.7)` 从 30 改为 20，`slice([1,2,3,4],1.2,3.7)` 从 `[2,3,4]` 改为 `[2,3]`。
要保留原来的浮点取整结果，可显式调用 `round`。
`take`、`drop`、`truncate`、`grouped` 的数量向零截断。前两个函数以负数从末尾倒数切分，
旧脚本若要把负数当零，可写 `max(0,round(@n))`。分组大小至少为 1。
`range` 保留浮点参数，旧脚本需要整数序列时先对各参数调用 `round`。
空值处理按公开入口核对。例如 tva 的数组版 `take` 对空值返回空值，公开入口
把 `null` 交给文本版，`take(null,2)` 得 `"nu"`。其他规则见[取值和组合](expr/functions.md#取值和组合)。
`take` 和 `drop` 用 Unicode 标量计数，tva 旧实现按字节切分。
`replace_nth` 越界报 `Bounds`，tva 旧实现报类型错误。

### 文本连接与连续加号

升级前检查旧脚本中的连接运算符，包括没有空格的写法。文本操作数参与加法会报 `Type`，
两个数值参与时则可能正常执行并得到不同结果。按原来的操作数分组改写，不能只替换字符。

| 旧 tva | helixexpr | 预期文本 |
| --- | --- | --- |
| `1 ++ 2 + 3` | `concat(1,2 + 3)` | `"15"` |
| `"chr" ++ 7` | `concat("chr",7)` | `"chr7"` |
| `@first ++ " " ++ @last` | `fmt("%(@first) %(@last)")` | 两个名字间保留空格 |

空值按第 5 项处理。Rust 调用方构造语法树时将 `BinaryOp::Concat` 改为 `Expr::call("concat", args)`。
HelixLang 路径中的相对坐标、引号内的字面文本和原版 tva 中的历史示例不需要改写。

### 数组与文本

字符串大小比较沿用 tva 的 `lt`、`le`、`gt`、`ge`。例如 `"apple" < "banana"` 在两边都报错。
空分隔符沿用 helixexpr 的拆分规则，`split("中文","")` 得 `["中","文"]`，tva 在首尾各多一个空字符串。

tva 的 `unique` 和数组版 `contains` 按显示文本比较。公共库区分数字与文本，
保留文本编号；整数和浮点数按数值比较。数组逐层比较。
`substr` 和 `truncate` 与 `take` 一样按 Unicode 标量计数。`substr` 的负起点和负长度见第 4 项。
`truncate` 接受两个或三个参数，后缀长于上限时仍完整保留。
`sort(["10",2,"1"])` 在旧版按比较双方的类型切换数字和文本顺序，无法保证比较的传递性。
公共库按 tva 的 `sort_by` 规则得到 `[2,"1","10"]`。
`concat(123,[])` 报 `Type`，避免将数组的调试输出用作数据格式。

### 类型判断

`type` 和七个类型判断函数沿用 tva 对共同值类型的命名和判据。另有 `is_finite`、`is_inf`、`is_nan` 检查数值的有限性，见[类型判断](expr/functions.md#类型判断)。
关联列表的类型名为 `"list"`。日期时间的类型名为 `"datetime"`。Lambda 可绑定、调用、捕获和返回，也可存入数组。

### 数值、模板和文本处理

- 算术运算符要求数值。取整、绝对值、平方根和标量极值沿用 tva 的数字文本转换，详见[数值与缺省值](expr/functions.md#数值与缺省值)。除乘方外，整数结果越界报错，浮点运算保留无穷和 NaN。三角函数默认按弧度计算。按[超集原则](DESIGN.md#符号设计与宿主语言兼容性)迁移旧 HXS 图稿时，将按度计算的 `sin(90)` 改写为 `sin_deg(90)`，保留公共函数 `sin` 的弧度语义。
- `default` 沿用 tva 的假值判据和实参求值顺序。`if`、`and` 和 `or` 沿用相同的假值判据。旧版 `if` 先计算三个实参，公共库只计算选中的分支。
- 模板引用、位置编号、补零和舍入见[格式化](expr/fmt.md#格式化)。
- 正则、摘要与 Base64 的输入为文本。日期时间按 UTC 比较和输出。无效模式、日期、编码及格式的例子见[回归测试](../tests/functions.rs)。
- `now`、`env`、`cwd`、`version`、`platform`、`print` 和 `eprint` 由标准环境提供，网页在本机执行。

### 早期实现的差异

空数组取首尾得到 `null`。
排序只接受可比较的键，同键保留原顺序。`range` 的步长须有限且非零。
`min` 和 `max` 接受数值数组或多个数值。更完整的[语法迁移示例](LANGUAGE.md#从-tva-迁移)
列出参数引用、管道和表头的处理。

## 项目定位与迁移原则

helixexpr 是从 tva expr 独立出来的通用表达式引擎。HelixLang 的绘图需求促成了这次拆分。
helixexpr 继承 tva expr 的语言设计和函数体系，用 Chumsky 替换原有的 Pest 解析器，
并重构名称绑定、求值和常量折叠。hxe 已使用公共引擎。TVA 和 HelixLang 目前仍在生产入口使用各自的求值器。

迁移范围以 tva expr 的全部通用表达式能力为准。即使某项能力目前只有 tva 使用，
只要它能独立于表格文件和应用状态求值，就应纳入 helixexpr。

- **继承通用能力。** 保留 Perl 风格的两套比较运算符、管道、数组和高阶函数。
  用 `as @name` 绑定结果，用 `@name` 引用。再次绑定会遮蔽旧名字，先前创建的闭包仍读原值。早期 HelixExpr 接受的 `3 as @a as @b` 改写为 `3 as @a; @a as @b`。
  迁移功能时一并迁移原有测试、文档和演示，让它们能在独立仓库中运行和查阅。
- **修复实现缺陷。** 数值精度以 tva 的表格计算需求为准。整数比较、转换和聚合须保留有效数字，
  绘图需要的单精度转换留在 HelixLang 的输出边界。例如旧实现先转浮点数会丢失大整数低位，
  公共库按[精度回归用例](../tests/numeric.rs)验证修复。常量折叠前后的结果、类型和错误位置须一致。
- **单独审议语义差异。** 当两种行为都有合理用途时，列出同一输入在两边的结果及对旧脚本的影响。
  决定后更新[语言手册](LANGUAGE.md)、迁移说明和回归测试。未决项保留在对照记录中。
- **由宿主扩充应用能力。** hxe 管理文件、表头和跨行状态，HelixLang 处理绘图单位、几何和布局。
  接入公共引擎时，宿主通过输入绑定和函数注册扩充语言能力。宿主可以复用标准环境，也可以替换时钟和输出。

## 测试与复核

按[原测试名](#原测试与公共接口的对应关系)查迁移去向，按[回归编号](#单独运行回归用例)复现输入。
命令行用例见[迁移与复核记录](#迁移与复核记录)，计时范围见[性能复测](#性能复测)。
从 [Perl](#perl-边界用例) 和 [JSONata](#jsonata-测试分组复核) 借鉴的用例单独统计，另见[语法测试](#从-perl-和-jsonata-借鉴的语法测试)。

### 旧测试的迁移范围

[公共用例表](../tests/fixtures/tva_cases.rs)改写了 tva `5cd509f` 中
`src/libs/expr` 下全部 388 条 `#[test_case]` 参数行。重复的输入按原测试分别保留。
下表只统计参数行。

| 来源 | 参数行 | 公共接口的检查方式 |
| --- | ---: | --- |
| functions/numeric.rs | 118 | 数值、类型、定义域和转换 |
| functions/string.rs | 42 | 将第一列的输入写成文本，检查字符串和格式化结果 |
| mod.rs | 40 | 比较常量折叠前后的求值结果 |
| functions/list.rs | 44 | 检查空数组、切片、范围和高阶函数，高阶函数拒绝参数个数不符的 Lambda |
| runtime/mod.rs | 56 | 用管道传入占位符的值，二元运算放在 `first([_ + 10])` 这样的调用内 |
| runtime/value.rs | 88 | 用条件、比较、类型判断和格式化表达式检查值的行为 |

另有 71 个单独编写的 `#[test]` 已核对。哈希与编码 18 个、正则 22 个、
日期时间 16 个、逻辑函数 15 个。按断言拆分、合并重复输入后，公共用例表新增
114 条表达式。宿主联测另查 `now()` 的返回类型和 `if(@1 > @2, …)` 的列推断。
原来传给 `strftime` 的内部零参数闭包改写为 `x=>1`，检查传入函数时报类型错误。

运行时另核对 11 个独立测试，新增 41 条表达式，覆盖真假判断、短路、管道和筛选。
其中 `runtime/mod.rs` 涉及 `test_eval_logical`、`test_integration_logical_operators`、
`test_eval_boolean_operations`、`test_eval_unary_not_non_bool`、`test_unary_not_with_underscore`
及四个名称含 `short_circuit` 的测试。`runtime/value.rs` 涉及 `test_as_bool_with_datetime`
和 `test_as_bool_edge_cases`。最小正规双精度正数由[绑定参数测试](../tests/semantics.rs)检查。

`functions/string.rs` 的 29 个、`functions/list.rs` 的 90 个和 `functions/numeric.rs` 的
114 个独立测试已按公开入口核对。三组共新增 350 条表达式。宿主联测另查 10 组数值列输入。
无穷和 NaN 的输入、输出、聚合及排序见[非有限值测试](../tests/nonfinite.rs)。
极值调用中原先被忽略的数组现参与聚合，见第 23 项。

### 原测试与公共接口的对应关系

在独立检出中运行 `cargo test --locked --test syntax --test ported`。
[语法测试](../tests/syntax.rs)在迁移时有 234 个，其中 232 个沿用原解析器和 AST 的测试名。
后来从 [Perl 和 JSONata 借鉴的语法测试](#从-perl-和-jsonata-借鉴的语法测试)单独计数。
[运行时与函数测试](../tests/ported.rs)共 556 个，覆盖类型化输入、按行求值、函数注册和缓存。
这两组都不需要 tva 源码。原先直接调用内部函数的测试经公共入口运行，
例如 `take(123,2)` 会分派给文本函数，零参数 `print()` 在进入宿主前报 `Arity`。

HelixLang 的联测脚本读取 tva `5cd509f` 中的 935 个独立测试名，
按来源模块查找 719 个同名测试，再按[对应表](../tests/fixtures/tva_test_map.tsv)
查找另外 216 个测试的去向。多条旧测试可以共用一个参数循环。
脚本用 Cargo 列出实际可执行的测试，检查漏项、重复和失效的映射。
名称检查不能证明每一条内部断言都相同。旧实现的 935 个独立测试和 388 条参数行仍在源码副本中单独执行。

| 来源 | 公共库的处理方式 |
| --- | --- |
| parser/ | 共用解析器产生可检查的语法树，保留方法、管道、占位符和表头推导。Pest 构造细节不进入公共库 |
| functions/ | 按签名和实参类型检查分派。七个标准环境函数分别验证固定回调、原生实现和浏览器行为 |
| mod.rs | 解析缓存由调用方持有，列绑定和常量折叠分别返回独立程序。裸名字仍报语法错误 |
| runtime/mod.rs | 按行推断字段，显式传入跨行状态，模板引用按作用域绑定。未提供的名字报错，空源码报错 |
| runtime/value.rs | 值类型提供转换、显示、算术和排序。算术失败返回错误类别。Lambda 可作为数组元素传递，比较规则见第 9.3 项 |

HelixLang 的 `tools/check_expr_hosts.py` 另用两个公开求值器执行同一份用例表。
通用表 896 条，按行表 487 条。合计 1383 条，其中 1074 条成功且类型和值一致，
通用表的标量浮点结果允许小于 `1e-10` 的绝对误差。247 条双方均拒绝，
按输入顺序核对两边的错误类别、旧版可用的位置和新版 UTF-8 字节范围及其对应源码。另有 62 条结果有差异，联测分别检查两边的预期。
例如 `5 == 5.0` 在 tva 中为假，在公共库中为真。

通用表的 38 条差异中，19 条涉及字符计数、数量参数、浮点序列和数组极值。
按行表中的 24 条差异包括空值格式化、除零、零除数取模、整数乘方的类型、一元正号、混合数值比较、
嵌套数组与空值排序、数组格式化、管道传参、闭包读取外层列和列号后缀。
`@1abc` 在旧版读取第 1 列，迁移时写成 `@1`。管道左值参与计算时可用 `_` 明确指定位置。
旧版将数组格式化成固定的 `[list]`，保留数组结构用 `str`，自选分隔符用 `join`。

正则捕获组号 `1.0` 在两边都取第 1 组。
解析 `2024-03-15 14:30:00 +05:00` 时，格式 `%Y-%m-%d %H:%M:%S %z`
在旧版得 UTC 14:30，公共库按偏移量换算为 UTC 09:30。
换算可能跨日。对于以 `YYYY-MM-DD` 开头的时间文本，按当地日期分组可先用 `take(@time,10)` 保存原日期。
按 UTC 日期分组则用 `strftime(strptime(@time,"%F %T %z"),"%F")`。旧报表应复核午夜附近的记录。

表中行尾注释保留原单元测试的不同预期。内部方法和公开求值器的结果可能不同。
例如旧常量折叠测试期望 `20 / 4` 得到整数 5，两个公开求值器都返回浮点数 5.0。
旧字符串函数直接调用 `concat()` 得到空文本，两个公开入口都要求至少一个参数。

### 归并测试和错误对照

[对应表](../tests/fixtures/tva_test_map.tsv)中的 216 条映射落在 66 个目标测试中。同一语义的输入和预期共用参数循环，列引用、绑定、算术、比较、错误和闭包等分别运行。
复核时按来源文件和原测试名查找测试体，再按目标分组检查公共入口。
原先直接操作上下文、注册表、语法树的断言分别通过绑定与会话、函数签名、解析与优化前后求值核对。
旧版内部错误文案、缓存实现及可变作用域的细节不作为公共接口要求。

- [程序测试](../tests/ported/program.rs)补查闭包克隆后的调用、显示、真假、含函数的嵌套比较、日期与函数作为数组实参、排序键、空数组、模板引用和跨行累计。
- [环境测试](../tests/ported/host.rs)用固定回调检查环境查询和参数错误。平台路径与版本由调用方提供。
- [注册测试](../tests/ported/registry.rs)核对固定和可变参数数量。标量调用按[数组测试](../tests/ported/list.rs)核对公共分派结果。

HelixLang 的 `crates/expr-check/tests/shared/errors-cases.tsv` 和 `errors-rows.tsv` 分别保存 195 和 52 条失败记录。
列依次为公共表达式、输入行、旧类别、旧位置、新类别、新范围和对应源码。旧版 238 条没有结构化位置，用 `-` 标记。
9 条 Pest 诊断中有 8 条起点相同。`()` 在旧版指向末尾的字节 2，新版指向右括号 `1..2`。
例如旧版把 `'abc'%2` 报作除零，新版在百分号处报 `Type`。两边各自的预期都由联测检查。

### 性能复测

运行 `cargo run --locked --release --example expr_eval`。沿用 tva 的五列输入，18 个求值场景、2 个函数注册与查询场景、3 个列绑定场景。
每项预热 100 次，再取 10000 次的平均耗时。公共库用静态内置签名，原注册表构造改测注册宿主签名并解析调用。
按名字逐行查找改测每行重新绑定，与复用已绑定程序对照。两版计时范围不同，不能直接据此计算加速比。

### 单独运行回归用例

通用表的 896 条和按行表的 487 条各自使用 `#[test_case]` 生成独立入口。
每张表另有一条测试检查入口清单与数据源是否同步。双引擎联测继续读取同一份输入和预期。
例如 `cargo test --test tva_cases case_0000_` 只运行通用表第一条。
用 `cargo test --test tva_rows -- --list` 查按行用例名称。编号从零开始，重复表达式按编号区分。

修改数据后运行 `UPDATE_TVA_ENTRIES=1 cargo test --test tva_cases --test tva_rows entry_list_matches_fixtures`，
核对生成的入口清单。增删用例时同步检查数量断言和联测统计，随后重新运行完整测试。

### Perl 边界用例

[独立测试](../tests/perl.rs)借鉴 Perl 5.42.0 的 `t/op/` 和 `t/re/`，按本语言规范编写预期。运行 `cargo test --test perl` 可检查优化前后的结果，无须安装 Perl。这组用例单独统计，不计入 tva 迁移数。

Perl 和 JSONata 的本地参考源码放在 HelixExpr 根目录的 `ref/` 下，Git 忽略此目录。两组测试都可以脱离参考源码运行。
Perl 源码来自 CPAN 的 `https://www.cpan.org/src/5.0/perl-5.42.0.tar.xz`。按同目录下的 `perl-5.42.0.tar.xz.sha256.txt` 核对压缩包后解压到 `ref/`。此次压缩包的 SHA-256 为 `73cf6cc1ea2b2b1c110a18c14bbbc73a362073003893ffcedc26d22ebdbdd0c3`。

| 参考文件 | 检查范围 |
| --- | --- |
| split.t、split_unicode.t、substr.t、index.t | [文本](../tests/perl/text.rs)中的空字段、Unicode 标量、NUL 和区间交集。搜索通过 contains 检查是否匹配 |
| sort.t、pow.t、arith2.t | [排序与数值](../tests/perl/order.rs)中的相同键、公共前缀、指数奇偶、整数边界与极小浮点数 |
| sprintf.t | [格式化](../tests/perl/format.rs)中的符号、进制前缀、宽度、精度和字符计数 |
| op/lc.t | [大小写转换](../tests/perl/text.rs)中的字符展开、词尾形式和 NUL |
| re/pat.t、re/subst.t | [正则](../tests/perl/regex.rs)中的空匹配、可选组、重复捕获和替换模板 |
| op/join.t、op/reverse.t、op/grep.t | [数组](../tests/perl/arrays.rs)的空字段、浅反转、映射层数和筛选结果 |
| op/cond.t、op/bool.t | [条件与逻辑](../tests/perl/logic.rs)的优先级、短路、分支切换和解析、绑定、求值各阶段的错误 |
| op/closure.t | [闭包](../tests/perl/closures.rs)的同名遮蔽、跨层捕获、交错调用和失败后重用 |
| op/range.t | [范围与切片](../tests/perl/ranges.rs)的降序、空区间、端点裁剪、整数极值与求值预算 |
| op/numconvert.t、op/infnan.t | [带符号零](../tests/perl/zero.rs)的浮点位模式、条件判断和无穷运算 |
| op/int.t | [整数转换和余数](../tests/perl/integer.rs)的向零截断、符号、整数极值和绑定输入 |
| op/numconvert.t | [混合精度](../tests/perl/precision.rs)的相邻整数、浮点边界、成员查找、去重与稳定排序 |

#### Perl 测试目录复核

按路径和内容关键词筛查 `ref/perl-5.42.0/` 下 2979 个 `.t` 文件，结合现有回归测试选取下表场景。
筛查范围包括核心测试和随 Perl 分发的模块。计数按 HelixExpr 可独立运行的用例统计，不代表逐条移植了 Perl 断言。
本轮新增 118 条，连同前面的 177 条共 295 条。每条都检查优化前后结果，错误用例还核对 UTF-8 字节范围。

| 来源与取舍 | 新增 | 对应测试 |
| --- | ---: | --- |
| t/op/cmpchain.t、dor.t、hash.t、defined.t 的运算优先级、缺失与空值。按公共规则拒绝连续比较 | 22 | [语法与按键访问](../tests/perl/syntax.rs) |
| t/op/exp.t、infnan.t 和 Math-Complex 的实数函数边界。复数超出类型范围 | 12 | [数学函数](../tests/perl/math.rs) |
| Scalar-List-Utils 的 sum、min、max、reduce、zip、uniq、head-tail。采用显式初值和公共配对规则 | 22 | [列表](../tests/perl/lists.rs) |
| t/op/length.t、t/re/charset.t、pat.t、reg_fold.t 的字符、锚点和匹配顺序。环视按非法模式验证 | 17 | [Unicode 与正则](../tests/perl/unicode.rs) |
| Time-Local 和 Time-Piece 的闰年、年内序号、偏移和同一时刻。按 UTC 验证 | 12 | [日期](../tests/perl/dates.rs) |
| MIME-Base64、Digest-MD5、Digest-SHA 的字节长度、填充、NUL 和 UTF-8。用 Python 标准库独立计算预期，测试运行只需 Rust | 33 | [编码与摘要](../tests/perl/bytes.rs) |

已有的闭包、短路、切片和格式化测试继续沿用。文件、进程、信号、线程、终端和操作系统接口留给宿主。
Perl 的符号表、上下文、引用别名、原地修改、模块加载、编译器内部结构和 XS 没有对应的公共表达式接口。
不采用依赖本机时区、语言环境、随机种子或外部网络的结果。摘要测试只覆盖公共库提供的文本接口。

### JSONata 测试分组复核

本地 `ref/jsonata/` 对应 jsonata-js/jsonata 提交 `8be5a9b5156c7daeb6f57da299a92ec3b067d565`，测试分组在该仓库的 `test/test-suite/groups/` 下。
按分组审核 103 组，1416 个 JSON 文件中共有 2030 条顶层用例。下表计数来自上游，各组只计一次。
前四个主题选取场景改写为[独立用例](../tests/jsonata.rs)，运行 `cargo test --locked --test jsonata` 即可检查，无需 Node 或上游源码。
同一分组也可用于检查语法，下面单独列出这些场景。

| 主题 | 上游分组 | 组数 | 用例数 | 处理 |
| --- | --- | ---: | ---: | --- |
| 记录与集合 | `function-lookup`、`object-constructor`、`fields`、`missing-paths`、`null`、`function-distinct`、`inclusion-operator`、`comparison-operators` | 8 | 126 | 关联列表的顺序、查找、去重、缺键和空值 |
| 映射与归约 | `array-constructor`、`flattening`、`hof-filter`、`hof-map`、`hof-reduce`、`hof-zip-map`、`function-zip`、`predicates` | 8 | 131 | 显式映射、筛选、配对、归约与嵌套层数 |
| 组合与作用域 | `closures`、`higher-order-functions`、`lambdas`、`function-applications`、`blocks`、`variables` | 6 | 63 | 外层关联列表捕获、返回函数与变量遮蔽 |
| 排序 | `sorting`、`function-sort` | 2 | 37 | 复合键、相同键和排序后筛选 |
| 语法与运算 | `boolean-expresssions`、`comments`、`conditionals`、`default-operator`、`encoding`、`errors`、`literals`、`numeric-operators`、`parentheses`、`range-operator`、`string-concat` | 11 | 204 | 沿用公共语法、错误和 Perl 边界测试，补充[解析器用例](#从-perl-和-jsonata-借鉴的语法测试) |
| 沿用函数测试 | `function-abs`、`function-average`、`function-boolean`、`function-ceil`、`function-contains`、`function-count`、`function-floor`、`function-join`、`function-length`、`function-lowercase`、`function-max`、`function-number`、`function-power`、`function-replace`、`function-reverse`、`function-round`、`function-split`、`function-sqrt`、`function-string`、`function-substring`、`function-sum`、`function-trim`、`function-typeOf`、`function-uppercase`、`regex` | 25 | 363 | 现有测试覆盖对应操作，保留本语言的参数、数值和正则规则 |
| 路径和变换 | `context`、`descendent-operator`、`joins`、`multiple-array-selectors`、`parent-operator`、`quoted-selectors`、`simple-array-selectors`、`token-conversion`、`transform`、`transforms`、`wildcards` | 11 | 299 | 不引入隐式上下文、路径选择器或对象更新 |
| 格式方言 | `function-formatBase`、`function-formatInteger`、`function-formatNumber`、`function-fromMillis`、`function-parseInteger`、`function-tomillis`、`template-strings` | 7 | 565 | 保留 fmt 和日期格式规则，不移植专属模板 |
| 执行模型 | `function-eval`、`function-signatures`、`partial-application`、`tail-recursion`、`performance`、`matchers` | 6 | 86 | 动态执行、类型签名、部分应用和引擎性能假设不适用 |
| 其他专用接口 | `coalescing-operator`、`function-append`、`function-assert`、`function-decodeUrl`、`function-decodeUrlComponent`、`function-each`、`function-encodeUrl`、`function-encodeUrlComponent`、`function-error`、`function-exists`、`function-keys`、`function-merge`、`function-pad`、`function-shuffle`、`function-sift`、`function-spread`、`function-substringAfter`、`function-substringBefore`、`hof-single` | 19 | 156 | 没有直接对应的接口或调用约定，不添加别名 |

`function-lookup` 的四例见[按键查找测试](../tests/jsonata/associations.rs)。带空格的键可以按文本查找，
值为 `null` 时可用 `assoc` 确认该键仍在。JSONata 可以沿对象数组取同名字段，HelixExpr 用
`map(@rows,r=>lookup(@r,@key))` 逐行查找，保留顺序和重复值。传入编号数组等结构不合的值时，
JSONata 的相应用例没有结果，HelixExpr 报 `Type`。

### 从 Perl 和 JSONata 借鉴的语法测试

此前的 `tests/perl.rs` 有 295 项，`tests/jsonata.rs` 有 34 项，多从求值结果检查行为。
有些分组错误不改变结果，例如 `-3**3` 和 `(-3)**3` 都得到 −27。前者的语法树根节点是一元负号，后者是乘方。
测试直接比较 `ast::parse` 返回的语法树。用于显示表头的 `Expr::format()` 会省略分组括号。

借鉴两套语法测试时，`tests/syntax.rs` 保留原来 234 项的全部测试名，新增 528 项，当时合计 762 项。
关联列表改动后的数量见[规范验收](SPEC_PLAN.md#验收结果)。下表按可独立运行的 HelixExpr 测试计数。
原有用例中有一条对 `"hello\nworld"` 同时接受换行和字面上的 `\n`。现按[文本规则](expr/literals.md)只接受换行，
另查 `q(\n)` 保留反斜杠和字母 n。`&&` 和 `||` 也补查了报错的具体位置。

| 测试 | 新增 | 参考用例 | 在 HelixExpr 中检查什么 |
| --- | ---: | --- | --- |
| [优先级与结合方向](../tests/syntax/precedence.rs) | 417 | Perl `t/op/cmpchain.t`、`t/op/pow.t`，JSONata `numeric-operators`、`parentheses` | 20 种二元运算符两两组合，另查一元运算、乘方与后缀调用 |
| [分词](../tests/syntax/tokens.rs) | 38 | Perl `t/base/lex.t`、`t/base/num.t`、`t/comp/multiline.t`，JSONata `literals`、`comments`、`boolean-expresssions`、`token-conversion` | 区分小数点与方法调用、引号内外的注释、转义与原文、保留字与带引号的名字 |
| [分组与作用域](../tests/syntax/grouping.rs) | 15 | Perl `t/op/closure.t`，JSONata `blocks`、`variables`、`function-applications`、`lambdas` | 核对括号改变的绑定范围、返回函数的调用顺序、字段与方法的结合，以及管道占位符的归属 |
| [错误定位](../tests/syntax/diagnostics.rs) | 58 | Perl `t/comp/parser.t`，JSONata `errors`、`test/parser-recovery.js`、`test/implementation-tests.js` | 截断后再补全、错用定界符、重复声明、检查调用，以及模板中第二次插值的 UTF-8 字节范围 |

400 组二元运算符都检查显式左、右分组。去掉括号后，12 个比较符之间的 144 组组合须在第二个比较符处报 `Syntax`，
包括数值和文本比较混用的情形。其余 256 组按[优先级表](expr/operators.md#运算符优先级)构造预期语法树，还比较优化前后的类型和值。

JSONata 的两个 JavaScript 文件在前述 2030 条 JSON 用例之外。HelixExpr 遇错即停止，借鉴其中的输入和定位方法，不生成带错误节点的语法树。
例如 `@订单:` 报 `Syntax`，范围为 `8..8`，补成 `@订单:价格` 后两个入口都能解析。
`ast::parse` 允许尚未注册的函数，`helix_expr::parse` 还检查函数名和参数数量。模板中的名字到绑定时才检查是否有对应输入。
运行 `cargo test --locked -p helix-expr --test syntax` 即可复核，无需两个上游的源码或运行时。

#### 用临时改动检验测试

从 `76be236` 导出临时副本，将原语法测试改名为 `original`，并列放入本轮的 `syntax`。
每次只改 `src/parser.rs` 的一条规则，运行 `cargo test --workspace --locked --offline --no-fail-fast`，再恢复原实现。
下表是失败项数。两组都包含原有的 234 项语法测试，不能把两列相加。改动前及全部恢复后，两列均为零。

| 临时改动 | 原工作区 3071 项 | 新版语法测试 762 项 |
| --- | ---: | ---: |
| 将取余降到加减的优先级 | 0 | 4 |
| 报输入结束位置前先去掉末尾空白 | 0 | 2 |
| 构造语法树时退出嵌套管道后清空外层占位符状态 | 0 | 2 |
| 乘方改为左结合 | 6 | 3 |
| 将文本比较移到更高一级，连续比较检查仍只覆盖原来那一级 | 1 | 109 |
| 把 `q(\n)` 中的 `\n` 解释为换行 | 2 | 2 |
| 名字首字符后的字母和数字限于 ASCII | 8 | 15 |
| 重复形参和记录字段改报 `Syntax` | 4 | 3 |

### P4.5 测试质量验收

在 HelixExpr 根目录运行 `cargo llvm-cov --locked --show-missing-lines`。本机原生测试的库源码行覆盖率由 96.04% 升至 97.08%，2806 行中有 82 行未执行。
区域覆盖率由 93.49% 升至 94.59%。这是行和代码区域的统计，未测量分支覆盖率。剩余盲区包括平台专属输出、部分预算耗尽路径和内部不可达分支。

[质量测试](../tests/quality.rs)用 781 个短数组检查反转、排序、去重与映射长度，用 Unicode 样本检查 Base64 往返。
432 组算术输入对照优化前后的值、类型、错误类别与位置，并单独比较非 NaN 浮点结果的位模式。
解析器检查 5000 个固定种子输入的错误范围和深度边界。连续括号可以合并，连续加法仍受表达式深度限制。
这些有限样本不能排除所有异常输入。

运行 `python3 tools/regressions.py` 先在 wasm32-wasip1 上执行包含[语言一致性测试](SPEC.md#如何判定一致)的全部核心测试，
再对照原生和 wasm32-wasip1 的 release 求值输出，包括错误范围。
通用表 896 条中有 870 个不同源码，重复的 26 条保留原测试出处。按行表以表头、类型化输入和表达式为键，487 条均不同。
两端都通过 Cargo 按原测试预期逐项检查。Pages 工作流另跑跨平台对照。

### 迁移与复核记录

核对 TVA 提交 `5cd509f` 的 `src/tva.rs`、`src/cmd_tva/` 和 `tests/cli_expr*.rs`。
三个子命令最终都调用 `expr.rs` 中的 `execute_with_mode`。

TVA 的七份测试在 `cli/tests/` 保留同名文件，使用本仓库的测试数据，直接启动 hxe。按独立运行的用例计数，cli_expr 59 条、docs 61 条、docs_functions 107 条、docs_rosetta 28 条、fmt 26 条、global_var 8 条、headers 1 条，共 290 条。首批八条已归回对应文件。

- 按[语言手册](LANGUAGE.md)改写旧脚本。Lambda 参数引用带 @，拼接用 concat，管道省略占位符时自动插入首参。两条旧管道错例改验结果。未声明的跨行名字报 UnknownName。
- 独立测试覆盖单字母模式值、短开关及互斥。嵌套集合使用语言规定的紧凑文本。整行引用和多行歌词直接输出。
- `command.rs` 单独检查输出保护、行号、字段文本、失败后输出、跨命令隔离、列宽和预算。单次求值本身也有资源上限，可能早于输出预算报 Limit。
- 普通求值和替换均将 `null` 写成字面文本。空文件仍检查 mutate 末项绑定，空输入的目标校验按[输出规则](CLI.md#mutate-的目标检查)处理。

在仓库根目录运行 `cargo test --workspace --locked` 验证库和 CLI。单独检查命令行使用 `cargo test -p hxe --locked`。

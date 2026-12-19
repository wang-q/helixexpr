# 排查表达式和脚本问题

[六步入门](README.md) · [按错误名查找](#按错误名查找) · [能运行但结果不对](#能运行但结果不对)

先找一条能重现问题的输入。网页里可以点行列号选中源码。终端里先看错误名前面有没有文件名和行号。

- 看到 `positions.tsv:4` 这样的提示，先[找出对应的记录](#从报错找到输入记录)，再检查[源码位置](#读懂错误位置)。
- `hxe -c` 通过了，带上数据就失败，先[分别检查列名和值](#检查通过后仍然报错)。
- 不清楚哪个函数收到了错误的值，试着[逐段运行管道](#找到管道中出错的一步)或[打印中间值](#输出与错误)。

## 从报错找到输入记录

[位置表](../data/positions.tsv)里有一个缺失标记 `NA`。在仓库根目录用[本地构建的 hxe](../cli/README.md#运行第一条命令)直接做减法。
下例先列标准输出，再列标准错误。在终端中它们的[显示顺序](../cli/output.md#标准环境与输出通道)可能不同。

```console
$ hxe -H -E '@value - 180000000' docs/data/positions.tsv
@value - 180000000
0
3
hxe: docs/data/positions.tsv:4: Type at bytes 7..8
```

`:4:` 指文件的第 4 行，含表头。`7..8` 指表达式中的减号。命令以状态码 1 停止，前两条记录已经输出，最后一条还没有处理。
把减法换成字段和类型，就能读完全部记录，找出第 4 行对应的编号。

```console
$ hxe -H -E '[@__index,@id,@value,type(@value)]' docs/data/positions.tsv
@__index	id	value	type(@value)
1	A	180000000	int
2	B	180000003	int
3	C	NA	string
4	D	180000010	int
```

编号 C 的 `@__index` 是 3。它只计数据记录，换文件时继续累计，见[顺序执行与多文件](../cli/input.md#顺序执行与多文件)。
用 `-r` 只传这一条记录就能复现同一个 `Type`。如果输入允许缺失，按[脚本示例](scripts.md#给缺失的位置留空)在减法前检查类型。

```console
$ hxe -n value -r NA -E '@value - 180000000'
hxe: <inline>:1: Type at bytes 7..8
```

如果脚本会读取[上一行的结果](../spec/rows.md#会话)，复现时还要保留建立该状态的记录。

## 读懂错误位置

在[浏览器](https://wang-q.github.io/helixexpr/)输入 `"中文" + 1`，运行后点击结果区的行列号。选中的是第 6 列的 `+`。
在[终端](../cli/README.md#运行第一条命令)运行同一条表达式，位置按 UTF-8 字节计数。

```console
$ hxe -E '"中文" + 1'
hxe: Type at bytes 9..10
```

两个汉字各占 3 个 UTF-8 字节，加上两个双引号和一个空格，`+` 前面共有 9 个字节。
`9..10` 从 0 开始计，不包括末端。Rust 中可以[直接用这个范围截取原文](../host/README.md#定位输入错误)。

`Type` 表示这次加法收到了不合用的类型。如果想得到标签，改用 `concat`。如果想计算字数再加一，先取长度。

```console
$ hxe -E 'concat("中文",1)'
中文1
$ hxe -E 'len("中文") + 1'
3
```

## 检查通过后仍然报错

假设输入列名是 `price` 和 `qty`。`hxe -c -E '@price * @count'` 检查通过，因为没有绑定列。
带上一条记录后，错误就能定位到 `@count`。把它改成 `@qty`，再用一条数字记录和一条含 `NA` 的记录试算。

```console
$ hxe -n price,qty -r 10,2 -E '@price * @count'
hxe: <inline>:1: UnknownName at bytes 9..15
$ hxe -n price,qty -r 10,NA -E '@price * @qty'
hxe: <inline>:1: Type at bytes 7..8
```

第一条在绑定列名时指向 `@count`。第二条在计算时指向乘号。
列名已经正确，问题出在 `NA` 是文本。可以先取出字段类型，只对数值做乘法。

```console
$ hxe -n price,qty -r 10,2 -r 10,NA -E '[type(@qty),if(is_numeric(@qty),@price * @qty,null)]'
int	20
string	null
```

`is_numeric` 也接受 `NaN` 和无穷。只允许有限数时改用 [`is_finite`](../spec/values.md#非有限浮点数)。

## 找到管道中出错的一步

假设输入文本是 `"8,13,N/A"`，约定 `N/A` 代表缺失。转换再求和时，`int` 报 `Type`。
先去掉出错的那一步和后面的计算，观察前一步的结果。用 `str` 可以在 hxe 中看到数组结构和文本引号。

```console
$ hxe -E '"8,13,N/A" | split(",") | map(x => int(@x)) | sum()'
hxe: Type at bytes 35..38
$ hxe -E '"8,13,N/A" | split(",") | str()'
["8","13","N/A"]
$ hxe -E '"8,13,N/A" | split(",") | filter(x => @x ne "N/A") | map(x => int(@x)) | sum()'
21
```

`split` 产生三个文本，前两个可转为整数，第三个不行。先排除约定的缺失标记，再转换求和，可以让其他拼写错误继续报错。

## 输出与错误

想在乘法前看两个实参，可以用 [`print`](../functions/environment.md#输出和返回值) 打印标签和值。
如果最后一步也是 `print`，会看到两行相同的结果。第一行来自函数，第二行来自 hxe 输出的返回值。[网页](https://wang-q.github.io/helixexpr/#output-channels)把这两部分分列在 Output 和 Result 区。

```console
$ hxe -n price,qty -r 10,5 -E '@price | print("price:", _); print("qty:",@qty); @price * @qty'
price: 10
qty: 5
50
$ hxe -E 'print(3)'
3
3
```

如果连第一条调试信息也看不到，先检查输入绑定。下面的 `@2` 引用了不存在的列，整段程序在绑定时就停止了。

```console
$ hxe -r 1 -E 'print(1); @2'
hxe: <inline>:1: Bounds at bytes 10..12
```

要把调试输出和计算结果保存在不同地方，见 [`-o` 与输出通道](../cli/output.md#标准环境与输出通道)。

## 把连续加法改成求和

如果把从 1 到 100 的整数依次用 `+` 连成一条表达式，解析时会报 `Limit`。每多写一个加号，前面的结果就多嵌套一层，详见[深度计量](../spec/diagnostics.md#深度)。
要算 1 到 100 的和，可以用 `range` 生成一组数，把它们一次交给 `sum`。右端点 101 不在结果里。

```console
$ hxe -E 'sum(range(1,101))'
5050
```

已经有数组时直接用 `sum(@xs)`。若包含空值、浮点数，或中间结果可能越界，先核对[求和规则](../functions/numbers.md#sum-和-mean)。
例如 `sum` 跳过空值，普通加法遇到 `null` 会报 `Type`。

## 按错误名查找

先看报错标出的是名字、运算符还是函数。下表给出常见情况和改法。[错误规范](../spec/diagnostics.md#失败阶段)列出各阶段的完整判据。

| 报错 | 先检查什么 | 可以怎样改 |
| --- | --- | --- |
| `Syntax` | `@01`、`1 +` 或末尾多了分号 | 列号写 `@1`，列名为 01 时写 `@"01"`。补齐[表达式](../spec/syntax.md#多步计算和注释) |
| `UnknownName` | `unknown()`、缺少列名或读不到变量 | 查[函数名](../functions/README.md)和[作用域](../spec/evaluation.md#引入绑定)。Rust 默认没有[标准环境](../host/functions.md#注册标准环境) |
| `Duplicate` | `(x,x)=>@x` 使用两个同名参数，或尝试写入 `@__index` | 给参数取不同名字，另取[跨行变量](../spec/rows.md#跨行变量)保存计数 |
| `Arity` | `substr("a")` 少了起点，或管道已传入一个参数 | 按[签名](../functions/README.md#内置函数)核对个数，计入[管道传值](../spec/functions.md#管道) |
| `Bounds` | 只有一列却取 `@2`，或数组下标越界 | 检查[行宽](../cli/input.md#列顺序和行宽变化)。数组下标从 0 开始，允许缺项时用 [nth](../functions/collections.md#itemnth-和-replace_nth) |
| `Type` | `"hello" + 5` 混用了文本和数值 | 先用 [type](../spec/values.md#类型判断) 看输入。数字文本可先转成数值，拼接用 [concat](../functions/sequences.md#concat) |
| `Domain` | `range(0,3,0)` 的步长为零，或日期与格式不符 | 改用[非零步长](../functions/collections.md#范围生成)，核对[时间格式](../functions/datetime.md#从文本读出时刻) |
| `Overflow` | 整数超出范围，或编号被当成数字 | 检查[数值精度](../functions/numbers.md#int-和-float)，编号可从[原行](../examples/fields.md#保留编号开头的零)取回 |
| `Limit` | 表达式嵌套过深、生成的数组过长或保留了太多状态 | 缩小输入，再查[深度和容量](../spec/diagnostics.md#资源限制)。检查能否[把连续加法改成求和](#把连续加法改成求和) |
| `Io` | `print` 或 `eprint` 的输出通道写入失败 | 检查接收端，再确认[结果文件和退出码](../cli/output.md#结果文件和退出码) |

## 能运行但结果不对

- `001` 变成了 `1`。按列读取会推断类型，用[原始字段](../examples/fields.md#保留编号开头的零)保留前导零。
- 用 `default` 补缺失值时，零也被替换了。改用 [is_null 和 if](../examples/fields.md#只填空字段保留零)。
- 除以零没有报错。`10 / 0` 得到 `Inf`，`0 / 0` 得到 `NaN`。只接受有限数时用 [is_finite](../spec/values.md#非有限浮点数)。
- 多了一层数组。要把每次映射得到的数组合成一层，用 [flat_map](../functions/higher-order.md#flat_map)。要把数组写入 TSV 的一列，先[转成文本](../cli/output.md#输出文本和各模式)。
- 表头只有一列，有些行却有两列。查看[最外层数组和条件的位置](../cli/output.md#让结果列数和表头一致)。如果两列同名，改用[列号分别读取](../examples/fields.md#保留同名列)。
- 同一个值打印了两次，查[末项的返回值](#输出与错误)。
- 把网页示例粘到 hxe 以后读不到 `@value`。`// rows:` 在 hxe 中只起注释作用。用 [`-n value` 命名，再用 `-r` 提供记录](scripts.md#模拟逐行输入)。
- 管道传了两行却只执行一次。在命令末尾[显式指定 stdin](../cli/input.md#命令参数与输入)。
- 输出里看不到第二行，累计却包含了它。对照[两种累计写法](../examples/totals.md#只累计达标行)，检查条件放在什么位置。
- 之前能用的脚本算出了不同的结果。先对照[迁移指南](../migration/expressions.md#改写表达式)检查连续加号、管道和参数引用。

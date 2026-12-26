# 排查表达式和脚本问题

[规范目录](README.md) · [按错误名查找](#按错误名查找) · [用块后结果变了](#用块分步计算以后结果变了) · [能运行但结果不对](#能运行但结果不对) · [模拟逐行输入](#模拟逐行输入)

先找一条能重现问题的输入。网页里可以点行列号选中源码。终端里先看错误名前面有没有文件名和行号。

- 看到 `positions.tsv:4` 这样的提示，先[找出对应的记录](#从报错找到输入记录)，再检查[源码位置](#读懂错误位置)。
- `hxe -c` 通过了，带上数据就失败，先[分别检查列名和值](#检查通过后仍然报错)。
- 不清楚哪个函数收到了错误的值，试着[逐段运行管道](#找到管道中出错的一步)或[打印中间值](#输出与错误)。
- 网页和终端的结果看起来不同，先[用相同的输入重现命令](#在网页上重现终端命令)，再核对输出模式。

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
用 `-r` 只传这一条记录就能复现同一个 `Type`。如果输入允许缺失，按[脚本示例](../examples/positions.md#给缺失的位置留空)在减法前检查类型。

```console
$ hxe -n value -r NA -E '@value - 180000000'
hxe: <inline>:1: Type at bytes 7..8
```

如果脚本会读取[上一行的结果](rows.md#会话)，复现时还要保留建立该状态的记录。

## 读懂错误位置

在[浏览器](https://wang-q.github.io/helixexpr/)输入 `"中文" + 1`，运行后点击结果区的行列号。选中的是第 6 列的 `+`。
在[终端](../cli/README.md#运行第一条命令)运行同一条表达式，位置按 UTF-8 字节计数。

```console
$ hxe -E '"中文" + 1'
hxe: Type at bytes 9..10
```

两个汉字各占 3 个 UTF-8 字节，加上两个双引号和一个空格，`+` 前面共有 9 个字节。
`9..10` 从 0 开始计，不包括末端。Rust 中可以[直接用这个范围截取原文](../host/README.md#定位输入错误)。
如果第一列就报 `Syntax`，终端标出 `0..3`，却看不到字符，检查文件开头是否有 UTF-8 字节顺序标记（BOM）。将脚本另存为不带 BOM 的 UTF-8 再运行。

`Type` 表示这次加法收到了不合用的类型。如果想得到标签，先用 `str` 把数字转成文本，再用 `str:concat` 拼接。如果想计算字数再加一，先取长度。

```console
$ hxe -E 'str:concat("中文",str(1))'
中文1
$ hxe -E 'str:len("中文") + 1'
3
```

部分错误会在末尾附原因。下面第二条记录的字段无法转为整数。标准输出保留第一条结果，诊断包含第二条记录的位置和转换目标，字段原值不会写进诊断。

```console
$ hxe -r 1 -r NA -E 'int(@1)'
1
hxe: <inline>:2: Type at bytes 0..3 (Cannot convert the text argument to an integer)
```

## 检查通过后仍然报错

假设输入列名是 `price` 和 `qty`。`hxe -c -E '@price * @count'` 检查通过，因为没有绑定列。
用 [`--inspect -n`](../cli/options.md#查看引用和检查列名) 可以直接检查列名。普通执行时 `-n` 要配合 `-r` 才会生效，单写 `-n` 时连 `@price` 也找不到。

```console
$ hxe --inspect -n price,qty -E '@price * @count'
hxe: UnknownName at bytes 9..15
$ hxe -n price,qty -E '@price * @count'
hxe: UnknownName at bytes 0..6
$ hxe -n price,qty -r 1,2 -E '@price * @count'
hxe: <inline>:1: UnknownName at bytes 9..15
```

检查和带记录执行都指向 `@count`。把它改成 `@qty`，再用一条数字记录和一条含 `NA` 的记录试算。

```console
$ hxe -n price,qty -r 1,2 -r 10,NA -E '@price * @qty'
2
hxe: <inline>:2: Type at bytes 7..8
```

第二条记录在计算时指向乘号。
列名已经正确，问题出在 `NA` 是文本。可以先取出字段类型，只对数值做乘法。

```console
$ hxe -n price,qty -r 10,2 -r 10,NA -E '[type(@qty),str([if(is_numeric(@qty),@price * @qty,null)])]'
int	[20]
string	[null]
```

`is_numeric` 也接受 `NaN` 和无穷。只允许有限数时改用 [`is_finite`](values.md#非有限浮点数)。

## 找到管道中出错的一步

假设输入文本是 `"8,13,N/A"`，约定 `N/A` 代表缺失。转换再求和时，`int` 报 `Type`。
先去掉出错的那一步和后面的计算，观察前一步的结果。用 `str` 可以在 hxe 中看到数组结构和文本引号。

```console
$ hxe -E '"8,13,N/A" | str:split(",") | map(x => int(@x)) | sum()'
hxe: Type at bytes 39..42 (Cannot convert the text argument to an integer)
$ hxe -E '"8,13,N/A" | str:split(",") | str()'
["8","13","N/A"]
$ hxe -E '"8,13,N/A" | str:split(",") | filter(x => str:ne(@x,"N/A")) | map(x => int(@x)) | sum()'
21
```

`str:split` 产生三个文本，前两个可转为整数，第三个不行。先排除约定的缺失标记，再转换求和，可以让其他拼写错误继续报错。

## 输出与错误

想在乘法前看两个实参，可以用 [`print`](../functions/environment.md#输出和返回值) 打印标签和值。
`print(3)` 会显示两行 3。第一行来自函数，第二行来自 hxe 输出的返回值。只想打印一次就写 `print(3);`。[网页](https://wang-q.github.io/helixexpr/#output-channels)把这两部分分列在 Output 和 Result 区。

```console
$ hxe -n price,qty -r 10,5 -E '@price | print("price:", _); print("qty:",@qty); @price * @qty'
price: 10
qty: 5
50
$ hxe -E 'print(3)'
3
3
$ hxe -E 'print(3);'
3
```

如果连第一条调试信息也看不到，先检查输入绑定。下面的 `@2` 引用了不存在的列，整段程序在绑定时就停止了。

```console
$ hxe -r 1 -E 'print(1); @2'
hxe: <inline>:1: Bounds at bytes 10..12
```

要把调试输出和计算结果保存在不同地方，见 [`-o` 与输出通道](../cli/output.md#标准环境与输出通道)。

### 用块分步计算以后结果变了

- 得到 `null` 时，检查右花括号前的分号。`{ 1; 2; }` 返回 `null`。要返回 2，去掉 `2` 后的分号。分号写在右花括号之后，如 `{ 1; 2 };`，会丢弃整个块的结果。
- 块外读不到刚取的名字时，把 `as` 移到右花括号之后。例如用 `{ 1; 2 } as @total; @total` 把块的计算结果交给外面。
- 条件调用在 `if` 报 `Arity` 时，检查块里有没有 `_`。即使占位符所在的分支不会执行，管道也会按显式占位传参。对照[两种管道条件写法](functions.md#管道)核对实参数量。
- 截取前仍跑完了整个映射时，检查首参上的块是否含有前置语句或末尾分号。需要[逐项截取](functions.md#逐项处理与截取)时，可以把准备工作写在整个管道之前，让生成数组的调用直接接上截取。

## 在网页上重现终端命令

网页中看到一个数组，终端里却多出了几列。是计算出了问题，还是显示方式不同？先用三条不需要输入的命令做个对照。
把 `-E` 后面单引号里的表达式复制到[网页](https://wang-q.github.io/helixexpr/)，省去提示符 `$`、命令名和选项。

```console
$ hxe -E '42 + 3.14'
45.14
$ hxe -E '"hello" | str:upper()'
HELLO
$ hxe -E 'map([1,2,3,4,5], x => @x * @x)'
1	4	9	16	25
```

第一条在两边都显示 `45.14`。第二条在网页的 Result 区显示 `Text` 和 `"HELLO"`，hxe 输出文本时省略引号。
第三条在网页上[逐项平方](https://wang-q.github.io/helixexpr/#squares)得到 `[1, 4, 9, 16, 25]`，hxe 把最外层数组的每一项写到单独一列。
想写到同一列，可以用 [`str`](values.md#文本表示) 保留括号，或用 [`join`](../functions/sequences.md#join) 自选分隔符。

网页显示的整个结果最多为 1,000,000 个 UTF-8 字节。引号、转义、标点和空格都计入，多行模拟的结果合成一个数组后一起计。
显示超限会报 `Limit` 并选中整段源码。可以先用 `len` 查看数量，或用 `take` 只看前几项。
`print` 和 `eprint` 共用[另一份输出额度](diagnostics.md#工作量和容量)。hxe 写出 TSV 时按[每个计算结果字段](../cli/output.md#输出文本和各模式)分别检查。

### 模拟逐行输入

网页和 hxe 都能只执行一次，但提供的输入不同。hxe [省略数据源](../cli/input.md#选择数据源)时仍提供空的整行和会话变量。

```console
$ hxe -E 'str([@0,@__index,@__file])'
["",null,null]
```

[网页](https://wang-q.github.io/helixexpr/)默认没有表格和会话。单独运行 `@0` 报 `Bounds`，单独运行 `@__index` 或 `@__file` 报 `UnknownName`。
在**第一行开头**写 `// rows:` 就能开启会话，后面每个值代表一条单列记录。
只写标记而不给值时，网页仍先按一列 `value` 绑定程序。`@value` 能绑定，零条记录得到 `[]`。`@missing` 则报 `UnknownName`。
这和 hxe [读到第一条记录才绑定](../cli/options.md#位置脚本与静态检查)的时机不同。

当 `001` 变成了 `1`，可以把[原行和字段](../examples/fields.md#保留编号开头的零)放在一起检查。试着把第一项 `001` 改成 `A01`，观察前两列怎样变化。[试算](https://wang-q.github.io/helixexpr/#demo-rows)

```helixexpr
// rows: 001 10
[@0,@1,@value,@__index,@__file]
```

第一行返回 `["001", 1, 1, 1, "demo"]`。`@0` 保留原文，`@1` 和 `@value` 都读取[由字段推断出的值](rows.md#字段什么时候变成值)。
把首行改成 `// rows: 9223372036854775808`，只求 `@0` 能得到 `["9223372036854775808"]`。
改为 `@value` 就会在这个引用处报 `Overflow`，因为该整数超出了 64 位有符号整数的范围。

`@__index` 从 1 开始，`@__file` 固定为 `"demo"`。网页把结果收进一个数组，包含返回 `null` 的行。
[跨行变量](rows.md#跨行变量)在同一次运行中保留，重新运行时从头开始。

首行按空白拆分，连续空白不会产生空字段。最多提供 1000 条记录。需要多个字段、空字段或自定义表头时，用 [hxe 的 `-r` 和 `-n`](../cli/input.md#选择数据源)。

要重现下面的命令，把三个 `-r` 提供的值写进第一行，再把 `-sE` 后面的表达式放在下一行。
可以直接[试算这一版](https://wang-q.github.io/helixexpr/#distance-rows)。网页显示 `[null, 3, 10]`，hxe 的 `-s` 会跳过第一行的空值。

```console
$ hxe -n value -r 180000000 -r 180000003 -r 180000010 -sE '@value - 180000000 as @distance; if(@distance >= 3, @distance, null)'
3
10
```

反过来，把网页程序存成脚本时，hxe 会忽略首行注释。用 `-n value` 和 `-r` 提供单列记录，或[用 `-H` 从文件读取列名和数据](../examples/positions.md#保存脚本并处理-tsv)。

### 网页的运行限制

网页在本机运行 WebAssembly，不能直接打开本机表格。[时钟、进程和输出](../functions/environment.md)列出了各环境可用的功能。
网页编辑器最多接受 16384 个 UTF-16 代码单元，超过 3 秒会中止计算。
使用 `// rows:` 时，各行的求值额度分别计数，所有行的 `print` 和 `eprint` 共用一次运行的[输出额度](diagnostics.md#工作量和容量)。
hxe 则[按记录重置输出额度](../cli/output.md#标准环境与输出通道)。运行较大的文件可用 [hxe](../cli/input.md#选择数据源)。

## 把连续加法改成求和

如果把从 1 到 100 的整数依次用 `+` 连成一条表达式，解析时会报 `Limit`。每多写一个加号，前面的结果就多嵌套一层，详见[深度计量](diagnostics.md#深度)。
要算 1 到 100 的和，可以用 `range` 生成一组数，把它们一次交给 `sum`。右端点 101 不在结果里。

```console
$ hxe -E 'sum(range(1,101))'
5050
```

已经有数组时直接用 `sum(@xs)`。若包含空值、浮点数，或中间结果可能越界，先核对[求和规则](../functions/numbers.md#sum-和-mean)。
例如 `sum` 跳过空值，普通加法遇到 `null` 会报 `Type`。

## 按错误名查找

先看报错标出的是名字、运算符还是函数。下表给出常见情况和改法。[错误规范](diagnostics.md#失败阶段)列出各阶段的完整判据。

| 报错 | 先检查什么 | 可以怎样改 |
| --- | --- | --- |
| `Syntax` | `@01`、`1 +` 或 `1;;` | 列号写 `@1`，列名为 01 时写 `@"01"`。补齐操作数或删去多余的[分号](syntax.md#多步计算和注释) |
| `UnknownName` | 函数或选项名拼错、缺少列名或读不到变量 | 查[函数名与选项名](../functions/README.md)和[作用域](evaluation.md#引入绑定)。Rust 默认没有[标准环境](../host/functions.md#注册标准环境) |
| `Duplicate` | `(x,x)=>@x` 使用两个同名参数，或尝试写入 `@__index` | 给参数取不同名字，另取[跨行变量](rows.md#跨行变量)保存计数 |
| `Arity` | `str:substr("a")` 少了起点，`window(@xs,size=2)` 少了宽度，或管道已传入一个参数 | 按[签名](functions.md#调用约定)只数位置参数，计入[管道传值](functions.md#管道)。宽度写成 `window(@xs,2)` |
| `Bounds` | 只有一列却取 `@2`，或数组下标越界 | 检查[行宽](../cli/input.md#列顺序和行宽变化)。数组下标从 0 开始，允许缺项时用 [nth](../functions/collections.md#itemnth-和-replace_nth) |
| `Type` | `"hello" + 5` 混用了文本和数值 | 先用 [type](values.md#类型判断) 看输入。数字文本可先转成数值，拼接文本用 [str:concat](../functions/sequences.md#concat) |
| `Domain` | `range(0,3,step=0)` 的步长为零，或日期与格式不符 | 改用[非零步长](../functions/collections.md#范围生成)，核对[时间格式](../functions/datetime.md#从文本读出时刻) |
| `Overflow` | 整数超出范围，或编号被当成数字 | 检查[数值精度](../functions/numbers.md#int-和-float)，编号可[指定为文本列](../cli/input.md#指定文本列) |
| `Limit` | 调用或值嵌套过深、工作量超限或保留了太多状态 | 看到 `Nesting depth exceeds 96` 时也要检查数组和闭包的[嵌套层数](diagnostics.md#深度)。其他情况检查[工作量和容量](diagnostics.md#工作量和容量) |
| `Io` | `print` 或 `eprint` 的输出通道写入失败 | 检查接收端，再确认[结果文件和退出码](../cli/output.md#结果文件和退出码) |

## 能运行但结果不对

- `001` 变成了 `1`。按列读取会推断类型，用 [`--text-column`](../examples/fields.md#保留编号开头的零) 保留前导零。
- `default` 保留了零和空字符串。要替换所有假值，写 [`@x | if(_,_,9)`](operators.md#选择备用值)。
- 除以零没有报错。`10 / 0` 得到 `Inf`，`0 / 0` 得到 `NaN`。只接受有限数时用 [is_finite](values.md#非有限浮点数)。
- 多了一层数组。要把每次映射得到的数组合成一层，用 [flat_map](../functions/higher-order.md#flat_map)。要把数组写入 TSV 的一列，先[转成文本](../cli/output.md#输出文本和各模式)。
- 表头只有一列，有些行却有两列。查看[最外层数组和条件的位置](../cli/output.md#让结果列数和表头一致)。如果两列同名，改用[列号分别读取](../examples/fields.md#保留同名列)。
- 计算成功但没有结果，或同一个值打印了两次，查[末项的返回值](#输出与错误)。
- 把网页示例粘到 hxe 以后读不到 `@value`。检查是否[另外提供了输入记录](#模拟逐行输入)。
- 管道传了两行却只执行一次。在命令末尾[显式指定 stdin](../cli/input.md#命令参数与输入)。
- 输出里看不到第二行，累计却包含了它。对照[两种累计写法](../examples/totals.md#只累计达标行)，检查条件放在什么位置。

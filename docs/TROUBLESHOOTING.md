# 排查表达式和脚本问题

[文档目录](README.md) · [错误位置](#读懂错误位置) · [按错误名查找](#按错误名查找) · [脚本检查](#检查通过后仍然报错) · [结果异常](#能运行但结果不对)

## 读懂错误位置

在[浏览器](https://wang-q.github.io/helixexpr/)输入 `"中文" + 1`，运行后点击结果区的行列号。选中的是第 6 列的 `+`。
在[终端](cli/README.md#运行第一条命令)运行同一条表达式，会看到 `hxe: Type at bytes 9..10`。

```sh
hxe -E '"中文" + 1'
```

两个汉字各占 3 个 UTF-8 字节，加上两个双引号和一个空格，`+` 前面共有 9 个字节。
`9..10` 从 0 开始计，不包括末端。Rust 中可以[直接用这个范围截取原文](host/README.md#定位输入错误)。

`Type` 表示这次加法收到了不合用的类型。如果想得到标签，改用 `concat`。如果想计算字数再加一，先取长度。

```console
$ hxe -E 'concat("中文",1)'
中文1
$ hxe -E 'len("中文") + 1'
3
```

## 按错误名查找

先看报错标出的是名字、运算符还是函数。下表给出常见情况和改法。[错误规范](spec/diagnostics.md#失败阶段)列出各阶段的完整判据。

| 报错 | 先检查什么 | 可以怎样改 |
| --- | --- | --- |
| `Syntax` | `@01`、`1 +` 或末尾多了分号 | 列号写 `@1`，列名为 01 时写 `@"01"`。补齐[表达式](language/calls.md#多步计算和注释) |
| `UnknownName` | `unknown()`、缺少列名或读不到变量 | 查[函数名](functions/README.md)和[作用域](language/variables.md#名字和作用域)。Rust 默认没有[标准环境](host/functions.md#注册标准环境) |
| `Duplicate` | `(x,x)=>@x` 使用两个同名参数，或尝试写入 `@__index` | 给参数取不同名字，另取[跨行变量](language/variables.md#跨行变量)保存计数 |
| `Arity` | `substr("a")` 少了起点，或管道已传入一个参数 | 按[签名](functions/README.md#内置函数)核对个数，计入[管道传值](language/calls.md#管道调用) |
| `Bounds` | 只有一列却取 `@2`，或数组下标越界 | 检查[行宽](cli/input.md#列顺序和行宽变化)。数组下标从 0 开始，允许缺项时用 [nth](functions/collections.md#取值和组合) |
| `Type` | `"hello" + 5` 混用了文本和数值 | 先用 [type](language/values.md#类型判断) 看输入。数字文本可先转成数值，拼接用 [concat](functions/collections.md#concat) |
| `Domain` | `range(0,3,0)` 的步长为零，或日期与格式不符 | 改用[非零步长](functions/collections.md#范围生成)，核对[时间格式](functions/datetime.md#从文本读出时刻) |
| `Overflow` | 整数超出范围，或编号被当成数字 | 检查[数值精度](functions/numbers.md#int-和-float)，编号可从[原行](cli/recipes.md#保留编号开头的零)取回 |
| `Limit` | 表达式嵌套过深、生成的数组过长或保留了太多状态 | 缩小输入，再查[深度和容量](spec/diagnostics.md#资源限制)。检查能否[把连续加法改成求和](#把连续加法改成求和) |
| `Io` | `print` 或 `eprint` 的输出通道写入失败 | 检查接收端，再确认[结果文件和退出码](cli/output.md#结果文件和退出码) |

## 找到管道中出错的一步

假设输入文本是 `"8,13,N/A"`，约定 `N/A` 代表缺失。直接写 `"8,13,N/A" | split(",") | map(x => int(@x)) | sum()` 会在 `int` 报 `Type`。
先去掉出错的那一步和后面的计算，观察前一步的结果。用 `str` 可以在 hxe 中看到数组结构和文本引号。

```console
$ hxe -E '"8,13,N/A" | split(",") | str()'
["8","13","N/A"]
$ hxe -E '"8,13,N/A" | split(",") | filter(x => @x ne "N/A") | map(x => int(@x)) | sum()'
21
```

`split` 产生三个文本，前两个可转为整数，第三个不行。先排除约定的缺失标记，再转换求和，可以让其他拼写错误继续报错。

## 输出与错误

hxe 默认输出最后一项。`print` 写出一行并返回最后一个实参。若它本身就是末项，默认模式还会把返回值写一遍。`-o` 只改变结果的去向。[输出通道示例](https://wang-q.github.io/helixexpr/#output-channels)在浏览器里把两种输出分开显示。

```console
$ hxe -n price,qty -r 10,5 -E '@price | print("price:", _); print("qty:",@qty); @price * @qty'
price: 10
qty: 5
50
$ hxe -E 'print(3)'
3
3
```

表格求值前绑定整段源码。只有一列时 `print(1); @2` 在绑定阶段失败，不会打印 1。[诊断位置](spec/diagnostics.md#位置)是源码的 UTF-8 字节范围。脚本调试可先用 [hxe -c](cli/input.md#位置脚本与静态检查) 检查函数名与参数数量，再用 `-r` 试算一条记录。

## 检查通过后仍然报错

假设输入列名是 `price` 和 `qty`。`hxe -c -E '@price * @count'` 检查通过，因为没有绑定列。
带上一条记录后，错误就能定位到 `@count`。把它改成 `@qty`，再用一条数字记录和一条含 `NA` 的记录试算。

```sh
hxe -n price,qty -r 10,2 -E '@price * @count'
hxe -n price,qty -r 10,NA -E '@price * @qty'
```

第一条报 `UnknownName at bytes 9..15`，指向 `@count`。第二条报 `Type at bytes 7..8`，指向乘号。
列名已经正确，问题出在 `NA` 是文本。可以先取出字段类型，只对数值做乘法。

```console
$ hxe -n price,qty -r 10,2 -r 10,NA -E '[type(@qty),if(is_numeric(@qty),@price * @qty,null)]'
int	20
string	null
```

`is_numeric` 也接受 `NaN` 和无穷。只允许有限数时改用 [`is_finite`](language/operators.md#非有限浮点数)。
命令提前停止后，检查[退出码和已写出的内容](cli/output.md#结果文件和退出码)。

## 把连续加法改成求和

如果把从 1 到 100 的整数依次用 `+` 连成一条表达式，解析时会报 `Limit`。每多写一个加号，前面的结果就多嵌套一层，详见[深度计量](spec/diagnostics.md#深度)。
要算 1 到 100 的和，可以用 `range` 生成一组数，把它们一次交给 `sum`。右端点 101 不在结果里。

```console
$ hxe -E 'sum(range(1,101))'
5050
```

已经有数组时直接用 `sum(@xs)`。若包含空值、浮点数，或中间结果可能越界，先核对[求和规则](functions/numbers.md#sum-和-mean)。
例如 `sum` 跳过空值，普通加法遇到 `null` 会报 `Type`。

## 能运行但结果不对

- `001` 变成了 `1`。按列读取会推断类型，用[原始字段](cli/recipes.md#保留编号开头的零)保留前导零。
- 用 `default` 补缺失值时，零也被替换了。改用 [is_null 和 if](cli/recipes.md#只填空字段保留零)。
- 除以零没有报错。`10 / 0` 得到 `Inf`，`0 / 0` 得到 `NaN`。只接受有限数时用 [is_finite](language/operators.md#非有限浮点数)。
- 多了一层数组。要把每次映射得到的数组合成一层，用 [flat_map](functions/higher-order.md#flat_map)。要把数组写入 TSV 的一列，先[转成文本](cli/output.md#输出文本和各模式)。
- 把网页示例粘到 hxe 以后读不到 `@value`。用 [`-r` 提供记录](language/README.md#每次只读一个位置)，[`// rows:`](examples/playground.md#模拟逐行输入) 在 hxe 中只起注释作用。
- 管道传了两行却只执行一次。在命令末尾[显式指定 stdin](cli/input.md#命令参数与输入)。
- 输出里看不到第二行，累计却包含了它。对照[两种累计写法](cli/recipes.md#只累计达标行)，检查条件放在什么位置。
- 之前能用的脚本算出了不同的结果。先对照[迁移指南](MIGRATION.md#改写表达式)检查连续加号、管道和参数引用。

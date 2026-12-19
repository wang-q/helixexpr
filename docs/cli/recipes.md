# hxe 表格处理实例

[hxe 入门](README.md) · [保留编号](#保留编号开头的零) · [处理缺失值](#只填空字段保留零) · [数组和逐行输入](#一次处理一个数组) · [按条件累计](#只累计达标行) · [脚本排错](../TROUBLESHOOTING.md#检查通过后仍然报错) · [GNU Parallel](#与-gnu-parallel-一起使用)

前几组例子用 `-r` 在命令里提供数据。换成自己的 TSV 文件时，删去每组 `-r` 和记录，末尾写文件名或 `stdin`。
文件输入忽略 `-n`。首行是列名时加 `-H`，没有表头时用 `@1`、`@2` 等列号。详见[输入和表头](input.md#选择数据源)。

## 保留编号开头的零

输入第一列是编号 `001` 和 `007`，第二列是数量。要保留原行并追加一列，使用 `-a`，原编号会保持不变。
如果要重新选列并拼成标签，从 `@0` 中拆出原来的编号。

```console
$ hxe -a -r 001,5 -r 007,3 -E '@2 * 2'
001	5	10
007	3	6
$ hxe -r 001,5 -r 007,3 -E 'first(split(@0,"\t")) as @id; fmt("S%(@id) = %()",@2 * 2)'
S001 = 10
S007 = 6
```

`@1` 已经是整数，`str(@1)` 只能得到 `"1"`。`@0` 用制表符连接解码后的字段，因而可以取回 `"001"`。
编号原本有几位不重要，只要求固定三位时，直接用 [`fmt("S%(:03)",@1)`](../functions/fmt.md#格式说明符)。

## 只填空字段，保留零

数量为零表示确实测到了零，空字段才表示没有记录。用 `is_null` 检查第二列，避免把零也换成 `NA`。

```console
$ hxe -r 001,0 -r 007, -r 012,23 -E '[first(split(@0,"\t")),if(is_null(@2),"NA",@2)]'
001	0
007	NA
012	23
```

如果换成 `default(@2,"NA")`，第一行和第二行都会显示 `NA`。原因见 [if 和 default](../spec/evaluation.md#条件选择与短路)。
输入行缺了整列时，`@2` 会在求值前报 `Bounds`。要允许只有一列的行，可以用 `nth(split(@0,"\t"),1)` 取第二个文本字段。
这时缺列得到 `null`，行尾有分隔符得到空文本 `""`，两种情况都可用 `is_empty` 判断。

## 一次处理一个数组

[钻石表](../data/diamonds.tsv)里三笔价格依次是 2880、2000 和 3600。只关心不低于 2500 的价格，为什么有时看到两个数，有时看到三个值，中间还夹着一个 `null`？
可以先在浏览器中一次传入整个数组，再用 hxe 逐行读入同一组价格。

先看一笔价格。`as @price` 给 2880 取名，`if` 读这个名字，最后一项的值就是结果。

```console
$ hxe -E '2880 as @price; if(@price >= 2500,@price,null)'
2880
```

把三笔价格一起放进数组，分别用 `map` 和 `filter` 处理。两者检查的是同一条条件。[试算](https://wang-q.github.io/helixexpr/#price-stages)

```helixexpr
[2880, 2000, 3600] as @prices;
map(@prices, p => if(@p >= 2500, @p, null)) as @marked;
filter(@prices, p => @p >= 2500) as @kept;
[@marked, @kept, sum(@kept)]
```

| 读哪个值 | 结果 | 为什么 |
| --- | --- | --- |
| `@marked` | `[2880,null,3600]` | `map` 给每项留一个位置，第二次调用返回空值 |
| `@kept` | `[2880,3600]` | `filter` 只保留通过条件的原元素 |
| `sum(@kept)` | `6480` | 只对留下的两项求和 |

整段程序只求值一次。最后的方括号把三个结果装进同一个数组。网页显示数组的层次，hxe 默认把最外层的三项[写成三列](output.md#输出文本和各模式)。
想验证筛选后没有元素时的行为，把两处门槛都改为 4000。三个结果依次为 `[null,null,null]`、`[]` 和 `0`。

### 每次处理一条记录

把价格改成一行一个。`-n` 给列取名，三个 `-r` 各给一行。这里 `@price` 每次只读当前行的一个值。

```console
$ hxe -n price -r 2880 -r 2000 -r 3600 -E 'if(@price >= 2500,@price,null)'
2880
null
3600
```

这次 hxe 收到了三个返回值。`@price` 来自输入列，上一节同名的变量来自 `as`。
在两种情况下，写 `@price` 都只会读到[当前可见的值](../spec/evaluation.md#名字空间)。

`sum([@price])` 只能对一个元素求和。要把多行合起来算，可以让宿主一次传入整个数组，也可以在[会话](../spec/evaluation.md#会话)中保存累计值。

## 只累计达标行

还是这三笔价格。两条命令都只显示价格至少为 2500 的行。要让最终的总和等于前面数组筛选后的 6480，应把条件写在哪里？

第一条先累计每一行，再用 `if` 和 `-s` 决定是否输出。第二条把条件也放进累加式，未达标时加 0。

```console
$ hxe -n price -r 2880 -r 2000 -r 3600 -sE 'default(@__total,0)+@price as @__total; if(@price >= 2500,@__total,null)'
2880
8480
$ hxe -n price -r 2880 -r 2000 -r 3600 -sE 'default(@__total,0)+if(@price >= 2500,@price,0) as @__total; if(@price >= 2500,@__total,null)'
2880
6480
```

### 返回值和下一行的初值

在网页里运行第一种算法，可以看到第二行返回的 `null` 以及第三行的累计值 8480。[试算](https://wang-q.github.io/helixexpr/#running-prices)

```helixexpr
// rows: 2880 2000 3600
default(@__total, 0) + @1 as @__total;
if(@1 >= 2500, @__total, null)
```

| 输入价格 | 进入本行的累计值 | 本行算出的累计值 | 本行返回值 | 用 `-s` 写出 |
| --- | --- | --- | --- | --- |
| 2880 | `null`，按 0 起算 | 2880 | 2880 | 2880 |
| 2000 | 2880 | 4880 | `null` | 跳过 |
| 3600 | 4880 | 8480 | 8480 | 8480 |

第二行成功返回了 `null`，会话也保存了 4880。等到宿主决定跳过输出时，第三行的初值已经确定。第二种写法在这一行加 0，因此最后少了 2000。

如果求值失败，hxe 随即停止。Rust 应用可以[从上一份成功的状态继续](../host/rows.md#连续求值环境)。
已经由 `print` 写出的内容会保留，它走的是[单独的输出通道](output.md#标准环境与输出通道)。

### 在表格中累计

把第二种写法用于带表头的文件时，可以给条件取名。最外层的 `as @total` 决定输出的列名。

```console
$ hxe -HsE '@price >= 2500 as @keep; default(@__total,0)+if(@keep,@price,0) as @__total; if(@keep,@__total,null) as @total' docs/data/diamonds.tsv
total
2880
6480
```

如果条件换成切工名，可以[在原文件中累计一种切工的总价](../examples/grouping.md#在文件中逐行累计)，也可以把几条记录先放进数组，[一次返回各组的总价](../examples/grouping.md#按键分组求和)。

## 与 GNU Parallel 一起使用

GNU Parallel 会先在命令模板中替换 `{}`、`{1}` 等串，单引号和 `-q` 都不能保护其中的表达式。
内联格式优先用 `%()`、`%(1)` 或 `%[]`。例如 `fmt("%{1}",42)` 中的 `{1}` 也会被替换。
正则表达式、文本或模板确实需要这些字符时，把源码放进脚本文件。

```sh
parallel -q hxe -E 'fmt("%()",@1)' -r {} ::: 7 8
```

在安装 GNU Parallel 的终端中，可以把文件路径作为位置参数传给 hxe，表达式由脚本文件提供。这样文件名中的引号不会进入表达式源码。下面的脚本给每条记录添加来源，`{}` 留给 Parallel，`%(@__file)` 留给 hxe。命令在仓库根目录运行。

```sh
printf '%s\n' 'fmt("%(@__file) #%(@__index): %(@0)")' > label.hxe
parallel -k 'hxe label.hxe {}' ::: docs/data/diamonds.tsv cli/tests/data/expr/us_rent_income.tsv
```

这是按记录处理。每个进程都从第 1 行开始，例子把表头也当作普通记录，第一行以 `docs/data/diamonds.tsv #1:` 开头。多行文件会重复输出文件名，空文件没有输出。跨文件累计要改用一次 hxe 命令传入多个文件。

只想为每个文件名生成一个标签时，把路径本身作为一行送给 `stdin`，用 `@0` 取整行。下面的命令不打开数据文件，路径中可以有空格和逗号，不能有回车或换行。

```sh
printf '%s\n' 'fmt("File: %(@0)")' > name.hxe
parallel -k 'printf "%s\n" {} | hxe name.hxe stdin' ::: 'empty file.tsv' 'two,records.tsv'
```

输出两行，依次为 `File: empty file.tsv` 和 `File: two,records.tsv`。

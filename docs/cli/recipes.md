# hxe 表格处理实例

[hxe 入门](README.md) · [保留编号](#保留编号开头的零) · [处理缺失值](#只填空字段保留零) · [按条件累计](#只累计达标行) · [脚本排错](../TROUBLESHOOTING.md#检查通过后仍然报错) · [GNU Parallel](#与-gnu-parallel-一起使用)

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

如果换成 `default(@2,"NA")`，第一行和第二行都会显示 `NA`。原因见 [if 和 default](../language/operators.md#逻辑和控制)。
输入行缺了整列时，`@2` 会在求值前报 `Bounds`。要允许只有一列的行，可以用 `nth(split(@0,"\t"),1)` 取第二个文本字段。
这时缺列得到 `null`，行尾有分隔符得到空文本 `""`，两种情况都可用 `is_empty` 判断。

## 只累计达标行

用[三条价格记录](../data/diamonds.tsv)比较两种需求。两条命令都只显示价格至少为 2500 的行。

第一条先累计每一行，再用 `if` 和 `-s` 决定是否输出。第二条把条件也放进累加式，未达标时加 0。

```console
$ hxe -n price -r 2880 -r 2000 -r 3600 -sE 'default(@__total,0)+@price as @__total; if(@price >= 2500,@__total,null)'
2880
8480
$ hxe -n price -r 2880 -r 2000 -r 3600 -sE 'default(@__total,0)+if(@price >= 2500,@price,0) as @__total; if(@price >= 2500,@__total,null)'
2880
6480
```

相差的 2000 来自第二行。`-s` 只跳过空结果，求值成功后[跨行变量](../language/variables.md#跨行变量)仍然更新。
在网页里运行第一种算法，可以看到第二行返回的 `null` 以及第三行的累计值 8480。[试算](https://wang-q.github.io/helixexpr/#running-prices)

```helixexpr
// rows: 2880 2000 3600
default(@__total, 0) + @1 as @__total;
if(@1 >= 2500, @__total, null)
```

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

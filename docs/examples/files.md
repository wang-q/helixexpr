# 连续处理多个文件或按文件分别计算

[实例目录](README.md) · [跨文件累计](#接着上一份表累计) · [分别累计](#每份表从零开始) · [记录来源](#在结果中标记来源) · [GNU Parallel](#与-gnu-parallel-一起使用)

两份表各有三条记录。第二份表的第一条记录应该编号为 4，还是重新从 1 开始？这决定了要调用几次 hxe。

以下命令使用 Bash，在仓库根目录运行[本地构建的 hxe](../cli/README.md#运行第一条命令)。前两个例子把同一张[钻石表](../data/diamonds-example.tsv)用两次，便于核对换文件前后的结果。

## 接着上一份表累计

需要一列连续的累计金额时，把所有文件依次交给同一条命令。`-H` 会分别读取两份表头，输出只保留一份。

```console
$ hxe -H -E 'default(@__total,0)+@price as @__total; [@__index,@__total]' docs/data/diamonds-example.tsv docs/data/diamonds-example.tsv
@__index	@__total
1	2880
2	4880
3	8480
4	11360
5	13360
6	16960
```

第四条记录接着上一份表的 8480 累加，得到 11360。第二份表的三笔也都计入，最后得到 16960。
如果同一批表的列顺序不同，先核对[多文件的列顺序和行宽](../cli/input.md#列顺序和行宽变化)。

## 每份表从零开始

继续用同一段表达式，这次让 Shell 每次只交给 hxe 一份表。

```sh
for file in docs/data/diamonds-example.tsv docs/data/diamonds-example.tsv; do
  hxe -H -E 'default(@__total,0)+@price as @__total; [@__index,@__total]' "$file"
done
```

两次调用分别写出表头和三行结果。每次都得到下面这张表。

```tsv
@__index	@__total
1	2880
2	4880
3	8480
```

即使文件名相同，第二次调用也会从第一条记录开始计数。若想合并结果且只保留一个表头，用前一种调用方式。
在 Rust 应用中，可以为各文件分别创建[会话](../host/rows.md#连续求值环境)，或在下一个文件开始前调用 `reset`。

## 在结果中标记来源

[位置表](../data/positions.tsv)和钻石表的列数、列名都不同。只要查看每份文件的第一个字段，可以用默认模式，按位置取值，并把来源写到结果中。

```console
$ hxe -H -E '[@__file as @source, @__index as @row, @1 as @first]' docs/data/diamonds-example.tsv docs/data/positions.tsv
source	row	first
docs/data/diamonds-example.tsv	1	1.2
docs/data/diamonds-example.tsv	2	0.8
docs/data/diamonds-example.tsv	3	1.5
docs/data/positions.tsv	4	A
docs/data/positions.tsv	5	B
docs/data/positions.tsv	6	C
docs/data/positions.tsv	7	D
```

从第 4 条开始，`@1` 读到的是位置表的编号。这里显式取名 `first`，避免把第二份表的编号也标成 `carat`。
如果要保留原行并追加结果，先确保[两份表的列名相容](../cli/input.md#列顺序和行宽变化)。

## 与 GNU Parallel 一起使用

只有下面的例子需要 GNU Parallel。每个任务单独启动 hxe，适合文件之间没有累计关系的情况。`-k` 让输出遵循输入参数的顺序。

GNU Parallel 会先在命令模板中替换 `{}`、`{1}` 等串，单引号和 `-q` 都不能保护其中的表达式。
写[复合语句](../spec/evaluation.md#复合语句)时，在花括号内留空格。`{ 1 }` 和 `{1}` 单独交给 hxe 都得到 1，但 GNU Parallel 会把后者换成第一个参数。
内联格式优先用 `%()`、`%(1)` 或 `%[]`。例如 `fmt("%{1}",42)` 中的 `{1}` 也会被替换。
正则表达式、文本或模板确实需要这些字符时，把源码放进脚本文件。

```sh
parallel -q hxe -E 'fmt("%()",@1)' -r {} ::: 7 8
```

这两次任务分别输出 `7` 和 `8`。需要保持顺序时加上 `-k`，如下例。

### 每条记录生成一个标签

可以把文件路径作为位置参数传给 hxe，表达式由脚本文件提供。这样文件名中的引号不会进入表达式源码。下面的脚本给每条记录添加来源，`{}` 留给 Parallel，`%(@__file)` 留给 hxe。

```sh
printf '%s\n' 'fmt("%(@__file) #%(@__index): %(@0)")' > label.hxe
parallel -k 'hxe label.hxe {}' ::: docs/data/diamonds-example.tsv docs/data/positions.tsv
```

这里省略 `-H`，表头也算一条记录。输出一共 9 行，第一行以 `docs/data/diamonds-example.tsv #1:` 开头，第五行以 `docs/data/positions.tsv #1:` 开头。
多行文件会重复输出文件名，空文件没有输出。

### 每个文件名生成一个标签

只想为每个文件名生成一个标签时，把路径本身作为一行送给 `stdin`，用 `@0` 取整行。下面的命令不打开数据文件，路径中可以有空格和逗号，不能有回车或换行。

```sh
printf '%s\n' 'fmt("File: %(@0)")' > name.hxe
parallel -k 'printf "%s\n" {} | hxe name.hxe stdin' ::: 'empty file.tsv' 'two,records.tsv'
```

输出两行，依次为 `File: empty file.tsv` 和 `File: two,records.tsv`。

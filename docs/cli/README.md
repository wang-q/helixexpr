# 用 hxe 处理第一张表

[文档目录](../README.md) · [五种模式](#用同一张表比较五种模式) · [完整钻石表](#筛选完整的钻石表) · [参数和脚本](options.md#按参数查用法) · [输入与表头](input.md#命令参数与输入) · [输出与退出码](output.md) · [任务主题示例](../examples/README.md#按主题选示例) · [脚本排错](../spec/troubleshooting.md#检查通过后仍然报错)

hxe 可以计算一条[表达式](../spec/README.md#读懂一条管道)，也能把同一段脚本应用到表格的每一行。只运行可信脚本，本机标准环境允许读取工作目录和环境变量。
需要复用其他文件里的函数时，见[试用静态导入](options.md#试用静态导入)。

## 运行第一条命令

运行 `cargo install --locked helixexpr` 从 crates.io 安装 `hxe`。库和命令使用同一个版本号。本手册使用默认启用 `cli` 和 [`probability`](../host/README.md#选择概率和统计函数) 的构建，可直接调用 `dist:` 和 `stat:` 函数。
从本地源码安装时，在仓库根目录运行 `cargo install --locked --path .`。预编译程序见 [GitHub Release](https://github.com/wang-q/helixexpr/releases)。

只在当前终端试用时，可在仓库根目录用 Bash 构建并把编译目录加入 PATH。后面的 `$` 是提示符，复制时省略。

```sh
cargo build --locked --bin hxe
export PATH="$PWD/target/debug:$PATH"
hxe -E '2 as @x; @x * 3'
```

结果是 6。`-E` 后写表达式，`-n` 给各列命名，每个 `-r` 提供一条逗号分隔的记录。
先试一条没有输入的算式，再传入一条或多条记录。

```console
$ hxe -E '2 + 3 * 4'
14
$ hxe -n price,qty -r 100,2 -E '@price * @qty'
200
$ hxe -n name -r alice -E '@name | str:trim() | str:upper()'
ALICE
$ hxe -n score -r 65 -r 70 -E 'if(@score >= 70,"pass","fail")'
fail
pass
```

把管道当成数据源时要[显式指定 `stdin`](input.md#命令参数与输入)。
省略数据源只求值一次。接下来用同一张表试算五种输出模式。
想直接处理有多列和缺失值的实际数据，可以试试[一整月的航班记录](../examples/flights.md)。

## 用同一张表比较五种模式

仓库里的 [diamonds-example.tsv](../data/diamonds-example.tsv) 是三行教学用表，每行依次给出克拉数、切工和价格。先算每克拉的价格，再分别尝试追加、替换和筛选。

```tsv
carat	cut	price
1.2	Premium	2880
0.8	Ideal	2000
1.5	Premium	3600
```

每条命令都用 `-H` 读取列名。输入文件保持不变，结果写到标准输出，列之间用制表符分隔。短开关可以连写，`-HaE` 就是 `-H -a -E`。模式全名和缩写见[参数表](options.md#输出模式)。

### eval 计算新行

取出切工，再计算每克拉的价格。`@cut` 沿用输入列名，`as @unit` 给计算结果命名。

```console
$ hxe -H -E '[@cut,@price / @carat as @unit]' docs/data/diamonds-example.tsv
cut	unit
Premium	2400
Ideal	2500
Premium	2400
```

### extend 追加一列或多列

数组中的每个绑定给出一个新列名。在原来的三列后依次追加单价和取整后的克拉数。

```console
$ hxe -HaE '[@price / @carat as @unit,round(@carat) as @rounded]' docs/data/diamonds-example.tsv
carat	cut	price	unit	rounded
1.2	Premium	2880	2400	1
0.8	Ideal	2000	2500	1
1.5	Premium	3600	2400	2
```

### mutate 替换已有列

结果表达式必须绑定到一个列名，不能写 `as @3`。原文件保持不变，替换后的行写到输出。

```console
$ hxe -HuE '@price / @carat as @price' docs/data/diamonds-example.tsv
carat	cut	price
1.2	Premium	2400
0.8	Ideal	2500
1.5	Premium	2400
```

### skip-null 跳过空结果

只输出符合条件的价格。若表达式返回 0、空文本或 `false`，仍然会写出。

```console
$ hxe -HsE 'if(@carat > 1 and str:eq(@cut,q(Premium)) and @price < 3000,@price,null) as @offer' docs/data/diamonds-example.tsv
offer
2880
```

把上例中条件为真时的返回值从 `@price` 换成 `@0` 可以输出整行。此时表头仍按表达式生成。下面省略 `as`，第一行显示完整的条件表达式。

```console
$ hxe -H -m skip-null -E 'if(@carat > 1 and str:eq(@cut,q(Premium)) and @price < 3000,@0,null)' docs/data/diamonds-example.tsv
if(@carat > 1 and str:eq(@cut, "Premium") and @price < 3000, @0, null)
1.2	Premium	2880
```

### filter 保留原行

将同样的筛选条件直接写作表达式，表头和结果都保留输入的三列。

```console
$ hxe -HfE '@carat > 1 and str:eq(@cut,q(Premium)) and @price < 3000' docs/data/diamonds-example.tsv
carat	cut	price
1.2	Premium	2880
```

在浏览器中，把[同一张表](#用同一张表比较五种模式)的三条记录写成[关联列表](../spec/values.md#关联列表)，再用 `filter` 筛选数组。hxe 从当前行读 `@price`，这里从传进来的记录读 `@r:price`。[试算](https://wang-q.github.io/helixexpr/#diamonds)

```helixexpr
[
  [["carat",1.2], ["cut","Premium"], ["price",2880]],
  [["carat",0.8], ["cut","Ideal"],   ["price",2000]],
  [["carat",1.5], ["cut","Premium"], ["price",3600]]
] as @rows;
filter(@rows,r => @r:carat > 1 and
  str:eq(@r:cut,q(Premium)) and @r:price < 3000)
```

网页和 hxe 都只保留价格为 2880 的第一条记录。把两处的 `< 3000` 分别改成 `< 4000` 再运行，第三条也会留下。
要对留下的两笔价格求和，见[先筛选再求和](../examples/totals.md#一次处理一个数组)。

不同模式怎样处理空数组、空文本和空值，见[输出规则](output.md#空结果和替换目标)。要把脚本保存为文件，
可以跟着[从网页到文件](../examples/positions.md#保存脚本并处理-tsv)做一遍，或直接查[脚本参数](options.md#位置脚本与静态检查)和[表头选项](input.md#表头和分隔符)。
想把条件和计算结合起来，可以试试[只累计达标行](../examples/totals.md#只累计达标行)，或[决定换文件后是否继续累计](../examples/files.md)。

## 从 Perl 单行命令出发

用 Perl 处理 TSV 时，可以用 `-nla` 读行、去掉行尾并分列，再按需要打印。hxe 在指定数据源后自动逐行计算并写出结果。下面两条命令都保留第一列样本名，计算第二列和第三列的乘积。

```sh
printf 'A\t3\t4\nB\t2\t5\n' | perl -nla -F'\t' -e 'print join("\t", $F[0], $F[1] * $F[2])'
printf 'A\t3\t4\nB\t2\t5\n' | hxe -E '[@1, @2 * @3]' stdin
```

```tsv
A	12
B	10
```

Perl 的字段数组从 0 开始。hxe 的列号从 1 开始，`@0` 表示整行。顶层数组按[输出规则](output.md#数组和输出字段)拆为多列。若样本编号含前导零，按[字段转换](input.md#字段转换)指定需要保留的文本列。

### 什么时候用哪个工具

hxe 适合用脚本定义逐行筛选、派生列和跨行累计。tva 的原生命令适合选列、排序、连接等已有表格算法。两者可通过 TSV 管道配合，例如用 hxe 算金额，再把结果交给 tva 排序。

## 筛选完整的钻石表

[完整的 diamonds.tsv](../data/diamonds.tsv) 有 53,940 条记录、10 列。从仓库根目录运行，保留至少 4.5 克拉的记录。`-f` 保留原字段和列顺序。数据来源和版本见[钻石样本](../maintenance/test-sources.md#钻石样本)。

```console
$ hxe -HfE '@carat >= 4.5' docs/data/diamonds.tsv
carat	cut	color	clarity	depth	table	price	x	y	z
5.01	Fair	J	I1	65.5	59	18018	10.74	10.54	6.98
4.5	Fair	J	I1	65.8	58	18531	10.23	10.16	6.72
```

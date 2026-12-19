# hxe 命令行手册

[文档目录](README.md) · [五种模式](#输出模式) · [输入与表头](cli/input.md#命令参数与输入) · [脚本检查](cli/input.md#位置脚本与静态检查) · [多文件](cli/input.md#顺序执行与多文件) · [输出与退出码](cli/output.md)

hxe 可以计算一条[表达式](LANGUAGE.md)，也能把同一段脚本应用到表格的每一行。只运行可信脚本，本机标准环境允许读取工作目录和环境变量。

## 运行第一条命令

在仓库根目录构建，以下命令适用于 Bash。把编译目录放到当前终端的 PATH 后，整本手册都可以直接调用 `hxe`。后面的 `$` 是提示符，复制时省略。

```sh
cargo build --locked -p hxe
export PATH="$PWD/target/debug:$PATH"
hxe -E '2 as @x; @x * 3'
```

结果是 6。命令行参数见 `hxe --help`，表头选项见 `hxe --help-headers`，语法速查见 `hxe --help-expr`。`-h` 显示简短帮助，`-V` 或 `--version` 显示版本。
显示帮助或版本前仍会检查选项。`hxe --help --bad` 和 `hxe -V -m bad` 都报告参数错误并返回 2。

```console
$ hxe -E '2 + 3 * 4'
14
$ hxe -n price,qty -r 100,2 -E '@price * @qty'
200
$ hxe -n name -r alice -E '@name | trim() | upper()'
ALICE
$ hxe -n score -r 65 -r 70 -E 'if(@score >= 70,"pass","fail")'
fail
pass
```

## 从 Perl 单行命令出发

hxe 的设计起点是反复使用 `perl -nla -F'\t'` 处理 TSV。逐行读取、去掉行尾、按制表符拆列和按行输出都是常规工作。给出数据源后，用户只需描述要保留的列和计算方式。

下面两条命令都保留第一列样本名，计算第二列和第三列的乘积。示例假定样本名是普通文本，后两列是整数。

```sh
printf 'A\t3\t4\nB\t2\t5\n' | perl -nla -F'\t' -e 'print join("\t", $F[0], $F[1] * $F[2])'
printf 'A\t3\t4\nB\t2\t5\n' | hxe -E '[@1, @2 * @3]' stdin
```

两条命令的输出相同。

```tsv
A	12
B	10
```

Perl 的字段数组从 0 开始。hxe 的列号从 1 开始，`@0` 表示整行。顶层数组直接输出为多列。hxe 保留行末空字段的位置，引用空字段得到 `null`。取列会推断类型，保留前导零的方法见[字段转换](cli/input.md#字段转换)。

将数据通过管道送入时，在数据源位置写 `stdin`。下面只有第二行满足条件。

```sh
printf 'a\t3\nb\t7\n' | hxe -fE '@2 > 5' stdin
```

## 输出模式

内联输入 `-n price,qty -r 12,3` 声明两列并提供一行数据。试着改变 `qty` 的值，看哪种模式会保留原行。下表的模式名链接到文件示例。

| 模式 | 短开关 | `-m` 参数 | 试算一行 | 输出 |
| --- | --- | --- | --- | --- |
| [eval](#eval-计算新行) | 默认 | `eval` 或 `e` | `hxe -n price,qty -r 12,3 -E '@price * @qty'` | 金额 36 |
| [extend](#extend-追加一列或多列) | `-a` | `extend` 或 `a` | `hxe -n price,qty -r 12,3 -aE '@price * @qty as @total'` | 单价、数量、金额三列 |
| [mutate](#mutate-替换已有列) | `-u` | `mutate` 或 `u` | `hxe -n price,qty -r 12,3 -uE '@price * 2 as @price'` | 新单价 24 和原数量 3 |
| [skip-null](#skip-null-跳过空结果) | `-s` | `skip-null` 或 `s` | `hxe -n price,qty -r 12,3 -sE 'if(@qty > 5,@price,null)'` | 结果为 `null`，跳过此行 |
| [filter](#filter-保留原行) | `-f` | `filter` 或 `f` | `hxe -n price,qty -r 12,3 -fE '@qty > 2'` | 保留原行 |

四个短开关和 `-m/--mode` 互斥，重复指定同一模式也返回 2。组合短选项时，把取值的选项放在最后。例如 `-HaE` 等同于 `-H -a -E`。

## 用同一张表比较五种模式

以下命令直接读取仓库里的 [diamonds.tsv](data/diamonds.tsv)。样例保留原教材的克拉、切工和价格三列，使用三条教学数据。所有例子都在仓库根目录运行。

```tsv
carat	cut	price
1.2	Premium	2880
0.8	Ideal	2000
1.5	Premium	3600
```

每条命令都用 `-H` 读取列名。输入文件保持不变，结果写到标准输出，列之间用制表符分隔。

### eval 计算新行

取出切工，再计算每克拉的价格。`@cut` 沿用输入列名，`as @unit` 给计算结果命名。

```console
$ hxe -H -E '[@cut,@price / @carat as @unit]' docs/data/diamonds.tsv
cut	unit
Premium	2400
Ideal	2500
Premium	2400
```

### extend 追加一列或多列

数组中的每个绑定给出一个新列名。在原来的三列后依次追加单价和取整后的克拉数。

```console
$ hxe -HaE '[@price / @carat as @unit,round(@carat) as @rounded]' docs/data/diamonds.tsv
carat	cut	price	unit	rounded
1.2	Premium	2880	2400	1
0.8	Ideal	2000	2500	1
1.5	Premium	3600	2400	2
```

### mutate 替换已有列

最后一项必须绑定到一个列名，不能写 `as @3`。原文件保持不变，替换后的行写到输出。

```console
$ hxe -HuE '@price / @carat as @price' docs/data/diamonds.tsv
carat	cut	price
1.2	Premium	2400
0.8	Ideal	2500
1.5	Premium	2400
```

### skip-null 跳过空结果

只输出符合条件的价格。若表达式返回 0、空文本或 `false`，仍然会写出。

```console
$ hxe -HsE 'if(@carat > 1 and @cut eq q(Premium) and @price < 3000,@price,null) as @offer' docs/data/diamonds.tsv
offer
2880
```

把上例中条件为真时的返回值从 `@price` 换成 `@0` 可以输出整行。此时表头仍按表达式生成。下面省略 `as`，第一行显示完整的条件表达式。

```console
$ hxe -H -m skip-null -E 'if(@carat > 1 and @cut eq q(Premium) and @price < 3000,@0,null)' docs/data/diamonds.tsv
if(@carat > 1 and @cut eq "Premium" and @price < 3000, @0, null)
1.2	Premium	2880
```

### filter 保留原行

将同样的筛选条件直接写作表达式，表头和结果都保留输入的三列。[浏览器示例](https://wang-q.github.io/helixexpr/#diamonds)用关联列表表示每一行，演示相同条件。

```console
$ hxe -HfE '@carat > 1 and @cut eq q(Premium) and @price < 3000' docs/data/diamonds.tsv
carat	cut	price
1.2	Premium	2880
```

不同模式怎样处理空数组、空文本和空值，见[输出规则](cli/output.md#空结果和替换目标)。要把脚本保存为文件，
先[检查脚本](cli/input.md#位置脚本与静态检查)，再指定[输入文件和表头](cli/input.md#表头和分隔符)。

## 什么时候用哪个工具

hxe 和 tva 是两个平级的命令行工具。tva 让用户从已有算法中选择操作，用参数指定列和处理规则。hxe 让用户用 HelixExpr 表达式或脚本定义计算过程。两者各自安装、独立运行，可以通过标准输入和标准输出交换 TSV 数据。

以一张包含样本名、数量和单价的表为例。只选样本名和单价时，用 tva 的选列命令即可。需要逐行计算金额时，hxe 可以用 `[@1, @2 * @3]` 一次给出样本名和金额。如果还要按金额排序，可以把计算结果通过管道交给 tva。

| 任务 | tva | hxe |
| --- | --- | --- |
| 选列、过滤、文本替换 | 为常用规则提供原生命令 | 让用户组合列引用、条件和函数 |
| 计算列 | 提供有固定语义的专用操作 | 追加计算结果或替换已有列 |
| 累计与统计 | 使用专门的统计算法 | 用跨行绑定定义递推规则 |
| 全表排序、去重、连接 | 负责算法、内存使用和性能优化 | 首版通过管道交给其他工具 |

功能可以重叠。比如 tva 的原生 filter 适合已有参数能描述的筛选条件，hxe 的 filter 模式可以用多列计算的结果决定是否保留原行。两者共享表格读取能力，各自定义条件语义。迁移脚本时还需核对空值、数值转换和真假规则。

迁移 `tva expr`、`extend` 或 `mutate` 时，按[命令迁移表](MIGRATION.md#tva-的迁移范围)选择模式。各工具的职责见[项目分工](DESIGN.md#项目分工)。

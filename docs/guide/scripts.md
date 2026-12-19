# 从网页试算到处理文件

[六步入门](README.md) · [处理缺失值](#给缺失的位置留空) · [运行脚本](#保存脚本并处理-tsv) · [重现终端命令](#在网页上重现终端命令) · [逐行输入](#模拟逐行输入) · [脚本排错](troubleshooting.md)

沿用[上一步的三个位置](README.md#每次只读一个位置)，加一行缺失值 `NA`。先在网页中试算，随后把同一段代码交给 hxe，分别输出达标的距离和带距离的原表。
如果手头已有一条 hxe 命令，也可以直接[在网页里重现它](#在网页上重现终端命令)。

## 给缺失的位置留空

打开[原来的程序](https://wang-q.github.io/helixexpr/#distance-rows)，在首行最后两个数之间插入 `NA`，点击 Run。
网页报 `Type`。点击行列号会选中减号。第三条记录的 `@value` 是文本 `"NA"`，没法直接做减法。

这次约定只接受整数位置。先用 `is_int` 检查类型，再判断位置是否至少比起点大 3。最后用 `as @distance` 给结果列取名。[试算](https://wang-q.github.io/helixexpr/#distance-script)

```helixexpr
// rows: 180000000 180000003 NA 180000010
180000000 as @start;
if(is_int(@value) and @value >= @start + 3,
   @value - @start, null) as @distance
```

结果是 `[null, 3, null, 10]`。第一行离起点太近。第三行在 `is_int` 处就得到假，[`and` 跳过右边的比较](../spec/operators.md#条件选择与短路)，`if` 也跳过了减法。
把 `NA` 换成 `180000004.0` 仍会留空，因为这是浮点数。若也接受有限小数，把 `is_int` 换成 [`is_finite`](../spec/values.md#非有限浮点数)，这次第三项就会是 `4.0`。

## 保存脚本并处理 TSV

先按 [hxe 入门](../cli/README.md#运行第一条命令)构建 hxe。把[完整脚本](#给缺失的位置留空)复制到仓库根目录新建的 `distance.hxe` 中，保存为 UTF-8。
可以保留第一行。在 hxe 和普通 Rust 程序中，`// rows:` 只是一行注释，运行时要另外提供数据。

先检查脚本，然后用两条记录确认正常值和缺失值的处理。`-c` 成功时没有输出。第二条命令应依次输出 `3` 和 `null`。

```sh
hxe -c distance.hxe
hxe -n value -r 180000003 -r NA distance.hxe
```

仓库中的 [positions.tsv](../data/positions.tsv) 给每个位置加了一个编号。第一行为列名 `id` 和 `value`。
在仓库根目录运行下面的命令，`-H` 让 `@value` 绑定到第二列，`-s` 只写出有距离的记录。

```sh
hxe -Hs distance.hxe docs/data/positions.tsv
```

```tsv
distance
3
10
```

要核对哪个编号得到了哪个距离，用 `-a` 把结果追加到原行末尾。两条命令都保留输入文件，结果写到终端。

```sh
hxe -Ha distance.hxe docs/data/positions.tsv
```

```tsv
id	value	distance
A	180000000	null
B	180000003	3
C	NA	null
D	180000010	10
```

还可以调换输入的两列。下面用 `awk` 交换表头和每条记录中的两列，`stdin` 让 hxe 从管道读取数据。

```sh
awk -F '\t' '{print $2 "\t" $1}' docs/data/positions.tsv | hxe -Ha distance.hxe stdin
```

输出的前三列依次是 `value`、`id`、`distance`。距离仍然是 `null`、`3`、`null` 和 `10`。
`@value` 跟着列名走，`@1` 则从读取编号改成读取位置。
遇到列名拼错、行宽改变或某行计算失败的情况，见[从报错找到输入记录](troubleshooting.md#从报错找到输入记录)。

## 在网页上重现终端命令

手册的终端示例用 `$` 表示提示符。看到 `-E` 时，可以把后面单引号里的表达式复制到[网页](https://wang-q.github.io/helixexpr/)。
下面三条命令都不需要输入数据。比较数值、文本和数组在两边的显示方式。

```console
$ hxe -E '42 + 3.14'
45.14
$ hxe -E '"hello" | upper()'
HELLO
$ hxe -E 'map([1,2,3,4,5], x => @x * @x)'
1	4	9	16	25
```

网页的 Result 区显示类型和值。第二个结果为 `Text` 和 `"HELLO"`。在网页上[逐项平方](https://wang-q.github.io/helixexpr/#squares)能看到完整数组，hxe 把最外层的每一项写到单独一列。
需要一列时可以用 [`str`](../spec/values.md#文本表示) 保留括号，或用 [`join`](../functions/sequences.md#join) 自选分隔符。

### 模拟逐行输入

在[网页](https://wang-q.github.io/helixexpr/)里，普通表达式执行一次。在**第一行开头**写 `// rows:`，后面每个值就代表一条单列记录。
先看看每次计算能读到什么。试着把第一项 `001` 改成 `A01`，观察前两列怎样变化。[试算](https://wang-q.github.io/helixexpr/#demo-rows)

```helixexpr
// rows: 001 10
[@0,@1,@value,@__index,@__file]
```

第一行返回 `["001", 1, 1, 1, "demo"]`。`@0` 保留原文，`@1` 和 `@value` 都读取[由字段推断出的值](../spec/rows.md#字段什么时候变成值)。
`@__index` 从 1 开始，`@__file` 固定为 `"demo"`。网页把结果收进一个数组，包含返回 `null` 的行。
[跨行变量](../spec/rows.md#跨行变量)在同一次运行中保留，重新运行时从头开始。

首行按空白拆分，连续空白不会产生空字段。最多提供 1000 条记录。需要多个字段、空字段或自定义表头时，用 [hxe 的 `-r` 和 `-n`](../cli/input.md#选择数据源)。

要重现下面的命令，把三个 `-r` 提供的值写进第一行，再把 `-sE` 后面的表达式放在下一行。
可以直接[试算这一版](https://wang-q.github.io/helixexpr/#distance-rows)。网页显示 `[null, 3, 10]`，hxe 的 `-s` 会跳过第一行的空值。

```console
$ hxe -n value -r 180000000 -r 180000003 -r 180000010 -sE '@value - 180000000 as @distance; if(@distance >= 3, @distance, null)'
3
10
```

### 网页的运行限制

网页在本机运行 WebAssembly，不能直接打开本机表格。[时钟、进程和输出](../functions/environment.md)列出了各环境可用的功能。
网页编辑器最多接受 16384 个 UTF-16 代码单元，超过 3 秒会中止计算。运行较大的文件可用 [hxe](../cli/input.md#选择数据源)。

# 从表达式到 TSV 文件

[入门与实例](README.md) · [浏览器试算](#在浏览器里算距离) · [处理缺失值](#给缺失的位置留空) · [运行脚本](#保存脚本并处理-tsv) · [排查错误](troubleshooting.md)

区间起点是 180000000。哪些位置比起点至少大 3？先把达标的距离拼成标签 `"3, 10"`，再从一张含有缺失值的表里找出对应的编号。

## 在浏览器里算距离

点“试算”就能运行每一步，无须安装。

### 第一条表达式

用位置减去起点。[试算](https://wang-q.github.io/helixexpr/#offset)

```helixexpr
180000003 - 180000000
```

在 Result 区能看到类型 `Int` 和结果 `3`。试着在表达式后加上 `;` 再运行，Result 区会显示 `No result`。
加上分号就把表达式变成了一条[语句](../spec/syntax.md#多步计算和注释)。减法仍会执行，算出的值会被丢弃。

修改代码后点击 Run 或按 Ctrl+Enter、Command+Enter。Reset 恢复原例。网址只记录选了哪个例子，想保留改动时请另存源码。

### 给起点取名

算两个位置时，可以让它们共用一个起点。`as @start` 把刚算出的值取名为 `start`，后面写 `@start` 就能读到它。[试算](https://wang-q.github.io/helixexpr/#named-start)

```helixexpr
180000000 as @start;
[180000003 - @start, 180000010 - @start]
```

第一行是一条语句。分号丢弃计算出的值，绑定的名字 `@start` 仍能使用。第二行是结果表达式，程序返回数组 `[3, 10]`。
把第一行的起点改成 `179999999`，再运行一次，两个距离就都增加了 1。

### 对每个位置做同一件事

现在把起点也放进位置列表。位置再多，也只写一次减法。[试算](https://wang-q.github.io/helixexpr/#map-positions)

```helixexpr
180000000 as @start;
[180000000, 180000003, 180000010] as @positions;
map(@positions, p => @p - @start)
```

`map` 把数组里的位置依次交给 `p => @p - @start`。这是一段匿名函数，箭头左侧用 `p` 声明参数，右侧用 `@p` 读当前的位置。
第一次 `@p` 等于起点，距离是 0。三次计算共用同一个 `@start`，结果按输入顺序排成 `[0, 3, 10]`。

### 只留下达标的距离

把上一步的数组交给 `filter`。竖线 `|` 把左边的结果传到右边调用的第一个参数位置。
所以 `@positions | map(p => @p - @start)` 和刚才最后一行的意思相同。[试算](https://wang-q.github.io/helixexpr/#keep-distances)

```helixexpr
180000000 as @start;
[180000000, 180000003, 180000010] as @positions;
@positions
  | map(p => @p - @start)
  | filter(d => @d >= 3)
```

这里 `@d` 已经是距离。`filter` 保留条件为真的项，得到 `[3, 10]`。把 `>=` 改成 `>`，等于 3 的项也会被去掉，剩下 `[10]`。

### 组合成一段文本

要在标签上显示这些距离，可以在末尾再接一步 `join`，指定用什么文本隔开相邻的值。[试算](https://wang-q.github.io/helixexpr/#label-distances)

```helixexpr
180000000 as @start;
[180000000, 180000003, 180000010] as @positions;
@positions
  | map(p => @p - @start)
  | filter(d => @d >= 3)
  | join(", ")
```

结果是文本 `"3, 10"`。试着把门槛从 3 提到 11。没有一项满足条件，`filter` 产生空数组 `[]`，`join` 把它变成空文本 `""`。
想看中间结果时，删去最后一行再运行即可。

### 每次只读一个位置

现在把三个位置拆成三行。在网页的第一行写 `// rows:` 来[模拟逐行输入](troubleshooting.md#模拟逐行输入)，后面每个数代表一条记录。网页会运行三次，每次用 `@value` 读取当前行的数。[试算](https://wang-q.github.io/helixexpr/#distance-rows)

```helixexpr
// rows: 180000000 180000003 180000010
@value - 180000000 as @distance;
if(@distance >= 3, @distance, null)
```

`if` 在距离达标时返回距离，否则返回空值 `null`。网页收集了三次求值的结果 `[null, 3, 10]`。和前面的 `filter` 相比，这次第一条记录仍占一个位置。
把第一行末尾的 `180000010` 换成 `180000002`，再算一次。只剩中间一行达标，结果应为 `[null, 3, null]`。

## 从网页试算到处理文件

[位置表](../data/positions.tsv)有四条记录，编号从 A 到 D。A、B 和 D 对应刚才的三个位置，C 的位置缺失，记作 `NA`。先在网页中试算，再把同一段程序保存为脚本。

### 给缺失的位置留空

重新打开[三行输入的例子](https://wang-q.github.io/helixexpr/#distance-rows)，在首行最后两个数之间插入 `NA`，点击 Run。
网页报 `Type`。点行列号会选中减号。第三条记录的 `@value` 是文本 `"NA"`，没法直接做减法。

这次约定只接受整数位置。先用 `is_int` 检查类型，再判断位置是否至少比起点大 3。最后用 `as @distance` 给结果列取名。[试算](https://wang-q.github.io/helixexpr/#distance-script)

```helixexpr
// rows: 180000000 180000003 NA 180000010
180000000 as @start;
if(is_int(@value) and @value >= @start + 3,
   @value - @start, null) as @distance
```

结果是 `[null, 3, null, 10]`。第一行离起点太近。第三行在 `is_int` 处就得到假，[`and` 跳过右边的比较](../spec/operators.md#条件选择与短路)，`if` 也跳过了减法。
把 `NA` 换成 `180000004.0` 再试。第三项仍是 `null`，因为输入是浮点数。若也接受有限小数，把 `is_int` 换成 [`is_finite`](../spec/values.md#非有限浮点数)，这次第三项就会是 `4.0`。

### 保存脚本并处理 TSV

按 [hxe 入门](../cli/README.md#运行第一条命令)构建 hxe，在仓库根目录新建 `distance.hxe`。把[上面使用 `is_int` 的完整脚本](#给缺失的位置留空)复制进去，保存为 UTF-8。
可以保留第一行。在 hxe 和普通 Rust 程序中，`// rows:` 只是一行注释，运行时要另外提供数据。

先用 `-c` 检查脚本，成功时没有输出。再用 `-n value` 给输入列命名，用两个 `-r` 各传一条记录。第二条命令应依次输出 `3` 和一条空白记录。

```sh
hxe -c distance.hxe
hxe -n value -r 180000003 -r NA distance.hxe
```

接下来读文件。`-H` 把第一行的 `id` 和 `value` 当作列名。用 `-E '@value'` 单独取出位置这一列，核对四个值和网页里 `// rows:` 后面的输入是否一致。复制命令时省略提示符 `$`。

```console
$ hxe -H -E '@value' docs/data/positions.tsv
value
180000000
180000003
NA
180000010
```

把 `-E '@value'` 换成脚本名，再加 `-s` 跳过返回 `null` 的记录。结果里只剩下两个距离，列名来自脚本末尾的 `as @distance`。

```sh
hxe -Hs distance.hxe docs/data/positions.tsv
```

```tsv
distance
3
10
```

要核对每个编号的距离，把 `-s` 换成 `-a`。这次每行末尾都会多一列，空值写成空字段。两条命令都保留输入文件，结果写到终端。

```sh
hxe -Ha distance.hxe docs/data/positions.tsv
```

| id | value | distance |
| --- | --- | --- |
| A | 180000000 | |
| B | 180000003 | 3 |
| C | NA | |
| D | 180000010 | 10 |

最后一列和网页的 `[null, 3, null, 10]` 逐行吻合。A 离起点太近，C 缺少位置，只有 B 和 D 达标。

### 交换两列再试

如果位置换到第一列，脚本还要改吗？用 `awk` 交换表头和每条记录中的两列，`stdin` 让 hxe 从管道读取数据。

```sh
awk -F '\t' '{print $2 "\t" $1}' docs/data/positions.tsv | hxe -Ha distance.hxe stdin
```

输出的三列依次是 `value`、`id`、`distance`。最后一列依次是空字段、`3`、空字段和 `10`。
`@value` 跟着列名走，`@1` 则从读取编号改成读取位置。
遇到列名拼错、行宽改变或某行计算失败的情况，见[从报错找到输入记录](troubleshooting.md#从报错找到输入记录)。

## 接下来做什么

- 想换成自己的表，先[检查列名和值](troubleshooting.md#检查通过后仍然报错)，再试试[处理缺列、空字段和 NA](fields.md#区分缺列空字段和缺失标记)。
- 想知道数组和逐行输入怎样影响累计值，用[同一批价格试算两种写法](totals.md#一次处理一个数组)。
- 想改写这段代码，查[管道的传参位置](../spec/functions.md#管道)、[函数怎样记住起点](../spec/functions.md#闭包)或[名字的作用域](../spec/evaluation.md#引入绑定)。
- 想把起点交给应用来指定，试试[在 Rust 中传入位置和起点](../host/README.md#一次绑定多次求值)。

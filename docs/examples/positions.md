# 计算位置差并保留编号

[实例目录](README.md) · [处理缺失值](#给缺失的位置留空) · [运行脚本](#保存脚本并处理-tsv) · [交换两列](#交换两列再试)

[位置表](../data/positions.tsv)记录了 A 到 D 四个编号的位置，其中 C 的位置缺失，记为 `NA`。哪些编号的位置比起点 180000000 至少大 3？

## 从网页试算到处理文件

[按数组筛选](../spec/README.md#读懂一条管道)能得到达标的距离，却看不出它们对应哪一行。这里要给原表追加一列，保留全部编号。距离过小或位置缺失时，结果留空。

### 给缺失的位置留空

在[逐行试算](https://wang-q.github.io/helixexpr/#distance-rows)的首行最后两个数之间插入 `NA`，点击 Run。网页报 `Type`，点行列号会选中减号。第三条记录的 `@value` 是文本 `"NA"`，没法直接做减法。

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
遇到列名拼错、行宽改变或某行计算失败的情况，见[从报错找到输入记录](../spec/troubleshooting.md#从报错找到输入记录)。

## 接下来做什么

换成自己的表时，先[检查列名和值](../spec/troubleshooting.md#检查通过后仍然报错)，再决定怎样[处理缺列、空字段和 NA](fields.md#区分缺列空字段和缺失标记)。
若要把每一行与前一行比较，可以[在会话里保留上一个值](totals.md#计算相邻两行的差)。若由应用指定起点，见[在 Rust 中传入位置和起点](../host/README.md#一次绑定多次求值)。

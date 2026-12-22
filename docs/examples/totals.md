# 筛选、累计和相邻行差值

[入门与实例](README.md) · [筛选数组](#一次处理一个数组) · [逐行输入](#每次处理一条记录) · [条件累计](#只累计达标行) · [相邻行差值](#计算相邻两行的差) · [分组汇总](grouping.md)

三笔价格是 2880、2000 和 3600。只累计不低于 2500 的价格，正确总额是 6480。
下面的写法都可以单独运行。先决定每次交给表达式的数据有多少。

| 已有的输入 | 需要的结果 | 选用的写法 |
| --- | --- | --- |
| 一组价格 | 两笔达标价，或它们的总额 | [先筛选再求和](#一次处理一个数组) |
| 一组带列名的记录 | 达标记录中的价格 | [用字段作条件](#按记录的字段筛选) |
| 一组数值 | 逐项相加的每一步结果 | [对每段前缀求和](#查看每一步的结果) |
| 每次一行 | 每笔达标后的累计金额 | [把条件放进加法里](#只累计达标行) |
| 带表头的 TSV 文件 | 一列有名字的累计值 | [对文件求值](#在表格中累计) |
| 每次一行 | 与上一条记录相比的变化 | [保留前一个值](#计算相邻两行的差) |

## 一次处理一个数组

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

整段程序只求值一次。最后的方括号把三个结果装进同一个数组。网页显示数组的层次，hxe 默认把最外层的三项[写成三列](../cli/output.md#输出文本和各模式)。
想验证筛选后没有元素时的行为，把两处门槛都改为 4000。三个结果依次为 `[null,null,null]`、`[]` 和 `0`。

### 按记录的字段筛选

每条记录用一个[关联列表](../spec/values.md#关联列表)表示，多条记录放进同一个数组。先筛行，再提取每行的价格。门槛设为 2500 时得到 `[2880, 3600]`，改为 4000 会得到空数组。[试算](https://wang-q.github.io/helixexpr/#price-filter)

```helixexpr
[
  [["price",2880]],
  [["price",2000]],
  [["price",3600]]
] as @rows;
@rows | filter(r => @r:price >= 2500) | map(r => @r:price)
```

`filter` 保留整条记录，最后一个 `map` 才读出每条记录的 `price`。想保留其他字段时，去掉最后一个管道调用即可。

## 每次处理一条记录

把价格改成一行一个，交给 [hxe](../cli/README.md#运行第一条命令)。`-n` 给列取名，三个 `-r` 各给一行。这里 `@price` 每次只读当前行的一个值。

```console
$ hxe -n price -r 2880 -r 2000 -r 3600 -E 'if(@price >= 2500,@price,null)'
2880

3600
```

这次 hxe 收到了三个返回值，第二个是 `null`，写成一条空白记录。`@price` 来自输入列，上一节同名的变量来自 `as`。
在两种情况下，写 `@price` 都只会读到[当前可见的值](../spec/evaluation.md#名字空间)。

`sum([@price])` 只能对一个元素求和。要把多行合起来算，可以让宿主一次传入整个数组，也可以在[会话](../spec/rows.md#会话)中保存累计值。

## 只累计达标行

要得到与数组筛选相同的总额 6480，把条件写进累加式。只隐藏未达标的行，结果会多出 2000。

对照下面两条命令。第一条累计每一行，用 `if` 和 [`-s`](../cli/README.md#skip-null-跳过空结果) 决定是否输出。第二条在未达标时加 0。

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

| 输入价格 | 本行计算前后的累计值 | 脚本返回值与 `-s` 输出 |
| --- | --- | --- |
| 2880 | `null` → 2880，从 0 起算 | 返回并写出 2880 |
| 2000 | 2880 → 4880 | 返回 `null`，跳过输出 |
| 3600 | 4880 → 8480 | 返回并写出 8480 |

第二行成功返回了 `null`，会话也保存了 4880。等到宿主决定跳过输出时，第三行的初值已经确定。第二种写法在这一行加 0，因此最后少了 2000。

如果求值失败，hxe 随即停止。Rust 应用可以[从上一份成功的状态继续](../host/rows.md#连续求值环境)。
已经由 `print` 写出的内容会保留，它走的是[单独的输出通道](../cli/output.md#标准环境与输出通道)。

### 在表格中累计

在仓库根目录处理[钻石表](../data/diamonds-example.tsv)时，可以给条件取名，把它同时用于累计和输出。最外层的 `as @total` 决定输出的列名。

```console
$ hxe -HsE '@price >= 2500 as @keep; default(@__total,0)+if(@keep,@price,0) as @__total; if(@keep,@__total,null) as @total' docs/data/diamonds-example.tsv
total
2880
6480
```

如果条件换成切工名，可以[在原文件中累计一种切工的总价](grouping.md#在文件中逐行累计)，也可以把几条记录先放进数组，[一次返回各组的总价](grouping.md#按键分组求和)。

## 查看每一步的结果

手里已经有整数数组时，用 [`scan`](../functions/higher-order.md#scan) 从 0 开始，每次加一项，依次得到 10、30、60。初值 0 不出现在结果中。[试算](https://wang-q.github.io/helixexpr/#total)

```helixexpr
scan([10,20,30], 0, (a,x) => @a + @x)
```

对照 [`reduce`](../functions/higher-order.md#reduce)，它只返回最后一个累计值。
读文件时，让 hxe 逐行[保存一个总数](../spec/rows.md#跨行变量)，就不需要把整个文件装进数组。

如果各段都要跳过 `null` 或使用 [sum 的浮点补偿](../functions/numbers.md#sum-和-mean)，仍可逐段取出前缀求和，代价是前面的项会被反复处理。

```console
$ hxe -E '[10,null,30] as @xs; map(range(1,len(@xs)+1),n=>sum(slice(@xs,0,@n))) | str()'
[10,10,40]
```

## 计算相邻两行的差

要算相邻两行的差，先算差值，再更新 `@__prev`，最后返回本行的 `@diff`。

```console
$ hxe -r 10 -r 0 -r 5 -E 'if(is_null(@__prev),null,@1-@__prev) as @diff; @1 as @__prev; @diff'

-10
5
```

第一行没有前一项，返回 `null`，写成一条空白记录。第二行的 0 是有效数据，所以第三行仍能算出 `5 - 0`。
用 `if(@__prev,...)` 会把 0 也当作假。删去 `as @__prev`，单独读取 `@__prev` 则会报 `UnknownName`。

把更新 `@__prev` 的一步移到减法之前，读到的就会是本行自己的值。若要始终与第一条记录比较，可以[只在第一行保存基准](../spec/rows.md#跨行保存闭包)。
一条 hxe 命令处理多个文件时，[上一行可能来自前一个文件](../cli/input.md#顺序执行与多文件)。要让每份表的第一行都返回 `null`，按文件[分别运行](files.md#每份表从零开始)。

# 六步学会写 HelixExpr 表达式

[文档目录](../README.md) · [保存脚本并处理文件](scripts.md) · [排查错误](troubleshooting.md)

一段区间从 180000000 开始。给定三个位置，先算它们离起点有多远，再筛出距离至少为 3 的项，最后做成标签 `"3, 10"`。
前五步把所有位置放在一起算，第六步改成每次读一个位置。

点每一步的“试算”就能在浏览器中运行，无须安装。修改代码后点击 Run 或按 Ctrl+Enter、Command+Enter。Reset 恢复原例。
网址只记录选了哪个例子，想保留改动时请另存源码。

## 第一条表达式

先算一个位置。用位置减去起点。[试算](https://wang-q.github.io/helixexpr/#offset)

```helixexpr
180000003 - 180000000
```

在 Result 区能看到类型 `Int` 和结果 `3`。最后一个表达式的值就是整个程序的结果，不需要写 `return` 或 `print`。

## 给起点取名

算两个位置时，可以让它们共用一个起点。`as @start` 把刚算出的值取名为 `start`，后面写 `@start` 就能读到它。[试算](https://wang-q.github.io/helixexpr/#named-start)

```helixexpr
180000000 as @start;
[180000003 - @start, 180000010 - @start]
```

方括号把两个结果放进一个数组，得到 `[3, 10]`。分号隔开前后两步，最后不加分号。
把第一行的起点改成 `179999999`，再运行一次，两个距离就都增加了 1。

## 对每个位置做同一件事

现在把起点也放进位置列表。位置再多，也只写一次减法。[试算](https://wang-q.github.io/helixexpr/#map-positions)

```helixexpr
180000000 as @start;
[180000000, 180000003, 180000010] as @positions;
map(@positions, p => @p - @start)
```

`map` 把数组里的位置依次交给 `p => @p - @start`。这是一段匿名函数，箭头左侧用 `p` 声明参数，右侧用 `@p` 读当前的位置。
第一次 `@p` 等于起点，距离是 0。三次计算共用同一个 `@start`，结果按输入顺序排成 `[0, 3, 10]`。

## 只留下达标的距离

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

## 组合成一段文本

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

## 每次只读一个位置

如果文件里每行只有一个位置，可以让读取文件的程序逐行调用表达式。在网页中用首行的 `// rows:` [模拟三行输入](scripts.md#模拟逐行输入)。
每次运行到 `@value` 时，它只代表当前行的数。[试算](https://wang-q.github.io/helixexpr/#distance-rows)

```helixexpr
// rows: 180000000 180000003 180000010
@value - 180000000 as @distance;
if(@distance >= 3, @distance, null)
```

网页收集了三次求值的结果 `[null, 3, 10]`。第一行不满足条件，`if` 返回空值 `null`，它仍占一个位置。
把第一行末尾的 `180000010` 换成 `180000002`，再算一次。只剩中间一行达标，结果应为 `[null, 3, null]`。

## 接下来做什么

如果有个位置记成了 `NA`，减法会在哪里停下？继续[从网页试算到处理文件](scripts.md)，让程序跳过缺失位置，再把同一段代码保存成 hxe 脚本。遇到报错可以[按错误名查找](troubleshooting.md#按错误名查找)。

- 想知道数组和逐行输入怎样影响累计值，用[同一批价格试算两种写法](../examples/totals.md#一次处理一个数组)。
- 想改写这段代码，查[管道的传参位置](../spec/functions.md#管道)、[函数怎样记住起点](../spec/functions.md#闭包)或[名字的作用域](../spec/evaluation.md#引入绑定)。
- 想把起点交给应用来指定，试试[在 Rust 中传入位置和起点](../host/README.md#一次绑定多次求值)。

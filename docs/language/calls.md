# 函数调用与多步表达式

[语言入门](README.md) · [函数索引](../functions/README.md) · [匿名函数与闭包](lambda.md) · [排查脚本错误](../TROUBLESHOOTING.md#输出与错误)

## 表达式元素与求值

把一个值依次交给几个函数时，可以嵌套调用、使用方法或写成管道。中途需要多次使用同一个值时，用 `as` 取名，再用分号隔开各步。

`@price * @qty as @total; if(@total > 100, @total * 0.9, @total)` 先计算两列的乘积，再按金额决定是否打折。名字、字面量、函数调用和匿名函数都能作为更大表达式的一部分。

[运算符优先级](operators.md#运算符优先级)决定分组。分号分隔的各项、普通函数的实参和数组元素按书写顺序求值。左边已完成的绑定可在后面使用。只计算选中分支的规则见[逻辑运算](operators.md#逻辑运算)。完整定义见[文法](../spec/02-grammar.md)和[求值](../spec/05-evaluation.md)。

解析器限制递归深度和表达式树的深度，超过 96 层报 `Limit`。连续的加法从左结合，用 `+` 连接 97 个 `1` 有 96 层，连接 98 个就超限。
生成求和表达式时可把数值放入一维数组交给 `sum`，例如 `sum(map(range(98),x=>1))` 得 98。数组里有多少项与嵌套层数分开计算。若中途可能溢出或涉及浮点舍入，先看[求和规则](../functions/numbers.md#sum-和-mean)。

## 函数调用

下列三种写法都从 `"  hello world  "` 中取出 `hello`。前缀调用把输入写在括号内，方法调用将接收者放在点号前，管道把上一步的结果交给下一个函数。

```console
$ hxe -E 'substr(trim("  hello world  "),0,5)'
hello
$ hxe -E '"  hello world  ".trim().substr(0,5)'
hello
$ hxe -E '"  hello world  " | trim() | substr(0,5)'
hello
```

把同一个数组交给 `sum`，三种写法都得到整数 6。[试算](https://wang-q.github.io/helixexpr/#calls)

```helixexpr
[1,2,3] as @a;
[sum(@a), @a | sum(), @a.sum()]
```

方法调用先计算接收者，`@x.f(a)` 等价于 `f(@x,a)`。Lambda 的函数体在调用时执行。
方法和管道确定参数位置后再检查参数数量。缺少或多出参数报 `Arity`。
直接写出或能静态确定的 Lambda 也检查形参数量，即使输入为空或调用位于未选分支。
从数组或调用结果中取得的回调按[高阶函数](../functions/higher-order.md#实参和回调何时执行)的输入类型决定何时检查。

## 管道调用

[入门教程](README.md#只留下达标的距离)把位置转换成距离，再交给 `filter`。管道默认把左侧值放在右侧调用的第一个参数位置。
例如 `[1,2] | join(",")` 得 `"1,2"`，`1 | pow(2,3)` 因传入三个参数报 `Arity`。
写了属于本层管道的 `_` 就取消自动插入，`2 | pow(3,_)` 得 9.0。
占位符可以重复和嵌套，`2 | max(_+1,_*3)` 得 6，`"abc" | first([_.upper()])` 得 `"ABC"`。
`_` 属于最近一层管道的右侧。比如 `10 | max(2 | pow(_,_))` 中两个 `_` 都取 2，
外层仍将 10 传给 `max`，结果为 10。

[管道](../spec/05-evaluation.md#管道)先计算左侧一次，再计算右侧。即使 `_` 位于未选分支，左侧也已经执行。
调用变量中的函数时也遵守此顺序。`1 as @f; int("bad") | @f()` 先在 `int` 报错，来不及检查整数 1 是否能调用。
`if(true,1,int("bad"))` 得 1，`int("bad") | if(true,1,_)` 在进入 `if` 前报 `Type`。
哪些步骤会在短路前完成，见[求值过程](evaluation.md#为什么没选中的分支也会报错)。

## 表达式组合

第一条命令清理邮件地址，再判断结尾。第二条先拆分文本，逐项转成数字并乘以二，最后把结果连接为一段文本。

```console
$ hxe -n email -r Test@Example.COM -E '@email | trim() | lower() | regex_match(".*@.*[.]com$")'
true
$ hxe -E '"1|2|3|4|5" | split("|") | map(x => int(@x) * 2) | join("-")'
2-4-6-8-10
```

要保留中间的数组，可以在 `map(...)` 后加 `as @doubled`，接下来用 `; sum(@doubled)` 计算总和。只取最终文本时直接接 `| join("-")`。

下面的管道依次得到 `[3,4]`、`[6,8]` 和文本 `"6, 8"`。删去最后一行就能看到拼接前的数组。[试算](https://wang-q.github.io/helixexpr/#pipeline)

```helixexpr
[1,2,3,4]
  | filter(x => @x > 2)
  | map(x => @x * 2)
  | join(", ")
```

## 多步计算和注释

换行是空白，行末 `//` 后的内容是注释。每个分号后都需要一项表达式，最后一项末尾不加分号。Shell 自己的 `#` 注释写在引号外。

把下面四行保存为 `invoice.hxe`，执行 `hxe -n price,qty,tax -r 10,5,0.1 invoice.hxe`，得到 `55.00`。

```text
@price * @qty as @subtotal;
// Round only for display.
@subtotal * (1 + @tax) as @total;
fmt("%(@total:.2)")
```

要在脚本里观察中间值、分清列名错误和求值错误，见[输出与错误](../TROUBLESHOOTING.md#输出与错误)。

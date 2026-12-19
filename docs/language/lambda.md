# 传递函数，用闭包保存值

[语言入门](README.md) · [传入函数](#lambda-参数) · [闭包捕获](#闭包捕获) · [跨行保存闭包](#跨行保存闭包) · [递归](#用匿名函数递归) · [高阶函数](../functions/higher-order.md)

想让一组数都加上同一个偏移量，可以把每次变化的数写成参数，让函数记住固定的偏移量。
先从一个只用参数的例子开始。

## Lambda 参数

`x => @x * @x` 是求平方的匿名函数，也叫 Lambda。箭头左边用 `x` 声明参数，右边用 `@x` 读它。
给整个函数加上括号，再用 `as @square` 取名。内层调用把 3 变成 9，外层把 9 变成 81。[试算](https://wang-q.github.io/helixexpr/#lambda)

```helixexpr
(x => @x * @x) as @square;
// Apply twice
@square(@square(3))
```

要对数组里的每个数求平方，把 `@square` 传给 `map`。`map` 会依次用 2、3、4 调用它。

```console
$ hxe -E '(x=>@x*@x) as @square; map([2,3,4],@square)'
4	9	16
```

如果写成 `map([2,3,4],@square(3))`，会先算出 9。`map` 收到整数，无法调用它，于是报 `Type`。

下面先用两种方式调用翻倍函数，再分别给 `reduce` 和 `sort_by` 写回调。
`reduce` 每次传入累计值和当前项，`sort_by` 每次只传入一个待排序的词。

```console
$ hxe -E '(x => @x * 2) as @double; [@double(3),3 | @double()]'
6	6
$ hxe -E 'reduce([1,2,3],0,(acc,x) => @acc + @x)'
6
$ hxe -E 'sort_by(["cherry","apple","pear"],s => len(@s))'
pear	apple	cherry
```

遇到 `Arity`，对照[高阶函数](../functions/higher-order.md#高阶函数)核对回调要接收几个参数。
调用变量里的函数要保留 `@`，`double(3)` 会去查[宿主和内置函数](../spec/evaluation.md#核心和注册表)。

## 闭包捕获

给每项加 5。这里 `@x` 来自本次调用，`@offset` 来自定义函数的地方。函数连同它记住的外部值，称为闭包。
三次调用共用偏移量 5，得到 `[6,7,8]`。[试算](https://wang-q.github.io/helixexpr/#capture)

```helixexpr
5 as @offset;
map([1,2,3], x => @x + @offset)
```

在[同名遮蔽的例子](variables.md#名字和作用域)里，重新绑定 `@x` 后，早先定义的函数仍用 10。
如果希望每次都按调用时的 `@x` 来算，把基准值也写成参数。

```console
$ hxe -E '10 as @x; ((n,base)=>@n+@base) as @f; 20 as @x; @f(1,@x)'
21
```

需要几种固定的偏移量时，让一个函数生成多个闭包。`@make(10)` 返回加 10 的函数，`@make(20)` 返回加 20 的函数。
把 1 分别交给它们，就能得到 `[11,21]`。[试算](https://wang-q.github.io/helixexpr/#return-closure)

```helixexpr
(a => (x => @x + @a)) as @make;
[@make(10), @make(20)] as @fs;
map(@fs, f => @f(1))
```

把最后一行中的 `@fs` 换成 `reverse(@fs)`，两个结果也会对调。每个偏移量跟着自己的函数走。
还可以直接写 `@make(10)(5)`，前一对括号创建函数，后一对括号调用它，得到 15。

## 匿名函数值

函数多了，可以把它们放进数组，或者用[关联列表](associations.md#按固定键读取字段)给常用操作取名。
这里把第一个函数放在键 `"add"` 下，再把最后一个函数交给 `map`。

```text
map([10,20], a => (x => @x + @a)) as @fs;
[["add",first(@fs)]] as @ops;
@ops:add as @f;
[@f(1), map([1,2],last(@fs))]
```

`@f(1)` 用第一个偏移量 10，`map` 用第二个偏移量 20，结果是 `[11,[21,22]]`。
要省去临时名字 `@f`，可以直接写 `@ops:add(1)`。

调试时，`type(@f)` 得到文本 `"lambda"`。下例先由 `print` 显示函数，再用返回的函数计算 `4 + 1`。

```console
$ hxe -E 'print(x=>@x+1)(4)'
<lambda>
5
```

如果记录中含有函数，直接比较整条记录会报 `Type`。需要排序时，用 `sort_by(@rows,r=>@r:score)` 提取能比较的字段。
函数值的[调用检查](../spec/functions.md#调用约定)、[显示](../spec/values.md#文本表示)和[集合比较](../spec/values.md#集合比较)分别见规范。

## 跨行保存闭包

三条读数是 100、120、85。要看每条读数相对**第一条**的变化，可以在第一行创建函数，把它保存在 `@__f` 中。
用 `// rows:` [模拟逐行输入](../examples/playground.md#模拟逐行输入)。[试算](https://wang-q.github.io/helixexpr/#row-baseline)

```helixexpr
// rows: 100 120 85
if(@__index == 1, x => @x - @1, @__f) as @__f;
@__f(@1)
```

这里的两个 `@1` 在不同时间取值。函数体里的 `@1` 在创建闭包时记住了 100，最后一行 `@__f(@1)` 传入的是当前读数。
在 hxe 中用三个 `-r` 提供相同的输入。

```console
$ hxe -r 100 -r 120 -r 85 -E 'if(@__index == 1, x => @x - @1, @__f) as @__f; @__f(@1)'
0
20
-15
```

如果只需要保存一个数，也可以直接记住第一条读数。

```console
$ hxe -r 100 -r 120 -r 85 -E 'if(@__index == 1, @1, @__base) as @__base; @1 - @__base'
0
20
-15
```

要比较**相邻两条**读数，改成[每行都更新前值](variables.md#跨行变量)。同样三条输入会得到 `null`、20、−35，最后一项算的是 `85 - 120`。
hxe [换文件时继续计数](../cli/input.md#顺序执行与多文件)，所以上例的基准会沿用到下一份文件。
会话也要保存闭包[捕获的内容](../spec/evaluation.md#闭包)。只用一列时，直接引用该列就能避免保存整行 `@0`。

## 用匿名函数递归

计算 5 的阶乘，可以先求 4 的阶乘再乘以 5。依次往下推，到 0 时返回 1。
`as @fact` 在函数创建后才引入新名字。要让函数调用自己，可以把函数本身也作为参数传进去。

```console
$ hxe -E '((self,n) => if(@n == 0, 1, @n * @self(@self, @n - 1))) as @fact; @fact(@fact, 5)'
120
```

`@fact(@fact, 5)` 中，第一个 `@fact` 是要调用的函数，第二个传给形参 `self`。
每次调用都把同一个函数传下去，把 `n` 减一。到 0 时，内置 `if` 跳过递归调用。

去掉乘法就能单独观察递归。先从 5 倒数到 0，再把起始值换成 100。后一次会触及[运行时深度限制](../spec/diagnostics.md#深度)。[试算](https://wang-q.github.io/helixexpr/#countdown)

```helixexpr
((self,n) => if(@n == 0, 0, @self(@self, @n - 1))) as @down;
@down(@down, 5)
```

如果起点是负整数，每次减一就会离 0 更远。`Limit` 既可能出现在能结束的计算中，也可能出现在一直递归的计算中。
有关语言的图灵完备性和实际求值器的限制，见[计算能力与终止性](../design/README.md#计算能力与终止性)。

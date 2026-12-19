# 匿名函数与闭包

[语言入门](README.md) · [函数调用](calls.md) · [匿名函数速查](../examples/quick.md#调用匿名函数) · [高阶函数](../functions/higher-order.md) · [跨行保存闭包](#跨行保存闭包)

## Lambda 参数

`x => @x * 2` 接受一个参数，`(a,x) => @a + @x` 接受两个参数。箭头右侧的表达式是函数体，绑定整个函数时写 `(x => @x * 2) as @double`。

给平方函数取名 `@square`。内层调用先把 3 变成 9，外层再把 9 变成 81。[试算](https://wang-q.github.io/helixexpr/#lambda)

```helixexpr
(x => @x * @x) as @square;
// Apply twice
@square(@square(3))
```

参数可以有零个或多个。例如 `(()=>42) as @answer; @answer()` 得 42，
`((a,b,c)=>@a+@b*@c) as @f; @f(1,2,3)` 得 7。参数名不能重复。
`@f(3)` 调用变量绑定的匿名函数，`map([1,2],@f)` 传递它。`3 | @f()` 等价于 `@f(3)`。
`f(3)`、`3 | f()` 和方法调用只查宿主及内置函数。找不到名字报 `UnknownName`，调用普通数值报 `Type`。
调用时实参数量须和定义一致。`map` 等逐元素调用要求一个参数，`reduce` 要求两个。
参数只在函数体内生效。与外层变量同名时，函数体优先读取参数，见[名字查找与函数参数](variables.md#名字查找与函数参数)。

```console
$ hxe -E '(x => @x * 2) as @double; [@double(3),3 | @double()]'
6	6
$ hxe -E 'reduce([1,2,3],0,(acc,x) => @acc + @x)'
6
$ hxe -E 'sort_by(["cherry","apple","pear"],s => len(@s))'
pear	apple	cherry
```

## 匿名函数值

匿名函数可以作为实参、返回值、数组元素和关联列表的值。下例的两个闭包分别保存 10 和 20。
函数调用、字段访问和方法调用具有相同的高优先级，从左向右结合。调用目标只求值一次。
例如 `(x=>@x*2)(5)` 得 10，`@make(10)(5)` 先调用 `@make`，再把 5 传给返回的函数。
下例也能写成 `[@ops:add(1),map([1,2],last(@fs))]`。对非函数值调用报 `Type`，字符串不会转换为函数名。

```text
map([10,20], a => (x => @x + @a)) as @fs;
[["add",first(@fs)]] as @ops;
@ops:add as @f;
[@f(1), map([1,2],last(@fs))]
```

结果为 `[11,[21,22]]`。动态取得的函数在调用时检查参数数量，不匹配报 `Arity`。
动态调用共用当前求值预算，嵌套过深报 `Limit`。
函数在真假判断中为真。若 `@f` 绑定了函数，`if(@f,1,0)` 得 1，`not @f` 得 `false`。
`type(@f)` 得字符串 `"lambda"`，直接显示为 `<lambda>`，`str(@f)` 得字符串 `"<lambda>"`。
隐式文本转换、数值转换、相等和大小比较均报 `Type`。数组可以保存函数。
`sort`、`unique` 和 `contains` 遇到含函数的元素时报 `Type`。可用 `sort_by` 提取可比较的键，
例如 `sort_by(@rows,r=>@r:score)`。`min` 和 `max` 跳过单独传入的函数和一维数组内的函数。`sum` 和 `mean` 遇到函数元素报 `Type`，见[数值聚合](../functions/numbers.md#min-和-max)。

类型检查、读取和显示函数值都不会执行函数体。`str` 和 `print` 在集合内也将函数写成 `<lambda>`。

```console
$ hxe -E 'print(x=>@x+1)(4)'
<lambda>
5
```

## 闭包捕获

Lambda 从定义处由内向外查找最近的绑定，包括参数和局部 `as`，最后查找宿主输入。
函数体可以读取外层 Lambda、当前行的列号与列名、行号、文件名以及累计值。
函数体内的同名绑定只在本地生效。宿主切换输入行后，已经保存的闭包仍读定义时的值。

例子里 `@x` 取自数组，`@offset` 取自函数定义处。结果为 `[6,7,8]`。[试算](https://wang-q.github.io/helixexpr/#capture)

```helixexpr
5 as @offset;
map([1,2,3], x => @x + @offset)
```

每次调用外层函数都会产生独立的捕获值。下例按相反顺序调用三个闭包，结果为 `[13,12,11]`。

```text
map([1,2,3],a=>(x=>@a+@x)) as @fs;
map(reverse(@fs),f=>@f(10))
```

也可以让一个函数专门生成闭包。下例分别保存 10 和 20，给两个函数传入同一个参数 1，得到 `[11,21]`。[试算](https://wang-q.github.io/helixexpr/#return-closure)

```helixexpr
(a => (x => @x + @a)) as @make;
[@make(10), @make(20)] as @fs;
map(@fs, f => @f(1))
```

内层函数可以越过未引用该名字的中间函数读取外层参数。若中间函数也声明同名参数，则读取最近一层的值。

例如 `@__sum` 初值为 100 时，下面的表达式返回 101。整行成功后，会话保存的累计值为 120。

```text
(x => @x + @__sum) as @f;
@__sum + 20 as @__sum;
@f(1)
```

闭包只保留函数体可能读取的外部值，包括嵌套调用和条件分支中的引用。引用 `@0` 时需要整行原文，引用 `@price` 时只需要这一列。

## 用匿名函数递归

`as @fact` 在函数创建后才引入新名字，函数体看不到这次绑定的 `@fact`。
要递归计算阶乘，可以把函数本身作为第一个参数传进去。

```console
$ hxe -E '((self,n) => if(@n == 0, 1, @n * @self(@self, @n - 1))) as @fact; @fact(@fact, 5)'
120
```

`@fact(@fact, 5)` 中，第一个 `@fact` 是要调用的函数，第二个传给形参 `self`。`self` 是普通参数名，可以换成别的名字。
每次递归调用都把同一个函数传下去，把 `n` 减一。当 `n` 为 0 时，内置 `if` 返回 1，跳过递归调用。

在不设资源上限的计算模型中，HelixExpr [图灵完备](../design/README.md#计算能力与终止性)，表达式可能一直递归下去。
实际求值时，即使有退出条件，也可能先超过[深度或工作量限制](../spec/diagnostics.md#资源限制)，报 `Limit`。

先从 5 倒数到 0，再把起始值换成 100。第二次计算会触及[递归深度限制](../spec/diagnostics.md#深度)。[试算](https://wang-q.github.io/helixexpr/#countdown)

```helixexpr
((self,n) => if(@n == 0, 0, @self(@self, @n - 1))) as @down;
@down(@down, 5)
```

## 跨行保存闭包

跨行变量可以保存函数，也可以保存含函数的数组。
下面的表达式用第一行的第一列作基准。第一列依次为 100、120、85 时，结果依次为 0、20、−15。

用 `// rows:` [模拟逐行输入](../examples/playground.md#模拟逐行输入)，第一行创建闭包，后两行调用它。[试算](https://wang-q.github.io/helixexpr/#row-baseline)

```helixexpr
// rows: 100 120 85
if(@__index == 1, x => @x - @1, @__f) as @__f;
@__f(@1)
```

列值、行号、文件名和其他跨行变量取定义时的值。换文件或重新绑定列不改变已有闭包。普通求值不保存跨行状态。Rust 宿主如何提供初值、重置会话见[连续求值环境](../host/rows.md#连续求值环境)。

闭包会把捕获的值一起留在会话里。例如这里只读取 `@1`，保存的内容可能比引用整行 `@0` 少得多。
会话在初始化和每行提交前检查[整份状态的大小](../spec/diagnostics.md#工作量和容量)和[嵌套深度](../spec/diagnostics.md#深度)。
超限报 `Limit`，当行的新绑定都不会提交。

在 hxe 中，同一段表达式的输入由三个 `-r` 提供。

```console
$ hxe -r 100 -r 120 -r 85 -E 'if(@__index == 1, x => @x - @1, @__f) as @__f; @__f(@1)'
0
20
-15
```

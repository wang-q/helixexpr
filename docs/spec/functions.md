# 函数调用、管道与闭包

[规范目录](README.md) · [函数索引](../functions/README.md) · [管道](#管道) · [匿名函数](#lambda-参数) · [闭包](#闭包) · [递归](#用匿名函数递归) · [函数用例](cases.md#07-函数)

## 调用约定

普通调用显式写出每个实参。方法把点号左边的值放在首参位置。管道默认也传入首参，还可以用 `_` 指定位置。
下面三条命令先清理文本，再取前五个字符。`substr` 收到的三个参数依次是清理后的文本、起点 0 和长度 5。

```console
$ hxe -E 'substr(trim("  hello world  "),0,5)'
hello
$ hxe -E '"  hello world  ".trim().substr(0,5)'
hello
$ hxe -E '"  hello world  " | trim() | substr(0,5)'
hello
```

把下面三种调用中的 `sum` 都换成 `count`，每一项都会从 6 变成 3。[试算](https://wang-q.github.io/helixexpr/#calls)

```helixexpr
[1,2,3] as @a;
[sum(@a), @a | sum(), @a.sum()]
```

参数位置确定后，再按[内置函数表](../functions/README.md#内置函数)、[标准环境表](../functions/README.md#标准环境)或宿主提供的签名检查数量。

| 调用目标 | 何时检查 |
| --- | --- |
| 裸函数名、方法、管道中的注册名 | 按[注册表](#核心和注册表)选定签名，计入接收者和管道参数后静态检查 |
| 直接写出的 Lambda，或直接绑定它的普通局部名字 | 直接调用或传给内置高阶函数时，执行前检查形参数量 |
| 通过 `as @__name` 保存的函数，或从输入、形参、条件、容器、调用结果中取得的值 | 直接调用时先检查目标，再求显式实参。管道左侧[先于目标执行](#管道)。作为回调传入时按[高阶函数](../functions/higher-order.md#实参和回调何时执行)的输入检查 |

非函数值报 `Type`，参数数量不合报 `Arity`。除内置 `if` 外，命名调用先[依次求出实参](evaluation.md#一次求值)，再应用函数规则。
普通调用即使会返回空值，也要先算完实参。无适用的类型组合报 `Type`。空值规则只在明确列出的位置生效。

调用函数值时，实参里的 `as @f` 只能影响后续引用。比如 `@f(1 as @f)` 用原来的函数处理整数 1，之后再读 `@f` 才得到整数 1。

即使调用写在[未选分支](evaluation.md#为什么没选中的分支也会报错)，检查时也能看出 `@f` 需要一个参数。
把绑定名改成以双下划线开头的 `@__f`，则按动态调用处理。这条规则在未启用[会话](rows.md#会话)时也适用。

```console
$ hxe -E '(x=>@x) as @f; if(true,1,@f())'
hxe: Arity at bytes 25..27
$ hxe -E '(x=>@x) as @__f; if(true,1,@__f())'
1
$ hxe -E '(x=>@x) as @__f; if(false,1,@__f())'
hxe: Arity at bytes 28..32
```

## 核心和注册表

公共核心提供[内置函数](../functions/README.md#内置函数)。普通 `parse` 不读取时钟、工作目录或进程环境，也不产生进程输出。
宿主可以按名字注册函数，声明接受的实参数量或范围。查询签名时不得执行函数，更换注册表后须重新检查调用。

- 普通调用、方法和管道都先查宿主注册表，再查内置函数。显式注册的同名函数采用宿主签名，
  参数数量不符报 `Arity`，不得回退到内置函数。两处都没有这个名字时报 `UnknownName`。
- 覆盖 `if` 后按普通调用求全部实参，覆盖 `fmt` 后模板只是普通实参。注册函数不能改变保留字、分词、运算符或优先级。
  例如 [`q(1+2)`](syntax.md#文本) 始终为文本，注册 `q` 后可用 `q (1+2)` 调用。
- 实际调用时宿主取得名字和已经算出的实参，返回一个值或一种错误类别。未提供已声明的实现报 `UnknownName`。
  宿主错误指向调用名，求值器不重试。时钟、版本、平台、进程信息及输出见[标准环境](../functions/environment.md)。

## 管道

`a | f(…)` 先求左侧的 `a` 一次，再调用右侧的函数。管道的结果就是这次调用的返回值。
左侧失败时，右侧不产生任何调用。左侧的其他效果先于右侧的动态调用检查和实参求值。

| 右侧调用 | 传参方式 | 等价的普通调用 |
| --- | --- | --- |
| `2 \| pow(3)` | 没有本层的 `_`，自动传入首参 | `pow(2,3)`，得浮点数 8 |
| `2 \| pow(3,_)` | 有本层的 `_`，只在占位处读左值 | `pow(3,2)`，得浮点数 9 |
| `2 \| pow(3,2)` | 仍然自动传入首参，实参过多 | `pow(2,3,2)`，检查时报 `Arity` |

第一条命令把 2 传给 [`pow`](../functions/numbers.md#幂和对数) 作指数。第二条命令用两种写法拼出 `"A-B"`，分别把数组和分隔符传给 [`join`](../functions/sequences.md#join)。

```console
$ hxe -E '2 | pow(3,_)'
9
$ hxe -E '["A","B"] as @xs; [@xs | join("-"),"-" | join(@xs,_)]'
A-B	A-B
```

同一层的多个 `_` 共用一个左值。两个占位符都读到 3，`print` 只打印一次，`max` 在 4 和 6 中选出 6。

```console
$ hxe -E 'print(3) | max(_+1,_*2)'
3
6
```

占位符按语法确定。管道调用内置 `if` 时，先按上表确定三个参数的位置。`true | if(1,2)` 将左值用作条件。
即使所有占位符都在未选分支，左侧也已经求值。`int("bad") | if(true,1,_)` 在[选择分支](operators.md#条件选择与短路)前失败。

### 嵌套管道和回调

嵌套管道右侧的占位符属于内层。读取内层左侧时仍处于外层环境。
`10 | max(2 | pow(_,_))` 中内层两个占位符都为 2，外层仍自动传入 10。

匿名函数自身不创建管道。`[1,2] | map(_,x=>@x+count(_))` 中两个占位符都取外层数组，结果为 `[3,4]`。
只写 `map(x=>@x+count(_))` 时，函数体里已有占位符，管道不会再补首参，因而缺少一个实参。

求每项占总数的比例时，`[2,3,5] | map(_,x=>@x/sum(_))` 会为每一项重新求和。
把总数提到外面只算一次，回调就只剩下除法。总和可能为零时，先[检查分母](operators.md#条件选择与短路)。

```console
$ hxe -E '[2,3,5] as @xs; sum(@xs) as @total; map(@xs,x=>@x/@total)'
0.2	0.3	0.5
```

### 表达式组合

读一条长管道时，可以从末尾逐行删去调用，看每一步的结果。下面先留下 `[3,4]`，再得到 `[6,8]`，最后拼成文本 `"6, 8"`。[试算](https://wang-q.github.io/helixexpr/#pipeline)

```helixexpr
[1,2,3,4]
  | filter(x => @x > 2)
  | map(x => @x * 2)
  | join(", ")
```

第一条命令清理邮件地址，再检查结尾。第二条把一段文本拆开，逐项转为整数并翻倍，最后拼接。引号内的 `"|"` 是输入中的分隔符。

```console
$ hxe -n email -r Test@Example.COM -E '@email | trim() | lower() | regex_match(".*@.*[.]com$")'
true
$ hxe -E '"1|2|3|4|5" | split("|") | map(x => int(@x) * 2) | join("-")'
2-4-6-8-10
```

要同时使用中间结果和最终结果，把 `as` 放在需要保留的那一步后面。`@doubled` 保存的是数组，`@clean` 保存的是还没截短的文本。

```console
$ hxe -E '"1|2|3|4|5" | split("|") | map(x => int(@x) * 2) as @doubled; [sum(@doubled),join(@doubled,"-")]'
30	2-4-6-8-10
$ hxe -E '"  hello world  " | trim() as @clean; [@clean,substr(@clean,0,5)]'
hello world	hello
```

怎样把管道结果用于算术或再次绑定，见[管道和绑定](syntax.md#管道和绑定)。遇到类型错误时可以[逐段检查](../examples/troubleshooting.md#找到管道中出错的一步)。

## Lambda 参数

`x => @x * @x` 是求平方的匿名函数，也叫 Lambda。箭头左侧[声明形参](syntax.md#名字形参和调用)，右侧用 `@x` 读值。
给整个函数加上括号，再用 `as @square` 取名。内层调用把 3 变成 9，外层把 9 变成 81。[试算](https://wang-q.github.io/helixexpr/#lambda)

```helixexpr
(x => @x * @x) as @square;
// Apply twice
@square(@square(3))
```

要对数组里的每个数求平方，把函数值 `@square` 传给 `map`。若写成 `@square(3)`，传入的是整数 9，无法调用，报 `Type`。

```console
$ hxe -E '(x=>@x*@x) as @square; map([2,3,4],@square)'
4	9	16
```

先用两种方式调用翻倍函数，再分别给 `reduce` 和 `sort_by` 写回调。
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
调用变量里的函数要保留 `@`，`double(3)` 会去查[宿主和内置函数](#核心和注册表)。

## 闭包

函数连同它记住的外部值，称为闭包。Lambda 在定义处确定每一个自由名字的来源，捕获该处的值。
下面的 `@x` 来自本次调用，`@offset` 来自定义函数的地方。三次调用共用偏移量 5，得到 `[6,7,8]`。[试算](https://wang-q.github.io/helixexpr/#capture)

```helixexpr
5 as @offset;
map([1,2,3], x => @x + @offset)
```

闭包包含定义时使用的列、会话输入和局部值。之后重绑定同名变量、重排输入或进入下一行不能改变已经保存的值。
函数体可能读取的外部值包括嵌套 Lambda 和条件分支中的引用。引用 `@0` 要保存整行，单独引用 `@price` 只需保存这一列。
形参和函数体内新建的绑定由每次调用提供。即使先前调用过同一个函数，保存它时也不会带上上次调用的实参或局部值。
仅声明一个函数不会运行函数体，也不会提前执行其中的宿主调用。函数体里的宿主调用在执行时仍由[调用方](../host/functions.md#调用函数值)提供实现。

在两次绑定之间定义函数，`@f` 记住了 10，所以 `@f(1)` 得 11。最后一行单独读 `@x`，已经是 20。[试算](https://wang-q.github.io/helixexpr/#closure)

```helixexpr
10 as @x;
(n => @n + @x) as @f;
20 as @x;
[@f(1), @x]
```

把 `20 as @x` 移到定义 `@f` 的前一行，结果变成 `[21,20]`。如果希望每次都按调用时的 `@x` 计算，把基准值改成参数。

```console
$ hxe -E '10 as @x; ((n,base)=>@n+@base) as @f; 20 as @x; @f(1,@x)'
21
```

### 从函数返回闭包

内层 Lambda 引用外层的形参时，每次外层调用都生成相应的捕获。
`@make(10)` 返回加 10 的函数，`@make(20)` 返回加 20 的函数。把 1 分别交给它们，就能得到 `[11,21]`。[试算](https://wang-q.github.io/helixexpr/#return-closure)

```helixexpr
(a => (x => @x + @a)) as @make;
[@make(10), @make(20)] as @fs;
map(@fs, f => @f(1))
```

把最后一行中的 `@fs` 换成 `reverse(@fs)`，两个结果也会对调。
还可以直接写 `@make(10)(5)`，前一对括号创建函数，后一对括号调用它，得到 15。
要用第一条记录创建函数，后面各行沿用它，见[跨行保存闭包](rows.md#跨行保存闭包)。

### 匿名函数值

函数多了，可以把它们放进数组，或者用[关联列表](values.md#关联列表)给常用操作取名。
这里把第一个函数放在键 `"add"` 下，再把最后一个函数交给 `map`。[试算](https://wang-q.github.io/helixexpr/#stored-functions)

```helixexpr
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

函数可以[显示成文本](values.md#文本表示)，但含有函数的记录不能[直接比较](operators.md#集合比较)。要按得分排序，用 `sort_by(@rows,r=>@r:score)` 提取能比较的字段。

## 用匿名函数递归

计算 5 的阶乘，可以先求 4 的阶乘再乘以 5。依次往下推，到 0 时返回 1。
`as @fact` 在函数创建后才引入新名字。要让函数调用自己，可以把函数本身也作为参数传进去。

```console
$ hxe -E '((self,n) => if(@n == 0, 1, @n * @self(@self, @n - 1))) as @fact; @fact(@fact, 5)'
120
```

`@fact(@fact, 5)` 中，第一个 `@fact` 是要调用的函数，第二个传给形参 `self`。
每次调用都把同一个函数传下去，把 `n` 减一。到 0 时，内置 `if` 跳过递归调用。

要观察递归深度，可以去掉乘法，从 5 倒数到 0，再把起始值换成 100。运行结果和超限原因见[运行时深度](diagnostics.md#深度)。
有关不设上限时的计算能力，见[设计原则](../design/README.md#计算能力与终止性)。

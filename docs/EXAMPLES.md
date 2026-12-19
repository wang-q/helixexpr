# HelixExpr 在线示例手册

[文档目录](README.md) · [语言手册](LANGUAGE.md) · [单行速查](QUICK.md)

点击示例标题，在浏览器中编辑并运行。按 Ctrl+Enter 或 Command+Enter 重新计算。

| 想完成的任务 | 示例 |
| --- | --- |
| 处理一组数字 | [逐项平方](https://wang-q.github.io/helixexpr/#squares)、[订单总额](https://wang-q.github.io/helixexpr/#order) |
| 提取编号或生成标签 | [正则提取](https://wang-q.github.io/helixexpr/#sample-ids)、[格式化标签](https://wang-q.github.io/helixexpr/#sample-labels) |
| 处理日期和连续输入 | [UTC 时间](https://wang-q.github.io/helixexpr/#utc)、[首行基准](https://wang-q.github.io/helixexpr/#row-baseline) |
| 比较筛选与累计 | [筛出达标价格](https://wang-q.github.io/helixexpr/#price-filter)、[累计全部价格](https://wang-q.github.io/helixexpr/#running-prices) |
| 组合多个函数 | [词频统计](https://wang-q.github.io/helixexpr/#words)、[素数筛](https://wang-q.github.io/helixexpr/#sieve) |

表格处理见 [hxe 命令示例](CLI.md#用同一张表比较五种模式)。每次构建都用 WebAssembly 核对示例结果。

## Overview

### [Squares](https://wang-q.github.io/helixexpr/#squares)

函数体用 @x 读取当前元素。map 将各项的平方按原顺序放入数组。

```helixexpr
map([1,2,3,4,5], x => @x * @x)
```

### [Order total](https://wang-q.github.io/helixexpr/#order)

把一行数据写成关联列表，按键读取单价和数量。

```helixexpr
[["price",100], ["qty",2]] as @row;
@row:price * @row:qty
```

### [Find a key](https://wang-q.github.io/helixexpr/#association-list)

`lookup` 按变量指定的键读值。`assoc` 返回第一个匹配的键值对，可以区分值为 `null` 和缺键。

```helixexpr
[["id","001"], ["x",null], ["x",2]] as @r;
"x" as @key;
[@r:id, lookup(@r,@key), assoc(@r,@key), assoc(@r,"y")]
```

## Literals

### [Mixed values](https://wang-q.github.io/helixexpr/#types)

整数、浮点、字符串、布尔、空值和嵌套数组可以放在同一个数组里。

```helixexpr
[[1,2], "001", 3.14, true, null, -5]
```

### [Raw strings](https://wang-q.github.io/helixexpr/#quotes)

q(...) 中可以直接写单双引号。

```helixexpr
q(He said "hello")
```

### [Empty fields](https://wang-q.github.io/helixexpr/#empty)

空字符串、空数组和空值分别保留。

```helixexpr
["", [], null]
```

## Variables

### [Shadow a name](https://wang-q.github.io/helixexpr/#shadow)

先读旧的价格，再把翻倍后的结果绑定到同一个名字。

```helixexpr
100 as @price;
@price * 2 as @price;
@price
```

### [Capture a variable](https://wang-q.github.io/helixexpr/#capture)

Lambda 可以读取外层的数值。

```helixexpr
5 as @offset;
map([1,2,3], x => @x + @offset)
```

### [Parameter scope](https://wang-q.github.io/helixexpr/#scope)

形参在函数体内遮蔽外层同名变量。

```helixexpr
100 as @x;
[map([1,2,3], x => @x + 10), @x]
```

### [Capture before shadowing](https://wang-q.github.io/helixexpr/#closure)

函数记住定义时的值。后面的同名绑定只影响新引用。

```helixexpr
10 as @x;
(n => @n + @x) as @f;
20 as @x;
[@f(1), @x]
```

### [Bind in a pipeline](https://wang-q.github.io/helixexpr/#bind)

分号后用刚绑定的数组开始下一条管道。最后一项同时读取原数组和总和。

```helixexpr
[1,2,3] as @xs; @xs | sum() as @total;
[@xs, @total]
```

## Operators

### [Power and signs](https://wang-q.github.io/helixexpr/#power)

幂运算从右往左结合。负号作用于幂运算的结果。

```helixexpr
[2 ** 3 ** 2, -3 ** 2, (-3) ** 2]
```

### [Text and numbers](https://wang-q.github.io/helixexpr/#compare)

lt 按文本排序，< 比较数值。

```helixexpr
["10" lt "2", 10 < 2, concat("John",".","Smith")]
```

### [Short circuit](https://wang-q.github.io/helixexpr/#short)

左侧为假时不计算右侧的除法。

```helixexpr
0 as @d;
@d != 0 and 100 / @d > 2
```

## Functions

### [Clean a name](https://wang-q.github.io/helixexpr/#tidy)

去掉首尾空白后转为大写。

```helixexpr
"  Helix  " | trim() | upper()
```

### [Split and join](https://wang-q.github.io/helixexpr/#parts)

按逗号拆开，再把反序排列的各项用短横连接。

```helixexpr
split("1,2,3", ",") | reverse() | join("-")
```

### [Range steps](https://wang-q.github.io/helixexpr/#step)

终点不在结果中，负步长生成降序数组。

```helixexpr
[range(4), range(0,10,3), range(0,-5,-1)]
```

### [Sort by magnitude](https://wang-q.github.io/helixexpr/#abs)

用绝对值作为排序键，保留元素的符号。

```helixexpr
sort_by([-5,3,-1,4], x => abs(@x))
```

### [Sort by length](https://wang-q.github.io/helixexpr/#length)

按 Unicode 字符数排序。

```helixexpr
sort_by(["apple","cherry","pear"], s => len(@s))
```

### [Numeric summary](https://wang-q.github.io/helixexpr/#stats)

从同一数组计算个数、总和、均值和极值。

```helixexpr
[1, 5, 3, 9, 2] as @a;
[count(@a), sum(@a), mean(@a), min(@a), max(@a)]
```

### [Angles and roots](https://wang-q.github.io/helixexpr/#roots)

显式选择角度或弧度。

```helixexpr
[abs(-42), sqrt(16), sin_deg(90), sin_rad(0)]
```

### [Extract sample identifiers](https://wang-q.github.io/helixexpr/#sample-ids)

保留编号前面的零。未匹配的文件名得到空值。

```helixexpr
["sample-003.tsv", "readme", "sample-012.tsv"] |
map(path => regex_extract(@path, "^sample-([0-9]+)[.]tsv$", 1))
```

### [Normalize timestamps](https://wang-q.github.io/helixexpr/#utc)

先按输入格式读取日期时间，再按 UTC 输出年月日。

```helixexpr
["2024-03-01 01:00 +0800", "2024-03-01 01:00 -0400"] |
map(s => strptime(@s, "%F %R %z") | strftime("%F"))
```

### [Decode and check text](https://wang-q.github.io/helixexpr/#decode)

解码后对原始文本计算摘要，核对重新编码的结果。

```helixexpr
"YWJj" as @encoded;
unbase64(@encoded) as @plain;
[@plain, base64(@plain) == @encoded, md5(@plain)]
```

## Formatting

### [Label samples](https://wang-q.github.io/helixexpr/#sample-labels)

样本编号补足三位，测量值保留两位小数。

```helixexpr
[[["id",3], ["value",1.25]], [["id",12], ["value",0.5]]] |
map(r => fmt("S%(:03) = %(:.2)", @r:id, @r:value))
```

### [Reorder values](https://wang-q.github.io/helixexpr/#fmt)

显式编号从 1 开始。顺序占位符仍从第一个参数取值。

```helixexpr
fmt("%[2] %{1} %() %%", "001", "中文")
```

### [Format each row](https://wang-q.github.io/helixexpr/#labels)

按键取出姓名和数量，作为显式参数传给 `fmt`。

```helixexpr
[[["name","Ada"], ["n",2]], [["name","Lin"], ["n",3]]] as @rows;
map(@rows, r => fmt("%(): %()", @r:name, @r:n))
```

## Syntax

### [Three call styles](https://wang-q.github.io/helixexpr/#calls)

普通调用、管道和方法把同一数组交给同一函数。

```helixexpr
[1,2,3] as @a;
[sum(@a), @a | sum(), @a.sum()]
```

### [Filter and map](https://wang-q.github.io/helixexpr/#pipeline)

先选出大于 2 的项，再逐项乘以 2。

```helixexpr
[1,2,3,4]
  | filter(x => @x > 2)
  | map(x => @x * 2)
  | join(", ")
```

### [Call a bound lambda](https://wang-q.github.io/helixexpr/#lambda)

参数声明写裸名字，引用参数和调用绑定的 Lambda 都带 `@`。

```helixexpr
(x => @x * @x) as @square;
// Apply twice
@square(@square(3))
```

### [Return a closure](https://wang-q.github.io/helixexpr/#return-closure)

每次调用生成一个保存不同偏移量的匿名函数。把它们放进数组，再分别调用。

```helixexpr
(a => (x => @x + @a)) as @make;
[@make(10), @make(20)] as @fs;
map(@fs, f => @f(1))
```

## Comparison

### [Filter prices](https://wang-q.github.io/helixexpr/#price-filter)

从[三行样本](COMPARISON.md#筛出价格至少为-2500-的记录)中取出达标的价格。把 2500 改成 3000 或 4000，看数组中还剩几项。

```helixexpr
[
  [["price",2880]],
  [["price",2000]],
  [["price",3600]]
] as @rows;
@rows | filter(r => @r:price >= 2500) | map(r => @r:price)
```

### [Running prices](https://wang-q.github.io/helixexpr/#running-prices)

逐行累计全部价格，只在达标时返回累计值。第二行返回 null，第三行的累计值仍包括第二行的 2000。见[跨行累计](COMPARISON.md#跳过输出会改变累计值吗)。

```helixexpr
// rows: 2880 2000 3600
default(@__total, 0) + @1 as @__total;
if(@1 >= 2500, @__total, null)
```

### [Recursive countdown](https://wang-q.github.io/helixexpr/#countdown)

从 5 开始倒数，返回 0。把 5 改成 100，观察[递归深度限制](COMPARISON.md#从-100-倒数到-0)。

```helixexpr
((self,n) => if(@n == 0, 0, @self(@self, @n - 1))) as @down;
@down(@down, 5)
```

## Rosetta Code

[完整程序与解题说明](expr/rosetta.md)按任务逐一解释输入、算法和输出。以下链接直接打开对应程序。

[Hello World](https://wang-q.github.io/helixexpr/#hello) · [99 Bottles of Beer](https://wang-q.github.io/helixexpr/#bottles) · [FizzBuzz](https://wang-q.github.io/helixexpr/#fizzbuzz) · [Factorial](https://wang-q.github.io/helixexpr/#factorial) · [Fibonacci sequence](https://wang-q.github.io/helixexpr/#fib) · [Palindrome detection](https://wang-q.github.io/helixexpr/#palindrome) · [Word frequency](https://wang-q.github.io/helixexpr/#words) · [Sieve of Eratosthenes](https://wang-q.github.io/helixexpr/#sieve) · [Greatest common divisor](https://wang-q.github.io/helixexpr/#gcd)

## CLI

### [Filter diamonds](https://wang-q.github.io/helixexpr/#diamonds)

每行用一个关联列表表示。网页按 hxe 的 filter 条件筛选，保留命中的行，不读 TSV 文件。

```helixexpr
[
  [["carat",1.2], ["cut","Premium"], ["price",2800]],
  [["carat",0.8], ["cut","Ideal"], ["price",2000]]
] as @rows;
filter(@rows,r => @r:carat > 1 and
  @r:cut eq q(Premium) and @r:price < 3000)
```

### [Pass or fail](https://wang-q.github.io/helixexpr/#grades)

把 hxe 逐行运行的条件写成数组映射。

```helixexpr
map([60,70,85], score => if(@score >= 70,"pass","fail"))
```

### [Running total](https://wang-q.github.io/helixexpr/#total)

hxe 用跨行绑定保存累计值。给定整列时，可按前缀求和演示每一步。

```helixexpr
[10,20,30] as @xs;
map(range(1,len(@xs)+1), n => sum(slice(@xs,0,@n)))
```

### [Row baseline](https://wang-q.github.io/helixexpr/#row-baseline)

演示器把首行 `// rows:` 后的空白分隔字段依次作为单列输入。最多输入 1000 行，可用 @1 或 @value 读当前字段。每次运行新建会话，第一行定义的闭包保存基准值 100，结果为 [0,20,-15]。这行注释由演示器读取。

```helixexpr
// rows: 100 120 85
if(@__index == 1, x => @x - @1, @__f) as @__f;
@__f(@1)
```

### [Environment](https://wang-q.github.io/helixexpr/#environment)

浏览器的运行平台为 wasm，工作目录和环境变量返回 null。这里只检查类型和版本是否非空，原生环境也能运行。

```helixexpr
[type(now()),type(platform()),len(version())>0,is_null(env("")),is_null(cwd()) or is_string(cwd())]
```

### [Output channels](https://wang-q.github.io/helixexpr/#output-channels)

浏览器将标准输出和标准错误分别显示在控制台，两个函数都返回最后一个参数。

```helixexpr
[print("out"),eprint("err")]
```

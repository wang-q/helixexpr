# 复合语句与词法作用域

[设计原则](README.md) · [块的返回值](#分号决定哪一层的结果) · [名字的范围](#哪些地方建立词法作用域) · [条件分支](#if-的条件和分支) · [闭包](#旧函数会不会读到新值) · [试验范围](#试验范围) · [其他语言](#其他语言的设计取舍)

**设计草案。** 用 `{ … }` 包住一段非空的程序，就得到一条**复合语句**，简称**块**。块可以用在任何允许表达式的位置。每个块建立一层词法作用域。现版 hxe 已支持同名遮蔽和闭包，尚不接受这种花括号写法。

例如，一件商品原价 100，优惠 20，另收运费 5。要同时保留应付金额和原价，可以把计价过程放进块里。

```text
100 as @price;
{
  @price - 20 as @price;
  @price + 5
} as @total;
[@total, @price]
```

结果是 `[85,100]`。计算优惠价时先读外层的 100，再在块里给 80 取名 `@price`。每次 `as` 都建立新的绑定，原来的绑定保持不变。块外的 `as @total` 给应付金额取名，最后一行的 `@price` 仍指原价。

- **块返回什么？** 末项 `@price + 5` 提供结果 85。给它加上分号，块就返回 `null`，整个程序得到 `[null,100]`。
- **名字在哪里可见？** 只有块内的第二行用 `@price` 读取优惠价。把块内两行改成 `@price - 20 as @net;` 和 `@net + 5`，程序仍得到 `[85,100]`。

## 块的值和局部绑定

花括号里的程序和顶层一样，按书写顺序执行。块本身是一个表达式，可以嵌套，也可以加上分号写成一条语句 `{ … };`。算式、分支和 Lambda 都用这套规则。

### 分号决定哪一层的结果

[现行文法](../spec/syntax.md#多步计算和注释)把 `表达式;` 叫作语句。分号丢弃该表达式的值，保留已经发生的输出和当前作用域中的绑定。留在末尾、没有分号的表达式提供结果。

**顶层没有结果时，宿主可以不输出任何记录。** 复合语句用在实参或数组元素等位置时必须给出一个值，所以把内部程序缺少的结果补成 `null`。整个程序仍由最外层决定是否向宿主返回值。

| 源码 | 试验版 hxe 默认写出的字节 | 宿主收到的结果 |
| --- | --- | --- |
| `1; 2` | `2\n` | 整数 2 |
| `1; 2;` | 0 字节 | 无返回值 |
| `{ 1; 2 }` | `2\n` | 整数 2 |
| `{ 1; 2; }` | `\n` | `null` |
| `{ 1; 2 };` | 0 字节 | 无返回值 |
| `{ print(42); }` | `42\n\n` | `null` |
| `{ print(42); };` | `42\n` | 无返回值 |

`\n` 表示一个换行。最后两行都只调用一次 `print`。倒数第二行多出的空行来自 [hxe 对空值的输出](../cli/output.md#空结果和替换目标)。Rust 宿主已有 `Ok(None)` 和 `Ok(Some(Value::Null))` 两种结果，网页也区分 `No result` 和 `null`。把顶层的 `print(42);` 一并改成返回 `null`，会让现有脚本多出一行。

在回调末尾加一个分号，求和结果也会改变。下面两种写法都依次打印 2、4、6。

```text
[1,2,3] | map(x => { print(@x * 2) }) | sum()
```

```text
[1,2,3] | map(x => { print(@x * 2); }) | sum()
```

第一条把 `print` 返回的三个数交给 `sum`，得到 12。第二条的 `map` 仍然保留三项，交给 `sum` 的是 `[null,null,null]`，按[求和规则](../functions/numbers.md#数值与缺省值)得到 0。若只要打印，可以写 `[1,2,3] | map(x => print(@x * 2));`，在最外层丢弃整个数组。

### 块的词法作用域

“局部”说明一个名字在哪段代码里可见，“词法”说明怎样从引用在源码中的位置找到对应的绑定。**块可以读取外层的名字，块内引入的名字只在块内可见。** 即使块里只有一个表达式，这条规则也成立。

```text
100 as @x;
{ 1 as @x; };
@x
```

最后的 `@x` 读到外层的 100。内层分号使块返回 `null`，外层分号丢弃块的结果。去掉内层分号，块返回 1，最后的 `@x` 仍然是 100。

去掉第一行，`{ 1 as @x; }; @x` 的最后一个 `@x` 就要查找同名输入。没有这个输入时，绑定阶段报 `UnknownName`。要给外层引入名字，把 `as` 写在右花括号之后。`{ 1 } as @x; @x` 和 `1 as @x; @x` 都返回 1。

嵌套的块各自建立作用域。`100 as @x; [{ 1 as @x; [{ 2 as @x }, @x] }, @x]` 得到 `[[2,1],100]`。最内层块返回 2，离开它后读到上一层的 1，再离开一层就读到 100。

要把多个值交给外层，可以在块外解构。`{ 2 as @x; [@x,@x+1] } as [@a,@b]; @a*@b` 得到 6。`@a` 和 `@b` 属于外层，`@x` 留在块内。

### 文法只增加一种表达式

在 [`Primary` 的备选项](../spec/syntax.md#程序)中加入 `Compound`，让分词器识别两个花括号。下面只有第一行是新规则。双引号里的花括号是脚本中的字符，其余花括号是 EBNF 的重复记号。

```ebnf
Compound   = "{" Program "}" ;
Program    = { Statement } Expression
           | Statement { Statement } ;
Statement  = Expression ";" ;
Lambda     = (Param | "(" [ Params ] ")") "=>" Expression ;
```

这样可以把一段程序用作一个操作数、实参、数组元素、条件分支或函数体。块的结果还能继续调用、按键读取、送进管道或用 `as` 绑定。形参、绑定目标、冒号后的键和管道右侧的函数名仍按各自的文法读。

| 源码 | 结果 | 分组依据 |
| --- | --- | --- |
| `1 + { 2; 3 } * 4` | `13` | 块贡献一个乘数 |
| `[1, { 2; }, 3]` | `[1,null,3]` | 数组的第二项保留位置 |
| `{ 2 as @a; x => @x + @a }(3)` | `5` | 块返回函数，外面的圆括号调用它 |
| `{ [["id",7]] }:id` | `7` | 在返回的关联列表上取键 |
| `{ 1; [1,2] } \| sum()` | `3` | 块的值作为管道的输入 |
| `map([2],x => { @x+1 as @y; @y*@y } + 1)` | `[10]` | `+ 1` 在块外，仍在箭头右侧 |
| `x => @x + 1; 42` | `42` | 分号结束最外层的语句，函数没有被调用 |

右花括号只结束当前块。要给整个函数取名，仍写 `(x => { @x+1 }) as @f; @f(2)`，得到 3。去掉包住 Lambda 的圆括号，`as @f` 就属于函数体，外面没有同名输入时会在 `@f(2)` 报 `UnknownName`。

两条语句之间仍用分号隔开，如 `{ print(1); }; { print(2); 3 }`。换行不能代替分号。`{ 1 } { 2 }` 报错，`{ x => @x }(2)` 则是一次调用。文本、引号名字和注释里的花括号、分号都不参与配对。

块里至少要有一个表达式。`{ 1 }` 和 `{ 1; }` 都有效，`{}`、`{ ; }`、`{ 1;; 2 }` 和只有空白或注释的块都报 `Syntax`。即使分支不会执行，`if(true,1,{})` 也报 `Syntax`。需要空值时可以直接写 `null`。圆括号继续表示分组，`(1;2)`、`abs(1;2)` 和 `[1;2]` 仍然报错。

## 哪些地方建立词法作用域

下表把[现行规则](../spec/evaluation.md#引入绑定)和草案放在一起。草案只增加花括号这一行。`as` 左边的表达式使用已有的绑定。新名字从绑定处往后可见，直到所在作用域结束，或被同名绑定遮蔽。

| 位置 | 名字在哪里可见 |
| --- | --- |
| 顶层程序 | 从绑定处到本次程序结束。分号丢弃值，保留绑定 |
| 复合语句 `{ … }`（草案） | 块内可以读外层名字，在块内引入的名字到右花括号为止 |
| Lambda | 形参和函数体里的绑定只在函数体内可见。外部引用按定义处的环境确定 |
| 分组圆括号、数组元素、普通调用的实参、管道 | 沿用所在作用域。后面的元素、实参、管道步骤和语句可以读前面引入的名字 |
| 内置 `if` 的条件 | 沿用所在作用域，直接引入的名字对两个分支和调用之后的代码都可见 |
| 内置 `if` 的两个分支 | 各有一层作用域，互相独立，选中哪一支都不会把分支内的名字带到外面 |
| `and`、`or` 的右操作数 | 右侧引入的名字只在右操作数内可见。左操作数沿用所在作用域 |

### 数组里的名字能用到哪里

`e as @x` 既返回 `e` 的值，也让后文的 `@x` 指向新绑定。把下表各行分别放进 `10 as @x; … as @p; [@p,@x]` 的省略号处。先看数组的第二项读到什么，再看下一句的 `@x` 读到什么。

| 范围 | 数组表达式 | 最后得到 |
| --- | --- | --- |
| 直接计算 | `[@x + 1, @x]` | `[[11,10],10]` |
| 数组沿用当前作用域 | `[@x + 1 as @x, @x]` | `[[11,11],11]` |
| 用圆括号分组 | `[(@x + 1 as @x), @x]` | `[[11,11],11]` |
| 用块包住整个数组 | `{ [@x + 1 as @x, @x] }` | `[[11,11],10]` |
| 只用块包住第一项 | `[{ @x + 1 as @x }, @x]` | `[[11,10],10]` |
| 块末项加分号 | `[{ @x + 1 as @x; }, @x]` | `[[null,10],10]` |
| 在块外给结果取名 | `[{ @x + 1 } as @x, @x]` | `[[11,11],11]` |

把块放在数组外面，两项能共用新名字，下一句仍能读到原值。把块缩到第一项，第二项就已经读到原值。最后一行的 `as @x` 写在块外，第二项和下一句都读到 11。[现有示例的对照试验](#数组元素和实参要不要各开一层)分别检查了后续元素和后续语句能否读取新名字。

### 实参和函数体各用哪一层

**调用者在当前作用域里计算实参。Lambda 有自己的词法作用域，形参只在函数体内可见。** 实参和函数体即使都写了 `@x`，读到的也可能是两个值。

```text
10 as @x;
(n => [@n, @x]) as @f;
[@f(-3 as @x), @x]
```

现版得到 `[[-3,10],-3]`。调用者先计算实参，给 −3 取名 `@x`，再把这个值传给形参 `@n`。函数体里的 `@x` 在定义函数时已经指向 10。调用结束后，数组第二项仍在调用者这一层，看到的是 −3。按草案，改成 `[@f({ -3 as @x }), @x]` 就得到 `[[-3,10],10]`。

同一个调用改写成管道也遵守这条规则。`10 as @x; abs(-3 as @x); @x` 和 `10 as @x; (-3 as @x) | abs(); @x` 都得到 −3。若在调用的右圆括号处隐藏实参引入的名字，直接调用会得到 10，管道仍得到 −3，因为左侧先于调用求值。

函数体里的块再开一层作用域。下面两种写法只换了一对括号，最后一个 `@x` 读到的值就不同了。

- `map([2,5], x => (@x + 1 as @x) + @x)` 得到 `[6,12]`。圆括号只分组，最后一个 `@x` 读到新值，第一轮算的是 3 加 3。
- `map([2,5], x => { @x + 1 as @x } + @x)` 得到 `[5,11]`。块返回新值，块外的 `@x` 仍指形参，第一轮算的是 3 加 2。

## if 的条件和分支

HelixExpr 用内置函数 `if(条件, 真分支, 假分支)` 选择一个值。草案保留这三个参数，无须增加 `if` 语句。**三个实参都可以写成块，也可以只在需要多步计算的地方写块。** 内置 `if` 沿用[短路规则](../spec/operators.md#条件选择与短路)，先求一次条件，再求选中的分支，直接返回该分支的值。

例如，去掉每个字段两端的空白，保留清理后的文本和数字的平方。遇到 `"NA"` 时打印一次提示，把平方留空。

```text
map([" NA ", " 3 "], raw => {
  trim(@raw) as @s;
  if(@s eq "NA", {
    print("missing");
  }, {
    int(@s) as @n;
    @n * @n
  }) as @result;
  [@s, @result]
})
```

在提供 `print` 的环境里，这段程序打印一行 `missing`，返回 `[["NA",null],["3",9]]`。

- 外层块先绑定 `@s`，条件、两个分支和最后的数组都能读它。
- 真分支以分号结尾，打印后返回 `null`。假分支才执行 `int`，所以不会尝试转换 `"NA"`。`@n` 只在假分支的块内可见。
- `as @result` 写在整个调用后面。无论选中哪一支，后面的数组都能读到这次的结果。要同时取回几个值，可以让两支返回相同长度的数组，在调用后[一次解构](../spec/evaluation.md#定长数组解构)。

### 分支的结果在哪里取名

**两个分支各有自己的作用域。** 即使不写块，这条现行规则也适用。在 `if(@flag, 1 as @x, 0); @x` 中，真分支里的绑定可能根本不会执行。末尾的 `@x` 始终从外层绑定或输入读取，读源码时就能确定它的来源。

即使条件是常量、两支都写了 `as @x`，`if(true, 1 as @x, 2 as @x); @x` 在缺少同名输入时仍会报 `UnknownName`。写成 `if(true, 1, 2) as @x; @x` 就得到 1。

在分支里写块，会再增加一层作用域。第一行的 `as @x` 在块外，仍在真分支内。第二行把它移到整个调用之后，数组第二项才能读到 20。

| 结果 | 给分支或整个调用取名 |
| --- | --- |
| `[20,10]` | `10 as @x; [if(true, { 20 } as @x, 0), @x]` |
| `[20,20]` | `10 as @x; [if(true, { 20 }, 0) as @x, @x]` |

### 条件和分支怎样共用名字

条件在当前作用域中求值。只给条件加花括号，块里的名字在选分支前就已不可见。**要让条件和分支共用一个临时名字，可以用块包住整个调用。** 下面每个数组的第一项是所选分支的值，第二项是在调用之后读到的 `@x`。

| 结果 | 程序 |
| --- | --- |
| `[3,3]` | `10 as @x; [if((3 as @x) > 0, @x, 0), @x]` |
| `[10,10]` | `10 as @x; [if({ 3 as @x; @x > 0 }, @x, 0), @x]` |
| `[3,10]` | `10 as @x; [{ 3 as @x; if(@x > 0, @x, 0) }, @x]` |

三次都用 3 判断正负。第一行的圆括号只分组，两个位置都读到 3。第二行在选分支前就离开了条件块，两个位置都读到外层的 10。第三行直到选中的分支算完才离开块，只有数组第二项读到 10。

- 没有外层绑定或同名输入时，`if({ 3 as @n; @n > 0 }, @n, 0)` 会在真分支的 `@n` 报 `UnknownName`。
- 条件块同样遵守[末尾分号的规则](#分号决定哪一层的结果)。`if({ true; }, 1, 2)` 得到 2，因为条件块返回 `null`，按[真假规则](../spec/operators.md#真假)为假。

条件里还可能嵌套短路运算。`10 as @x; if((3 as @x) and true, @x, 0)` 得到 3。把绑定移到 `and` 右边，`10 as @x; if(true and (3 as @x), @x, 0)` 得到 10。两次都执行了绑定，也都选中了真分支。第二次的名字只在右操作数内可见，到了真分支就读到原来的 10。

## 没有赋值为什么还需要作用域

同一个名字可以多次出现。**绑定不可变**指每次建立绑定后，它关联的值就固定了。**词法作用域**让我们从源码判断，一处引用究竟指向哪一条绑定。即使程序只做乘法，也需要回答这个问题。

```text
2 as @factor;
(n => @n * @factor) as @scale;
map([10,20], factor => @scale(@factor))
```

现版得到 `[20,40]`。`@scale` 里的 `@factor` 指向第一行的 2。最后一行的 `@factor` 指向回调形参，两次调用分别绑定 10 和 20。把最后一行改成 `map([10,20], item => @scale(@item))`，结果相同。**给形参和它的引用一起换个没有冲突的名字，不应改变另一个函数的计算。** 这就是函数式语言里常说的 α 改名。

如果按调用时最近的同名绑定查找，第一种写法会得到 `[100,400]`，改名后才得到 `[20,40]`。全程都可以只引入新绑定。区别在于调用方给形参取什么名字，能否改变 `@scale` 读取的倍率。在 Clojure 中用普通 `let` 和显式的[动态绑定](#五个-lisp-实现怎样划分作用域)分别试算，可以复现这两组数。

### 旧函数会不会读到新值

同一层作用域里也可以先创建函数，再引入同名绑定。下面这段不用花括号，现版就能运行。

```text
10 as @x;
(() => @x) as @read;
20 as @x;
[@read(), @x]
```

结果是 `[10,20]`。把两次绑定分别写成 `@first_x` 和 `@second_x`，就能看出每处引用的来源。

```text
10 as @first_x;
(() => @first_x) as @read;
20 as @second_x;
[@read(), @second_x]
```

**新绑定只对后面的代码可见。** 把原例的 `20 as @x` 换成 `@x + 1 as @x`，左侧读的是第一行的 10，结果为 `[10,11]`。写成 `[2,5] as [@x,@y]` 时，先算完整个数组，再同时引入两个名字。一次[解构](../spec/evaluation.md#定长数组解构)里的目标必须互不重名。以上规则在块内也一样。

### 闭包和跨行绑定

在块里调用外层定义的函数，它仍然读定义处的绑定。`(() => @x) as @read; { 20 as @x; @read() }` 在输入 `x=7` 时返回 7。没有这列时，`--inspect` 仍列出定义处的 `@x`，绑定时报 `UnknownName`，字节范围 `7..9`。

反过来，块内创建的[闭包](../spec/functions.md#闭包)能把捕获的值带出块。每次调用回调都会创建新的绑定。下面每轮先算出 `@y`，创建闭包后再用 99 遮蔽它。两个闭包分别交回 3 和 6。

```text
map([2,5], x => {
  @x + 1 as @y;
  (() => @y) as @read;
  99 as @y;
  @read
}) as @fs;
[first(@fs)(),last(@fs)()]
```

按源码确定绑定，不要求提前知道值。`@price` 可以在绑定时确定来自哪一列，逐行求值时收到不同的价格。某一行创建的闭包保留那一行的值。`Session` 把上一行提交的值作为下一行的输入，[跨行保存的闭包](../spec/rows.md#跨行保存闭包)仍按创建时的绑定求值。

[会话](../spec/rows.md#会话)只保存顶层目标。下面两行输入 10、20 依次得到 `[999,10]` 和 `[999,30]`。块内的 999 不会传到下一行。

```text
{ default(@__sum,0) + @1 } as @__sum;
[{ 999 as @__sum; @__sum }, @__sum]
```

块内的绑定也不会替会话声明初值。只有 `{ default(@__sum,0)+@1 as @__sum; @__sum }` 时，若没有外部来源，第一次读取 `@__sum` 就报 `UnknownName`。`Session` 仍拒绝在块内绑定只读的 `@__index` 和 `@__file`。本行失败时不提交任何新状态，之前的打印仍然可见。

## 什么时候执行块

块放在哪里，就遵循那个位置的[求值顺序](../spec/evaluation.md#一次求值)。尤其要分清“求出回调”和“调用回调”。以下两条都得到空数组。

```text
map([], { print(1); x => @x * 2 })
```

```text
map([], x => { print(1); @x * 2 })
```

第一条在求回调实参时打印一次。第二条只有进入函数体才会打印，所以没有输出。`{ … }` 自身不推迟计算。内置 `if`、`and`、`or` 仍然可以跳过整个块，已执行的项遇到首次错误就停止。

[短路只跳过求值](../spec/evaluation.md#为什么没选中的分支也会报错)。未选中的块仍要通过语法检查、静态调用检查和名字绑定。调用 `@if` 或由宿主注册的同名函数时，按[普通调用](README.md#条件选择也产生一个值)依次求所有实参。用[管道](../spec/functions.md#管道)调用内置 `if` 时，左侧已经求值，哪怕只有未选中的块用到了 `_`。

| 试验输入 | 预期与实测 |
| --- | --- |
| `if(true,3,{ print(2); int("bad") })` | 返回 3，无打印 |
| `if(true,3,{ print(2); abs() })` | 静态检查在 `abs` 报 `Arity`，无打印 |
| `if(true,3,{ print(2); @missing })` | 缺少同名输入时，绑定在 `@missing` 报 `UnknownName`，无打印 |
| `print(1) \| if(true, { print(2); 3 }, { print(_); 4 })` | 依次打印 1、2，返回 3 |
| `map([],x => { @x; abs() })` | 静态检查在 `abs` 报 `Arity` |
| `map([],x => { @x; @absent })` | 缺少同名输入时，绑定在 `@absent` 报 `UnknownName` |
| `map([],x => { @x; int("bad") })` | `[]`，没有执行转换 |
| `any([0,1,2],x => { print(@x); @x==1 })` | 只打印 0、1，返回 `true` |
| `map([1], 值 => {print(@值); @值 + "坏"; 7})` | 打印 1，随后在 `+` 的 UTF-8 字节范围 `35..36` 报 `Type`，不返回 7 |
| `[1,2] \| map(_,x => { count(_) as @n; @x+@n })` | `[3,4]`，两个 `_` 都取外层管道的输入 |

## 哪些算法值得改写

[Rosetta Code 的例子](rosetta.md#函数体里怎样给中间结果取名)里，有些回调为了给中间值取名，定义了用完就丢的函数。改写时先看这些名字要用到哪里，再决定块放在整个回调上，还是只放在某个分支上。

### 把中间值留在回调里

[Hamming 数列](../examples/stepwise-algorithms.md#hamming-numbers)每轮先算出三个候选数，再取最小值。除了把它追加到数组，还要用三个候选数判断哪些下标要前进。例如 6 同时来自 2 × 3 和 3 × 2，两个下标都要更新。

```text
reduce(range(19), [[1],0,0,0], ([values,i2,i3,i5],step) => {
  2 * item(@values,@i2) as @n2;
  3 * item(@values,@i3) as @n3;
  5 * item(@values,@i5) as @n5;
  min(@n2,@n3,@n5) as @next;
  [concat(@values,[@next]),
   @i2 + if(@n2 == @next,1,0),
   @i3 + if(@n3 == @next,1,0),
   @i5 + if(@n5 == @next,1,0)]
}) | first()
```

原例用两个立即调用的 Lambda 给四个中间值取名。改写后只剩下归约回调，定义和使用的顺序也一致。每轮仍然要复制增长中的数组，[累计复制量](rosetta.md#哪些中间数组可以省去)没有减少。

[累计标准差](../examples/records-and-statistics.md#cumulative-standard-deviation)可以保留原写法。新计数和新均值就是结果数组的前两项，给它们加上 `as` 后，第三项直接引用即可。把两个定义提到数组前面，还得在数组里再写一次这两个名字。

### 背包问题里的条件分支

[背包问题](../examples/combinatorics-and-functions.md#knapsack-problem0-1)中，先取出不放当前物品的方案 `@skip`。只有物品放得下，才可以按剩余容量查表，算出放入物品后的分数，再比较两种方案。

```text
((previous,[name,weight,value],capacity) => {
  item(@previous,@capacity) as @skip;
  if(@capacity < @weight, @skip, {
    item(@previous,@capacity-@weight) as [@base,@names];
    @base + @value as @score;
    if(first(@skip) >= @score, @skip, [@score,concat(@names,[@name])])
  })
}) as @update
```

这里两个块遵循同一套规则。内层可以直接读外层的 `@skip`，无须再把候选方案和物品信息交给另一个函数。也避免了把查表提前到判断之前。剩余容量若是 −1，`item` 会读到[最后一格](../functions/collections.md#itemnth-和-replace_nth)，负下标超出范围时还会报 `Bounds`。

## 试验范围

试验在 HelixExpr `e8b211d` 的源码副本中完成。工作区的 [53 段主程序](rosetta.md#逐题速查)原样运行、整段套入花括号运行，结果都与现版一致。下面六题另用现有语法和复合语句分别改写，在 249 组输入上与原例和独立算法核对，均得到预期结果。

| 题目 | 核对方法 | 复合语句放在哪里 |
| --- | --- | --- |
| [螺旋矩阵](../examples/sequences-and-matrices.md#spiral-matrix) | 21 个边长，按方向逐格填数 | 计算每格的回调，先算环号、边长，再算偏移 |
| [Hamming 数列](../examples/stepwise-algorithms.md#hamming-numbers) | 15 种长度，枚举 2、3、5 的幂的乘积并排序 | 在组装新状态前绑定四个数 |
| [Kadane](../examples/records-and-statistics.md#greatest-subsequential-sumlinear-scan) | 81 个数组，枚举连续片段和空片段 | 内层计算新和与起点，外层解构最终状态 |
| [矩阵转置](../examples/sequences-and-matrices.md#matrix-transposition) | 43 个输入，含空矩阵、行宽不同和非列表 | 通过首行检查的分支内，先取宽度再逐行检查 |
| [Dijkstra](../examples/stepwise-algorithms.md#dijkstras-algorithm) | 35 张六节点连通非负权图，按 Floyd–Warshall 核对 | 先选出节点，再更新距离和已访问列表 |
| [背包](../examples/combinatorics-and-functions.md#knapsack-problem0-1) | 54 组物品和容量，枚举子集，核对同值取舍 | 只在容量足够的分支中查表、算分和比较 |

### 数组元素和实参要不要各开一层

**建议保留现在从左到右可见的规则，需要隔离时显式写块。** 后一项能不能读到前一项的名字，和下一句能不能读到这个名字，是两个问题。在 `e8b211d` 的试验副本中，保留内置 `if` 的分支规则，逐一比较 332 个在线示例的返回类型、值、输出和错误。普通程序和 `optimized()` 的结果一致。

| 试验规则 | 与现版结果不同的在线示例 |
| --- | --- |
| 每个数组元素和普通实参各自独立 | 4 例。仅隔离数组元素影响 1 例，仅隔离实参影响 3 例 |
| 同一数组或普通调用内共享，到 `]` 或调用的 `)` 为止 | 3 例。全都依赖调用结束后仍能读到实参里的名字 |
| 同一句内共享，只有整条语句最外层的 `as` 引入的名字能带到下一句 | 0 例 |

前两种试验中，受影响的示例都在绑定阶段报 `UnknownName`。只有累计标准差依赖数组元素之间的共享。

- [累计标准差](../examples/records-and-statistics.md#cumulative-standard-deviation)在数组第一项绑定新计数 `@k`，第二项用它算新均值 `@next`，第三项再用新均值。
- [编辑距离](../examples/stepwise-algorithms.md#levenshtein-distance)在 `scan` 的实参中绑定 `@start`，下一步 `concat` 要把它补回行首。
- [清理字段](../examples/fields.md#区分缺列空字段和缺失标记)和[补齐订单数量](../examples/grouping.md#只给缺少数量的订单补一件)分别在 `is_empty` 和 `is_null` 的实参里绑定 `@v` 和 `@hit`，后续判断或分支还要读取它们。

第三种规则仍会改变[名称与绑定核验](../spec/cases.md#04-名称与绑定)中的 4 例。其中 3 例找不到名字，另 1 例更容易漏掉。`1 as @x; map(null,@x+1 as @x); @x` 现在得到 2，改后会读到外层的 1。即使没有元素要遍历，[计算实参](README.md#取得回调与执行函数体)这一步仍会执行。保留当前规则，分号只丢弃值，想限制名字时可以直接写出范围。

### 直接把现有程序包起来

从[核验用例](../spec/cases.md)取出语法通过的 315 条源码，外面各加一对花括号。按[块的返回值规则](#分号决定哪一层的结果)和前缀字节数折算，比较返回值、输出和首次错误。第一版把块当成额外一次调用，三条接近工作量上限的格式化用例改报 `Limit`，递归倒数的超限位置也改变了。

改为和顶层共用语句执行逻辑，让块内各项沿用外层的运行深度和剩余额度。分别套一层、套两层、在开头加含多字节字符的注释，普通程序和 `optimized()` 都通过了这 315 条核验。并列 512 条 `1;` 再返回形参也能成功。`{ range(600000); range(600000); }` 则在第二次调用报 `Limit`。语法嵌套仍受[深度限制](../spec/diagnostics.md#深度)，不能据此推断任意深度的程序都可以再加一层。

## 实现与宿主兼容性

### 绑定和静态检查

现有实现已经把名字和运行时的值分开。[读普通名字](../../src/parser.rs)时在[当前作用域](../../src/parser/scope.rs)查最近的绑定，找到后记录对应的位置或已知函数，找不到才记作输入。[创建闭包](../../src/function.rs)时保存需要的值。试验副本只在读完右花括号时恢复外层可见的名字。运行时无须为每个块复制一份名字表，也无须在退出时给外层写回原值。

如果块里只有一个不带分号的表达式，建议保留对字面量和已知函数的识别。试验时把所有块都当成运行时才取得的值，出现了两处差异。

- `2 as @x; fmt({ "%(@x)" })` 原本应像 `fmt("%(@x)")` 一样输出 `"2"`，当成动态模板后却在 `fmt` 报 `Syntax`。保留字面量识别后得到 `"2"`。有前置语句时，`fmt({ 1; "%()" },@x)` 可以显式传值，或写成 `{ 1; fmt("%(@x)") }`，让[引用留在字面量模板中](../functions/fmt.md#模板引用)。
- `if(false,map([],{ (x,y) => @x }),42)` 中的 `map` 需要一元函数。丢失已知函数信息时，错误会被短路隐藏，最后返回 42。保留识别后，静态检查仍在 `map` 报 `Arity`。若有前置语句，如 `map([],{ print(9); (x,y) => @x })`，试验按[计算得到的回调](../functions/higher-order.md#实参和回调何时执行)处理，先打印 9，再报告参数数量错误。

### 落地前需要核对的接口

- TVA `5cd509f` 和现版 hxe 都拒绝 `{1}`、`{ 1; }` 和 `map([2],x=>{ @x+1 as @y; @y*@y })`。试验分别得到 1、`null` 和 `[9]`。花括号只组织计算，[关联列表](README.md#用数组表示关联列表)仍用数组表示。`{x:1}` 不会构造记录。
- 有些形似旧记录的写法恰好能读成表达式。例如 `{"x":"y"}` 在现版报 `Syntax`。试验按[冒号取键](../spec/values.md#关联列表)处理，从文本 `"x"` 取键 `"y"`，执行到这里才报 `Type`。因此 `if(true,7,{"x":"y"})` 会得到 7。要构造记录仍写 `[["x","y"]]`。
- 在副本中跑原测试，13 个 Rust 用例和 2 个[网页断言](../../site/test.mjs)的 `Syntax` 位置发生变化。`{}` 从 `0..1` 移到 `1..2` 的右花括号，`{中:1,中:2}` 从 `0..1` 移到 `1..4` 的第一个裸名字。只在副本里调整这些范围后，原测试通过。正式改动要同步[规范用例](../spec/cases.md#02-文法)和诊断测试。
- [公开语法树](../../src/ast.rs)要区分顶层程序 `1; 2` 与单个复合表达式 `{ 1; 2 }`。试验用 `Expr::Compound(Box<Expr>)` 包住原有程序表示。若采用这个公开变体，穷举匹配 `Expr` 的 Rust 代码要增加处理分支。普通程序和 `optimized()` 都要核对闭包捕获、首次错误、输出和会话回滚。
- [表达式显示](../../src/ast/display.rs)要保留块内的每条语句和结尾分号。按[现有表头规则](../cli/output.md#表头怎样生成)，`{ [1,2] }` 只生成一个列名，数值仍展开成两列。可在块外加 `as [@a,@b]` 提供两个列名。`mutate` 也只认块外的最终绑定。
- [HXS](hosts.md#花括号与复合语句) 已用花括号包围绘图语句，接入时要在正确的语法位置识别表达式，保留内外两层分号。

### GNU Parallel 会改写哪些花括号

GNU Parallel 先处理命令模板，hxe 才能读到源码。用 GNU Parallel `20240222` 和试验版 hxe 运行下面两条命令，分别得到两行 `7`、`8` 和两行 `1`、`1`。

```sh
parallel -k -q hxe -E '{1}' -r {} ::: 7 8
parallel -k -q hxe -E '{ 1 }' -r {} ::: 7 8
```

`{1}` 和 `{-1}` 都会被替换。`{ 1 }`、`{1;}`、`{1;2}` 在这组命令里保持原样。单引号和 `-q` 不能阻止这一步。语言仍应把 `{1}` 和 `{ 1 }` 读成同一个块，建议示例和表达式显示统一在花括号内留空格。

空格只处理眼前这一对花括号。`{ q({1}) }` 里的文本仍会被改写。含模板、正则等任意源码时，把表达式保存在脚本文件中，命令模板只传文件名。下面的两次任务都输出 1。现版 hxe 的文件用法见[与 GNU Parallel 一起使用](../examples/files.md#与-gnu-parallel-一起使用)。

```sh
printf '%s\n' '{1}' > constant.hxe
parallel -k -q hxe -F constant.hxe -r {} ::: 7 8
```

## 其他语言的设计取舍

判断两种块的行为是否相同，可以先看[跨层调用](#用三个数区分三种规则)和[同层绑定](#顺序绑定和递归绑定)时闭包各读到什么，再看[没人读取的初值](#没有读这个名字还要求值吗)是否求值，以及[末尾的分号](#末项分号和空块)是否改变结果。

### 用三个数区分三种规则

先在 `@x` 为 10 时定义 `@before`。进入第一个块，把 `@x` 绑定为 20，调用一次旧函数，再带出一个新函数。最后在另一个块里把 `@x` 绑定为 30，调用带出来的函数。

```text
10 as @x;
(() => @x) as @before;
{
  20 as @x;
  [@before(), () => @x]
} as [@seen, @inside];
[@seen, @x,
 { 30 as @x; @inside() }]
```

结果的三项依次是旧函数 `@before()` 在块里读到的值、离开块后直接读到的 `@x`、新函数 `@inside()` 换个地方调用时读到的值。

| 作用域对照 | 三次读取 |
| --- | --- |
| HelixExpr 草案的块级词法作用域 | `[10,10,20]` |
| 沿用外层作用域（Janet `upscope`） | `[10,20,20]` |
| 动态绑定（Perl `local`） | `[20,10,30]` |

按 HelixExpr 的设计，`@before` 记住了 10，离开第一个块后 `@x` 也仍是 10。`@inside` 记住了 20，即使调用时有另一个值为 30 的 `@x`，它仍然返回 20。**右花括号结束名字的作用域，闭包保存的值可以继续使用。**

第二行里，块外的代码也能直接读到 20。第三行的两个函数分别读到调用时临时换上的 20 和 30。前两行在 HelixExpr `e8b211d` 的两个试验副本中分别跑过，区别只有读完右花括号时是否恢复外层名字。下面的 Janet 和 Perl 程序也能复现这些差异。

### Perl 的 my 和 local

Perl 5.42.0 的 [`do BLOCK`](https://github.com/Perl/perl5/blob/v5.42.0/pod/perlfunc.pod#L2005-L2014) 可以把多条语句放进表达式。先用 [`my`](https://github.com/Perl/perl5/blob/v5.42.0/pod/perlsub.pod#L560-L600) 写一遍，输出 `10,10,20`。

```perl
my $x = 10;
my $before = sub { $x };
my ($seen, $inside) = do {
    my $x = 20;
    ($before->(), sub { $x })
};
print join(",", $seen, $x, do { my $x = 30; $inside->() }), "\n";
```

把第一行换成 `our $x = 10;`，另两处 `my $x` 都换成 `local $x`，输出变成 `20,10,30`。第一处也要改，因为这个例子里 [`local`](https://github.com/Perl/perl5/blob/v5.42.0/pod/perlsub.pod#L893-L912) 临时替换的是包变量。保留第一行的 `my` 会报 `Can't localize lexical variable $x`。

实现上，[`pad_findlex`](https://github.com/Perl/perl5/blob/v5.42.0/pad.c#L1060-L1081) 沿函数定义的嵌套关系寻找词法名字。`local` 则在进入时[保存旧值](https://github.com/Perl/perl5/blob/v5.42.0/scope.c#L331-L344)，退出时[恢复旧值](https://github.com/Perl/perl5/blob/v5.42.0/scope.c#L1152-L1161)。在 `local $x = 20` 后抛出异常，外层接住异常后也读到 10。决定旧函数能否读到 20 的是绑定方式，两段程序都用了同一个 `do`。

### 五个 Lisp 实现怎样划分作用域

Janet 1.43.1 的 [`do` 和 `upscope`](https://github.com/janet-lang/janet/blob/b80a5a9d941028f20b87d22905c2bc8276f6b634/src/core/specials.c#L748-L796) 正好能对照[上表](#用三个数区分三种规则)的前两行。两者都按顺序求值、丢弃中间结果、交回末项。编译 `do` 时建立一层词法作用域，离开时留下结果。`upscope` 直接使用外层。

```janet
(pp (do
  (def x 10)
  (def before (fn [] x))
  (def [seen inside] (do (def x 20) [(before) (fn [] x)]))
  [seen x (do (def x 30) (inside))]))
```

这段得到 `(10 10 20)`。只把里面两处 `do` 换成 `upscope`，得到 `(10 20 20)`。外层仍用 `do`，让 `def` 都是局部定义。

另四个实现也用 10、20、30 做了同一试验。表中把输出统一写成数组。相同的结果可以来自不同的机制。

| 实现 | 得到 `[10,10,20]` 的写法 | 得到 `[20,10,30]` 的写法 |
| --- | --- | --- |
| Clojure 1.12.8 | [`let`](https://github.com/clojure/clojure/blob/252cd3d4efa06f5d9e4086603dbbeef4078c0e13/src/jvm/clojure/lang/Compiler.java#L6955-L6996) 先分析初值，再逐项登记局部名字 | 对声明为 `^:dynamic` 的 Var 用 [`binding`](https://github.com/clojure/clojure/blob/252cd3d4efa06f5d9e4086603dbbeef4078c0e13/src/clj/clojure/core.clj#L1968-L1992)，退出时撤销临时绑定 |
| Common Lisp，SBCL 2.6.0 | 普通词法变量用 [`let` 或 `let*`](https://github.com/sbcl/sbcl/blob/fc9f5a9d14cb923eb31dbe7ef443b134137819d2/src/compiler/ir1-translators.lisp#L827-L875) | 用 `defparameter` 声明特殊变量，再用 `let` [动态绑定](https://github.com/sbcl/sbcl/blob/fc9f5a9d14cb923eb31dbe7ef443b134137819d2/src/compiler/ir1tran-lambda.lisp#L143-L179) |
| Racket CS 8.18 | 在 [`block`](https://github.com/racket/racket/blob/657a006747c199241b2569b56e07f26585eb0437/racket/collects/racket/block.rkt#L11-L34) 内 `define` 一个新的 `x` | 用 `make-parameter` 创建参数对象，通过 [`parameterize`](https://github.com/racket/racket/blob/657a006747c199241b2569b56e07f26585eb0437/racket/collects/racket/private/more-scheme.rkt#L80-L101) 临时改变读取它的结果 |
| PicoLisp 25.12.21 | 用 [`(curry (X) () X)`](https://github.com/picolisp/pil21/blob/1c085ec4b17c726c8eb655d2f55e9815d5a8925b/lib.l#L66-L72) 显式保存 `X`，调用时用 [`job`](https://github.com/picolisp/pil21/blob/1c085ec4b17c726c8eb655d2f55e9815d5a8925b/src/flow.l#L917-L937) 恢复这份环境 | 用 `'(() X)` 作读函数，读到调用时的 `X`。[`let`](https://github.com/picolisp/pil21/blob/1c085ec4b17c726c8eb655d2f55e9815d5a8925b/src/flow.l#L954-L972) 暂存符号旧值，执行完再恢复 |

Clojure 的 [`do`](https://github.com/clojure/clojure/blob/252cd3d4efa06f5d9e4086603dbbeef4078c0e13/src/jvm/clojure/lang/Compiler.java#L6678-L6740) 和 Common Lisp 的 [`progn`](https://github.com/sbcl/sbcl/blob/fc9f5a9d14cb923eb31dbe7ef443b134137819d2/src/compiler/ir1-translators.lisp#L17-L22) 负责依次计算，另用 `let` 引入名字。PicoLisp 的 `let` 会让被调用的函数看到临时值。左栏能读到 10 和 20，靠的是在两个函数里分别列出要保存的 `X`。HelixExpr 的闭包已经能从函数体找出需要保存的名字。

动态绑定适合让一串相互调用的函数临时共用某个设置，例如这次输出采用的单位。如果普通的 `as @price` 也有这种效果，给中间结果取名就可能改变另一个函数读取的价格。HelixExpr 保留 `as` 现有的含义。调用方要指定价格时，可以把它作为实参传入。

### 顺序绑定和递归绑定

连续几条 `as` 语句可以按嵌套的 `let` 理解。每次先在原来的环境里计算初值，再让后面的程序使用新名字。Racket 的 [`let*`](https://github.com/racket/racket/blob/657a006747c199241b2569b56e07f26585eb0437/racket/collects/racket/private/qq-and-or.rkt#L184-L195) 把各组绑定展开为嵌套的 `let-values`。Clojure 的 [`let`](https://github.com/clojure/clojure/blob/252cd3d4efa06f5d9e4086603dbbeef4078c0e13/src/clj/clojure/core.clj#L4527-L4543) 也逐项引入名字。用[同一层里两次绑定](#旧函数会不会读到新值)的两种初值试算，两者都分别得到 `[10,20]` 和 `[10,11]`。

Gleam 1.12.0 的花括号与草案尤其接近。编译器[进入新作用域后按顺序分析块](https://github.com/gleam-lang/gleam/blob/0fd345668f14b82381b4cf650d302c3401b705c4/compiler-core/src/type_/expression.rs#L4415-L4423)，每条 `let` 都[先分析初值，再处理绑定模式](https://github.com/gleam-lang/gleam/blob/0fd345668f14b82381b4cf650d302c3401b705c4/compiler-core/src/type_/expression.rs#L1819-L1842)。

```gleam
pub fn shadow() {
  let x = 10
  let read = fn() { x }
  let x = x + 1
  [read(), x]
}
```

两个后端都得到 `[10,11]`。检查生成的代码，[JavaScript 后端](https://github.com/gleam-lang/gleam/blob/0fd345668f14b82381b4cf650d302c3401b705c4/compiler-core/src/javascript/expression.rs#L213-L229)把两条绑定写成 `x` 和 `x$1`，[Erlang 后端](https://github.com/gleam-lang/gleam/blob/0fd345668f14b82381b4cf650d302c3401b705c4/compiler-core/src/erlang.rs#L65-L87)用 `X` 和 `X@1`。两个版本的 `read` 都引用第一条绑定。编译时区分开这两个名字就够了。

Haskell 也采用词法作用域，绑定也不可变，但[同一个 `let` 中的声明可以互相引用](https://github.com/haskell/haskell-report/blob/f6a7d7328cd9c1452899f7727aa884ff5b1bf8f2/report/exps.verb#L713-L720)。下面两行在 GHC 9.10.3 中分别得到 `[20,20]` 和 `[10,20]`。

```haskell
let x = 10 in let { readOld () = x; x = 20 } in [readOld (), x]
let x = 10 in let readOld () = x in let x = 20 in [readOld (), x]
```

第一行的 `readOld` 从一开始就指向内层的 `x`。第二行把两个定义分到两层，`readOld` 才读到外层的 10。即便只写一个定义，Haskell 的 `let x = x + 1 in x` 中右侧的 `x` 也指向它自己。HelixExpr 需要的是顺序绑定，让 `@x + 1 as @x` 能直接用上一步的值。函数也遵守这条规则，`as @f` 左边的 Lambda 不会自动获得一个指向自身的 `@f`，见[递归写法](../spec/functions.md#用匿名函数递归)。

### 在同一个环境里改写值

JSONata 的[括号块](https://github.com/jsonata-js/jsonata/blob/8be5a9b5156c7daeb6f57da299a92ec3b067d565/src/jsonata.js#L1176-L1189)有自己的环境。哪怕只有一个表达式，`($x:=10; [($x:=20),$x])` 也得到 `[20,10]`。HelixExpr 现有的[分组圆括号](#块的词法作用域)沿用外层作用域。

JSONata [创建函数](https://github.com/jsonata-js/jsonata/blob/8be5a9b5156c7daeb6f57da299a92ec3b067d565/src/jsonata.js#L1705-L1714)时记住环境，[调用](https://github.com/jsonata-js/jsonata/blob/8be5a9b5156c7daeb6f57da299a92ec3b067d565/src/jsonata.js#L1794-L1806)时沿定义处的环境查找。下面两条分别得到 `[10,10,20]` 和 `[20,20]`。

```jsonata
($x:=10; $before:=function(){$x};
 $pair:=($x:=20; [$before(),function(){$x}]);
 [$pair[0],$x,($x:=30; $pair[1]())])
```

```jsonata
($x:=10; $read:=function(){$x}; $x:=20; [$read(),$x])
```

第一条分了层，第二条的两次 `:=` 则写入了[同一个环境里的同一个名字](https://github.com/jsonata-js/jsonata/blob/8be5a9b5156c7daeb6f57da299a92ec3b067d565/src/jsonata.js#L1982-L1996)。函数依旧按词法作用域查找，只是那里存的值变了。Janet 在一个 `do` 里两次写 `def x` 得到 `[10,20]`，改用 `var x` 和 `set x` 得到 `[20,20]`。可见还得单独规定同名绑定会不会改写旧值。

### 让后面的定义在前面就可见

Racket 的 [`block` 支持相互递归的定义](https://github.com/racket/racket/blob/657a006747c199241b2569b56e07f26585eb0437/pkgs/racket-doc/scribblings/reference/block.scrbl#L11-L23)。下面只有内层的一处 `define x`，它的作用域却包括前面的 `read` 函数体。等 `read` 真正被调用时，这个 `x` 已经初始化为 20。

```racket
#lang racket/base
(require racket/block)
(displayln
 (let ([x 10])
   (block
     (define read (lambda () x))
     (define x 20)
     (list (read) x))))
```

它打印 `(20 20)`。把内层改成 `(let* ([read (lambda () x)] [x 20]) (list (read) x))`，就得到 `(10 20)`。这个区别也影响初值。若把 `(define x 20)` 改成 `(define x (+ x 1))`，Racket 会报告读到了还没初始化的 `x`。

HelixExpr 已有[先算左侧再引入名字](../spec/evaluation.md#引入绑定)的规则。按此规则，`10 as @x; { @x + 1 as @x; @x }` 得到 11。去掉外层那条绑定，又没有同名输入，第一次读取 `@x` 就报 `UnknownName`。块里无须预先声明名字，也不能靠下一条同名绑定补上前面缺少的输入。

### 数组元素之间怎样共享名字

沿用[数组里的例子](#数组里的名字能用到哪里)，开始时 `x` 为 10，在第一项里给 11 取名 `x`。HelixExpr 直接绑定得到 `[[11,11],11]`，只用块包住第一项就得到 `[[11,10],10]`。

Elixir 1.18.3 给出了另一种合法的词法规则。`x = 10; p = [x = x + 1, x]; [p, x]` 得到 `[[11,10],11]`。编译器处理[列表元素](https://github.com/elixir-lang/elixir/blob/e35ffc5a903bff3b595e323eb1ac12c4ecd515ad/lib/elixir/src/elixir_expand.erl#L518-L525)和[普通实参](https://github.com/elixir-lang/elixir/blob/e35ffc5a903bff3b595e323eb1ac12c4ecd515ad/lib/elixir/src/elixir_expand.erl#L666-L693)时，每一项都从进入列表或调用时的环境读名字，处理完才[合并新绑定](https://github.com/elixir-lang/elixir/blob/e35ffc5a903bff3b595e323eb1ac12c4ecd515ad/lib/elixir/src/elixir_env.erl#L63-L79)。所以第二项读 10，下一句却读 11。

jq 1.8.1 的 [`as`](https://github.com/jqlang/jq/blob/4467af7068b1bcd7f882defff6e7ea674c5357f4/docs/content/manual/v1.8/manual.yml#L2904-L2919) 也只引入新绑定。`10 as $x | [(($x + 1) as $x | $x), $x] as $p | [$p, $x]` 得到 `[[11,10],10]`。它的[文法](https://github.com/jqlang/jq/blob/4467af7068b1bcd7f882defff6e7ea674c5357f4/src/parser.y#L324-L330)把竖线后的查询作为绑定的作用范围。[编译器](https://github.com/jqlang/jq/blob/4467af7068b1bcd7f882defff6e7ea674c5357f4/src/compile.c#L985-L998)把原输入交给后续查询，所以 `7 | 10 as $x | [., $x]` 得到 `[7,10]`。HelixExpr 的 `as` 自己返回刚命名的值。

### 没有读这个名字还要求值吗

CEL 的 `cel.bind(x, 初值, 结果)` 是可选扩展。[Go 实现](https://github.com/cel-expr/cel-go/blob/114eca5ad73444ab645be93792b3f25a56dd857b/ext/bindings.go#L124-L146)和 [Rust 实现](https://github.com/cel-rust/cel-rust/blob/bf9d201c4d80292872830b5e57a5c0544d9850d9/cel/src/parser/parser.rs#L55-L71)都把它展开为对空列表的推导式。初值中的 `x` 指向外层，新绑定的 `x` 只对结果表达式可见。名字的来源相同，求初值的时机却可以不同。

在两个实现中都启用绑定扩展，注册函数 `tick()`。每调用一次，计数加一并返回 10。每行从零开始计数。

| 输入 | cel-go | cel-rust |
| --- | --- | --- |
| `cel.bind(x, 10, [cel.bind(x, x + 10, x), x])` | `[20,10]` | `[20,10]` |
| `cel.bind(x, tick(), 7)` | 得 7，调用 0 次 | 得 7，调用 1 次 |
| `cel.bind(x, tick(), x + x)` | 得 20，调用 1 次 | 得 20，调用 1 次 |
| `cel.bind(x, 1 / 0, 7)` | 得 7 | 除零错误 |

这里的 [Go 求值器](https://github.com/cel-expr/cel-go/blob/114eca5ad73444ab645be93792b3f25a56dd857b/interpreter/interpretable.go#L1665-L1699)等到使用时才求初值，[Rust 求值器](https://github.com/cel-rust/cel-rust/blob/bf9d201c4d80292872830b5e57a5c0544d9850d9/cel/src/objects.rs#L1544-L1554)先求初值。这组结果只针对所链接的两个版本。

在 HelixExpr 里，[未选中的分支](#什么时候执行块)可以跳过整段。进入块后，每条语句都应当和顶层一样依次执行。`{ print(10) as @x; 7 }` 打印一次 10，返回 7。`{ int("x") as @unused; 7 }` 在 `int` 报 `Type`，到不了 7。不能因为后面没读某个名字就省略这一步。

### 末项、分号和空块

| 写法 | 末项是表达式 | 末尾加分号或块里没有结果表达式 |
| --- | --- | --- |
| HelixExpr 草案 | `{ 1; 2 }` 得 2 | `{ 1; 2; }` 得 `null`，`{}` 报 `Syntax` |
| Perl，标量上下文 | `do { 1; 2 }` 得 2 | `do { 1; 2; }` 仍得 2，`do {}` 得 `undef` |
| JSONata | `(1; 2)` 得 2 | `(1; 2;)` 仍得 2，`()` 在 JavaScript 接口返回 `undefined` |
| Racket | `(block 1 2)` 得 2 | `(block)` 和 `(block (define x 2))` 都得 `#<void>` |
| Janet、Clojure | `(do 1 2)` 得 2 | `(do)` 得 `nil` |
| Common Lisp、PicoLisp | 分别用 `(progn 1 2)` 和 `(prog 1 2)` 得 2 | 空的 `(progn)` 和 `(prog)` 都得 `NIL` |

JSONata [解析括号块](https://github.com/jsonata-js/jsonata/blob/8be5a9b5156c7daeb6f57da299a92ec3b067d565/src/parser.js#L819-L833)时只保留读到的表达式，最后一个分号不会增加一项。HelixExpr 需要保留这个分号，才能区分 `{ 2 }` 和 `{ 2; }`。块沿用[现行程序的文法](../spec/syntax.md#程序)，至少有一个表达式。空块 `{}` 在解析时就报错。

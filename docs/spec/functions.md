# 函数调用、管道与闭包

[规范目录](README.md) · [函数索引](../functions/README.md) · [管道](#管道) · [匿名函数](#lambda-参数) · [命名选项](#声明命名选项) · [闭包](#闭包) · [提取函数](#提取函数时哪些行为会变化) · [递归](#用匿名函数递归) · [函数用例](cases.md#07-函数)

## 调用约定

普通调用把实参写在括号里，例如 `abs(-1)`。管道把左侧的值传给右侧的调用，例如 `-1 | abs()`。两者都得到整数 1。

连续处理同一份数据时，管道能让各步按执行顺序从左到右排列。下面两条命令都先清理文本，再取前五个字符。
`str:substr` 的两个位置参数是清理后的文本和起点 0，选项 `length=5` 指定长度。

```console
$ hxe -E 'str:substr(str:trim("  hello world  "),0,length=5)'
hello
$ hxe -E '"  hello world  " | str:trim() | str:substr(0,length=5)'
hello
```

下面两次调用都把 `@a` 传给 `sum`。把 `sum` 都换成 `count`，两项结果都会从 6 变成 3。[试算](https://wang-q.github.io/helixexpr/#calls)

```helixexpr
[1,2,3] as @a;
[sum(@a), @a | sum()]
```

管道默认把左值传给第一个参数，也可以用 [`_` 指定位置](#管道)。

**位置参数按顺序传，命名选项写在最后。** `window(@xs,2,step=3)` 需要两个位置参数。省略 `step` 时步长为 1。
[函数索引](../functions/README.md)用 `名字=默认值` 标出选项。`...` 表示还能追加位置参数。

选项可换序，名字逐字匹配，每项最多传一次。右侧是普通表达式。`step=3` 不会在调用处绑定 `@step`，有需要可写 `step=3 as @n` 供后续表达式引用。
[匿名函数](#声明命名选项)和[宿主函数](../host/functions.md#宿主的命名参数)都可以声明选项。同名宿主覆盖内置函数时，只用宿主的签名。hxe 和在线演示启用了 [`print` 和 `eprint` 的 `sep`、`end`](../functions/environment.md#输出和返回值)。

**检查签名时，先数位置参数，再按书写顺序核对选项名。** 命名选项不能补足缺少的位置参数。内置函数、宿主函数和用户定义的函数都遵守这条规则。内置[高阶函数](../functions/higher-order.md#实参和回调何时执行)最后核对已知回调的位置形参数量。
静态检查从实参里的调用开始。例如 `window([],1,bad=abs())` 先在 `abs` 报 `Arity`。改成 `abs(-2)` 后，才在 `bad` 报 `UnknownName`。

| 调用 | 检查结果 |
| --- | --- |
| `window(@xs,2,3)` | 多传了一个位置参数，在 `window` 报 `Arity`。要指定步长，写 `step=3` |
| `window(@xs,size=2)` | 只传了一个位置参数，在 `window` 报 `Arity`。窗口宽度应写在第二个位置，改成 `window(@xs,2)` |
| `window(@xs,2,size=2)` | 位置数量正确，但只声明了 `step` 选项，在 `size` 报 `UnknownName` |
| `abs(-2,x=1)` | `abs` 没有声明选项，在 `x` 报 `UnknownName` |

检查能否在执行前完成，取决于何时能确定调用目标。

| 调用目标 | 何时检查 |
| --- | --- |
| 直接调用或管道右侧的短名、全名 | 按[名字空间](#核心和注册表)选定签名，计入管道传入的参数后静态检查 |
| 直接写出的 Lambda、[注册函数值](#注册函数的全名)或直接绑定它们的普通局部名字 | 直接调用或传给内置高阶函数时，执行前检查位置参数数量和调用中写出的选项名 |
| 通过 `as @__name` 保存的函数，或从输入、形参、条件、容器（含数组解构）、调用结果中取得的值 | 直接调用时先检查目标、位置参数数量和选项名，再求显式实参。管道左侧[先于目标执行](#管道)。作为回调传入时按[高阶函数](../functions/higher-order.md#实参和回调何时执行)的输入检查 |

只包住一个已知函数的[块](evaluation.md#复合语句)仍能静态检查。例如 `if(false,map([],{ (x,y)=>@x }),42)` 在 `map` 报 `Arity`。
给块加上前置语句，写成 `{ 0; (x,y)=>@x }`，回调要等块执行后才能确定。这里跳过了 `map`，结果为 42。

**取出内置函数再调用，仍检查已知回调。** `std:map([],std:pow)`、`(std:map)([],std:pow)` 和 `std:map as @m; @m([],std:pow)` 都在执行前报 `Arity`。
从数组中取出高阶函数或回调时，检查留到运行时。例如 `first([std:map])(null,std:pow)` 和 `(std:map)(null,first([std:pow]))` 都返回 `null`，没有数组可遍历。

非函数值报 `Type`，参数数量不合报 `Arity`。命名调用通常先[依次求出实参](evaluation.md#一次求值)，再应用函数规则，即使函数会返回空值也是如此。
内置 `if`、`default` 和[逐项处理与截取](#逐项处理与截取)各有专门的求值规则。无适用的类型组合报 `Type`。空值规则只在明确列出的位置生效。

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

### 调用表达式的结果

在表达式后面接一对括号，会把表达式的值当作函数调用。`first([x=>@x+1])` 返回一个函数，可以继续传入 `2`。
整数和数组都不能调用。乘法要写 `2*(3+4)`，取首项可写 `nth([1,2],0)`。

```console
$ hxe -E 'first([x=>@x+1])(2)'
3
$ hxe -E '2(3+4)'
hxe: Type at bytes 1..2 (Cannot call a value of type int)
$ hxe -E '[1,2](0)'
hxe: Type at bytes 5..6 (Cannot call a value of type list)
$ hxe -E 'if(true,1,2(3+4))'
1
```

上面四条都能通过 `-c`。只有实际执行到调用时才检查目标的类型。
换行也不会结束调用。上一行是 `print(1)`、下一行是 `(print(2))` 时，程序先打印 `1`，再尝试调用整数 `1`，
在第二行的左括号报 `Type`。此时还没求实参 `print(2)`。要打印两行，可以写 `print(1); print(2);`。

## 注册函数的全名

**调用写括号，传递注册函数写全名。** `std` 是默认名字空间。调用 `std:abs(-2)` 可以简写成 `abs(-2)`。要让 `map` 对每个数取绝对值，把 `std:abs` 交给它。`map([-2,3],abs)` 缺少名字空间，`abs(_)` 也不能用来构造函数。

```console
$ hxe -E 'map([-2,3],std:abs)'
2	3
$ hxe -E 'std:range as @f; @f(0,5,step=2)'
0	2	4
```

`len` 和 `std:len` 按[列表项数](../functions/sequences.md#长度和空值)计数，整段文本算一项。`str:len` 属于字符串库，前缀必须保留。`"上海" | str:len()` 和 `"上海" | str:len(_)` 都得到 2。`str:len()` 单独调用缺少参数，报 `Arity`。

函数名决定操作的对象。截取、反转、查找和拼接数组用 `take`、`drop`、`reverse`、`contains` 和 `concat`。处理文本时，给这些名字加上 `str:`。例如 `contains(["上海"],"上")` 找不到这样的数组元素，`str:contains("上海","上")` 能找到子串。
[判空](../functions/sequences.md#is_empty)与计数使用同一单位。`is_empty("")` 为假，`str:is_empty("")` 为真。

[字符串库](../functions/text.md)里的函数在普通调用、管道和函数值中都要写 `str:`。例如 `str:upper("a")` 和 `"a" | str:upper()` 都得 `"A"`，`map(["a","b"],str:upper)` 得 `["A","B"]`。
把任意值转为文本的 `str(x)`、把数组拼成文本的 `join` 和按模板排版的 `fmt` 属于 `std`，调用时可以省略 `std:`。

下面分别数城市和每个城市名里的字。把第二行的 `str:len` 换成 `std:len`，观察 `[2,3]` 怎样变成 `[1,1]`。[试算](https://wang-q.github.io/helixexpr/#count-items)

```helixexpr
["上海","洛杉矶"] as @cities;
[len(@cities), map(@cities, str:len)]
```

调用和传递[日期函数](../functions/datetime.md)都要保留 `date:` 前缀。`date:from_rfc3339(@s) | date:format("%F")` 先读出时刻，再输出 UTC 日期。

[分布](../functions/probability.md)和[统计](../functions/statistics.md)函数同样使用全名。`map([0.25,0.5,0.75],dist:normal_quantile)` 接收默认参数的函数值。固定选项时写 `map(@ps,p=>dist:normal_quantile(@p,mean=10,sd=2))`。

名字空间无需导入，也不会创建同名变量。`map(@times,date:year)` 把取年份的函数传给 `map`。写成 `@date:year` 时，先读变量 `@date`，再取它的[字段](values.md#固定键和动态键) `year`。用 [`import`](libraries.md#库返回什么) 取得的多函数库也按字段取值。

全名可以存进变量、数组或字段，也能从函数返回。`std:abs as @f; @f(-2)` 和 `(std:abs)(-2)` 都得到 2。取函数值时不会调用函数。`type(std:abs)` 得 `"lambda"`，调用和传递时保留位置参数数量与命名选项。

能作为值传递的注册函数有固定的位置参数数量，调用它们时按普通函数值的规则先求实参。下列函数仍可用全名直接调用，单独取值在检查阶段报 `Type`。

| 需要保留的行为 | 写法 |
| --- | --- |
| `if` 和 `default` 的分支求值 | 用 `x=>default(@x,0)` 固定备用值 |
| `fmt` 的模板捕获 | 用 `x=>fmt("%(:.2)",@x)` 指定模板 |
| `concat`、`str:concat`、`min`、`max`、`zip` 的可变位置参数数量 | 用 `(x,y)=>max(@x,@y)` 明确接收两个参数 |

[`str:min` 和 `str:max`](../functions/text.md#strmin-和-strmax) 固定接收两个文本，可以直接传给 `reduce` 和 `scan`。例如 `reduce(["10","2"],"",str:max)` 得 `"2"`。

直接写出的内置调用保留各自的求值规则。通过函数值调用时先取得完整实参，但已知内置映射或截取函数的直接引用和普通局部别名仍可[逐项截取](#逐项处理与截取)。例如 `std:map(@xs,@f) | take_while(@p)` 和 `std:map as @m; @m(@xs,@f) | take_while(@p)` 都能提前停止；给计算结果取名 `map(...) as @ys; @ys | ...` 或从容器动态取函数仍先算出整个数组。

## 核心和注册表

公共核心提供[内置函数](../functions/README.md#内置函数)。普通 `parse` 不读取时钟、工作目录或进程环境，也不产生进程输出。
宿主可以按名字注册函数，声明接受的实参数量或范围。查询签名时不得执行函数，更换注册表后须重新检查调用。

- 普通调用和管道中的短名都先查宿主注册表，再查默认名字空间。显式注册的同名函数采用宿主签名，
  参数数量不符报 `Arity`，不得回退到内置函数。两处都没有这个名字时报 `UnknownName`。
- `std:`、`str:` 和 `date:` 固定查对应的内置函数，宿主不能覆盖或扩展这些名字空间。`date:now` 是唯一例外：只有宿主把全名 `date:now` 声明为零个位置参数且没有命名选项时才启用时钟，注册缺失或签名不符都按未注册处理并报 `UnknownName`。假定宿主的 `len` 总是返回 99，`len([1,2])` 就得 99，`std:len([1,2])` 仍得 2。`std:if` 和 `std:default` 保留短路，`std:fmt` 保留模板捕获。
- 启用 [`probability`](../host/README.md#选择概率和统计函数) 时，`dist:` 和 `stat:` 整个名字空间由内置函数保留。未知成员报 `UnknownName`，不查询宿主。关闭时两个前缀都可注册为宿主函数。该特性不占用 `test:`，也不增加任何短名或 `std:` 别名。
- 其他全名由宿主按完整名字注册。`geo:scale` 与 `scale` 独立查找。只注册短名不会自动产生全名。`print` 等[标准环境](../functions/environment.md)中的函数也不属于 `std:`；除 `date:now` 外，`date:` 中的其他名字也不查询宿主。
- 每处短名或宿主全名独立查询一次。解析 `if` 或 `default` 时在读取实参前选定定义，用同一份答复确定分支作用域和调用目标。
  [静态检查](diagnostics.md#失败阶段)先处理实参里的调用，再检查外层签名。覆盖 `if` 或 `default` 后按普通调用求全部实参，前面实参引入的绑定在后面仍可见。
- 覆盖 `fmt` 后模板只是普通实参。注册函数不能改变保留字、分词、运算符或优先级。
  例如 [`q(1+2)`](syntax.md#文本) 始终为文本，注册 `q` 后可用 `q (1+2)` 调用。
- 实际调用时宿主取得名字和已经算出的实参，返回一个值或一种错误类别。未提供已声明的实现报 `UnknownName`。
  宿主错误指向调用名，求值器不重试。时钟、版本、平台、进程信息及输出见[标准环境](../functions/environment.md)。

## 管道

`a | f(…)` 通常先求左侧的 `a` 一次，再调用右侧的函数。管道的结果就是这次调用的返回值。
按该顺序执行时，左侧失败，右侧不产生任何调用。左侧的其他效果先于右侧的动态调用检查和实参求值。符合[逐项处理与截取](#逐项处理与截取)规则的管道会先准备相关调用，再交替执行它们的回调。

| 右侧调用 | 传参方式 | 等价的普通调用 |
| --- | --- | --- |
| `2 \| pow(3)` | 没有本层的 `_`，自动传入首参 | `pow(2,3)`，得整数 8 |
| `2 \| pow(3,_)` | 有本层的 `_`，只在占位处读左值 | `pow(3,2)`，得整数 9 |
| `2 \| pow(3,2)` | 仍然自动传入首参，实参过多 | `pow(2,3,2)`，检查时报 `Arity` |

连续调用时，每一步都接收上一步的结果。`map` 把位置换算成距离 `[0,3,10]`，所以 `filter` 检查的是距离，留下 `[3,10]`。把 `>=` 换成 `>`，就只留下 `[10]`。[试算](https://wang-q.github.io/helixexpr/#keep-distances)

```helixexpr
180000000 as @start;
[180000000, 180000003, 180000010] as @positions;
@positions
  | map(p => @p - @start)
  | filter(d => @d >= 3)
```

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

`_` 直接占据回调位置时，沿用管道左侧已知的形参数量。`std:pow | map(null,_)` 在 `map` 报 `Arity`。
如果回调还需经过条件选择或从数组取出，例如 `std:pow | map(null,first([_]))`，则按动态回调处理。

`_` 直接写成调用目标时也沿用签名。静态检查只传递左侧已经知道的函数签名，包括直接写出的匿名函数、注册函数值和直接绑定它们的普通局部名字；字段、形参、会话、条件和调用结果中的函数仍按动态目标处理。
检查位置参数数量、选项名和已知回调，错误位置是调用的左括号或选项名。例如 `std:pow | if(false,_(1),0)` 在左括号报 `Arity`，`std:abs | if(false,_(1,bad=2),0)` 在 `bad` 报 `UnknownName`，`std:map | if(true,_(null,std:pow),0)` 报 `Arity`。
命名选项也随签名传递，`std:window | if(true,_([1,2,3],1,step=2),null)` 得 `[[1],[3]]`。对直接匿名函数、内置函数、宿主注册函数值和局部别名都核对合法选项及未知选项；重复选项和选项后再写位置实参仍由语法阶段拒绝。静态检查不执行未选中的分支，也不重复求管道左值。`ast::parse` 仍只检查写法。

管道调用内置 `if` 和 `default` 时也按占位规则传参。`@x | default(9)` 等价于 `@x | default(_,9)`。
`print(9) | default(0,_)` 先打印 9，再返回 0。要延迟打印，写 `0 | default(print(9))`。

内置 `if` 要收到一个条件和两个分支。

| 写法 | 左值怎样传入 |
| --- | --- |
| `true \| if({ 1; 2 },3)` | 作为条件，选中第一个块，得到 2 |
| `0 \| if(true,{ _+1 },3)` | 在选中的块里读到 0，以显式写出的 `true` 为条件，得到 1 |
| `1 \| if({ _; 1 },2)` | 块里的 `_` 已占用左值，调用只收到两个参数，报 `Arity` |

条件直接引入的名字能在两支中使用，写进条件自己的块时则留在块内，见[作用域](evaluation.md#引入绑定)。
即使所有占位符都在未选分支，左侧也已经求值。`int("bad") | if(true,1,_)` 在[选择分支](operators.md#条件选择与短路)前失败。若转换要按条件执行，把它写进对应的分支。

### 调用字段中的函数

[关联列表](values.md#关联列表)里可以存函数。用 `@ops:diff` 取出函数，写 `7 | @ops:diff(2)` 就能把 7 传给它。交换两个实参时，结果从 5 变成 −5。[试算](https://wang-q.github.io/helixexpr/#field-pipe)

```helixexpr
[["diff", (a,b) => @a - @b]] as @ops;
[7 | @ops:diff(2), 7 | @ops:diff(2,_)]
```

1. 先求一次左侧。即使字段不存在，已经发生的输出也会保留。
2. 从引用开始逐个取字段。`@lib:math:diff` 先取 `math`，再取 `diff`。关联列表格式错误时报 `Type`，位置是该步的键名。
3. 检查最后取得的值是否为函数，以及位置实参数量是否正确。缺键得到的 `null` 和其他不可调用的值都报 `Type`，数量不符报 `Arity`，位置是调用的左括号。
4. 按字段中函数自己声明的选项检查名字，再按书写顺序求其余实参并调用函数。同名的注册函数不参与检查。`_` 也可以出现在选项值里。

例如 `print(7) | @ops:diff(print(2))` 会先打印 7。如果找不到 `diff`，不会打印 2。直接写 `@ops:diff(print(7),print(2))` 时先检查目标，找不到就没有输出。参见[核验用例](cases.md#13-字段函数管道)和[查询更新记录的库](../examples/grouping.md#把历史查询放进一个库)。

### 逐项处理与截取

内置 `take_while` 或 `take_until` 可以逐项接收直接相连的内置 `map`、`filter`、`flat_map` 和 `scan` 的输出。上游映射函数和下游截取函数可以直接写出，也可以是对应内置函数的直接引用或沿词法绑定逐级取得的普通局部别名；宿主覆盖的短名按宿主调用处理，`std:` 全名仍指向内置函数。多步相连时，停止后这些步骤都不再处理后续项。截取返回普通数组。
下面三种写法都在得到 2 时停止，结果为 `[1,2]`。

```text
take_until(map([1,2,"bad"],x=>int(@x)),x=>@x==2)
[1,2,"bad"] | map(x=>int(@x)) | take_until(x=>@x==2)
[1,2,"bad"] | map(x=>int(@x)) | take_until(_,x=>@x==2)
```

逐项处理只沿首参相接的调用传递。普通调用、隐式管道首参、仅用一次 `_` 直接填写首参都可以连接。分组用的圆括号和没有末尾分号的单表达式块不影响这样的连接。
两端都要能沿词法绑定确认是对应的内置函数，例如 `(std:map)([1,"bad"],std:int) | take_until(x=>true)`、`std:take_until as @t; map([1,"bad"],std:int) | @t(x=>true)` 和 `std:map as @m; @m as @f; @f([1,"bad"],std:int) | take_until(x=>true)` 都得到 `[1]`。
`as` 绑定计算结果、排序、数据分组、从容器动态选函数、跨越用户函数边界、多次读取同一左值、`take`、`any`、`all` 等调用以及宿主覆盖的调用都照常取得完整实参。用多个 `_` 读取左值也会先得到完整左值。例如 `map([1,"bad"],std:int) as @ys; @ys | take_until(x=>true)` 和 `first([std:map])([1,"bad"],std:int) | take_until(x=>true)` 都在 `std:int` 报 `Type`。

给上述普通调用的 `map(…)` 套一层 `{ map(…) }`，仍能提前停止。若首参写成 `{ 0; map(…) }`，需要先执行完整的块，因而第三项会在 `int` 报错。
回调内使用块并不切断连接，可以写 `map(x=>{ int(@x) as @n; @n*2 })`，让每次处理一项时执行块内的步骤。

1. 先完整求输入数组，再从前到后求各步的其他实参并检查回调值的类型与形参数量。输入为 `null` 时仍求其他实参，跳过运行时回调检查并返回 `null`。空数组仍检查回调。
2. 准备完成后，从第一项开始，处理完一项就把产生的结果传给后一步。`filter` 丢弃的项不传下去。`flat_map` 先求出本次回调的完整返回值，再按顺序传递展开的项。`take_until` 保留停止项，`take_while` 丢弃停止项。
3. 截取在检查当前项后决定是否停止，停止后不再调用上游回调。没有遇到停止项时仍按逐项顺序执行全部回调。没有 `take_while` 或 `take_until` 的普通组合保持各步依次完成的顺序。

通过普通调用或隐式管道把整数 `range`、`window` 或 `zip` 的结果直接传给第一步时，求值器可以先检查完整结果的[工作量和深度](diagnostics.md#资源限制)，再按需取项。第一步使用内置函数的别名时也适用。
例如 `std:map as @m; window([1,2,3],1) | @m([x]=>@x) | take_until(x=>true)` 得到 `[1]`。三个窗口都计入构造开销，只有第一个窗口需要解构。

逐项执行可以改变回调次数、输出顺序和首次错误。先按执行顺序确定首次失败；若失败仍发生在同一次调用的同一处，保留源码标识、字节范围和调用栈，普通程序和 `optimized()` 都要符合这一点。
例如 `std:map as @m; @m([0],x=>item([],0)) | take_until(x=>true)` 在 `item` 报 `Bounds`，不预先调用 `item`；准备谓词本身失败时则先报谓词错误。`std:map as @m; @m([print(1)],first([std:pow]))` 没有截取，仍先打印 1，再在 `std:map` 报 `Arity`；末尾加上 `| take_until(x=>true)` 时保留这个位置和 `@m` 的调用帧。
同一名字随后重新绑定为用户函数时，新的引用进入用户函数体，不再识别为内置别名。

静态调用检查和绑定照常进行。数组字面量中的全部元素仍在遍历之前求值，例如把输入换成 `[1,2,int("bad")]` 会在数组构造时失败。已执行的实参和回调按各自的规则报错。

把管道[提取成函数](#提取函数时哪些行为会变化)时，截取放在函数体内还是调用处，会影响哪些项被检查。

### 直接截取扫描结果

内置 `scan` 遵循上面的[逐项处理与截取](#逐项处理与截取)规则。下面三种写法等价。

```text
take_until(scan(@xs, @initial, @step), @stop)
scan(@xs, @initial, @step) | take_until(@stop)
scan(@xs, @initial, @step) | take_until(_, @stop)
```

先准备扫描输入、初值和步进函数，再求谓词实参一次。每次步进得到的新值立即交给谓词，初值不占一项。
先用 `as` 绑定扫描结果时，会取得完整的扫描数组。两种截取怎样处理停止项，见[提前停止扫描](../functions/higher-order.md#提前停止扫描)。

### 嵌套管道和回调

嵌套管道右侧的占位符属于内层。读取内层左侧时仍处于外层环境。
`10 | max(2 | pow(_,_))` 中内层两个占位符都为 2，外层仍自动传入 10。

块和匿名函数自身都不创建管道。`10 | max({ 2 | pow(_,_) })` 仍得到 10。
改成 `10 | max({ _; 2 | pow(_,_) })` 时，`_;` 已使用外层输入，`max` 只收到一个参数，得到 4。
`[1,2] | map(_,x=>@x+count(_))` 中两个占位符都取外层数组，结果为 `[3,4]`。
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
$ hxe -n email -r Test@Example.COM -E '@email | str:trim() | str:lower() | str:regex_match(".*@.*[.]com$")'
true
$ hxe -E '"1|2|3|4|5" | str:split("|") | map(x => int(@x) * 2) | join("-")'
2-4-6-8-10
```

要同时使用中间结果和最终结果，把 `as` 放在需要保留的那一步后面。`@doubled` 保存的是数组，`@clean` 保存的是还没截短的文本。

```console
$ hxe -E '"1|2|3|4|5" | str:split("|") | map(x => int(@x) * 2) as @doubled; [sum(@doubled),join(@doubled,"-")]'
30	2-4-6-8-10
$ hxe -E '"  hello world  " | str:trim() as @clean; [@clean,str:substr(@clean,0,length=5)]'
hello world	hello
```

怎样把管道结果用于算术或再次绑定，见[管道和绑定](syntax.md#管道和绑定)。遇到类型错误时可以[逐段检查](troubleshooting.md#找到管道中出错的一步)。

## Lambda 参数

`p => @p - @start` 是一个匿名函数，也叫 Lambda。箭头左侧用 `p` [声明形参](syntax.md#名字形参和调用)，右侧用 `@p` 读取本次传入的位置。`@start` 取自外层。
函数体可以是[复合语句](evaluation.md#复合语句)。例如 `map([2,5], x => { @x+1 as @y; @y*@y })` 得到 `[9,36]`。
每次调用都有自己的 `@y`。在 `@y*@y` 后加分号，两次调用都返回 `null`，结果变为 `[null,null]`。

`map` 依次把三个位置传给同一个函数。三次调用共用一个起点，得到 `[0,3,10]`。[试算](https://wang-q.github.io/helixexpr/#map-positions)

```helixexpr
180000000 as @start;
[180000000, 180000003, 180000010] as @positions;
map(@positions, p => @p - @start)
```

也可以给匿名函数取名。下面把求平方的函数括起来，用 `as @square` 保存。内层调用把 3 变成 9，外层把 9 变成 81。[试算](https://wang-q.github.io/helixexpr/#lambda)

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
$ hxe -E 'sort_by(["cherry","apple","pear"],str:len)'
pear	apple	cherry
```

遇到 `Arity`，对照[高阶函数](../functions/higher-order.md#高阶函数)核对回调要接收几个参数。
调用变量里的函数要保留 `@`，`double(3)` 会去查[宿主和内置函数](#核心和注册表)。

### 声明命名选项

把选项写在位置形参之后，用 `=` 给出默认值。下面的换算函数只需要一个位置参数，既能直接传给 `map`，也能在某次调用中单独指定倍率或偏移量。结果是 `[6,12,7,[2,4]]`。[试算](https://wang-q.github.io/helixexpr/#lambda-options)

```helixexpr
((x, factor=2, offset=0) => @x * @factor + @offset) as @scale;
[@scale(3), @scale(3, factor=4), 3 | @scale(offset=1), map([1,2], @scale)]
```

`@scale(3,4)` 报 `Arity`。只有 `factor` 和 `offset` 能按名字传入，位置形参 `x` 可以在定义内改名。只声明选项也可以，例如 `((n=2)=>@n)()` 得 2。无论有几个选项，声明都要写圆括号。

1. 调用者按书写顺序求出全部显式实参，包括选项值。传入 `null`、`[]` 或 `""` 都算已提供。
2. 绑定位置参数，完成[数组解构](#数组形参)。接着按**声明顺序**绑定各选项。已经传入的直接取值，省略的才在这次调用中计算一次默认表达式。即使函数体不读该选项，也要完成这一步。
3. 默认表达式能读定义处的外层名字、本次的位置参数和前面的选项。当前选项和后面的选项此时还未绑定。默认表达式内部用 `as` 引入的名字，只在该表达式中可见。
4. 所有选项绑定成功后才执行函数体。创建闭包、未选中的分支和不发生回调的空数组都不会计算默认值。默认表达式里的静态调用和外部引用仍须通过检查与绑定。

下例的终点默认依赖起点。指定 `start=2` 时，`end` 取 4。第二条命令显式传入空值，跳过本会失败的转换，用 `is_null` 确认结果。

```console
$ hxe -E '((xs,start=0,end=@start+2)=>slice(@xs,@start,end=@end)) as @part; @part([10,20,30,40],start=2)'
30	40
$ hxe -E 'is_null(((x=int("bad"))=>@x)(x=null))'
true
```

如果目标来自输入、数组或字段，执行调用时才能核对它接受的选项。例如 `if(false,0(1,bad=2),42)` 得 42。
把目标换成已知定义，`if(false,((x,n=1)=>@x)(1,bad=2),42)` 在检查时就会在 `bad` 报 `UnknownName`。同一次调用重复写选项，总是在语法阶段报 `Duplicate`。见[核验用例](cases.md#14-命名选项)。

### 数组形参

`[x,y] => @x * @y` 接收一个两项数组，`(x,y) => @x * @y` 接收两个实参。前者可以直接交给 `map`，后者适合接收两个数的调用。参数个数按实参计，每个数组形参只占一个位置。

```console
$ hxe -E 'map([[2,5],[3,7]], [x,y] => @x * @y)'
10	21
$ hxe -E '((x,y) => @x * @y)(2,5)'
10
$ hxe -E 'map([[2,5]], (x,y) => @x * @y)'
hxe: Arity at bytes 0..3
```

先从左到右求完显式实参，再按形参顺序[检查数组并绑定名字](evaluation.md#定长数组解构)，全部成功才计算省略的选项并执行函数体。
`(([x,y],n)=>0)([1],int("bad"))` 中第二个实参先报转换错误。把它换成整数 2，才会在 `[x,y]` 报行宽错误。
回调只检查实际传入的元素。`any([[2,5],[1]], [x,y]=>@x==2)` 在第一行就返回 `true`，不会检查第二行。空数组也不触发解构。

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
要省去临时名字 `@f`，可以直接写 `@ops:add(1)` 或 [`1 | @ops:add()`](#调用字段中的函数)。

调试时，`type(@f)` 得到文本 `"lambda"`。下例先由 `print` 显示函数，再用返回的函数计算 `4 + 1`。

```console
$ hxe -E 'print(x=>@x+1)(4)'
<lambda>
5
```

函数可以[显示成文本](values.md#文本表示)，但含有函数的记录不能[直接比较](operators.md#集合比较)。要按得分排序，用 `sort_by(@rows,r=>@r:score)` 提取能比较的字段。

## 提取函数时哪些行为会变化

**什么时候取出回调？** `map(@xs,@m:f)` 在遍历前取一次字段。`map(@xs,x=>@m:f(@x))` 每处理一项才取一次。假设字段里误存了整数，空数组就能看出区别。

```console
$ hxe -E '[["f",0]] as @m; map([],@m:f)'
hxe: Type at bytes 17..20 (Cannot call a value of type int)
$ hxe -E '[["f",0]] as @m; map([],x=>@m:f(@x))'
[]
```

第一条在 `map` 检查回调时失败。第二条传入的是一元函数，数组为空时函数体不执行。把输入改成 `[1]`，第二条会在 `@m:f(@x)` 的左括号报 `Type`。若输入为 `null`，两条都返回 `null`，只有第一条会读取字段。见[实参和回调何时执行](../functions/higher-order.md#实参和回调何时执行)。

**什么时候计算备用值？** 内置 `default(1,print(9))` 跳过打印。封装成普通函数时，调用者会先求出所有实参。若要按需计算，把备用计算放进零参数函数，在 [`default` 的备用分支](operators.md#选择备用值)调用它。

```console
$ hxe -E '((x,alt)=>default(@x,@alt)) as @fill; @fill(1,print(9))'
9
1
$ hxe -E '((x,alt)=>default(@x,@alt())) as @fill; @fill(1,()=>print(9))'
1
```

**在哪里停止遍历？** 要跳过停止项之后的数据，把[逐项处理和截取](#逐项处理与截取)一起放进函数体，例如 `((xs,read,stop)=>map(@xs,@read) | take_until(@stop))`。若要检查整列，先让函数返回完整的映射结果，再截取。两种写法对坏记录的处理见[历史查询库](../examples/grouping.md#把历史查询放进一个库)。

调用者准备 `@stop` 的时候，函数体内的 `map` 还没有检查 `@read`。若准备谓词会产生输出，而且必须等到 `@read` 通过检查才允许输出，可以把最后一个参数改成零参数函数 `prepare`，在函数体里写 `map(@xs,@read) | take_until(@prepare())`。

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

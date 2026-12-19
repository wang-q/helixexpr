# 判断类型，保留原文

[语言入门](README.md) · [判断类型](#类型判断) · [空字段](#空值和空字段) · [转换数字](#类型转换) · [引号和反斜杠](#文本和转义) · [类型表](../spec/values.md#值的集合)

一笔订单有商品编号 `001`、数量 `5` 和单价 `12.50`。为了保留编号开头的零，只把数量和单价转为数值。
先看怎样辨认类型，再[计算订单金额](#类型转换)。

## 字面量写法

在表达式里把编号写成 `"001"`，引号表示它是文本。去掉引号再试一次，观察开头的两个零。[试算](https://wang-q.github.io/helixexpr/#types)

```helixexpr
[[1,2], "001", 3.14, true, null, -5]
```

方括号里可以混放数组、文本、数字、布尔值和空值。把整组值交给 `map`，让 `type` 逐项返回类型名。

```console
$ hxe -E 'map([[1,2],"001",3.14,true,null,-5],x=>type(@x))'
list	string	float	bool	null	int
```

`[1,2]` 虽然有两个数，在外层仍只占一个位置。想单独改一个值试算，可以从[单行速查](../examples/quick.md#值和类型)里选。

## 类型判断

碰到来源不明的值，先用 `type(@x)` 看实际类型。已经知道要保留什么，就用 `is_` 开头的函数做筛选。
例如下列数据中只有 `1` 和 `2.5` 本来就是数值。`is_numeric` 会跳过看似数字的编号。

```console
$ hxe -E '[1,"001",2.5,null] | filter(x=>is_numeric(@x)) | str()'
[1,2.5]
```

同样可以用 `is_string` 留下文本、`is_list` 找到子数组、`is_bool` 区分 `false` 和 `"false"`。要细分数值，用 `is_int` 或 `is_float`。
`type` 还可以辨认[日期时间](../functions/datetime.md)和[函数值](lambda.md#匿名函数值)。下面的 `now()` 由 hxe 的[标准环境](../functions/environment.md)提供。

```console
$ hxe -E '[type(now()),type(x=>@x),is_numeric("42"),is_numeric(NaN),is_finite(1/0),is_inf(1/0),is_nan(0/0)]'
datetime	lambda	false	true	false	true	true
```

`NaN` 也是数值。需要排除它和无穷时，改用 [is_finite](operators.md#非有限浮点数)。各种判断与类型名的对应关系见[值的集合](../spec/values.md#值的集合)。

## 空值和空字段

`""` 是空文本，`[]` 是没有元素的数组，`null` 表示空值。
试着把最外层的数组交给 `map`，用 `x => is_null(@x)` 检查每项。只有最后一项为真。[试算](https://wang-q.github.io/helixexpr/#empty)

```helixexpr
["", [], null]
```

hxe 单独打印空值和文本 `"null"` 时看起来一样。要看清区别，可以并排显示同一行的两种读法。
左列从 `@0` 按制表符拆出原文，右列取 hxe [准备好的列值](evaluation.md#字段什么时候变成值)。
两边都用 `str` 显示整个数组，保留文本的引号。

```console
$ hxe -r 001,0 -r 002, -r 003,null -E '[str(split(@0,"\t")),str([@1,@2])]'
["001","0"]	[1,0]
["002",""]	[2,null]
["003","null"]	[3,"null"]
```

第二行的末尾有分隔符，第二列为空。第三行写了四个字母。只想给空字段补值时，用 `is_null`。例如给没有邮箱的联系人标注 `no-email`。

```console
$ hxe -n name,email -r Ada, -r Bob,b@example.org -E 'if(is_null(@email),"no-email",@email)'
no-email
b@example.org
```

如果有的行连第二列都没有，直接引用 `@2` 会报 `Bounds`。怎样同时处理缺列和空字段，见[只填空字段，保留零](../cli/recipes.md#只填空字段保留零)。

## 类型转换

回到订单。`split` 拆出来的三项都是文本。保留第一项，把第二项转成整数，把最后一项转成浮点数，再计算金额。

```console
$ hxe -E 'split("001,5,12.50",",") as @fields; [first(@fields),int(item(@fields,1)) * float(last(@fields))]'
001	62.5
```

数组下标从 0 开始，所以 `item(@fields,1)` 取到 `"5"`。如果 hxe 已经把编号读成整数 1，`str(1)` 得到的也只有 `"1"`。
处理文件时可[从原行取回编号](../cli/recipes.md#保留编号开头的零)。

`int` 会舍掉小数部分。需要小数时用 `float`。如果数据用 `"null"` 标记缺失，先[识别缺失标记](evaluation.md#为什么没选中的分支也会报错)，直接转为数字会报 `Type`。

```console
$ hxe -E '[int("-3.8"),float("1.25"),type(1+2.5)]'
-3	1.25	float
$ hxe -E '[type(null),type("null"),type("")]'
null	string	string
```

更多例子见[取整和精度](../functions/numbers.md#int-和-float)。同一段字符写在源码、文本或表格中怎样解释，见[输入和数值转换](../spec/values.md#输入和数值转换)。

### 整数和浮点数

hxe 可能把 `42` 和 `42.0` 都写成 `42`。需要验证整数精度时，把 `type` 放在运算外面，看哪一步开始得到浮点数。

```console
$ hxe -E '[type(42),type(42.0),type(1e6),type(4/2)]'
int	float	float	float
$ hxe -E '[9007199254740993 > 9007199254740992.0,3**34,type(2**63)]'
true	16677181699666569	float
```

第一条里 `4/2` 能整除，类型仍是 `float`。第二条里大整数只比右边的浮点数多 1，直接比较仍能区分。
`3**34` 保留了整数的低位，`2**63` 已超出整数范围。涉及边界时查[算术](../spec/values.md#算术)和[混合数值比较](../spec/values.md#比较)。

## 值和字段

取一个数组中的几项时，可以在最后一对方括号里指定输出顺序。要把多项合成一个字段，可以在筛选和计算后用 `join` 拼接。

```console
$ hxe -E '[1,2,3] as @xs; [first(@xs),last(@xs),item(@xs,1),count(@xs)]'
1	3	2	3
$ hxe -E '[1,2,3] | filter(x => @x > 1) | map(x => @x * 2) | join("-")'
4-6
```

第一条把四个结果写成四列。第二条把 `[4,6]` 写成一列文本 `4-6`。如果要保留数组结构，像前面那样用 [str](../functions/text.md#把值转成文本)。
要用 `price` 和 `qty` 代替下标，见[按键读取订单](associations.md#按固定键读取字段)。

## 文本和转义

要把双引号也写进结果，可以用单引号包住整段文本，如 `'He said "hello"'`。在终端里，外层单引号通常已经留给了 Shell，这时用 `q(...)` 更方便。[试算](https://wang-q.github.io/helixexpr/#quotes)

```helixexpr
q(He said "hello")
```

遇到反斜杠，先看你要的是一个换行符，还是原样的 `\` 和 `n`。前者写 `"\n"`，后者可以写 `q(\n)`。用 `len` 检查长度。

```console
$ hxe -E '[len("\n"),len(q(\n)),q(He said "hello"),q(a\(b\))]'
1	2	He said "hello"	a(b)
```

`q(...)` 用圆括号标出首尾，内容里的圆括号要写成 `\(` 和 `\)`。写匹配模式时可参考[正则里的反斜杠](../functions/regex.md#如何写出反斜杠)，完整转义规则见[文本分词](../spec/syntax.md#文本)。

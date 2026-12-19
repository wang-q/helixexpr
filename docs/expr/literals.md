# 字面量与类型

[语言入门](../LANGUAGE.md) · [列引用和变量](variables.md) · [函数索引](functions.md) · [单行速查](../QUICK.md#值和类型)

## 字面量写法

同一个数组可以保存不同类型的值。下面的 `"001"` 用引号保留开头的两个零。[试算](https://wang-q.github.io/helixexpr/#types)

```helixexpr
[[1,2], "001", 3.14, true, null, -5]
```

| 类型 | 写法 | `type` 返回的文本 |
| --- | --- | --- |
| 整数 | `42`、`-10` | `"int"` |
| 浮点数 | `3.14`、`-0.5`、`1e10`、`Inf`、`NaN` | `"float"` |
| 文本 | `"hello"`、`'world'`、`q(a "quote")` | `"string"` |
| 布尔值 | `true`、`false` | `"bool"` |
| 空值 | `null` | `"null"` |
| 数组 | `[1, "a", null]`、`[]` | `"list"` |
| 匿名函数 | `x => @x + 1`、`(x,y) => @x + @y` | `"lambda"` |

[日期时间](datetime.md)通过 `strptime`、`now` 或宿主输入获得。`type(now())` 返回 `"datetime"`。引号内的日期仍是文本。

## 类型判断

查看具体类型时用 `type`，返回值见[上表](#字面量写法)。只想判断是否属于某个类型时，可用
`is_null`、`is_bool`、`is_int`、`is_float`、`is_string` 和 `is_list`。这六个函数遇到匿名函数都返回 `false`，不执行函数体。
要检查一个值是不是函数，可以写 `type(@x) == "lambda"`。[is_empty](collections.md#lenis_empty-和-contains) 检查内容是否为空，传入函数值会报 `Type`。

`is_finite`、`is_inf`、`is_nan` 分别检查有限数、无穷和 NaN。对非数值输入都返回 `false`，详见[非有限浮点数](operators.md#非有限浮点数)。
`is_numeric` 只对整数和浮点数返回 `true`。例如 `filter([1,"001",2.5,null],x=>is_numeric(@x))`
得 `[1,2.5]`。

```console
$ hxe -E '[type(now()),type(x=>@x),is_numeric("42"),is_numeric(NaN),is_finite(1/0),is_inf(1/0),is_nan(0/0)]'
datetime	lambda	false	true	false	true	true
```

## 类型转换

`int` 将数值向零截断，`float` 转成双精度浮点数，`str` 将值写成文本。算术中的整数和浮点数可混算，数字文本先显式转换。`int("bad")` 报 `Type`，`int(null)` 仍得 `null`。取整和精度见[数值转换](numbers.md#int-和-float)，可接受的数字文本见[输入和数值转换](../spec/03-values.md#输入和数值转换)。

```console
$ hxe -E '[int("-3.8"),float("1.25"),type(1+2.5)]'
-3	1.25	float
$ hxe -E '[type(null),type("null"),type("")]'
null	string	string
```

## 空值和空字段

`""`、`[]` 和 `null` 是三个不同的值。把下面的数组交给 `map`，写成 `map(["", [], null], x => type(@x))`，可以看到三个类型名。[试算](https://wang-q.github.io/helixexpr/#empty)

```helixexpr
["", [], null]
```

hxe 把空字段读为 `null`。从文件读到四个字母 `null` 时，字段的值是文本 `"null"`。直接在表达式里写 `null` 才表示空值。`type(null)` 返回的也是文本，命令行打印文本时不加引号。

| 写法 | 空字段 | 非空字段 `abc` |
| --- | --- | --- |
| `@1 == ""` | `false` | `false` |
| `is_null(@1)` | `true` | `false` |
| `not @1` | `true` | `false` |
| `len(@1)` | 0 | 3 |

```console
$ hxe -n name,email -r Ada, -r Bob,b@example.org -E 'if(is_null(@email),"no-email",@email)'
no-email
b@example.org
```

`default` 也能给空字段提供备用值，但还会替换零和 `false`。若零表示实测结果，使用上例的 `is_null`。

## 文本和转义

单引号和双引号文本识别 `\n`、`\r`、`\t` 和 `\\`，分别表示换行、回车、制表符和反斜杠。要写同种引号，换另一种定界符或使用 `q(...)`。例如 `'say "hello"'` 与 `q(say "hello")` 的值相同。

`q(...)` 直接保留引号与换行，只对圆括号和反斜杠转义。`q(a\(b\))` 得 `"a(b)"`。`q(\n)` 中是反斜杠和字母 n。命令行最外层单引号由 Shell 处理。

保留原文里的双引号可以这样写。[试算](https://wang-q.github.io/helixexpr/#quotes)

```helixexpr
q(He said "hello")
```

紧邻的 `q(` 固定引出文本，`q(1+(2))` 在内层左括号处报 `Syntax`。要写出这段文本用 `q(1+\(2\))`。
若宿主注册了函数 `q`，在名字与左括号之间留空白，写 `q (1+(2))`。详见[文本分词](../spec/01-lexical.md#文本)。

```console
$ hxe -E '[len("\n"),len(q(\n)),q(He said "hello"),q(a\(b\))]'
1	2	He said "hello"	a(b)
```

## 值和字段

数组按写入顺序保存元素。`first`、`last` 取首尾，`item` 从 0 开始取值，`count` 统计元素数。数组可嵌套。`[]` 是空数组，`[null]` 有一个元素。

```console
$ hxe -E '[1,2,3] as @xs; [first(@xs),last(@xs),item(@xs,1),count(@xs)]'
1	3	2	3
$ hxe -E '[1,2,3] | filter(x => @x > 1) | map(x => @x * 2) | join("-")'
4-6
```

要把一行数据放在一起，可以把每个字段写成 `[键,值]`，再把这些数组按原序放进一个数组，称为关联列表。
`[]` 表示没有字段。键写成文本，值可以是空串、`null`、另一个数组或函数。

一条订单的单价是 100、数量是 2。读出这两个键的值，乘积是 200。[试算](https://wang-q.github.io/helixexpr/#order)

```helixexpr
[["price",100], ["qty",2]] as @row;
@row:price * @row:qty
```

输入已经按表头绑定时，仍可直接用 `@id` 取列。

```console
$ hxe -E '[["id","001"],["unit price",3]] as @r; [type(@r),@r:id,@r:"unit price"]'
list	001	3
```

冒号后是固定键，带空格、以数字开头或与保留字同名的键要加引号。按键读取第一个匹配的值。
缺键和键对应的值为 `null` 时都会读到 `null`。要区分两者或使用计算得出的键，见[关联列表](collections.md#关联列表)。

## 整数和浮点数

整数范围是 −9223372036854775808 到 9223372036854775807。纯整数相加、相减和相乘保留整数类型，越界报 `Overflow`。`1.0` 和 `1e0` 是浮点数。hxe 可能把这两个值都打印成 `1`，可用 `type` 区分。

```console
$ hxe -E '[type(42),type(42.0),type(1e6),type(4/2)]'
int	float	float	float
$ hxe -E '[9007199254740993 > 9007199254740992.0,3**34,type(2**63)]'
true	16677181699666569	float
```

混合数值比较保留整数低位。乘方溢出和余数见[算术运算](operators.md#算术运算)，带符号的零、无穷和 NaN 见[非有限浮点数](operators.md#非有限浮点数)。

## 布尔值与匿名函数

布尔字面量只有 `true` 和 `false`。文本 `"false"` 非空，作为条件时为真。完整规则见[逻辑运算](operators.md#逻辑运算)。

匿名函数的参数写在箭头左侧，函数体内用 `@` 引用。`x => @x * @x` 表示一个函数，`(x => @x * @x)(3)` 才调用它。见[匿名函数值](lambda.md#匿名函数值)。

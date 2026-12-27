# 值、类型与转换

[规范目录](README.md) · [类型表](#值的集合) · [转换](#输入和数值转换) · [文本表示](#文本表示) · [按键查找](#关联列表) · [类型用例](cases.md#03-值与类型) · [运算符与条件](operators.md)

## 值的集合

每个值恰有一个类型。`type(x)` 返回下表第一列对应的文本。绑定没有预先声明的类型，
函数调用必须检查实际收到的值。值不可原地修改，产生新数组的操作不影响原值。

| 类型名 | 值域 | 例子 |
| --- | --- | --- |
| `null` | 唯一的空值 | `null` |
| `bool` | 两个布尔值 | `false`、`true` |
| `int` | 有符号 64 位整数，−2⁶³ 到 2⁶³−1 | `-1`、`9007199254740993` |
| `float` | IEEE 754 binary64，包括正负零、正负无穷和 NaN | `-0.0`、`1e3`、`Inf` |
| `string` | 有限的 Unicode 标量序列 | `""`、`"甲"` |
| `list` | 从位置 0 开始的有序异构序列 | `[1,"1",null]` |
| `datetime` | [UTC 时间轴上的时刻](#时间值与-utc)，保留可表示的秒以下精度 | `date:parse("2000-01-01 00:00:00","%F %T")` |
| `lambda` | 函数签名及可调用的实现。匿名函数还保存捕获的外部绑定 | `x=>@x+1`、[`std:abs`](functions.md#注册函数的全名) |

数组可以嵌套，也可以保存函数。`list` 是唯一的容器类型。以下用法都采用同一种数组表示。

| 用途 | 示例 | 读法 |
| --- | --- | --- |
| 序列 | `[100,120,90]` | 按顺序处理一列单价 |
| 定长数据 | `[100,2]` | 用[解构](evaluation.md#定长数组解构)给单价和数量取名，同时检查项数 |
| 记录 | `[["price",100],["qty",2]]` | 用[关联列表](#关联列表)按字段名取值 |
| 字典 | `[["pear",2],["apple",1]]` | 用关联列表按数据中的键查询计数 |

构造、传递、比较和显示数组都不推断键值关系。只有按键访问时才检查键值对的形状。
文本长度和索引均按 Unicode 标量计。组合字符可以占多个位置，不进行大小写折叠或 Unicode 规范化。
源码位置另用 UTF-8 字节计量。

### 类型判断

下面的数组里有一个编号 `"001"`。去掉编号的引号再试，观察开头的两个零。[试算](https://wang-q.github.io/helixexpr/#types)

```helixexpr
[[1,2], "001", 3.14, true, null, -5]
```

把这组值交给 `map`，让 `type` 逐项返回类型名。编号带引号时，第二项的类型为 `string`。

```console
$ hxe -E 'map([[1,2],"001",3.14,true,null,-5],x=>type(@x))'
list	string	float	bool	null	int
```

`is_null`、`is_bool`、`is_int`、`is_float`、`is_string` 和 `is_list` 各自只对同名类型返回真。
`is_numeric` 只对 `int` 和 `float` 返回真，包括[无穷和 NaN](#非有限浮点数)。
这些判断都不转换输入，对非数值执行数值判断得到假。检查函数值时不执行函数体。

下例先筛掉文本编号，再检查不同的数值。`is_numeric` 会保留非有限数。`date:now()` 来自 hxe 注册的[标准环境](../functions/environment.md)。

```console
$ hxe -E '[1,"001",2.5,null] | filter(x=>is_numeric(@x)) | str()'
[1,2.5]
$ hxe -E '[type(date:now()),type(x=>@x),is_numeric("42"),is_numeric(NaN),is_finite(1/0),is_inf(1/0),is_nan(0/0)]'
datetime	lambda	false	true	false	true	true
```

### 空值、空文本和空数组

`""`、`[]` 和 `null` 的类型依次是 `string`、`list` 和 `null`。在方括号后接上 `| map(x => is_null(@x))`，只有最后一项为真。[试算](https://wang-q.github.io/helixexpr/#empty)

```helixexpr
["", [], null]
```

三项在[条件判断](operators.md#真假)中都为假。[`is_empty`](../functions/sequences.md#is_empty) 判断是否为零项，只有 `[]` 和 `null` 为真。空文本占一项，`is_empty("")` 为假，`str:is_empty("")` 为真。
数组里只要有一个元素，即使是 `null`，数组也不再为空。见[怎样区分数组缺失、数组为空和首项为空](../functions/collections.md#数组与空值)。

需要把缺失值当作零项时，显式调用 [`list(x)`](../functions/collections.md#list)。`list(null)` 得 `[]`，`list("")` 得 `[""]`，`list([null])` 保留这一项。

再加一项 `"null"`。它是含有四个字母的非空文本，在条件中为真。用 `type` 和 `is_null` 检查每一项。

```console
$ hxe -E 'map(["",[],null,"null"],x=>[type(@x),is_null(@x)])'
["string",false]	["list",false]	["null",true]	["string",false]
```

在表格中，要区分空字段和写着 `null` 的字段，见[字段转换前后的对照](rows.md#字段什么时候变成值)。

### 时间值与 UTC

`datetime` 表示一个确定的时刻。[按指定格式读取时间](../functions/datetime.md#从文本读出时刻)时，带偏移量的输入换算到 UTC，未指定偏移量的输入直接按 UTC 解释。运行机器的时区不影响[时刻比较](operators.md#比较)、排序和分组。

时间值不保留原始偏移量和当地日期。两条记录可以指向同一时刻，却写着不同的日期。要按[出发地的日期排班](../examples/flights.md#航班跨日和跨周)，应保留原始年月日列。

## 输入和数值转换

同样的字符写成[源码字面量](syntax.md#数字与正负号)、放进引号或从[表格字段](rows.md#字段什么时候变成值)读入，得到的值可能不同。
先看 `010`、`1e2` 和 `null`。后两条命令再加一个空串或空字段。用 [`str`](#文本表示) 显示数组，保留文本的引号和浮点数的小数点。

```console
$ hxe -E 'str([010,1e2,null])'
[10,100.0,null]
$ hxe -E 'str(["010","1e2","null",""])'
["010","1e2","null",""]
$ hxe -r 010,1e2,null, -E 'str([@1,@2,@3,@4])'
[10,100.0,"null",null]
```

源码中的 `null` 是空值。表格中同样四个字母是文本，只有最后的空字段变成了空值。空串直接用作整段源码会报 `Syntax`。
宿主[直接提供的值](../host/README.md#一次绑定多次求值)保留类型。对文本[显式调用 `int`](../functions/numbers.md#int-和-float) 时，`"010"` 和 `"1e2"` 分别得到整数 10 和 100，`"null"` 和 `""` 都报 `Type`。

整数越界也取决于[处理阶段](diagnostics.md#失败阶段)。`9223372036854775808` 作为不带引号的整数在语法阶段报 `Overflow`，作为被引用的表格字段在输入准备阶段报错。文本 `"9223372036854775808"` 本身合法，对它调用 `int` 才会在求值阶段报 `Overflow`。

一笔订单有商品编号 `001`、数量 `5` 和单价 `12.50`。`str:split` 返回三个文本，保留编号，只转换参与计算的两项。

```console
$ hxe -E 'str:split("001,5,12.50",",") as @fields; [first(@fields),int(item(@fields,1)) * float(last(@fields))]'
001	62.5
```

`item(@fields,1)` 取第二项。若编号先被读成整数，`str(1)` 只能得到 `"1"`。文件输入可[从原行取回编号](../examples/fields.md#保留编号开头的零)。

表格字段和接受数字文本的函数使用同一套格式。整段文本须符合格式，不忽略首尾空白。

- 十进制整数文本由可选正负号和一串 ASCII 数字组成。按整数优先读取时，保留整数精度，越界报 `Overflow`。
  `"9223372036854775808x"` 的末尾还有一个字母，整串不构成数字。作为表格字段时保留原文，对它调用 `int` 报 `Type`。
- 浮点文本允许正负号、小数点和十进制指数，小数点两边至少一边有数字。
  另接受忽略 ASCII 大小写的 `inf`、`infinity`、`nan`，可带符号。
  `float(".5")` 产生 0.5，单独把 `.5` 写在源码中则不符合数字词法。

要让数字文本参与[算术](operators.md#算术)，先做转换。`"2"+1` 报 `Type`，`int("2")+1` 得到整数 3。
[下标与数量](../functions/sequences.md#位置与数量)只接受有限的整数值。有小数部分时可以先调用[取整函数](../functions/numbers.md#absceilfloorround-和-sqrt)。

```console
$ hxe -E '[int("-3.8"),float("1.25"),type(1+2.5)]'
-3	1.25	float
```

### 整数和浮点数

hxe 可能把 `42` 和 `42.0` 都显示成 `42`。用 `type` 检查运算结果，`4/2` 即便能整除也得到浮点数。

```console
$ hxe -E '[type(42),type(42.0),type(1e6),type(4/2)]'
int	float	float	float
$ hxe -E '[9007199254740993 > 9007199254740992.0,pow(3,34),type(pow(2,63))]'
true	16677181699666569	float
```

第二条命令先[比较](operators.md#比较)相差 1 的两个数。`pow(3,34)` 保留了整数的低位，`pow(2,63)` 则超出整数范围，按[乘方规则](operators.md#算术)改用浮点数。

### 非有限浮点数

`is_finite` 只对整数和有限浮点数返回真，`is_inf` 判断正负无穷，`is_nan` 判断 NaN。三者对非数值都返回假。
`8/0` 得到无穷 `Inf`，`0/0` 得到 `NaN`。要让结果和原记录一一对应，用 `map` 把非有限值换成 `null`。只关心可用于统计的数值时，用 `filter` 去掉这些项。

```console
$ hxe -E '[8/2,8/0,0/0] as @xs; [@xs,map(@xs,x=>if(is_finite(@x),@x,null)),filter(@xs,x=>is_finite(@x))]'
[4.0,Inf,NaN]	[4.0,null,null]	[4.0]
```

检查 NaN 要用 `is_nan`，因为 `NaN == NaN` 为假。另见[集合比较](operators.md#集合比较)和[统计中的缺省值](../functions/numbers.md#数值与缺省值)。

## 文本表示

- `str` 对文本返回原值，对单独的 `null` 返回空文本，对布尔返回 `"true"` 或 `"false"`，整数用十进制，
  有限浮点使用可往返的十进制表示，整数值可省略小数点，保留负零符号。非有限数分别写作 `Inf`、`-Inf`、`NaN`。
  时间按 UTC 写出，偏移量为 `+00:00`。年份为 0000 到 9999 时采用 RFC 3339 格式，超出四位年份范围时带正负号，可用 [`date:parse(@s,"%+")`](../functions/datetime.md#构造时刻) 读回。
  函数写成 `<lambda>`，不调用其函数体。
- 数组用 `[]`，各项保持原序，用逗号分隔，无额外空白。
  内部空值写 `null`，有限浮点数保留能辨认浮点类型的小数点或指数，文本和时间用双引号。
  双引号和反斜杠前加反斜杠，换行、回车和制表符写为 `\n`、`\r`、`\t`，其余控制字符写为 `\u` 后接四位小写十六进制数。
  嵌套函数仍写 `<lambda>`。这种显示允许非有限数和函数，不能假定它是 JSON 或可重新解析的源码。

函数规则中的“标量文本”指文本、整数、浮点数、布尔值和日期时间按上述规则得到的文本。
空值在[按值比较](operators.md#比较)、[文本比较](../functions/text.md#文本比较)、[序列处理和拼接](../functions/sequences.md)中各有规定。

例如 `str([["z",null],["a",[1,1.0,"1"]]])` 返回的文本内容为 `[["z",null],["a",[1,1.0,"1"]]]`。
数字 `1`、浮点数 `1.0` 和文本 `"1"` 在数组中仍能分辨。下面用 `str` 区分函数和内容恰为 `"<lambda>"` 的文本。

```console
$ hxe -E 'str([x=>1,"<lambda>"])'
[<lambda>,"<lambda>"]
$ hxe -E 'str([["f",x=>1]])'
[["f",<lambda>]]
```

[拼接](../functions/sequences.md#concat)或[格式化](../functions/fmt.md#格式说明符)时，要把数组或函数放进文本，先用 `str` 转换。
例如 `str:concat("x=",str([1,2]))` 得 `"x=[1,2]"`。直接把数组交给 hxe 时，命令还会[把结果分列](../cli/output.md#数组和输出字段)。

## 关联列表

关联列表是由 `[键,值]` 这样的二元数组组成的数组。键必须是文本，值可以是任意类型。空数组也是有效的关联列表。
按键读取时，`assoc` 和 `lookup` 的首参是关联列表，第二个实参是要查找的文本键。固定键还可以用冒号读取。

按键访问时检查这一层的所有项。即使前面已经命中，后面有不合要求的项也报 `Type`。
例如 `[["x",1],[2,3]]:x` 的第二对用了数字键。首参或查找键为 `null` 同样报 `Type`。

按文本键分组的 [group_by](../functions/higher-order.md#group_by) 保证结果是关联列表。[collect_by](../functions/higher-order.md#collect_by) 和 [frequency](../functions/collections.md#frequency) 也返回键值对数组，只有所有键都是文本时才能按名读取。

### 固定键和动态键

`e:k` 按内置 `lookup` 的规则查找固定键，宿主覆盖同名函数不改变冒号的含义。
`@row:price` 在 `@row` 里找键 `"price"`，`@price` 则按[作用域](evaluation.md#名字空间)查找名字。
交换下面两个字段的位置，金额仍是 200。[试算](https://wang-q.github.io/helixexpr/#order)

```helixexpr
[["price",100], ["qty",2]] as @row;
@row:price * @row:qty
```

键里有空格时，用[引号](syntax.md#名字和引用)括起完整的键。

```console
$ hxe -E '[["id","001"],["unit price",3]] as @r; [type(@r),@r:id,@r:"unit price"]'
list	001	3
```

要在运行时选择字段，用 `lookup`。把键按需要的输出顺序放在数组里，就可以先读数量，再读单价。

```console
$ hxe -E '[["price",100],["qty",2]] as @row; ["qty","price"] | map(k=>lookup(@row,@k))'
2	100
```

### 重名键和缺键

按文本原样匹配，区分大小写，不转换数字或规范化 Unicode。若多项匹配，取输入顺序中的第一项。
`assoc` 返回整对，`lookup` 返回其中的值。未命中时两者都返回 `null`。
下面的键 `"x"` 有两项，第一项的值为 `null`，键 `"y"` 则完全缺失。[试算](https://wang-q.github.io/helixexpr/#association-list)

```helixexpr
[["id","001"], ["x",null], ["x",2]] as @r;
"x" as @key;
[@r:id, lookup(@r,@key), assoc(@r,@key), assoc(@r,"y")]
```

结果是 `["001",null,["x",null],null]`。只在缺键时填入 `"missing"`，可以在条件中把 `assoc` 的结果[绑定](evaluation.md#引入绑定)为 `@hit`。命中时用 `last(@hit)` 取出值，只需查一次键。

```console
$ hxe -E 'map([[["x",null]],[]],r=>if(is_null(assoc(@r,"x") as @hit),"missing",last(@hit))) | str()'
[null,"missing"]
```

用 `zip` 把列名和值配成对，重名项仍在原位置。`item(@r,1)` 可以取出第二对。按任务选择[只给缺键的订单补值](../examples/grouping.md#只给缺少数量的订单补一件)或[取出所有同名项](../examples/grouping.md#取出所有同名项)。

```console
$ hxe -E 'zip(["x","x","y"],[1,2,null]) as @r; "x" as @key; [@r:x,lookup(@r,@key),item(@r,1)]'
1	1	["x",2]
$ hxe -E '[["y",null]] as @r; str([@r:y,@r:z,assoc(@r,"y"),assoc(@r,"z")])'
[null,null,["y",null],null]
```

### 读取可缺省的嵌套字段

连续后缀逐层执行。`@r:address:city` 在没有地址时先得到 `null`，再查 `city` 就会报 `Type`。
如果缺地址和缺城市都显示为 `"NA"`，可以分两步[补值](operators.md#选择备用值)。空数组是合法的关联列表，第一步用它代替缺失的地址，第二步给缺失的城市补上显示文本。

```console
$ hxe -E 'str(map([[],[["address",null]],[["address",[]]],[["address",[["city",""]]]],[["address",[["city","北京"]]]]],r=>default(@r:address,[]):city | default("NA")))'
["NA","NA","NA","","北京"]
```

前三条记录依次缺少地址、地址为 `null`、地址中缺少城市。第四条记录的城市是空文本，原样保留。若地址是 `"oops"`，读取 `city` 仍报 `Type`。

如果缺少地址时要跳过查找，可以在条件中给地址[取名](evaluation.md#引入绑定)，只在有地址时查找城市。

```console
$ hxe -E 'map([[["address",[["city","Paris"]]]],[]],r=>if(is_null(@r:address as @addr),null,@addr:city)) | str()'
["Paris",null]
```

这里的 `@addr` 在两个分支中都可见。如果用表达式计算键名，即使记录为空，`lookup([],str(@id))` 仍会计算键。把查找放在 `if` 的未选分支中就能跳过这次计算。要区分缺键与空地址，沿用上面的 `assoc` 写法。
命中、缺键与格式错误见[函数用例](cases.md#07-函数)。处理多笔订单，见[按金额排序和汇总](../examples/grouping.md#关联列表的映射与归约)。

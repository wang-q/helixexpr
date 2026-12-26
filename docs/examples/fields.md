# 清理字段并计算比例

[实例目录](README.md) · [保留前导零](#保留编号开头的零) · [填空值](#只填空字段保留零) · [缺列](#区分缺列空字段和缺失标记) · [核对金额](#逐列核对整数金额) · [同名列](#保留同名列) · [得分率](#计算比例和筛选原行)

第一列是编号，`001` 必须保留三位。第二列是数量，`0` 是有效数据。先看输入是否每行都有两列。

| 输入的样子 | 应当怎样读 |
| --- | --- |
| `001,0` | 保留编号，数量取整数 0 |
| `002,` | 第二列存在，按列取值时得到 `null` |
| `003` | 没有第二列。改用 `@0` 拆出已有字段 |
| `004,NA` | 第二列是文本。只有约定了 `NA` 表示缺失时才替换它 |

在[终端](../cli/README.md#运行第一条命令)里，每个 `-r` 给出一条逗号分隔的记录。换成无表头的 TSV 文件时，去掉所有 `-r` 和对应记录，在命令末尾写文件名或 `stdin`。
如果示例用 `-n` 指定列名，改读带表头的文件时，用 [`-H`](../cli/input.md#表头和分隔符) 代替 `-n` 及其参数。也可以在[浏览器](https://wang-q.github.io/helixexpr/#clean-fields)试算。

## 保留编号开头的零

输入第一列是编号 `001` 和 `007`，第二列是数量。要保留原行并追加一列，使用 `-a`，原编号会保持不变。
如果要在表达式中拼成标签，用 [`--text-column @1`](../cli/input.md#指定文本列) 保留第一列的拼写。

```console
$ hxe -a -r 001,5 -r 007,3 -E '@2 * 2'
001	5	10
007	3	6
$ hxe --text-column @1 -r 001,5 -r 007,3 -E 'fmt("S%(@1) = %()",@2 * 2)'
S001 = 10
S007 = 6
```

[清理文本](../functions/text.md#文本参数的类型)前也要先检查读入类型。编号 `007` 默认读成整数 7。直接调用 `str:trim` 会报 `Type`，再转回文本也找不回开头的零。

```console
$ hxe -n code -r 007 -E 'str:trim(@code)'
hxe: <inline>:1: Type at bytes 0..8
$ hxe -n code -r 007 -E 'str:trim(str(@code))'
7
$ hxe -n code -r 007 --text-column @code -E 'str:trim(@code)'
007
```

`--text-column` 仍把空字段读成 `null`。如果希望空字段得到空文本，写 `str:trim(default(@code,""))`。
如果只要求把编号补足三位，可以直接用 [`fmt("S%(:03)",@1)`](../functions/fmt.md#格式说明符)。

## 只填空字段，保留零

数量为零表示确实测到了零，空字段才表示没有记录。用 [`default`](../spec/operators.md#选择备用值) 只给空字段补值。
`@1 // 99` 只会读第一列，`//` 后面是[行注释](../spec/syntax.md#源码与分词)。只给空值补上 99 要写 `default(@1,99)`，这样也会保留 `false`。

```console
$ hxe --text-column @1 -r 001,0 -r 007, -r 012,23 -E '[@1,default(@2,"NA")]'
001	0
007	NA
012	23
```

同样的办法也能给缺失的邮箱地址填入提示。

```console
$ hxe -n name,email -r Ada, -r Bob,b@example.org -E 'default(@email,"no-email")'
no-email
b@example.org
```

## 把缺失标记换成空值

如果价格用 `NA` 表示缺失，先识别标记，再在另一个分支中调用 `int`。第二条记录的结果是 `null`，因此 hxe 写出一条空白记录。

```console
$ hxe -r 12 -r NA -E 'if(@1 == "NA",null,int(@1))'
12

```

改写成 `int(@1) | if(@1 == "NA",null,_)`，第二行会在 `int` 处报 `Type`。
[管道左侧](../spec/functions.md#管道)先执行，转换失败后就到不了 `if`。
原来的写法只对约定的标记跳过转换。把 `NA` 改成 `oops`，程序仍会报告错误，方便发现录入问题。

## 区分缺列、空字段和缺失标记

有的行只有编号时，即使在 `if` 中判断行宽，直接引用 `@2` 也会在[绑定阶段](../spec/rows.md#表格输入)报 `Bounds`。
可以只读取整行，再用 [`nth`](../functions/collections.md#itemnth-和-replace_nth) 尝试取第二项。这种做法要求字段本身不含制表符，因为 `@0` 会用制表符重连所有字段。下面先看每行缺了什么。

```console
$ hxe -r 001,0 -r 002, -r 003 -r 004,NA -r 005,12 -E 'str:split(@0,"\t") as @fields; nth(@fields,1) as @v; [first(@fields),if(is_null(@v),"missing",if(@v == "","empty",@v))]'
001	0
002	empty
003	missing
004	NA
005	12
```

`str:split` 保留末尾空项。`002,` 的第二项是 `""`，`003` 的第二项不存在，`nth` 返回 `null`。
如果三种缺失都要显示为 `NA`，先用 `default` 将缺列补成空文本，再用 [`str:is_empty`](../functions/sequences.md#is_empty) 判断空字段，单独判断 `"NA"`。
本例的数量是整数。需要保留小数时，把 `int` 换成 `float`。

```console
$ hxe -r 001,0 -r 002, -r 003 -r 004,NA -r 005,12 -E 'str:split(@0,"\t") as @fields; default(nth(@fields,1),"") as @v; [first(@fields),if(str:is_empty(@v) or @v == "NA","NA",int(@v))]'
001	0
002	NA
003	NA
004	NA
005	12
```

在网页上把五行原文放进数组。为了继续做统计，这次将缺失的数量写成 `null`。[试算](https://wang-q.github.io/helixexpr/#clean-fields)

```helixexpr
["001,0","002,","003","004,NA","005,12"]
  | map(line => str:split(@line,","))
  | map(row => [first(@row),
      if(str:is_empty(default(nth(@row,1),"") as @v) or @v == "NA",null,int(@v))])
```

网页示例直接按逗号拆分。hxe 已把内联记录拆成字段，再用制表符拼成 [`@0`](../cli/input.md#字段转换)。
`as @v` 写在条件中，后面的比较和转换都能[读到它](../spec/evaluation.md#引入绑定)。

第一项是 `["001",0]`，中间三项保留各自的编号，数量都是 `null`，最后一项是 `["005",12]`。
在网页程序末尾接上 `| map(row=>last(@row)) | mean()`，就能只对数量求平均。
[`mean`](../functions/numbers.md#sum-和-mean) 跳过三个空值，保留零，按 `(0 + 12) / 2` 得到 6。

## 逐列核对整数金额

每条记录有一个编号和五笔以分为单位的金额。录入错误要标出具体位置，同一行的其他金额和下一行仍要处理。约定空字段和 `NA` 表示缺失，金额只能写成带可选正负号的十进制整数。[试算](https://wang-q.github.io/helixexpr/#check-amounts)

```helixexpr
(s => if(str:is_empty(default(@s,"")) or @s == "NA", ["missing",null],
  if(not str:regex_match(@s, "\\A[+-]?[0-9]+\\z"), ["format",null], {
    str:regex_replace(@s, "\\A[+-]?0*", "") as @digits;
    if(str:starts_with(@s, "-"), "9223372036854775808", "9223372036854775807") as @limit;
    if(str:len(@digits) > 19 or (str:len(@digits) == 19 and str:gt(@digits,@limit)),
      ["range",null], ["ok",int(@s)])
  }))) as @cents;
[
  ["001",["0","","bad","9223372036854775808","42"]],
  ["002",["+0012","NA","1.5","-10","5"]]
] | map([id,fields] => [@id,map(@fields,@cents)])
```

`001` 这行的五项依次是有效的 0、缺失、格式错误、整数越界、有效的 42。`002` 照常处理，`+0012` 转为 12，`1.5` 标为格式错误。先去掉符号和前导零，比较十进制位数。位数与边界相同时用 [`str:gt`](../functions/text.md#文本比较) 按文本比较，这样无需用浮点数估算是否越界。最小整数的绝对值比最大整数大 1，所以负号单独决定边界。

处理同样六列的 TSV 时，用 [`--text-column`](../cli/input.md#指定文本列) 把编号和金额都指定为文本。在 hxe 脚本中保留 `@cents` 定义，将后面的数组和映射换成 `str([@1,map([@2,@3,@4,@5,@6],@cents)])`，每行输出一组带状态的结果。hxe 会把真正的空字段准备为 `null`，这里和网页中的空文本都得到 `missing`。汇总前应先查看 `format` 和 `range`，免得误把坏金额当作没有交易。

## 保留同名列

一张联系人表里有两个 `name` 和一个 `email`。要同时取出两个名字，先[按位置取列](../cli/input.md#列名重名或以双下划线开头)。下面用 `str` 显示取出的值，其中邮箱为 `null`。

```console
$ hxe -n name,name,email -r A,B, -E 'str([@name,@2,@email])'
["A","B",null]
```

如果还要把整条记录传给函数，用 [`zip`](../functions/collections.md#zip) 把表头和值配成[关联列表](../spec/values.md#关联列表)。这样两个 `name` 都会保留。

```console
$ hxe -n name,name,email -r A,B, -E 'zip(["name","name","email"],[@1,@2,@3]) as @r; str([@name,@r:name,item(@r,1),assoc(@r,"email"),assoc(@r,"missing")])'
["A","A",["name","B"],["email",null],null]
```

`@name` 和 `@r:name` 都读到第一个名字 `A`。`item(@r,1)` 取出第二对，名字是 `B`。
`assoc` 能区分末尾的空字段和不存在的列，前者得到 `["email",null]`，后者得到 `null`。
要按键取出全部名字，见[取出所有同名项](grouping.md#取出所有同名项)。

## 计算比例和筛选原行

现在每行有三列，依次是编号、得分和满分。给每人保留一行，得分为零要写成 `0.0%`。
满分必须大于零，得分和满分都必须是有限数。任一条件不成立就写 `NA`。

```console
$ hxe -r 001,8,10 -r 007,0,10 -r 009,,0 -r 011,NA,10 -r 013,5,0 -E 'is_finite(@2) and is_finite(@3) and @3 > 0 as @ok; [first(str:split(@0,"\t")),if(@ok,fmt("%(:.1)%%",100*@2/@3),"NA")]'
001	80.0%
007	0.0%
009	NA
011	NA
013	NA
```

条件通过后才做除法。`%(:.1)` 显示一位小数，`%%` 写出百分号，见[格式化](../functions/fmt.md#占位符)。

只想保留得分率超过八成的原始记录时，把同样的检查写进筛选条件。下面只给出得分和满分两列，用 [hxe 的 `-f`](../cli/README.md#filter-保留原行) 保留通过筛选的原行。

```console
$ hxe -n score,total -r 81,100 -r 80,100 -r 8,0 -r 8, -r NA,10 -fE 'is_finite(@score) and is_finite(@total) and @total > 0 and @score / @total > 0.8'
81	100
```

第二行刚好八成，后三行各有一个字段不满足计算条件。只有第一行通过筛选。

如果还要累计符合条件的值，见[只累计达标行](totals.md#只累计达标行)。

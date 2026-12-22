# 词法与文法

[规范目录](README.md) · [词法](#源码与分词) · [文本](#文本) · [程序文法](#程序) · [优先级表](operators.md#分组规则) · [词法用例](cases.md#01-词法) · [文法用例](cases.md#02-文法)

`1.5` 是一个数，`-2**2` 中的负号作用于整个乘方。前者取决于怎样分词，后者取决于怎样分组。
要查名字读到哪个值或先执行哪一步，见[绑定与求值](evaluation.md)。

## 多步计算和注释

在程序顶层，表达式后加 `;` 就构成一条**语句**。每条语句都求值一次，保留绑定和宿主调用的效果，丢弃表达式的值。
一个不带分号的**结果表达式**可以单独构成程序，也可以写在所有语句之后。它的值就是程序的返回值。如果程序只包含语句，[执行成功后没有返回值](evaluation.md#一次求值)。

下面返回整数 `3`。试着在末尾加上 `;` 再运行，减法仍会执行，网页的 Result 区会显示 `No result`。[试算](https://wang-q.github.io/helixexpr/#offset)

```helixexpr
180000003 - 180000000
```

一行可以写多条语句，一条语句也可以跨行。`//` 引出行末注释，文本和注释里的分号都不结束语句。
把下面四行保存为 `invoice.hxe`，执行 `hxe -n price,qty,tax -r 10,5,0.1 invoice.hxe`，得到 `55.00`。

```text
@price * @qty as @subtotal;
// Round only for display.
@subtotal * (1 + @tax) as @total;
fmt("%(@total:.2)")
```

这里给小计和含税总额分别[取名](evaluation.md#引入绑定)，只在最后显示时才[指定两位小数](../functions/fmt.md#金额保留两位小数)。
若只想打印金额，可以把最后一行改为 `print(fmt("%(@total:.2)"));`。这时程序有三条语句，只有 `print` 写出一行。
把脚本用于多份文件，见[顺序执行与多文件](../cli/input.md#顺序执行与多文件)。

## 源码与分词

输入是 UTF-8 编码的 Unicode 标量序列。字节位置以提交给引擎的整个字符串为准。
解析前不得清除首尾空白、转换换行或规范化 Unicode。文本和名字按照原标量序列比较。

从左向右分词。词之间允许任意数量的 Unicode 空白（`White_Space`）。
两个相邻的斜杠 `//` 在词的起点开始一条注释，直到换行符 LF 或输入结束。
空白和注释不产生语法节点。换行不能代替分号。`#` 不引出注释。
文本和引号名字内部的空白、换行和 `//` 都是内容。

下面的 EBNF 中，双引号标记固定串，单引号也可标记含双引号的固定串。
方括号表示可选，花括号表示重复零次或多次，圆括号用于分组，竖线分隔选择。
`? … ?` 是用文字说明的字符集合。固定串中的反斜杠只代表反斜杠。
词法产生式内部不跳过空白。符合多字符符号时取完整符号，名字、数字和列号分别取最长合法串。

```ebnf
Digit      = "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" ;
Digits     = Digit { Digit } ;
Exponent   = ("e" | "E") [ "+" | "-" ] Digits ;
Number     = Digits [ "." Digits ] [ Exponent ] ;
NameStart  = "_" | ? Unicode Alphabetic ? ;
NamePart   = NameStart | ? Unicode Nd、Nl 或 No ? ;
Name       = NameStart { NamePart } ;
Reserved   = "true" | "false" | "null" | "Inf" | "NaN"
           | "not" | "and" | "or" | "as" ;
Identifier = ? Name 去掉恰好等于 Reserved 的名字 ? ;
Quoted     = "'" { ? 除单引号外的标量 ? } "'"
           | '"' { ? 除双引号外的标量 ? } '"' ;
QText      = "q(" { QChar } ")" ;
QChar      = "\" ("(" | ")" | "\") | ? 除圆括号与反斜杠外的标量 ?
           | ? 后面不接圆括号或反斜杠的反斜杠 ? ;
NamedRef   = "@" Name ;
Reference  = NamedRef | "@" Digits | "@" Quoted ;
Symbol     = "++" | "--" | "**" | "==" | "!=" | "<=" | ">=" | "=>"
           | "+" | "-" | "*" | "/" | "%" | "<" | ">" | "|"
           | "(" | ")" | "[" | "]" | "," | ":" | ";" ;
```

## 名字和引用

名字区分大小写。首字符可以是下划线或 Unicode 字母，后续还允许数值字符。
`价格2` 是一个名字。`2` 只能用作数值、列号或引号内的名字。关键字按完整单词识别，
`notable` 与 `not` 不同。`eq ne lt le gt ge` 只在中缀比较的位置充当运算符，
`if` 是一个可调用的名字。单独的 `!`、`=` 和 `$` 不能构成运算符。
花括号不属于表达式符号。在文本、引号名字和注释中可以写花括号，`fmt` 另按[模板规则](../functions/fmt.md#格式模板)解释文本。

`@` 紧接名字、列号或引号名字。`@true`、`@as` 与 `@_` 都有效。
`@` 后的名字不排除保留字。`@0` 引用[整行](rows.md#表格输入)，其余列号从 1 起，不能有前导零。
列号后紧邻名字字符时整个写法非法，例如 `@1and true`。列号超过[目标平台的索引范围](diagnostics.md#索引范围)时报告 `Overflow`，
能表示但不在输入范围内时在绑定阶段报告 `Bounds`。引号名字与冒号后的引号键去掉外层引号，
内部不做转义替换。`@"01"` 按名字查找，`@01` 报 `Syntax`。

建议给单词运算符和 `as` 两边留空格。`1and true` 可以拆成数字 `1`、`and` 和 `true`，
`trueand 1` 中的 `trueand` 和 `1or0` 中的 `or0` 却各是一个完整名字。列号后也要留空格，写成 `@1 and true`。

把[计算位置差的回调](functions.md#lambda-参数)中的 `@start` 改成 `@起点`，三次减法仍读到同一个数。

```console
$ hxe -E '180000000 as @起点; [180000000,180000003,180000010] | map(p=>@p-@起点)'
0	3	10
```

## 数字与正负号

整数和浮点数字面量都从 ASCII 数字开始。整数用十进制，允许前导零。
小数点两侧必须有数字，指数必须完整。`.` 不能单独作运算符。`1.`、`.5` 和 `-1.abs()` 都在点号处报 `Syntax`。
对负数取绝对值，写 [`abs(-1)` 或 `-1 | abs()`](functions.md#调用约定)。带点的列名可以写成 `@"unit.price"`。
含小数部分或指数的数按二进制 64 位浮点数转换，`1e999` 得正无穷。
`Inf` 和 `NaN` 也表示浮点值。`inf` 和 `nan` 不是字面量。

指数之外，`++` 和 `--` 各识别为一个保留符号，在表达式中报告 `Syntax`，范围覆盖两个字符。
连续使用两个 `+` 或两个 `-` 运算符时须用空白分隔。其余 `+` 和 `-` 各自成词。整数的正值最大为 9223372036854775807。
只有当一元负号的直接操作数是数值恰为 9223372036854775808 的十进制整数词时，
两者合成最小整数。先按[乘方和前缀](operators.md#乘方和前缀)确定直接操作数，再检查范围。
`-9223372036854775808` 有效。`-(9223372036854775808)` 中的括号要求先读取内部正整数，报 `Overflow`。

## 文本

单引号与双引号文本均在下一个同种引号处结束。定界之后才替换 `\n`、`\r`、`\t`、`\\` 和反斜杠后面的另一种引号。
反斜杠不能让同种引号越过词的结束位置。未列出的组合保留两个字符，末尾单独的反斜杠原样保留。
含同种引号的文本可以换用另一种定界符，或写成 `q(...)`。

在词的起点紧邻的 `q(` 总是开始文本。读到第一个未转义的 `)` 结束。
`\(`、`\)`、`\\` 分别产生一个左括号、右括号、反斜杠。其余组合原样保留。
未转义的内层 `(` 报 `Syntax`，缺少结束符在输入结束处报 `Syntax`。
`q(2)` 表示文本 `"2"`。`q (2)` 中的空格把名字和左括号分开，表示用参数 `2` 调用函数 `q`。
HelixExpr 没有名为 `q` 的内置函数。宿主未注册时，`q (2)` 在检查阶段报 `UnknownName`。
即使宿主注册了同名函数，紧邻的 `q(` 也始终按文本分词。
`@q(3)` 的第一个词是 `@q`。`seq(3)` 的名字是 `seq`，都不含 `q` 文本词。
冒号后也按同一规则分词。`@r:q(2)` 中的 `q(2)` 是文本，不能作键。要调用键 `q` 下的函数，写 `@r:"q"(2)` 或 `@r:q (2)`。

在 Shell 里，外层单引号通常已经留给了整条表达式。要在输出中保留双引号，可以用 `q(...)`。[试算](https://wang-q.github.io/helixexpr/#quotes)

```helixexpr
q(He said "hello")
```

比较 `"\n"` 和 `q(\n)` 的长度，前者是一个换行符，后者保留反斜杠和字母 n。另见[正则里的反斜杠](../functions/regex.md#如何写出反斜杠)。

```console
$ hxe -E '[len("\n"),len(q(\n)),q(He said "hello"),q(a\(b\))]'
1	2	He said "hello"	a(b)
```

## 程序

以下 EBNF 沿用[分词规则](#源码与分词)中的记号。终结符是完整的词，词之间忽略空白与注释。
起点是 `Program`，必须读完所有词。`Expression` 在实参、集合元素、函数体和显式分组内重新开始。
产生式、[运算符的分组规则](operators.md#分组规则)和下文的上下文限制共同确定唯一的解析结果。

```ebnf
Program    = { Statement } Expression
           | Statement { Statement } ;
Statement  = Expression ";" ;
Expression = Or { Pipe } [ "as" Target { Pipe } ] ;
Target     = NamedRef | "[" NamedRef { "," NamedRef } "]" ;
Pipe       = "|" (Identifier | Reference) Arguments ;
Or         = And { "or" And } ;
And        = Relation { "and" Relation } ;
Relation   = Sum [ Compare Sum ] ;
Compare    = "==" | "!=" | "<" | "<=" | ">" | ">="
           | "eq" | "ne" | "lt" | "le" | "gt" | "ge" ;
Sum        = Product { ("+" | "-") Product } ;
Product    = Signed { ("*" | "/" | "%") Signed } ;
Signed     = ("+" | "-") Signed | Power ;
Power      = Postfix [ "**" Signed ] ;
Postfix    = Primary { Suffix } ;
Suffix     = Arguments | ":" Field ;
Primary    = Literal | Reference | Identifier Arguments | Placeholder
           | "(" Expression ")" | Array | Lambda | "not" Relation ;
Literal    = Number | Quoted | QText | "true" | "false" | "null" | "Inf" | "NaN" ;
Array      = "[" [ Elements ] "]" ;
Field      = Identifier | Quoted ;
Arguments  = "(" [ Elements ] ")" ;
Elements   = Expression { "," Expression } ;
Lambda     = (Param | "(" [ Params ] ")") "=>" Expression ;
Params     = Param { "," Param } ;
Param      = Identifier | "[" Identifier { "," Identifier } "]" ;
Placeholder = "_" ;
```

每条语句都必须有表达式。`;1`、`1;;` 和 `1;;2` 均报 `Syntax`。
语句只出现在程序顶层。分组、实参、数组元素和 Lambda 体只接受表达式，`(1;)`、`(1;2)`、`is_null((1;))` 和 `[1;]` 均报 `Syntax`。
在 `x => @x + 1;` 中，分号结束的是包含整个 Lambda 的语句。函数体仍是 `@x + 1`。
空程序、空分组、空实参位和尾逗号也报 `Syntax`。
数组字面量和实参列表可以为空。[定长数组解构](evaluation.md#定长数组解构)的方括号中至少写一个名字，只拆一层，不接受嵌套目标、默认值或剩余项。
[关联列表](values.md#关联列表)沿用 `Array`，键和值都是表达式，允许重名。

`Relation` 对应[比较](operators.md#比较)，`Signed` 和 `Power` 共同确定[负号与乘方](operators.md#乘方和前缀)的相对位置。

### 名字、形参和调用

- 看见左括号时，若其配对右括号后是 `=>`，则括号内必须是形参列表，否则按分组读取。
  `x=>@x` 和 `(x)=>@x` 等价。零个或多个形参必须加圆括号。形参不带 `@`，引用时带 `@`。
- 配对的右方括号后紧跟 `=>` 时，方括号声明一个数组形参。`[x,y]=>@x*@y` 和 `([x,y])=>@x*@y` 等价。
  `(acc,[x,y])=>@acc+@x*@y` 声明两个形参。没有箭头的 `[@x,@y]` 在表达式中是数组字面量。
- 同一个 Lambda 的所有形参共用一组名字。`([x,y],x)=>0` 在第二个 `x` 报 `Duplicate`。
  方括号内的 `_` 是普通名字，`[_,y]=>@_+@y` 有效，`[_,_]=>0` 重名。
- 箭头右侧尽量读到本层表达式结束，包括管道与绑定。`x=>@x as @v` 在函数体内绑定。
  给函数值命名写 `(x=>@x) as @v`。`x=>y=>@x+@y` 是返回另一函数的函数。
- 裸名字只能引出调用、单形参函数或处在文法指定的名字位置。`f(3)` 和 `@f(3)` 的[名字来源](evaluation.md#名字空间)不同。
  后缀可以连续使用，如 `first(@fs)(3)`。换行后紧接的左括号也会[调用上一行的结果](functions.md#调用表达式的结果)。
  按下标取元素用 `item` 或 `nth`。按固定键查找用冒号，后接标识符或引号名字，
  例如 `@r:x`、`@r:"unit price"`、`@r:"null"`。动态键写 `lookup(@r,@key)`，`@r:@key` 报 `Syntax`。
- `_` 在某一管道的右侧实参表达式中单独作为操作数时指代最近的管道输入，
  优先于同名裸调用或单形参简写。在此位置声明下划线形参可写 `(_)=>@_`。
  在管道右侧实参之外，`_` 可用作普通标识符，但不能单独作操作数。`@_` 始终是引用。

### 管道和绑定

管道右侧只允许一个写明实参列表的调用。何时插入首参由[管道的占位符](functions.md#管道)决定。`1 | abs() | str()` 有效。
要对整个管道结果施加更高优先级的操作，写 `(1 | abs()) + 1` 或 `(@rows | first()):price`。
`as` 后写一个名字 `@x`，或一组按位置绑定的名字 `[@x,@y]`。每个名字都要带 `@`，不能用列号或引号名字。
同一次绑定中第二次出现同名目标时报 `Duplicate`，范围包含它的 `@`。再次绑定可以遮蔽旧值。
绑定后还能继续接管道，但必须先分组或另起顶层表达式才能再次绑定。
`(1 as @x) as @y` 有效，`1 as @x | abs() as @y` 报 `Syntax`。
括号重新开始语法层次，名字的可见性见[引入绑定](evaluation.md#引入绑定)。

第一条命令把两个调用从左到右串起来。第二条给整个管道的结果加一，去掉括号就会在 `+` 处报 `Syntax`。

```console
$ hxe -E '"  abc " | trim() | upper()'
ABC
$ hxe -E '(-2 | abs()) + 1'
3
```

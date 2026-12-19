# hxe 命令行手册

hxe 可以计算一条[表达式](LANGUAGE.md)，也能把同一段脚本应用到表格的每一行。只运行可信脚本，本机标准环境允许读取工作目录和环境变量。

## 运行第一条命令

在仓库根目录构建，以下命令适用于 Bash。把编译目录放到当前终端的 PATH 后，整本手册都可以直接调用 `hxe`。后面的 `$` 是提示符，复制时省略。

```sh
cargo build --locked -p hxe
export PATH="$PWD/target/debug:$PATH"
hxe -E '2 as @x; @x * 3'
```

结果是 6。命令行参数见 `hxe --help`，表头选项见 `hxe --help-headers`，语法速查见 `hxe --help-expr`。`-h` 显示简短帮助，`-V` 或 `--version` 显示版本。
显示帮助或版本前仍会检查选项。`hxe --help --bad` 和 `hxe -V -m bad` 都报告参数错误并返回 2。

```console
$ hxe -E '2 + 3 * 4'
14
$ hxe -n price,qty -r 100,2 -E '@price * @qty'
200
$ hxe -n name -r alice -E '@name | trim() | upper()'
ALICE
$ hxe -n score -r 65 -r 70 -E 'if(@score >= 70,"pass","fail")'
fail
pass
```

## 从 Perl 单行命令出发

hxe 的设计起点是反复使用 `perl -nla -F'\t'` 处理 TSV。逐行读取、去掉行尾、按制表符拆列和按行输出都是常规工作。给出数据源后，用户只需描述要保留的列和计算方式。

下面两条命令都保留第一列样本名，计算第二列和第三列的乘积。示例假定样本名是普通文本，后两列是整数。

```sh
printf 'A\t3\t4\nB\t2\t5\n' | perl -nla -F'\t' -e 'print join("\t", $F[0], $F[1] * $F[2])'
printf 'A\t3\t4\nB\t2\t5\n' | hxe -E '[@1, @2 * @3]' stdin
```

两条命令的输出相同。

```tsv
A	12
B	10
```

Perl 的字段数组从 0 开始。hxe 的列号从 1 开始，`@0` 表示整行。顶层数组直接输出为多列。hxe 保留行末空字段的位置，引用空字段得到 `null`。取列会推断类型，保留前导零的方法见[字段转换](#字段转换)。

将数据通过管道送入时，在数据源位置写 `stdin`。下面只有第二行满足条件。

```sh
printf 'a\t3\nb\t7\n' | hxe -fE '@2 > 5' stdin
```

## 用同一张表比较五种模式

以下命令直接读取仓库里的 [diamonds.tsv](data/diamonds.tsv)。样例保留原教材的克拉、切工和价格三列，使用三条教学数据。所有例子都在仓库根目录运行。

```tsv
carat	cut	price
1.2	Premium	2880
0.8	Ideal	2000
1.5	Premium	3600
```

| 模式 | 短开关 | `-m` 参数 | 对原行的处理 |
| --- | --- | --- | --- |
| eval | 默认 | `eval` 或 `e` | 只写结果 |
| extend | `-a` | `extend` 或 `a` | 在原行末尾追加结果 |
| mutate | `-u` | `mutate` 或 `u` | 替换已有列 |
| skip-null | `-s` | `skip-null` 或 `s` | 跳过空值，其余只写结果 |
| filter | `-f` | `filter` 或 `f` | 条件为真时写原行 |

四个短开关和 `-m/--mode` 互斥，重复指定同一模式也返回 2。组合短选项时，把取值的选项放在最后。例如 `-HaE` 等同于 `-H -a -E`。

### eval 计算新行

取出切工，再计算每克拉的价格。`@cut` 沿用输入列名，`as @unit` 给计算结果命名。

```console
$ hxe -H -E '[@cut,@price / @carat as @unit]' docs/data/diamonds.tsv
cut	unit
Premium	2400
Ideal	2500
Premium	2400
```

### extend 追加一列或多列

数组中的每个绑定给出一个新列名。在原来的三列后依次追加单价和取整后的克拉数。

```console
$ hxe -HaE '[@price / @carat as @unit,round(@carat) as @rounded]' docs/data/diamonds.tsv
carat	cut	price	unit	rounded
1.2	Premium	2880	2400	1
0.8	Ideal	2000	2500	1
1.5	Premium	3600	2400	2
```

### mutate 替换已有列

最后一项必须绑定到一个列名，不能写 `as @3`。原文件保持不变，替换后的行写到输出。

```console
$ hxe -HuE '@price / @carat as @price' docs/data/diamonds.tsv
carat	cut	price
1.2	Premium	2400
0.8	Ideal	2500
1.5	Premium	2400
```

### skip-null 跳过空结果

只输出符合条件的价格。若表达式返回 0、空文本或 `false`，仍然会写出。

```console
$ hxe -HsE 'if(@carat > 1 and @cut eq q(Premium) and @price < 3000,@price,null) as @offer' docs/data/diamonds.tsv
offer
2880
```

把上例中条件为真时的返回值从 `@price` 换成 `@0` 可以输出整行。此时表头仍按表达式生成。下面省略 `as`，第一行显示完整的条件表达式。

```console
$ hxe -H -m skip-null -E 'if(@carat > 1 and @cut eq q(Premium) and @price < 3000,@0,null)' docs/data/diamonds.tsv
if(@carat > 1 and @cut eq "Premium" and @price < 3000, @0, null)
1.2	Premium	2880
```

### filter 保留原行

将同样的筛选条件直接写作表达式，表头和结果都保留输入的三列。[浏览器示例](https://wang-q.github.io/helixexpr/#diamonds)用关联列表表示每一行，演示相同条件。

```console
$ hxe -HfE '@carat > 1 and @cut eq q(Premium) and @price < 3000' docs/data/diamonds.tsv
carat	cut	price
1.2	Premium	2880
```

## 命令参数与输入

读取标准输入必须显式写 `stdin`。管道和输入重定向本身不会开启逐行求值。此规则对 `-E`、`-F` 和位置脚本相同。见[设计决定](DESIGN.md#为什么显式指定-stdin)。

| 命令 | 标准输入为空 | 标准输入有两行 |
| --- | --- | --- |
| `hxe -E '42'` | 输出一次 42 | 输出一次 42 |
| `hxe -E '42' stdin` | 无输出 | 输出两次 42 |
| `hxe -fE 'true'` | 输出一个空行 | 输出一个空行 |

### 选择数据源

| 数据源 | 怎样指定 | 执行次数 |
| --- | --- | --- |
| 无 | 只给出表达式或脚本 | 一次。`@0` 是空文本，`@__index` 和 `@__file` 是 `null` |
| 内联记录 | 每条用一个 `-r/--row`，可用 `-n/--colnames` 命名 | 每条一次。即使给出数据文件也只处理内联记录 |
| 文件与管道 | 依次列出文件名或 `stdin` | 每条数据记录一次。空文件和没有数据的管道均为零次 |

内联记录和列名都按逗号拆分，去掉每个字段两端的空白，字段数和列名数可以不同。内联输入忽略文件表头选项和分隔符。文件输入忽略 `-n`。两者使用相同的字段转换与计算规则。

hxe 先打开所有输入文件，再按参数顺序处理。后一个文件打不开时，前面的文件也不会执行脚本。`stdin` 可以重复指定，但读完的数据不会重放。后缀为 `.gz` 的数据文件支持多成员 gzip，标准输入与输出使用未压缩的文本。

### 表头和分隔符

四种表头选项互斥。省略时按位置取列，输入的第一行也参与计算。

| 参数 | 每个文件开头如何处理 | 能否按名取列 |
| --- | --- | --- |
| `-H`、`--header` | 第一行提供列名 | 可以 |
| `--header-hash1` | 跳过前导空行和 `#` 注释，随后一行提供列名。仅有注释的文件跳过 | 可以 |
| `--header-hash` | 取开头连续的 `#` 注释作为元数据 | 不可以 |
| `--header-lines N` | 前 N 行作为元数据，N 为正整数 | 不可以 |

列名只输出一次，`--header-hash1` 跳过的注释不写出。元数据模式只写首份元数据，行尾统一为 LF，不能用于 mutate。数据区的 `#` 保留。内联输入即便提供了 `-n/--colnames` 也不写表头。

```sh
printf '# source\nname,age\nAda,30\n' | hxe --header-hash1 -d , -uE '@age + 1 as @age' stdin
```

输出表头 `name` 和 `age`，数据行是 `Ada` 和 `31`。字段之间是制表符。

`-d/--delimiter` 仅为文件和标准输入指定字段分隔符，接收一个字节，默认制表符，也接受两个字符的 `\t`。内联和无输入时不校验该选项。实际 CR 作为字段分隔符时，LF 仍结束记录，CRLF 会产生末尾空字段。实际 LF 作为字段分隔符时，每个文件的数据区整体读入内存作为一条记录，末尾 LF 产生空字段。输出字段始终用制表符分隔。

## 位置脚本与静态检查

同一条表达式可以通过 `-E/--expr` 直接给出，也能保存到 UTF-8 文件中。下面把计算每克拉价格的表达式写到当前目录的 `unit.hxe`，先检查再运行。最后两次调用等价。

```sh
printf '%s\n' '@price / @carat as @unit' > unit.hxe
hxe -c unit.hxe
hxe -H unit.hxe docs/data/diamonds.tsv
hxe -H -F unit.hxe docs/data/diamonds.tsv
```

`-c/--check` 检查语法、函数名和参数数量，包括标准环境函数。成功时静默退出。检查期间不执行函数，不读数据，也不绑定列名。脚本里即使把 `@carat` 写成 `@cart` 也能通过静态检查，需要用一条记录试算才能发现。

```console
$ hxe -n price,carat -r 2880,1.2 -E '@price / @carat as @unit'
2400
```

`-c` 只接受源码。与内联行、列名、数据文件、表头、分隔符、结果文件、`--line-buffered`、任一输出模式、帮助或版本选项同用时返回 2。

### 源码和路径

- 同时给出 `-E` 和 `-F/--expr-file` 时使用 `-E`。给出任一选项时，所有位置参数都是数据源。两者都省略时，第一个位置参数固定为脚本文件，后面的才是数据源。文件扩展名不影响判断。
- 位置参数中的脚本名和数据文件名必须是 UTF-8。`-F` 和 `-o` 直接接收操作系统路径，在文件系统允许时也能使用含非 UTF-8 字节的路径。脚本内容必须是 UTF-8。
- 脚本按原文解析，保留首尾空白和错误位置。脚本不能从 `stdin` 读取，不支持 shebang。用分号连接多项表达式，换行不触发求值。含注释的脚本见[多步计算](expr/syntax.md#多步计算和注释)。
- `hxe -E '-2 ** 2'` 允许直接写负号。文件名以连字符开头时，放到 `--` 后面。单独的 `-` 不能作为输入、输出或脚本路径，返回 2。读写同名文件可用 `./-`、`./stdin` 或 `./stdout`。

## 字段转换

输入的列名和字段按 UTF-8 解码，非法字节序列用 U+FFFD 替换。`@0` 用制表符连接解码后的所有字段，保留前导零和空字段。单独取列时，空字段得到 `null`，其余依次尝试 64 位整数、双精度浮点数和文本。

```console
$ hxe -r 001,x -E '[@1,type(@1),@0]'
1	int	001	x
```

这里的 `@1` 是整数 1，`@0` 中的 `001` 仍保留原始拼写。`filter`、`extend` 和 `mutate` 保留的原字段也沿用这种拼写。

只对表达式引用的列推断类型，包括出现在未选条件分支中的引用。超范围整数字段报 `Overflow`，错误位置指向首次引用该列的源码。非有限浮点数仍作为浮点数读取。未引用的列不检查数字溢出。

例如第一列为 `9223372036854775808` 时，`print(1); false and @1` 在打印前就报 `Overflow`。改成 `print(1); false and int("bad")` 后没有列引用，短路也跳过了 `int`，依次输出 1 和 `false`。

## 标准环境与输出通道

`version()` 和 `--version` 使用同一版本号。`env` 与 `cwd` 读取本机环境。标准环境的七个函数见[函数手册](expr/functions.md#标准环境)。

`-o/--outfile` 指定结果文件，默认 `stdout`。`print` 始终写标准输出，`eprint` 和诊断写标准错误。下例在终端打印 `price 12`，文件 `total.tsv` 中只有 `36` 和行尾换行。

```sh
hxe -n price,qty -r 12,3 -E 'print("price",@price); @price * @qty' -o total.tsv
```

结果使用缓冲写出，`print` 直接写标准输出。后调用的 `print` 可能先于缓冲中的表头或前一行出现。要逐行保持顺序，使用 `--line-buffered`。过滤、跳过和求值失败都不会撤销已经执行的 `print`。

`print` 和 `eprint` 共享每次求值 1,000,000 字节的输出预算，超限报 `Limit`。每条记录开始时重新计数。结果行不计入该预算。hxe 不限制整条命令的累计输出量。

## 输出文本和各模式

每条结果末尾加一个 LF 换行符。文本中的制表符、回车和换行原样输出，不加引号或转义。`@0` 可以直接输出，也能经绑定、数组、函数或条件返回。一条计算结果可能产生多列或多行，需要固定列数时应先清理这些字符。

| 结果 | 写出形式 |
| --- | --- |
| `null`、布尔值 | `null`、`true` 或 `false` |
| 整数、浮点数 | 十进制数或 `Inf`、`-Inf`、`NaN` |
| 日期时间、匿名函数 | UTC 的 RFC 3339 时间或 `<lambda>` |
| 非空顶层数组 | 每项一列，只展开一层，列数可以随记录变化 |
| 空数组、嵌套数组 | 单个字段，采用 `str` 的紧凑表示，内部文本转义控制字符 |

[关联列表](expr/functions.md#关联列表)作为顶层数组时，每一对单独占一列。用 `str` 可将整个数组写入一列。

```console
$ hxe -E '[[],[1,2],[["b",false],["a",null]]]'
[]	[1,2]	[["b",false],["a",null]]
$ hxe -E '[["b",false],["a",null]]'
["b",false]	["a",null]
$ hxe -E 'str([["b",false],["a",null]])'
[["b",false],["a",null]]
$ hxe -E '[]'
[]
$ hxe -E 'x=>1'
<lambda>
$ hxe -E 'print([x=>1,2])'
[<lambda>,2]
<lambda>	2
```

最后一条命令中，`print` 先按 `str` 的规则把数组写成一行，随后 hxe 把返回的原数组分成两列。显示函数时不执行函数体。

### 空结果和替换目标

`eval` 输出所有结果。`skip-null` 只跳过顶层 `null`。`filter` 按[真假规则](expr/operators.md#逻辑运算)选择原行，不增加结果列。没有数据源时，`filter` 为真写一个空行，为假不写。此时 `extend` 和末项带绑定的 `mutate` 直接输出结果。

`extend` 在原字段后追加计算结果。结果展开后只有一个空文本字段时不追加。`null` 和空数组各追加一列。比较两段输出中 B 行的列数。

```console
$ hxe -a -r A,3 -r B,0 -E 'if(@2 == 0,"",@2 * 2)'
A	3	6
B	0
$ hxe -a -r A,3 -r B,0 -E 'if(@2 == 0,null,@2 * 2)'
A	3	6
B	0	null
```

`mutate` 按末项的绑定名替换第一个同名字段，数组仍展开一层。目标已声明但实际行太短时，文件输入报错，内联输入保留原行。重排时同时缺少目标字段且行宽不符，先报缺少目标字段。

### 表头怎样生成

`-H` 和 `--header-hash1` 在首个有列名的文件输出一次表头，即使只有表头也会输出。`filter` 和 `mutate` 保留首份列名，`extend` 在原列名后追加结果列名。`eval` 和 `skip-null` 只输出结果列名。

`as @name` 生成 `name`。直接引用列名或列号时沿用输入列名，其余表达式取末项的显示形式。数组字面量中每项单独命名。空数组字面量不生成列名，`eval` 写出空白表头，结果仍为 `[]`。动态生成的数组按实际长度展开，列数可能与表头不同。

允许输入和输出重名。按名读取和替换都选择第一项。双下划线开头的列名保留在输出表头中。用位置或 `@"__file"` 读取这样的列，不带引号的 `@__file` 读取来源名。

要把重名列一起传给函数，可以按列号取值，用 `zip` 与列名组成[关联列表](expr/functions.md#关联列表)。
下例的 `@name` 和 `@r:name` 都取第一列。按下标仍能取到第二个名字。末列为空，`email` 键仍在。

```console
$ hxe -n name,name,email -r A,B, -E 'zip(["name","name","email"],[@1,@2,@3]) as @r; [@name,@r:name,item(@r,1),assoc(@r,"email"),assoc(@r,"missing")]'
A	A	["name","B"]	["email",null]	null
```

## 顺序执行与多文件

一次命令按参数顺序处理所有记录。跨行目标从 `null` 开始，整行求值成功后才更新。过滤和跳过输出不会撤销更新。`@__file` 和 `@__index` 由命令提供，其他跨行名字见[列引用和变量](expr/variables.md#跨行变量)。

下面把同一份样例传两次。第二个文件的第一条记录编号为 4，累计从上一文件末尾的 8480 继续。

```console
$ hxe -H -E 'default(@__total,0)+@price as @__total; [@__index,@__total]' docs/data/diamonds.tsv docs/data/diamonds.tsv
@__index	@__total
1	2880
2	4880
3	8480
4	11360
5	13360
6	16960
```

每条交给求值的记录令 `@__index` 递增一次，包括被过滤或跳过的记录。`@__file` 为文件参数原文、`stdin` 或 `<inline>`。诊断中的行号按文件内物理行计数，包括注释和表头。

### 列顺序和行宽变化

`filter`、`extend`、`mutate` 保留原字段，因此文件间的列名和各名字出现的次数必须相同。列顺序可以不同，重名列按出现顺序配对。下面在文件后接一行从管道读入的数据，管道中的第一列是价格。

```sh
printf 'price\tcarat\tcut\n100\t0.5\tGood\n' | hxe -HfE 'true' docs/data/diamonds.tsv stdin
```

表达式按当前文件的列顺序求值，写出时恢复首文件的列顺序。最后一行依次为 `0.5`、`Good`、`100`。表头不兼容时在处理该文件的数据之前停止，该文件的 `print` 也不会执行。`eval` 和 `skip-null` 只要求脚本能绑定到当前输入。

每条记录可以比表头更宽或更窄。多出的列按位置访问，只有表头或 `-n` 明确给出的空列名才可以写 `@""`。当原字段需要重排时，写出的记录必须与该文件表头同宽。

换文件或行宽变化时，hxe 按当前实际字段重新绑定整段脚本。只有一列时，`print(1); @2` 在打印前就会失败。绑定失败立即停止。已有累计值和[闭包捕获的值](expr/syntax.md#闭包捕获)不会随列顺序变化。

## 结果文件和退出码

`-o` 不能指向脚本、具名输入或实际读取的 `stdin`。文件即使尚未处理，或通过符号链接、硬链接和输入重定向指向同一文件，也要避开。已有的脚本和数据文件即使因 `-E` 或 `-r` 而未读入，仍受保护。

例如 `hxe -E '@1' stdin -o data.tsv < data.tsv` 返回 2，原文件保持不变。不要写成 `hxe -E '@1' data.tsv > data.tsv`，Shell 会在 hxe 启动前截断文件。

hxe 先检查输入冲突，到第一次写结果时才打开输出文件。打开时保留原内容，再次核对文件身份后才截断普通文件。在 Unix 上，若输出为指向不存在文件的符号链接，目标目录存在且可写时会沿链接创建目标，链接本身保留。

如果父目录 `absent` 不存在，`hxe -E 'print(1)' -o absent/out` 会先向标准输出写 1，再报告打开失败并返回 1。hxe 不会创建父目录。

| 执行情形 | `-o` 指向的文件 |
| --- | --- |
| 首次写出前解析、绑定、求值或格式化失败 | 保留原文件。执行 `print` 不会打开结果文件 |
| 已经写出表头、元数据或数据行，随后出错 | 保留已经写出的内容 |
| 成功但没有结果 | 仍创建或清空结果文件 |

### mutate 的目标检查

使用标准输出时，hxe 先写出表头，遇到数据行时先求值再检查替换目标。内联和无表头记录也按此顺序检查。目标不存在时，已经执行的 `print` 仍然可见。输入全是零字节文件时，合法的末项绑定不会产生输出。

使用 `-o` 写入文件时，若首份表头缺少目标列，hxe 暂缓写出表头。首行求值后报告目标错误，只有表头时在文件结束处报错。指定的数据文件全为零字节时也无法确认目标。这些情况下返回 1 并保留原文件，避免用一个无法确认替换列的结果覆盖旧数据。

例如 `hxe -HuE '1 as @x' stdin -o out` 只读到表头 `y` 时保留旧文件，只读到表头 `x` 时成功写出该表头。显式指定空的 `stdin` 与省略数据源不同，后者按单次求值处理。

### 退出码

| 退出码 | 含义 |
| --- | --- |
| 0 | 成功，包括检查通过、显示帮助或版本 |
| 1 | 源码或数据错误、分隔符长度不合法、绑定或求值失败、读写或最终刷新失败 |
| 2 | 用法错误，包括缺少必要参数、选项冲突和输出路径冲突 |

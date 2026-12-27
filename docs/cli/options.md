# hxe 参数、脚本和输出模式

[hxe 入门](README.md) · [参数表](#按参数查用法) · [检查脚本](#位置脚本与静态检查) · [查看引用](#查看引用和检查列名) · [脚本路径](#源码和路径) · [五种模式](#输出模式) · [输入](input.md) · [输出](output.md) · [表格实例](../examples/README.md#按主题选示例)

先选一种脚本来源。方括号中的部分可以省略，`…` 表示还可以继续添加数据源。

```text
hxe [选项] -E '表达式' [数据源…]
hxe [选项] -F 脚本文件 [数据源…]
hxe [选项] 脚本文件 [数据源…]
```

不写数据源时只算一次。文件名和 `stdin` 可按处理顺序混排。要把结果存到文件，用 `-o` 指定路径。
同时出现多个文件时，先分清[哪个是脚本](#源码和路径)，再按[数据源规则](input.md#选择数据源)判断读取顺序。

## 按参数查用法

| 任务 | 参数 | 取值和限制 |
| --- | --- | --- |
| 选择脚本 | `-E`、`--expr`，`-F`、`--expr-file` | 前者接表达式，后者接 UTF-8 文件的路径。见[脚本路径](#源码和路径) |
| 试用静态导入 | `--imports` | 指定[入口和依赖的共同目录](#试用静态导入)，默认关闭 |
| 检查源码 | `-c`、`--check` | [检查语法和静态调用](#位置脚本与静态检查)，通过时不输出内容 |
| 查看引用 | `--inspect` | [列出引用及正则、模板和日期格式提示](#查看引用和检查列名)，加 `-n` 还会核对列名和列号 |
| 内联输入 | `-r`、`--row`，`-n`、`--colnames` | 每个 `-r` 给一行，`-n` 给列名，两者都用逗号分隔。内联行[优先于文件](input.md#选择数据源) |
| 保留编号等文本 | `--text-column` | 每次指定一个 [`@列名` 或 `@列号`](input.md#指定文本列)，可重复。空字段仍为 `null` |
| 读取列名 | `-H`、`--header`，`--header-hash1` | [用第一行作列名，或先跳过开头的空行和连续注释](input.md#表头和分隔符) |
| 保留元数据 | `--header-hash`、`--header-lines` | 前者保留开头的注释，后者接正整数，保留指定行数。[四种表头选项](input.md#表头和分隔符)互斥 |
| 改输入分隔符 | `-d`、`--delimiter` | 接一个字节或 `\t`，只影响[文件和标准输入](input.md#表头和分隔符)。默认用制表符 |
| 选择输出模式 | `-m`、`--mode`，或 `-a`、`-u`、`-s`、`-f` | [选择模式](#输出模式)，再查[空结果和替换目标](output.md#空结果和替换目标) |
| 指定结果文件 | `-o`、`--outfile` | 接路径，默认为 `stdout`。先核对[路径冲突与失败时的文件内容](output.md#结果文件和退出码) |
| 逐行刷新 | `--line-buffered` | [让结果和 print 按顺序出现](output.md#标准环境与输出通道) |
| 查看帮助 | `-h`、`--help`、`--help-expr`、`--help-headers` | 依次显示简短帮助、完整帮助、表达式写法和表头规则 |
| 查看版本 | `-V`、`--version` | 与 [version()](../functions/environment.md#时钟版本和进程信息) 返回的版本号相同 |

`--help-expr` 和 `--help-headers` 都要单独使用。
显示普通帮助或版本前，Clap 仍会检查选项名、参数类型和互斥关系。`hxe --help --bad` 和 `hxe -V -m bad` 都返回 [退出码 2](output.md#退出码)。
需要进入执行流程才做的检查会跳过。例如 `hxe --help --header-lines 0` 显示帮助，实际运行时 `--header-lines` 要求正整数。

## 位置脚本与静态检查

`-E` 直接给出表达式。脚本较长时，可以保存成 UTF-8 文件，再用位置参数或 `-F` 指定路径。
下面把[计算每克拉价格](README.md#eval-计算新行)的表达式写到 `unit.hxe`，先检查再运行。在仓库根目录执行，最后两次调用等价。

```sh
printf '%s\n' '@price / @carat as @unit' > unit.hxe
hxe -c unit.hxe
hxe -H unit.hxe docs/data/diamonds-example.tsv
hxe -H -F unit.hxe docs/data/diamonds-example.tsv
```

`-c/--check` 检查语法和[静态调用](../spec/functions.md#调用约定)，包括标准环境的函数名和参数数量，以及已知高阶函数的回调签名。成功时静默退出。
检查期间不执行函数，不读数据，也不绑定列名。动态取得的函数值要到调用时才核对参数数量。要检查列名，可用 [`--inspect -n`](#查看引用和检查列名)。要检查字段值，再[提供一行数据试算](../spec/troubleshooting.md#检查通过后仍然报错)。

`-c` 也不建立[会话](../spec/rows.md#会话)。例如 `hxe -c -E '1 as @__index'` 能通过，实际执行时才会发现该名字只读。
省略数据源会执行一次。指定文件或 `stdin` 时，读到第一条数据记录才开始绑定，空文件或只有表头的文件不会建立会话。`-u` 另有[目标列检查](output.md#mutate-的目标检查)。
带 `-H`、`--header-hash1` 读取文件或使用 `-u` 时，hxe 还会在读入数据前建立结果表达式的语法树，检查其[深度](../spec/diagnostics.md#深度)。
`-c` 仍会检查解析递归和可执行深度，无需建立源码语法树。

```console
$ hxe -n price,carat -r 2880,1.2 -E '@price / @carat as @unit'
2400
$ hxe -E '1 as @__index'
hxe: Duplicate at bytes 5..13
```

`-c` 只接受源码。与内联行、列名、文本列、数据文件、表头、分隔符、结果文件、`--line-buffered`、任一输出模式、帮助或版本选项同用时返回 2。

### 查看引用和检查列名

用 `--inspect` 查看脚本可能读取的列、会话变量和直接调用的宿主函数。只给源码时不绑定列，给出 `-n` 时按列名的个数确定行宽，用[会话](../spec/rows.md#会话)检查绑定。两种用法都不读记录、不执行脚本。

```console
$ hxe --inspect -n price,qty -E 'default(@__s,0)+@price*@qty as @__s; print(@__s)'
session read @__s at bytes 8..12
column @price at bytes 16..22
column @qty at bytes 23..27
session write @__s at bytes 31..35
host print at bytes 37..42
```

开头的 `@__s` 读上次的值，`as @__s` 标出本行成功后要保存的目标。`print` 的参数读本行局部值，所以没有第三条会话引用。使用 `as [@__sum,@current,@__n]` 时，报告按源码顺序列出两个 `session write`，省略局部名字 `@current`。报告还区分整行 `@0`（`row`）、会话输入 `@__index`（`session read`）和同名列 `@"__index"`（`column`）。

同一个名字每处都列，范围是原文中的 UTF-8 字节。报告按源码顺序排列，包括字面量模板引用和未选分支。带引号的列名保留引号，控制字符和反斜线会转义。
绑定失败时只报[首次错误](../spec/diagnostics.md#位置)，返回 1。下面两个名字都缺，绑定时先检查显式参数。

```console
$ hxe --inspect -E 'fmt("%(@first)",@last)'
column @first at bytes 7..13
column @last at bytes 16..21
$ hxe --inspect -n id -E 'fmt("%(@first)",@last)'
hxe: UnknownName at bytes 16..21
```

报告末尾按源码顺序列出无法编译的[正则模式](../functions/regex.md)、有误的 [`fmt` 模板](../functions/fmt.md#格式模板)和[日期格式](../functions/datetime.md#从文本读出时刻)。只检查内置函数的字面量实参，包括未选分支。每次调用最多提示第一个问题，范围包含字面量的定界符。动态值留到执行时检查。提示随报告写到标准输出，退出码仍为 0。既无引用也无提示时标准输出为空。

正则和日期函数用全名取出再调用，或先绑定到普通局部名字，仍检查调用处写出的字面量。通过变量、`_` 或计算结果传入的模式和格式按动态值处理。

```console
$ hxe --inspect -E 'str:regex_match as @f; @f("中","[")'
warning regex literal: Domain at bytes 32..35
$ hxe --inspect -E '(date:parse)("x","%Z")'
warning date literal: Domain at bytes 17..21 (date:parse cannot parse time zone names with %Z)
$ hxe --inspect -E 'if(true,1,str:regex_match("x","["))'
warning regex literal: Domain at bytes 30..33
$ hxe -E 'if(true,1,str:regex_match("x","["))'
1
$ hxe --inspect -E 'fmt("%(",1)'
warning fmt literal: Syntax at bytes 4..8 (Missing ')' to close the fmt placeholder at template byte 0)
$ hxe --inspect -E 'if(false,date:parse("x","%Z"),1)'
warning date literal: Domain at bytes 24..28 (date:parse cannot parse time zone names with %Z)
$ hxe -E 'if(false,date:parse("x","%Z"),1)'
1
```

`--inspect` 只接受脚本来源和可选的 `-n/--colnames`。与 `-c`、数据源、读写选项、输出模式、帮助或版本同用时返回 2。

### 源码和路径

先按下表区分脚本和数据。文件扩展名不影响判断。

| 命令中有哪些选项 | 脚本取自哪里 | 位置参数的含义 |
| --- | --- | --- |
| 有 `-E`，可以同时有 `-F` | `-E` 后的表达式 | 全部是数据源 |
| 只有 `-F` 提供脚本 | `-F` 后的文件 | 全部是数据源 |
| 都没有 | 第一个位置参数指定的文件 | 从第二个开始才是数据源 |

即使 `-E` 优先，`-F` 的保留路径名和[输出路径冲突](output.md#结果文件和退出码)仍会检查。

- 位置参数中的脚本名和数据文件名必须是 UTF-8。`-F` 和 `-o` 直接接收操作系统路径，在文件系统允许时也能使用含非 UTF-8 字节的路径。脚本内容必须是 UTF-8。
- 脚本按原文解析，保留首尾空白和错误位置。脚本不能从 `stdin` 读取，不支持 shebang。三种脚本来源遵循同一套[语句规则](../spec/syntax.md#多步计算和注释)。用分号结束语句，结果表达式不加分号。换行不能代替分号。
- `hxe -E '-pow(2, 2)'` 允许直接写负号。文件名以连字符开头时，放到 `--` 后面。单独的 `-` 不能作为输入、输出或脚本路径，返回 2。读写同名文件可用 `./-`、`./stdin` 或 `./stdout`。

## 输出模式

要在现有表格上选行就用 `-f`，改列用 `-a` 或 `-u`。只要脚本返回的结果，使用默认模式或 `-s`。
下表的模式名链接到同一份 TSV 上的实际命令和输出。

| 模式和短开关 | `-m` 参数 | 写出什么 |
| --- | --- | --- |
| [eval](README.md#eval-计算新行)（默认） | `eval` 或 `e` | 每条记录的计算结果 |
| [extend](README.md#extend-追加一列或多列) `-a` | `extend` 或 `a` | 原行后追加结果列 |
| [mutate](README.md#mutate-替换已有列) `-u` | `mutate` 或 `u` | 用结果替换指定的列 |
| [skip-null](README.md#skip-null-跳过空结果) `-s` | `skip-null` 或 `s` | 顶层结果为 `null` 时不写，其他结果照写 |
| [filter](README.md#filter-保留原行) `-f` | `filter` 或 `f` | 条件为真时保留原行 |

四个短开关和 `-m/--mode` 互斥，重复指定同一模式也返回 2。组合短选项时，把取值的选项放在最后。例如 `-HaE` 等同于 `-H -a -E`。
只有语句的脚本可以在 `eval` 和 `skip-null` 下执行。其他三种模式要求提供结果表达式。无返回值、空数组、空文本和空值对各模式的影响见[空结果和替换目标](output.md#空结果和替换目标)。

## 试用静态导入

用 `--imports DIR` 指定库和入口文件共同所在的目录。默认关闭。下面的库返回一个函数，先给倍率，再传入每行的值。

```sh
dir=$(mktemp -d)
printf '%s\n' 'r => (x => @x * @r)' > "$dir/scale.hxe"
hxe --imports "$dir" -E 'import("scale.hxe") as @make; @make(3)(4)'
printf 'x\n4\n7\n' | hxe --imports "$dir" -HE 'import("scale.hxe") as @make; @make(3)(@x) as @triple' stdin
```

第一条命令输出 12。第二条输出表头 `triple` 和两行结果 12、21。库看不到输入列，调用时要传入 `@x`。仓库还提供了[按路径批量读取嵌套字段](../examples/grouping.md#按路径批量读取嵌套字段)的完整库和入口。

`-E` 从 DIR 解析相对导入路径。脚本文件仍按命令行路径打开，每个文件从自身所在目录解析导入。使用 UTF-8 相对路径和正斜杠，不接受反斜杠或冒号。解析符号链接后，入口和所有依赖都必须是 DIR 下的普通文件。只运行可信代码，库和入口都能调用本机标准环境。

`-c` 和 `--inspect` 读取并检查依赖，均不执行库。`--inspect` 用 `import` 标出入口引用的导入名。表头不能与导入名重复，即使正文没用到该名字。空表和仅有表头时不会初始化。第一条记录绑定成功后才初始化所有库，换文件或行宽变化时复用结果。库里的 `print` 与结果走不同缓冲，要求按行观察顺序时加 `--line-buffered`。

一次命令最多加载 256 份源码，共 16 MiB，包含入口。最多允许 4096 条声明，入口到依赖的最长路径最多 96 条边。相同规范路径只初始化一次。下次命令重新读取。另见[声明规则](../spec/syntax.md#静态导入声明)和[程序库与静态导入](../spec/libraries.md)。

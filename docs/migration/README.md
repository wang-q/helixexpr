# 迁移脚本与核对结果

[文档目录](../README.md) · [换命令](#tva-的迁移范围) · [改写 TVA 表达式](expressions.md) · [升级早期 HelixExpr](helixexpr.md) · [核对结果](#兼容性审核清单)

先确认脚本原来在哪里运行。保留一份原始输入、输出和错误记录，用它们核对改写后的脚本。

- 原来用 `tva expr`、`tva extend` 或 `tva mutate`，先按下表换成 hxe，再[检查表达式](expressions.md#改写表达式)。这里以 [TVA `5cd509f`](../maintenance/tva/README.md) 为基线。
- 原来已用 HelixExpr，直接查[早期记录、回调和语法的变化](helixexpr.md)。例如 `{x:1}` 是早期 HelixExpr 独有的记录写法。

## TVA 的迁移范围

TVA 的 `expr`、`extend` 和 `mutate` 在 hxe 中共用一个入口。下表给出对应的模式，[命令行手册](../cli/README.md#用同一张表比较五种模式)用同一份输入展示输出。

| TVA 入口 | hxe 参数 | 输出示例 |
| --- | --- | --- |
| `expr` | 默认或 `--mode eval` | [每行输出求值结果](../cli/README.md#eval-计算新行) |
| `expr --mode skip-null` | `-s` 或 `--mode skip-null` | [跳过空值](../cli/README.md#skip-null-跳过空结果)，保留 `0`、`false` 和空文本 |
| `expr --mode filter` | `-f` 或 `--mode filter` | [按条件保留原行](../cli/README.md#filter-保留原行) |
| `extend` 或 `expr --mode extend` | `-a` 或 `--mode extend` | [在原字段后追加结果](../cli/README.md#extend-追加一列或多列) |
| `mutate` 或 `expr --mode mutate` | `-u` 或 `--mode mutate` | [按末尾绑定替换已有列](../cli/README.md#mutate-替换已有列) |

另外检查旧命令怎样读写文件。最容易漏掉的是动态拼接参数的 Shell 脚本。

| 在旧命令里查找 | 换成 hxe 时怎样处理 |
| --- | --- |
| 用 `-` 读取管道 | 改写为 `stdin`。省略数据源只求值一次，[空管道](../cli/input.md#命令参数与输入)则执行零次 |
| `-o -` 或 `-F stdin` | 标准输出写 `stdout` 或省略 `-o`。普通文件名与保留名重合时写 `./-`、`./stdin`。用[独立的结果文件](../cli/output.md#结果文件和退出码)保护输入 |
| 可选脚本参数 `-E`、`-F` | 如果两个参数都省略，hxe 会把第一个位置参数当成[脚本文件](../cli/options.md#源码和路径)。检查 Shell 变量为空时还剩哪些参数 |
| 下游依赖自动生成的列名 | 复合表达式的引号、参数和占位符显示可能有变化。用 [`as @result`](../cli/output.md#表头怎样生成) 固定下游要读的名字 |
| `@__row` | 旧帮助中出现过这个名字。要整行用 `@0`，要记录序号用 `@__index` |

TVA 的全局帮助改用 `hxe --help-expr` 和 `hxe --help-headers`。原生 filter、select 等命令继续由 TVA 管理。

## 先迁移一条命令

假设原命令是 `tva expr -r 2,3 -r 4,5 -E 'map([@1,@2], x => x * x)'`，要把每行的两列分别平方。
只换命令时，箭头右边的第一个 `x` 会报错。
保留列引用和箭头左侧的参数声明，在读取参数的两处各加一个 `@`。[构建 hxe](../cli/README.md#运行第一条命令) 后试算。

```console
$ hxe -r 2,3 -r 4,5 -E 'map([@1,@2], x => x * x)'
hxe: Syntax at bytes 18..19
$ hxe -r 2,3 -r 4,5 -E 'map([@1,@2], x => @x * @x)'
4	9
16	25
```

改写后，两行的输出都和原命令相同。接下来检查仍能运行、结果却可能变化的地方。

- 输出里的文本变成了数字，查[连续加号](expressions.md#文本连接与连续加号)和[编号与模板](expressions.md#数值模板和文本处理)。
- 截取或去重后项数不同，查[下标取整](expressions.md#下标数量与范围)和[数组比较](expressions.md#数组与文本)。
- 少了一条调试信息或跨行累计不同，查[条件分支](expressions.md#条件分支中的绑定和输出)和[何时保存状态](expressions.md#连续求值)。

## 兼容性审核清单

先用几行有代表性的数据复核，再处理完整文件。

1. 运行 `hxe -c 脚本文件` 检查[语法和参数个数](../cli/options.md#位置脚本与静态检查)。再用一条记录验证列名，补一条含空字段的记录检查备用值。
2. 核对表达式的值和类型。整数和浮点数写到终端时可能相同，用 `type` 区分。嵌套数组和文本编号用 `str` 查看。
3. 核对实际写出的列名、顺序、前导零和行数。脚本有累计值时，加入一行不输出的数据，再检查[下一行的结果](../examples/totals.md#只累计达标行)。
4. 用一条错误记录检查脚本在哪一行停止，并核对[退出码、标准错误和已写出的结果](../cli/output.md#结果文件和退出码)。

## 核对错误类别和位置

如果旧脚本按英文错误消息决定是否重试，先改为检查[退出码](../cli/output.md#退出码)，把诊断和结果分开保存。
逐行处理时，hxe 会在错误前附上[文件名和物理行号](../examples/troubleshooting.md#从报错找到输入记录)。
Rust 应用可直接检查 [`Error.kind` 和 `Error.span`](../host/README.md#定位输入错误)。

旧版 tva 将 `"abc" / 2` 报为除零，将零步长和替换下标越界都报为类型错误。
下表列出公共库对这三种错误和非法符号的分类与定位。
每条输入前面的 `"中"; ` 占 7 个 UTF-8 字节，范围可以直接用于截取原文。

| 输入 | 类别 | 字节范围和对应原文 |
| --- | --- | --- |
| `"中"; !true` | `Syntax` | `7..8` 选中 `!` |
| `"中"; "abc" / 2` | `Type` | `13..14` 选中 `/` |
| `"中"; range(0,3,0)` | `Domain` | `7..12` 选中 `range` |
| `"中"; replace_nth([1],2,3)` | `Bounds` | `7..18` 选中 `replace_nth` |

独立的 `!` 曾把错误标在下一个字符或输入末尾。迁移编辑器的高亮测试时，`!true` 的预期范围从 `1..2` 改为 `0..1`。
嵌入 HXS 时，宿主将表达式内的范围映射回图稿原文。

这组诊断属于[第 32 项兼容性决定](../maintenance/tva/decisions.md#已确认)。要按旧输入复查，见[嵌入接口和错误的实测记录](../maintenance/tva/differences.md#嵌入接口和错误)。

# hxe 参数和模式速查

[hxe 入门](README.md) · [参数](#按参数查用法) · [五种模式](#输出模式) · [输入](input.md) · [输出](output.md) · [表格实例](../examples/README.md#表格处理实例)

先选一种脚本来源。方括号中的部分可以省略，`…` 表示还可以继续添加数据源。

```text
hxe [选项] -E '表达式' [数据源…]
hxe [选项] -F 脚本文件 [数据源…]
hxe [选项] 脚本文件 [数据源…]
```

不写数据源时只算一次。文件名和 `stdin` 可按处理顺序混排。要把结果存到文件，用 `-o` 指定路径。
`-E` 优先于 `-F`。两者都省略时，第一个位置参数是脚本文件。

## 按参数查用法

| 任务 | 参数 | 取值和限制 |
| --- | --- | --- |
| 选择脚本 | `-E`、`--expr`，`-F`、`--expr-file` | 前者接表达式，后者接 UTF-8 文件的路径。见[脚本路径](input.md#源码和路径) |
| 检查源码 | `-c`、`--check` | [只检查脚本](input.md#位置脚本与静态检查)。要检查列名还需[带一行数据试算](../TROUBLESHOOTING.md#检查通过后仍然报错) |
| 内联输入 | `-r`、`--row`，`-n`、`--colnames` | 每个 `-r` 给一行，`-n` 给列名，两者都用逗号分隔。内联行[优先于文件](input.md#选择数据源) |
| 读取列名 | `-H`、`--header`，`--header-hash1` | [按第一行或首个非注释行取列名](input.md#表头和分隔符) |
| 保留元数据 | `--header-hash`、`--header-lines` | 前者保留开头的注释，后者接正整数，保留指定行数。[四种表头选项](input.md#表头和分隔符)互斥 |
| 改输入分隔符 | `-d`、`--delimiter` | 接一个字节或 `\t`，只影响[文件和标准输入](input.md#表头和分隔符)。默认用制表符 |
| 选择输出模式 | `-m`、`--mode`，或 `-a`、`-u`、`-s`、`-f` | [选择模式](#输出模式)，再查[空结果和替换目标](output.md#空结果和替换目标) |
| 指定结果文件 | `-o`、`--outfile` | 接路径，默认为 `stdout`。先核对[路径冲突与失败时的文件内容](output.md#结果文件和退出码) |
| 逐行刷新 | `--line-buffered` | [让结果和 print 按顺序出现](output.md#标准环境与输出通道) |
| 查看帮助 | `-h`、`--help`、`--help-expr`、`--help-headers` | 依次显示简短帮助、完整帮助、表达式写法和表头规则 |
| 查看版本 | `-V`、`--version` | 与 [version()](../functions/environment.md#时钟版本和进程信息) 返回的版本号相同 |

显示帮助或版本前仍会检查选项。`hxe --help --bad` 和 `hxe -V -m bad` 都报告参数错误并返回 [退出码 2](output.md#退出码)。

## 输出模式

内联输入 `-n price,qty -r 12,3` 声明两列并提供一行数据。试着改变 `qty` 的值，看哪种模式会保留原行。下表的模式名链接到文件示例。

| 模式 | 短开关 | `-m` 参数 | 试算一行 | 输出 |
| --- | --- | --- | --- | --- |
| [eval](README.md#eval-计算新行) | 默认 | `eval` 或 `e` | `hxe -n price,qty -r 12,3 -E '@price * @qty'` | 金额 36 |
| [extend](README.md#extend-追加一列或多列) | `-a` | `extend` 或 `a` | `hxe -n price,qty -r 12,3 -aE '@price * @qty as @total'` | 单价、数量、金额三列 |
| [mutate](README.md#mutate-替换已有列) | `-u` | `mutate` 或 `u` | `hxe -n price,qty -r 12,3 -uE '@price * 2 as @price'` | 新单价 24 和原数量 3 |
| [skip-null](README.md#skip-null-跳过空结果) | `-s` | `skip-null` 或 `s` | `hxe -n price,qty -r 12,3 -sE 'if(@qty > 5,@price,null)'` | 结果为 `null`，跳过此行 |
| [filter](README.md#filter-保留原行) | `-f` | `filter` 或 `f` | `hxe -n price,qty -r 12,3 -fE '@qty > 2'` | 保留原行 |

四个短开关和 `-m/--mode` 互斥，重复指定同一模式也返回 2。组合短选项时，把取值的选项放在最后。例如 `-HaE` 等同于 `-H -a -E`。

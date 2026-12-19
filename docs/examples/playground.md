# 在浏览器中试算与排错

[示例索引](README.md) · [打开演示](https://wang-q.github.io/helixexpr/) · [模拟逐行输入](#模拟逐行输入) · [在终端运行](../cli/README.md#运行第一条命令)

## 快速示例

在[网页](https://wang-q.github.io/helixexpr/)里只输入单引号中的表达式，点击 Run 或按 Ctrl+Enter、Command+Enter。Reset 恢复选中的示例。
地址栏中的链接会打开原例。要保留自己的改动，请另存代码。

下面依次试算一个数、一段文本和一个数组。网页的 Result 区显示类型和值，例如第二个结果为 `Text` 和 `"HELLO"`。
在终端运行时，先[构建 hxe](../cli/README.md#运行第一条命令)。下面的 `$` 是 Shell 提示符。

```console
$ hxe -E '42 + 3.14'
45.14
$ hxe -E '"hello" | upper()'
HELLO
$ hxe -E 'map([1,2,3,4,5], x => @x * @x)'
1	4	9	16	25
```

最后一条命令产生一个数组。网页中[逐项平方](https://wang-q.github.io/helixexpr/#squares)可以看到完整数组，hxe 把最外层的每一项写到单独一列。
需要一列时可以用 [`str`](../functions/text.md#把值转成文本) 保留括号，或用 [`join`](../functions/collections.md#用分隔符拼接) 自选分隔符。

`print` 和 `eprint` 写出的内容在网页的 Output 区按顺序显示，Result 区仍显示表达式的返回值。可以[同时试两个通道](https://wang-q.github.io/helixexpr/#output-channels)。
遇到错误，点击行列号选中出错的源码，再[按错误名查找](../TROUBLESHOOTING.md#按错误名查找)。

## 模拟逐行输入

普通表达式在网页中只执行一次。要逐行试算，把 `// rows:` 写在源码开头，后面每个值代表一条单列记录。
试着把第一项 `001` 改成 `A01`，观察前两列怎样变化。[试算](https://wang-q.github.io/helixexpr/#demo-rows)

```helixexpr
// rows: 001 10
[@0,@1,@value,@__index,@__file]
```

第一行返回 `["001", 1, 1, 1, "demo"]`。`@0` 保留原文，`@1` 和 `@value` 都读取推断类型后的值。
`@__index` 从 1 开始，`@__file` 固定为 `"demo"`。网页把每行的结果收进一个数组，包含返回 `null` 的行。
[跨行变量](../language/variables.md#跨行变量)在同一次运行中保留，重新运行时从头开始。

- 首行按空白拆分，连续空白不会产生空字段。最多提供 1000 条记录。需要多个字段、空字段或自定义表头时，用 [hxe 的 `-r` 和 `-n`](../cli/input.md#选择数据源)。
- `// rows:` 由演示器读取。在 hxe 和普通 Rust 程序中它只是一行注释。[入门教程的最后一步](../language/README.md#每次只读一个位置)展示同一段计算怎样从网页搬到终端。
- 网页在本机运行 WebAssembly，无法读取本机文件和进程变量。[标准环境](../functions/environment.md#时钟版本和进程信息)中的 `env`、`cwd` 返回 `null`。
  除了求值器的[资源限制](../spec/diagnostics.md#资源限制)，网页还会停止运行超过 3 秒的计算。

# 标准环境中的时钟、进程和输出

[七个函数的签名](README.md#标准环境) · [读取环境](#时钟版本和进程信息) · [输出和返回值](#输出和返回值) · [从 Rust 注册](../host/functions.md#注册标准环境)

用 `print(version())` 可以检查当前宿主是否提供版本和输出功能。这些函数要先由[宿主注册](../spec/functions.md#核心和注册表)，执行到调用处才读取环境或产生输出。

- **本机 hxe** 打印 hxe 版本。`print` 写标准输出，`eprint` 写标准错误，详见[输出通道](../cli/output.md#标准环境与输出通道)。脚本能读取工作目录和环境变量，只运行可信脚本。
- **在线演示** 在 Output 区显示演示版本，Result 区显示返回值。两个输出通道都写入 Output 区。脚本能读取设备时钟，不能读取本机进程信息。
- **Rust 应用** 使用普通 `parse` 时会报 [`UnknownName`](../spec/cases.md#10-宿主与扩展)。应用可以[注册标准环境](../host/functions.md#注册标准环境)，也可以[只启用输出函数](../host/functions.md#只启用输出函数)。只启用输出时，`version()` 仍不可用。

## 时钟、版本和进程信息

`now()` 返回一个 [UTC 时刻](datetime.md#读取当前时间)。`version()` 返回宿主提供的版本文本。`platform()` 在本机返回 `linux`、`macos`、`windows` 等编译目标系统名。
`env` 要求变量名为文本。变量未设置或无法读取时返回 `null`，已设置的空串仍为空串。`cwd()` 返回工作目录，读取失败返回 `null`。
在 WebAssembly 目标上，包括浏览器和 WASI，`platform()` 返回 `"wasm"`，`env` 和 `cwd` 返回 `null`。

下面只检查类型和版本是否为空。同一段表达式也能在原生环境运行。[试算](https://wang-q.github.io/helixexpr/#environment)

```helixexpr
[type(now()),type(platform()),len(version())>0,is_null(env("")),is_null(cwd()) or is_string(cwd())]
```

同一个空值可能有多种原因。`env("HOME")` 返回 `null`，可能是宿主没有开放进程信息，也可能是环境中没有这个变量。

## 输出和返回值

浏览器按调用顺序显示两个输出通道，表达式结果单独显示为 `["out", "err"]`。[试算](https://wang-q.github.io/helixexpr/#output-channels)

```helixexpr
[print("out"),eprint("err")]
```

`print` 和 `eprint` 至少接受一个参数，各参数按 `str` 的规则[转成文本](../spec/values.md#文本表示)，用一个空格分隔，末尾追加 LF。消息按调用顺序交付。
返回最后一个参数的原值。
[打印函数值](../spec/functions.md#匿名函数值)后也能继续调用它。程序返回这个值时，hxe 会另行[分列输出](../cli/output.md#输出文本和各模式)。
输出失败报 `Io`，两个通道共用一份[输出额度](../spec/diagnostics.md#工作量和容量)，额度不足报 `Limit`，先前写出的内容保留。

要在求和前查看每次翻倍的结果，把 `print` 放进回调。第一步用 `eprint` 写一条提示，之后 `print` 依次写出 2、4、6，`sum` 仍然得到这三个整数，返回 12。[试算](https://wang-q.github.io/helixexpr/#trace-values)

```helixexpr
eprint("Doubling each value");
[1, 2, 3]
  | map(x => print(@x * 2))
  | sum()
```

第一条命令先打印一行，再写出返回的整数 42。第二条把 `print` 调用写成[语句](../spec/syntax.md#多步计算和注释)，丢弃返回的整数，只保留打印的那一行。如何单独保存结果见[输出通道](../cli/output.md#标准环境与输出通道)。

```console
$ hxe -E 'print("x",42)'
x 42
42
$ hxe -E 'print("x",42);'
x 42
```

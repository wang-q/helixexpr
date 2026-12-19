# 标准环境中的时钟、进程和输出

[七个函数的签名](README.md#标准环境) · [读取环境](#时钟版本和进程信息) · [输出和返回值](#输出和返回值) · [从 Rust 注册](../host/functions.md#注册标准环境)

同一段 `print(version())` 在 hxe 中会显示版本。普通 Rust `parse` 遇到未注册的函数会报 `UnknownName`。
先看宿主开放哪些函数，再判断它们能读到什么。

| 运行位置 | 时间、版本和平台 | 进程信息 | 输出去向 |
| --- | --- | --- | --- |
| 本机 hxe | 系统时钟、hxe 版本和编译目标 | 可读工作目录和环境变量，只运行可信脚本 | `print` 写标准输出，`eprint` 写标准错误 |
| 在线演示 | 设备时钟、演示版本和 `"wasm"` | `env` 和 `cwd` 返回 `null` | 网页的 Output 区 |
| Rust 应用 | 普通 `parse` 不注册这些函数 | 应用选择允许读取的内容 | 可以[只接收两个输出通道](../host/functions.md#只启用输出函数) |

## 时钟、版本和进程信息

`now()` 返回一个 [UTC 时刻](datetime.md#读取当前时间)。`version()` 由宿主提供。`platform()` 在本机返回 `linux`、`macos`、`windows` 等编译目标系统名。
原生环境下 `env` 要求变量名为文本，已设置的空串仍为空串。`cwd()` 读取工作目录。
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

`print` 和 `eprint` 至少接受一个参数，各参数按 `str` 的规则[转成文本](text.md#把值转成文本)，用一个空格分隔，末尾加换行。
返回最后一个参数的原值。例如 `[1,2,3] | map(x=>print(@x*2)) | sum()` 依次写出 2、4、6，结果为 12。
`print(x=>@x+1)(4)` 先写出 `<lambda>`，再调用返回的函数，得到 5。hxe 会对返回值另行[分列输出](../cli/output.md#输出文本和各模式)。
输出失败报 `Io`，同一个标准环境实例的输出累计超过 1,000,000 字节报 `Limit`，先前写出的内容保留。

hxe 在每行求值前重置输出预算。下面先输出一行，再写出返回的整数 42。如何单独保存结果见[输出通道](../cli/output.md#标准环境与输出通道)。

```console
$ hxe -E 'print("x",42)'
x 42
42
```

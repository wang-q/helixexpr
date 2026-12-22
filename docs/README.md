# HelixExpr 文档

[Rosetta Code](examples/rosetta/README.md) · [表格处理实例](examples/README.md#表格处理实例) · [语言规范](spec/README.md) · [函数索引](functions/README.md) · [hxe 参数](cli/options.md) · [按错误名查找](spec/troubleshooting.md#按错误名查找)

## 开始使用

一段英文里哪个词出现最多？[运行词频统计](https://wang-q.github.io/helixexpr/#words)，把第一行改成 `"Red blue red BLUE"` 再点 Run。两个词都出现两次，为什么 `blue` 排在前面？[看排序键怎样决定次序](examples/rosetta/text-and-groups.md#word-frequency)。

- **在浏览器里做题**。从 [Rosetta Code 题目索引](examples/README.md#rosetta-code)挑一道题。可以把[连续整数压缩成区间](examples/rosetta/sequences-and-matrices.md#range-extraction)，再[展开区间](examples/rosetta/sequences-and-matrices.md#range-expansion)核对原数组。想看递推怎样一步步更新，试试[杨辉三角](examples/rosetta/stepwise-algorithms.md#pascals-triangle)。
- **手里有一张表**。先用 [hxe 处理第一张表](cli/README.md)，再试试[清理字段](examples/fields.md)、[按条件累计](examples/totals.md#只累计达标行)或[筛出一整月的延误航班](examples/flights.md#筛出延误的航班)。
- **在 Rust 中接入**。从[一次绑定，多次求值](host/README.md#一次绑定多次求值)开始，按需学习[复用程序](host/README.md#语法树和解析缓存)、[逐行求值](host/rows.md)或[注册函数](host/functions.md)。

## 查写法和规则

| 要查什么 | 常用入口 |
| --- | --- |
| [语言规范](spec/README.md) | [读懂一条管道](spec/README.md#读懂一条管道)、[单行速查](spec/quick.md)、[语法](spec/syntax.md)、[类型与转换](spec/values.md)、[运算符和短路](spec/operators.md)、[变量与求值顺序](spec/evaluation.md)、[管道与闭包](spec/functions.md)、[列与跨行状态](spec/rows.md)、[错误与限制](spec/diagnostics.md) |
| [函数库](functions/README.md) | [按用途选函数](functions/README.md#按用途查函数)，按名字查[内置函数](functions/README.md#内置函数)和[标准环境](functions/README.md#标准环境)的签名与示例 |
| [hxe 命令行](cli/options.md) | [脚本来源](cli/options.md#源码和路径)、[五种模式](cli/options.md#输出模式)、[表头和分隔符](cli/input.md#表头和分隔符)、[结果文件和退出码](cli/output.md#结果文件和退出码) |

## 结果不符合预期时

[排错指南](spec/troubleshooting.md)从一条报错开始，演示怎样[逐段检查管道](spec/troubleshooting.md#找到管道中出错的一步)和[只用一行数据复现](spec/troubleshooting.md#检查通过后仍然报错)。
网页和终端的结果看起来不同，先[用同一组输入重现命令](spec/troubleshooting.md#在网页上重现终端命令)。遇到列数不对、编号丢零或累计偏大的情况，查[能运行但结果不对](spec/troubleshooting.md#能运行但结果不对)。

## 设计与验证

- [设计原则](design/README.md)解释[终止性](design/README.md#计算能力与终止性)、[数值精度](design/README.md#共享语义按数据精度设计)、[宿主分工](design/hosts.md)和[命令行约定](design/cli.md)。[语言对照](design/comparison.md)按任务组织，[Rosetta Code 评估](design/rosetta.md)比较同一道题的不同写法。
- 核对一个实现时，先看[一致性判据](spec/README.md#如何判定一致)，再用[核验用例](spec/cases.md)逐条检查行为。
- 参与开发时，见[本地构建](../README.md#local-development)、[编写手册](maintenance/handbook.md)和[维护与验证](maintenance/README.md)。

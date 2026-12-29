# HelixExpr 文档

[主题示例](examples/README.md#按主题选示例) · [语言规范](spec/README.md) · [函数索引](functions/README.md) · [hxe 参数](cli/options.md) · [按错误名查找](spec/troubleshooting.md#按错误名查找)

## 开始使用

一段英文里哪个词出现最多？[运行词频统计](https://wang-q.github.io/helixexpr/#words)，把第一行改成 `"Red blue red BLUE"` 再点 Run。两个词都出现两次，为什么 `blue` 排在前面？[看排序键怎样决定次序](examples/text-and-groups.md#word-frequency)。

- **在浏览器里做题**。从 [主题示例索引](examples/README.md#按主题选示例)挑一道题。可以把[连续整数压缩成区间](examples/sequences-and-matrices.md#range-extraction)，再[展开区间](examples/sequences-and-matrices.md#range-expansion)核对原数组。想看递推怎样一步步更新，试试[杨辉三角](examples/stepwise-algorithms.md#pascals-triangle)。
- **手里有一张表**。先用 [hxe 处理第一张表](cli/README.md)，再试试[清理字段](examples/fields.md)、[按条件累计](examples/totals.md#只累计达标行)或[筛出一整月的延误航班](examples/flights.md#筛出延误的航班)。
- **分析一组观测**。从[分布的分位数](functions/probability.md#从概率求分位数)生成理论位置，用[固定种子](functions/probability.md#可复现抽样)重复抽样，再比较[配对与独立两组的检验](functions/statistics.md#均值的-t-检验)。
- **在 Rust 中接入**。从[一次绑定，多次求值](host/README.md#一次绑定多次求值)开始，按需学习[复用程序](host/README.md#语法树和解析缓存)、[组合独立程序](host/libraries.md)、[逐行求值](host/rows.md)或[注册函数](host/functions.md)。

## 查写法和规则

| 要查什么 | 常用入口 |
| --- | --- |
| [语言规范](spec/README.md) | [读懂一条管道](spec/README.md#读懂一条管道)、[单行速查](spec/quick.md)、[语法](spec/syntax.md)、[类型与转换](spec/values.md)、[运算符和短路](spec/operators.md)、[变量与求值顺序](spec/evaluation.md)、[管道与闭包](spec/functions.md)、[程序库与静态导入](spec/libraries.md)、[列与跨行状态](spec/rows.md)、[错误与限制](spec/diagnostics.md) |
| [函数库](functions/README.md) | [按用途选函数](functions/README.md#按用途查函数)，按名字查[内置函数](functions/README.md#内置函数)和[标准环境](functions/README.md#标准环境)的签名与示例 |
| [hxe 命令行](cli/options.md) | [脚本来源](cli/options.md#源码和路径)、[五种模式](cli/options.md#输出模式)、[表头和分隔符](cli/input.md#表头和分隔符)、[结果文件和退出码](cli/output.md#结果文件和退出码) |

## 结果不符合预期时

[排错指南](spec/troubleshooting.md)从一条报错开始，演示怎样[逐段检查管道](spec/troubleshooting.md#找到管道中出错的一步)和[只用一行数据复现](spec/troubleshooting.md#检查通过后仍然报错)。
网页和终端的结果看起来不同，先[用同一组输入重现命令](spec/troubleshooting.md#在网页上重现终端命令)。遇到列数不对、编号丢零或累计偏大的情况，查[能运行但结果不对](spec/troubleshooting.md#能运行但结果不对)。

## 设计与验证

- [设计原则](design/README.md)解释绑定、终止性与数值精度。[为什么用函数值组织程序库](design/libraries.md)讨论跨程序复用和静态导入的取舍。[语言对照](design/comparison.md)比较各语言处理同一张表和同一道编程题的写法。宿主边界见[Rust 接入指南](host/README.md#核心与宿主的职责)。
- 核对一个实现时，先看[一致性判据](spec/README.md#如何判定一致)，再用[核验用例](spec/cases.md)逐条检查行为。
- 参与开发时，见[本地构建](../README.md#local-development)、[编写手册](maintenance/handbook.md)和[维护与验证](maintenance/README.md)。

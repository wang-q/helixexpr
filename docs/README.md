# HelixExpr 文档

HelixExpr 用一段表达式把输入数据转换成一个值。可以在浏览器里试算，用 `hxe` 逐行处理表格，或在 Rust 程序中复用同一条规则。

[六步入门](guide/README.md) · [在线试算](https://wang-q.github.io/helixexpr/#map-positions) · [函数索引](functions/README.md) · [单行速查](examples/quick.md) · [hxe 参数](cli/options.md) · [按错误名查找](guide/troubleshooting.md#按错误名查找)

## 开始使用

- **第一次写表达式**。在浏览器里[计算距离并筛选结果](guide/README.md#第一条表达式)，遇到 `NA` 时[跳过缺失值](guide/scripts.md#给缺失的位置留空)，再[把同一段脚本用于 TSV 文件](guide/scripts.md#保存脚本并处理-tsv)。
- **已经有一张表**。用 [hxe 处理第一张表](cli/README.md)，试着[清理字段](examples/fields.md)、[按条件累计](examples/totals.md#只累计达标行)、[分组汇总](examples/grouping.md)或[连续处理多个文件](examples/files.md)。
- **在 Rust 中接入**。从[一次绑定，多次求值](host/README.md)开始，按需学习[复用程序](host/README.md#语法树和解析缓存)、[逐行求值](host/rows.md)或[注册函数](host/functions.md)。
- **更新已有脚本**。按来源选择[迁移 TVA 命令和表达式](migration/README.md)或[升级早期 HelixExpr 脚本](migration/helixexpr.md)。

## 查写法和规则

| 要查什么 | 常用入口 |
| --- | --- |
| [语言规范与示例](spec/README.md) | [语法](spec/syntax.md)、[类型与转换](spec/values.md)、[运算符和短路](spec/operators.md)、[变量与求值顺序](spec/evaluation.md)、[管道与闭包](spec/functions.md)、[列与跨行状态](spec/rows.md)、[错误与限制](spec/diagnostics.md) |
| [函数库](functions/README.md) | [按用途选函数](functions/README.md#按用途查函数)，按名字查[内置函数](functions/README.md#内置函数)和[标准环境](functions/README.md#标准环境)的签名与示例 |
| [示例库](examples/README.md) | [表格处理实例](examples/README.md#表格处理实例)、[用浏览器模拟逐行输入](guide/scripts.md#模拟逐行输入)、[Rosetta Code 编程题](examples/rosetta.md) |
| [hxe 命令行](cli/options.md) | [脚本来源](cli/options.md#源码和路径)、[五种模式](cli/options.md#输出模式)、[表头和分隔符](cli/input.md#表头和分隔符)、[结果文件和退出码](cli/output.md#结果文件和退出码) |

## 结果不符合预期时

[排错指南](guide/troubleshooting.md)从一条报错开始，演示怎样[逐段检查管道](guide/troubleshooting.md#找到管道中出错的一步)和[只用一行数据复现](guide/troubleshooting.md#检查通过后仍然报错)。
命令成功却出现列数不对、编号丢零或累计偏大的情况，查[能运行但结果不对](guide/troubleshooting.md#能运行但结果不对)。

## 设计与验证

- [设计原则](design/README.md)解释[终止性](design/README.md#计算能力与终止性)、[数值精度](design/README.md#共享语义按数据精度设计)、[宿主分工](design/hosts.md)和[命令行约定](design/cli.md)。[语言对照](design/comparison.md)按任务组织。
- 核对一个实现时，先看[一致性判据](spec/README.md#如何判定一致)，再用[核验用例](spec/cases.md)逐条检查行为。
- 参与开发时，见[本地构建](../README.md#local-development)、[编写手册](maintenance/handbook.md)和[维护与验证](maintenance/README.md)。要追溯已有结论，查[核验记录](maintenance/conformance.md)、[待审清单](maintenance/README.md#待审清单)或 [TVA 迁移记录](maintenance/tva/README.md)。

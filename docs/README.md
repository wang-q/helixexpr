# HelixExpr 文档

HelixExpr 用一段表达式把输入数据转换成一个值。可以在浏览器里试算，用 `hxe` 逐行处理表格，或在 Rust 程序中复用同一条规则。

[六步入门](TUTORIAL.md) · [在线试算](https://wang-q.github.io/helixexpr/#map-positions) · [函数索引](functions/README.md) · [单行速查](examples/quick.md) · [hxe 参数](cli/options.md) · [按错误名查找](TROUBLESHOOTING.md#按错误名查找)

## 开始使用

- 写第一段表达式，从[计算一段距离](TUTORIAL.md#第一条表达式)开始，逐步学会[筛选](TUTORIAL.md#只留下达标的距离)和[生成标签](TUTORIAL.md#组合成一段文本)。
- 处理 TSV 文件，先[构建 hxe，试用五种输出模式](cli/README.md)，再练习[清理字段](examples/fields.md)、[按条件累计](examples/totals.md#只累计达标行)或[分组汇总](examples/grouping.md)。
- 在 Rust 中从[一次绑定，多次求值](host/README.md)开始，按需学习[复用程序](host/programs.md)、[逐行求值](host/rows.md)或[注册函数](host/functions.md)。
- 更新已有脚本时，按来源查[迁移 TVA 命令和表达式](MIGRATION.md)或[早期 HelixExpr 的语法和求值变化](MIGRATION.md#早期版本的语法和求值变化)。

## 查写法和规则

| 要查什么 | 从哪里开始 |
| --- | --- |
| [语言规范与示例](spec/README.md) | [运算符优先级](spec/syntax.md#分组规则)、[类型与转换](spec/values.md)、[变量与短路](spec/evaluation.md)、[列与跨行状态](spec/rows.md)、[管道与闭包](spec/functions.md)、[错误与限制](spec/diagnostics.md) |
| [函数库](functions/README.md) | [按用途选函数](functions/README.md#按用途查函数)，按名字查[内置函数](functions/README.md#内置函数)和[标准环境](functions/README.md#标准环境)的签名、行为和例子 |
| [示例库](examples/README.md) | [表格处理实例](examples/README.md#表格处理实例)、[用浏览器模拟逐行输入](examples/playground.md#模拟逐行输入)、[Rosetta Code 编程题](examples/rosetta.md) |
| [hxe 参数](cli/options.md) | [输入](cli/input.md)讲表头和多文件处理，[输出](cli/output.md)讲结果列、写文件和退出码 |

## 结果不符合预期时

[排错指南](TROUBLESHOOTING.md)从一条报错开始，演示怎样[逐段检查管道](TROUBLESHOOTING.md#找到管道中出错的一步)和[只用一行数据复现](TROUBLESHOOTING.md#检查通过后仍然报错)。
命令成功却出现列数不对、编号丢零或累计偏大的情况，查[能运行但结果不对](TROUBLESHOOTING.md#能运行但结果不对)。

## 设计与验证

[设计原则](design/README.md)解释[终止性](design/README.md#计算能力与终止性)、[数值精度](design/README.md#共享语义按数据精度设计)、[宿主分工](design/hosts.md)和[命令行约定](design/cli.md)。[语言对照](design/comparison.md)按任务组织。

核对一个实现时，先看[一致性判据](spec/README.md#如何判定一致)，再用[核验用例](spec/cases.md)逐条检查行为。

[维护与验证](maintenance/README.md)说明怎样更新手册、检查示例和运行测试。另见[本地构建](../README.md#local-development)、[规范核验记录](maintenance/conformance.md)、[待审清单](maintenance/README.md#待审清单)和 [TVA 迁移记录](maintenance/tva/README.md)。

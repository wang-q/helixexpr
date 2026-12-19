# HelixExpr 文档

HelixExpr 用一段表达式把输入数据转换成一个值。可以在浏览器里试算，用 `hxe` 逐行处理表格，或在 Rust 程序中复用同一条规则。

[在线试算](https://wang-q.github.io/helixexpr/#map-positions) · [函数索引](functions/README.md) · [单行速查](examples/quick.md) · [hxe 参数](cli/options.md) · [按错误名查找](TROUBLESHOOTING.md#按错误名查找)

## 开始使用

- **写第一条表达式**。跟着[语言入门](language/README.md)把一组位置变成距离标签，再看[一次处理数组和逐行处理有什么不同](language/evaluation.md)。
- **处理 TSV 文件**。先[构建 hxe，试用五种输出模式](cli/README.md)，再试试[保留编号、填补空字段、按条件累计](cli/recipes.md)。
- **在 Rust 中运行规则**。从[一次绑定，多次求值](host/README.md)开始，按需学习[复用程序](host/programs.md)、[逐行求值](host/rows.md)或[注册函数](host/functions.md)。
- **更新旧脚本**。按来源查[迁移 TVA 命令和表达式](MIGRATION.md)或[早期 HelixExpr 的语法和求值变化](MIGRATION.md#早期版本的语法和求值变化)。

## 查写法

- 在[语言手册](language/README.md#按任务查阅)里练习[保留编号和转换数字](language/values.md#类型转换)、[计算相邻两行的差](language/variables.md#跨行变量)、[检查分母](language/operators.md#逻辑运算)、[管道传参](language/calls.md#管道调用)、[用闭包保存首行基准](language/lambda.md#跨行保存闭包)和[按键取值](language/associations.md)。
- [函数库](functions/README.md#按用途查函数)可以按用途选函数，也可以直接查[内置函数签名](functions/README.md#内置函数)和[标准环境](functions/README.md#标准环境)。
- [示例库](examples/README.md)把每段程序的讲解和试算链接放在一起。可在网页里[模拟逐行输入](examples/playground.md#模拟逐行输入)、[按切工分组求和](examples/grouping.md)或改一道 [Rosetta Code 编程题](examples/rosetta.md)。
- [hxe 参数](cli/options.md)列出开关和缩写。[输入](cli/input.md)讲表头和多文件处理，[输出](cli/output.md)讲结果列、写文件和退出码。

## 结果不符合预期时

[排错指南](TROUBLESHOOTING.md)从一条报错开始，演示怎样[逐段检查管道](TROUBLESHOOTING.md#找到管道中出错的一步)和[只用一行数据复现](TROUBLESHOOTING.md#检查通过后仍然报错)。
命令成功却出现列数不对、编号丢零或累计偏大的情况，查[能运行但结果不对](TROUBLESHOOTING.md#能运行但结果不对)。

## 查规则和设计理由

[语言规范](spec/README.md)定义[语法和优先级](spec/syntax.md#分组规则)、[值与运算](spec/values.md)、[名字查找与求值顺序](spec/evaluation.md)、[函数](spec/functions.md)和[错误与限制](spec/diagnostics.md)。可用[核验用例](spec/cases.md)逐条检查行为。
[设计原则](design/README.md)解释[终止性](design/README.md#计算能力与终止性)、[数值精度](design/README.md#共享语义按数据精度设计)、[宿主分工](design/hosts.md)和[命令行约定](design/cli.md)。[语言对照](design/comparison.md)按任务组织。

## 复核实现和历史记录

[维护与验证](maintenance/README.md)说明怎样更新手册、检查示例和运行测试。另见[本地构建](../README.md#local-development)、[规范核验记录](maintenance/conformance.md)、[待审清单](maintenance/README.md#待审清单)和 [TVA 迁移记录](maintenance/tva/README.md)。

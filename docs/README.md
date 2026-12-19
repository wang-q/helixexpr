# HelixExpr 文档

HelixExpr 用表达式把输入数据转换成一个值。可以在浏览器里试算，用 `hxe` 逐行处理表格，也可以在 Rust 程序中复用同一条规则。

## 开始使用

- [从一个位置算到一列位置](LANGUAGE.md)。在[浏览器](https://wang-q.github.io/helixexpr/#offset)里做六个练习，学会命名、映射、筛选和拼接。再挑一道 [Rosetta Code 编程题](expr/rosetta.md)。
- [构建 hxe](CLI.md#运行第一条命令)，用[同一张表试五种模式](CLI.md#用同一张表比较五种模式)。要解决手头的 TSV 问题，试试[保留编号、处理缺失值、按条件累计](cli/recipes.md)。
- [从 Rust 接入](HOST.md#从本地源码引入)，用一条规则处理多组输入。继续学习[读取表格和保存状态](host/rows.md)，或[注册自己的函数](host/functions.md)。
- [迁移 TVA 命令](MIGRATION.md#tva-的迁移范围)，再[改写表达式](MIGRATION.md#改写表达式)。已有 HelixExpr 脚本请核对[早期版本的语法和求值变化](MIGRATION.md#早期版本的语法和求值变化)。

## 查写法

知道函数名，查[函数索引](expr/functions.md#内置函数)和[标准环境](expr/functions.md#标准环境)。
想看一条表达式的类型和结果，查[单行速查](QUICK.md)。想修改程序试试，查[在线示例](EXAMPLES.md#按任务选示例)，也可以[在网页里逐行试算](EXAMPLES.md#模拟逐行输入)。

| 查阅范围 | 手册 |
| --- | --- |
| 表达式 | [字面量与类型](expr/literals.md)、[列引用和变量](expr/variables.md)、[运算符优先级](expr/operators.md#运算符优先级)、[调用和管道](expr/syntax.md)、[匿名函数与闭包](expr/lambda.md) |
| 函数用法 | [数值转换与统计](expr/numbers.md)、[文本、正则与编码](expr/text.md)、[日期时间与 UTC](expr/datetime.md)、[数组与关联列表](expr/collections.md)、[高阶函数](expr/higher-order.md)、[字符串格式化](expr/fmt.md) |
| 命令行 | [参数速查](CLI.md#按参数查用法)、[脚本和数据源](cli/input.md)、[表头](cli/input.md#表头和分隔符)、[多文件](cli/input.md#顺序执行与多文件)、[结果分列](cli/output.md#输出文本和各模式)、[结果文件和退出码](cli/output.md#结果文件和退出码) |
| Rust 接入 | [选择接口](HOST.md#选择输入方式)、[处理错误](HOST.md#定位输入错误)、[重绑与重置](host/rows.md#连续求值环境)、[回调和资源开销](host/functions.md#控制调用开销) |

## 结果不符合预期时

看到报错，先看[怎样读错误位置](TROUBLESHOOTING.md#读懂错误位置)，再[按错误名查找](TROUBLESHOOTING.md#按错误名查找)。
多步计算可以[逐段检查管道](TROUBLESHOOTING.md#找到管道中出错的一步)，表格脚本可用[单条记录复现](TROUBLESHOOTING.md#检查通过后仍然报错)。
命令执行成功却丢失前导零、列数不对或累计值偏大，查[能运行但结果不对](TROUBLESHOOTING.md#能运行但结果不对)。

## 查规则和设计理由

[语言规范](SPEC.md)定义语法、类型、求值顺序和错误。[第 07 章](spec/07-functions.md#调用约定)引用的函数表和格式规则也是规范的一部分。
[设计原则](DESIGN.md)解释[计算能力与终止性](DESIGN.md#计算能力与终止性)、[数值精度](DESIGN.md#共享语义按数据精度设计)和[项目分工](DESIGN.md#项目分工)。
[语言对照](COMPARISON.md)展示不同工具怎样完成同一任务。

## 复核实现和历史记录

修改代码或文档前，查[维护与验证](maintenance/README.md)和[本地构建说明](../README.md#local-development)。
[一致性判据](SPEC.md#如何判定一致)说明怎样复核实现。[规范核验记录](maintenance/conformance.md)、[待审清单](maintenance/README.md#待审清单)和 [TVA 迁移记录](maintenance/tva/README.md)保留各自的版本与进度。

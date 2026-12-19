# HelixExpr 文档

HelixExpr 用表达式把输入数据转换成一个值。你可以在浏览器里试算，用 `hxe` 逐行处理表格，或在 Rust 程序中反复求值。

## 从哪里开始

- [写第一条表达式](LANGUAGE.md#第一条表达式)，在[浏览器](https://wang-q.github.io/helixexpr/)里算出三个位置相对起点的偏移量，再保留大于等于 3 的结果。
- [构建并运行 hxe](CLI.md#运行第一条命令)，用[同一张表](CLI.md#用同一张表比较五种模式)试试计算、添列、改列、跳过空值和筛行。
- [在 Rust 中引入本地库](HOST.md#从本地源码引入)，对[两组输入](HOST.md#一次绑定多次求值)复用同一个程序，再按数据来源[选择接口](HOST.md#选择输入方式)。
- [从 TVA 迁移](MIGRATION.md)，查旧命令对应的模式，核对需要改写的表达式。

## 查写法和结果

[语言手册](LANGUAGE.md#按任务查阅)按主题讲解写法。[速查表](QUICK.md)给出单行表达式的类型和结果。
[示例手册](EXAMPLES.md)收录可以编辑运行的程序，包括[九道 Rosetta Code 题](expr/rosetta.md)。
按用途查[通用与数值函数](expr/functions.md)、[文本、正则与日期](expr/text.md)或[数组与高阶函数](expr/collections.md)。
已知函数名时可以直接[搜索在线手册](https://wang-q.github.io/helixexpr/library.html#manual)。

| 遇到的问题 | 从这里查 |
| --- | --- |
| 表格里的 `010` 为什么变成了 `10`？空字段和空文本有什么区别？ | [表格输入](expr/variables.md#表格输入)、[空值和空字段](expr/literals.md#空值和空字段) |
| 怎样比较数字和文本？负号和乘方谁先算？ | [比较运算](expr/operators.md#比较运算)、[运算符优先级](expr/operators.md#运算符优先级) |
| 方法和管道怎样传参？能否把函数保存在变量里？ | [管道调用](expr/syntax.md#管道调用)、[匿名函数值](expr/syntax.md#匿名函数值) |
| 怎么给编号补零、给金额保留两位小数？ | [格式说明符](expr/fmt.md#格式说明符) |
| 为什么 Shell 管道送了两行，hxe 只执行一次？ | [数据源与显式 stdin](cli/input.md#命令参数与输入) |
| 为什么一个数组写出了多列？出错会不会清空结果文件？ | [结果分列](cli/output.md#输出文本和各模式)、[结果文件和退出码](cli/output.md#结果文件和退出码) |
| 换文件后怎样继续累计？过滤掉的行算不算？ | [跨行变量](expr/variables.md#跨行变量)、[多文件处理](cli/input.md#顺序执行与多文件)、[Rust 会话](HOST.md#连续求值环境) |
| 报错指向哪段源码？遇到 `Limit` 该查什么？ | [诊断示例](HOST.md#定位输入错误)、[错误位置](spec/08-errors.md#位置)、[资源限制](spec/09-limits.md) |

## 查规则和设计理由

- [语言规范](SPEC.md)定义语法、类型、求值顺序和错误。[第 07 章](spec/07-functions.md)引用的函数签名表和格式规则也是规范的一部分。
- 文件、参数和终端输出查 [hxe 手册](CLI.md)，Rust 接口查[宿主指南](HOST.md)。[项目分工](DESIGN.md#项目分工)说明哪些工作交给 hxe、TVA 或其他宿主。
- [设计原则](DESIGN.md)解释为什么要保留[数值精度](DESIGN.md#共享语义按数据精度设计)，以及[递归能否保证终止](DESIGN.md#计算能力与终止性)。[语言对照](COMPARISON.md)用同一份数据展示不同工具的用法。

## 复核实现和历史记录

- 修改实现或文档前，查[维护与验证](maintenance/README.md)了解哪些文件要同步。构建和预览网页见[开发说明](../README.md#local-development)。
- 判断实现是否符合规范，先看[一致性判据](SPEC.md#如何判定一致)。已完成的[规范核验记录](maintenance/conformance.md)和[待审清单](maintenance/README.md#待审清单)分开保存。
- [TVA 迁移记录](maintenance/tva/README.md)列出原函数、测试和[手册章节去向](maintenance/tva/README.md#文档来源与章节对照)。[逐项差异](maintenance/tva/differences.md)中的“现版”指对照时的固定提交。旧脚本改法见[迁移决定](MIGRATION.md#兼容性审核清单)。

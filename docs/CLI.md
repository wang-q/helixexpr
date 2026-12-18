# hxe 命令行宿主设计

本文是实现前的设计。当前库的用法见[接入指南](HOST.md)。脚本文件只包含一段 HelixExpr 源码，可以用分号连接多个表达式。换行不触发求值，也不引入循环或赋值语句。

## TVA 的迁移范围

核对 TVA 提交 `5cd509f` 的 `src/tva.rs`、`src/cmd_tva/` 和 `tests/cli_expr*.rs`。
三个子命令最终都调用 `expr.rs` 中的 `execute_with_mode`。hxe 沿用一个执行入口，用输出模式选择行为。

| TVA 入口 | 拟用的 hxe 参数 | 输出 |
| --- | --- | --- |
| expr | 默认或 --mode eval | 每行输出求值结果 |
| expr --mode skip-null | --mode skip-null | 跳过结果为 null 的行，保留 0、false 和空字符串 |
| expr --mode filter | --mode filter | 按语言的真假规则选择原始行 |
| extend 或 expr --mode extend | --mode extend | 在原始字段后追加结果 |
| mutate 或 expr --mode mutate | --mode mutate | 按末尾绑定指定的目标替换已有列 |

TVA 的全局 --help-expr 对应语言帮助。原生 filter、select 等命令继续由 TVA 管理。
本阶段不改 TVA 的命令注册，也不要求在 hxe 中复制短模式别名。

## 输入和输出

以下是拟定的验收示例，尚不能直接运行。

```sh
hxe -E '2 as @x; @x * 3'
hxe -F score.hxe scores.tsv
printf 'a\t3\nb\t7\n' | hxe --mode filter -E '@2 > 5' -
hxe --mode extend -E '@2 * 2' scores.tsv
```

- -E/--expr 和 -F/--expr-file 二选一。脚本按 UTF-8 整体读取。无数据参数时只求值一次，首例输出 6。显式的 - 从标准输入读表，空表求值零次。过滤示例只保留第二行。
- 沿用 --row 和 --colnames 作为内联调试输入，与数据文件互斥。内联行和文件行走相同的字段转换与输出逻辑。
- 默认写标准输出。诊断写标准错误，包含源码字节范围，处理数据时加文件名和行号。先读脚本并解析，避免语法错误导致输出文件提前被截断。
- 表格输出将顶层数组展开为列。替换单列时须先验证目标存在。数组替换单列、嵌套值的文本表示、含制表符或换行的结果和多文件表头兼容规则，在实现对应模式前逐项对照旧测试决定。

## 顺序执行

hxe 与库在同一仓库。文件、表头、诊断和输出由命令行宿主管理。纯求值库和浏览器演示无需加载 TSV 读取器。

1. 命令启动时解析一次。单次无输入求值使用普通绑定。表格输入由 HelixTSV 顺序读取，绑定列名和位置，按[迁移规则](MIGRATION.md#跨行变量的初值)初始化 Session。
2. 每次读取一条记录，提供当前行和文件信息，求值一次。成功后按模式输出。过滤掉的行仍参与累计，失败的求值不提交本行绑定。写出失败立即停止，已写出的字节无法回滚。
3. 文件切换时按新表头重新绑定，保留本次命令的跨行状态。不同命令各自创建会话。跨行闭包遵循[语言手册](LANGUAGE.md#跨行保存闭包)。
4. 保持输入顺序，复用缓冲区。累计和闭包可能引用前一行的结果，首版不提供工作线程、分块调度或并行合并。JSON 输入单独设计。

## 实施与验收

| 阶段 | TVA 测试来源 | hxe 需要验证的结果 |
| --- | --- | --- |
| 单次求值与脚本 | cli_expr.rs 的 basic、from_file、file_not_found 等 | 同一源码通过 -E 和 -F 得到相同结果和错误范围，参数冲突、空脚本和不可读文件返回非零 |
| 输入与表头 | cli_expr.rs、cli_expr_headers.rs | 比较内联行、标准输入和文件，检查按名与按序取列、空表、缺列、换文件和表头输出次数 |
| 五种输出模式 | cli_expr.rs | 比较结果字节，覆盖数组、空值、假值、原始行保留及替换目标错误 |
| 跨行与多文件 | cli_expr_global_var.rs | 检查累计、过滤、重新绑定及失败后状态，补测独立命令之间没有状态泄漏 |
| 示例与格式 | cli_expr_fmt.rs、cli_expr_docs.rs、cli_expr_docs_functions.rs、cli_expr_docs_rosetta.rs | 逐例核对新语法、数值显示、标准输出和退出状态，迁移差异关联到语言规则 |

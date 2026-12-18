# 从 TVA 原生命令复用表格处理经验

对照 TVA 5cd509f 的 docs/conventions.md、src/libs/cli.rs、src/libs/io.rs 和 src/cmd_tva 下的 select、filter、uniq。目标是让按列计算沿用已有的输入、分列和表头约定。

## 先确定列，再处理记录

TVA 先在 83703c8 统一按表头解析字段，随后在 467f59c、e828dc8 将不同命令迁到 FieldResolver。7d0bde3 又集中处理分隔符。对应到 hxe，参数只解析一次，换文件或行宽变化时重新绑定，行循环只使用已确定的列号。表达式的名字仍由 Session 绑定。TVA 的字段范围和排除列表属于选列语法，不引入表达式解析器。

| 环节 | TVA 的做法 | hxe 的实现和验收 |
| --- | --- | --- |
| 参数 | header_args_with_columns 只提供能识别列名的两种模式 | 沿用 header_args 的四种互斥模式，另两种按 sort 处理元数据。沿用 get_delimiter 对文字 `\t` 的处理，同时拒绝 CR 和 LF |
| 输入 | raw_reader 区分标准输入、普通文件和多成员 gzip | 逐文件打开，避免一次持有全部文件。仅显式 stdin 读取管道，见[决策记录](DESIGN.md#为什么显式指定-stdin) |
| 表头 | select 使用 read_header_mode，按列名输出一次 | 直接用 HelixTSV。跳过注释和无列名的注释文件，保留数据区井号。用读取器位置标出物理行 |
| 换文件 | select 跳过后续表头 | hxe 每个文件重新绑定。保留原字段的模式按首表顺序回写，用列名索引避免逐列线性搜索 |
| 写出 | writer 用缓冲写出，filter 和 uniq 可逐行刷新 | 复用整行字节缓冲并检查字段后写出。保留延迟打开及显式刷新，避免额外缓冲隐藏写入错误 |
| 错误 | 各命令向上传递 I/O 错误 | 保留文件名和行号、求值字节范围和失败前已写内容。测试同时检查退出码、标准输出和磁盘内容 |

## 对照方法

取 tests/cli_select.rs 的 hash1_select_by_name、hash1_no_column_names 等用例，比较以下两条命令的输出。输入包含多行注释、列名和数据时，两者都只输出选中的列名和数据。另测注释之后缺少引用列错误的物理行号及自定义分隔符。

```sh
tva select --header-hash1 -f x,y data.tsv
hxe --header-hash1 -E '[@x,@y]' data.tsv
```

样例应使用普通文本或无前导零的整数。hxe 对引用字段推断类型，select 保留原字节。原字节保留另用 filter 验证。

## expr 兼容性复核

按 5cd509f 的 src/cmd_tva/expr.rs 复核参数优先级、空上下文、重名列重排和写出。固定行宽会阻止处理可选尾列，单值索引会丢掉同名列，统一重定向会把 print 混入结果文件。具体规则见 [CLI](CLI.md)，回归用例在 cli/tests/command.rs。

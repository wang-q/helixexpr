# 从 TVA 原生命令复用表格处理经验

对照 TVA 5cd509f 的 docs/conventions.md、src/libs/cli.rs、src/libs/io.rs 和 src/cmd_tva 下的 select、filter、uniq。目标是让按列计算沿用已有的输入、分列和表头约定。

## 先确定列，再处理记录

TVA 先在 83703c8 统一按表头解析字段，随后在 467f59c、e828dc8 将不同命令迁到 FieldResolver。7d0bde3 又集中处理分隔符。对应到 hxe，参数只解析一次，换文件或行宽变化时重新绑定，行循环只使用已确定的列号。表达式的名字仍由 Session 绑定。TVA 的字段范围和排除列表属于选列语法，不引入表达式解析器。

| 环节 | TVA 的做法 | hxe 的实现和验收 |
| --- | --- | --- |
| 参数 | header_args_with_columns 只提供能识别列名的两种模式 | 沿用 header_args 的四种互斥模式，另两种按 sort 处理元数据。沿用 get_delimiter 对文字 `\t` 的处理，文件输入也接受实际 CR 和 LF。HelixTSV 的 next_row 不接受这两个字节，分别用 read_chunk 和 append_remainder_to 读取原始数据 |
| 输入 | raw_reader 区分标准输入、普通文件和多成员 gzip | 沿用 raw_input_sources，求值前打开全部输入，避免后续文件打不开时产生部分结果。仅显式 stdin 读取管道，见[决策记录](DESIGN.md#为什么显式指定-stdin) |
| 表头 | select 使用 read_header_mode，按列名输出一次 | 直接用 HelixTSV。跳过注释和无列名的注释文件，保留数据区井号。用读取器位置标出物理行 |
| 换文件 | select 跳过后续表头 | hxe 每个文件重新绑定。保留原字段的模式按首表顺序回写，用列名索引避免逐列线性搜索 |
| 写出 | writer 用缓冲写出，filter 和 uniq 可逐行刷新 | 沿用 BufWriter 和 --line-buffered，延迟打开结果文件。退出前显式刷新并检查写入错误 |
| 错误 | 各命令向上传递 I/O 错误 | 保留文件名和行号、求值字节范围和失败前已写内容。测试同时检查退出码、标准输出和磁盘内容 |

## 对照方法

取 tests/cli_select.rs 的 hash1_select_by_name、hash1_no_column_names 等用例，比较以下两条命令的输出。输入包含多行注释、列名和数据时，两者都只输出选中的列名和数据。另测注释之后缺少引用列错误的物理行号及自定义分隔符。

```sh
tva select --header-hash1 -f x,y data.tsv
hxe --header-hash1 -E '[@x,@y]' data.tsv
```

样例应使用普通文本或无前导零的整数。hxe 对引用字段推断类型，select 保留原字节。前导零保留另用 filter 验证。非法 UTF-8 与 expr 一样替换为 U+FFFD。

## expr 兼容性复核

按 5cd509f 的 src/cmd_tva/expr.rs 复核参数优先级、空上下文、重名列重排和写出。固定行宽会阻止处理可选尾列，单值索引会丢掉同名列，统一重定向会把 print 混入结果文件。具体规则见 [CLI](CLI.md)，回归用例在 cli/tests/command.rs。

### 重跑命令行对照

在 HelixExpr 根目录执行。TVA 使用上述提交构建的本地二进制，日常 cargo test 不需要安装 TVA。

    cargo build --locked -p hxe
    python3 tools/compare_tva.py --tva ../tva/target/debug/tva

脚本逐例比较退出码和标准输出字节。重定向组还比较结果文件，错误诊断措辞由各自的集成测试检查。

| 输入 | 对照组数 | 一致 | 已确认的语言差异 |
| --- | ---: | ---: | ---: |
| 无输入、内联、标准输入，交叉五种模式 | 550 | 530 | 20 |
| 双文件，含重名、重排、缺列、空文件、打不开的后续文件 | 600 | 600 | 0 |
| 指定结果路径，含多成员 gzip、脚本优先级和重复 stdin | 25 | 25 | 0 |
| 引号列名、实际 CR 和 LF、无效分隔符、目标校验和绑定顺序 | 67 | 67 | 0 |

其中 20 组嵌套数组采用紧凑文本，TVA 会输出 Rust 调试格式。连续 as 和同一层管道中二次绑定均按 TVA grammar.pest 的 bind 规则拒绝。脚本逐项核对不同的预期输出，遇到其他差异返回非零。

对照范围不含输出覆盖保护。TVA 在解析前创建输出文件，hxe 在首次写出时打开，并在写文件前检查 mutate 目标。相关失败路径由 cli/tests/command.rs 单独验证。

### 只有表头且文件末尾没有 LF

单独用 printf x 产生一个字节的输入，传给带 -H 的命令，表达式取 @0。TVA 5cd509f 会输出表头 @0 和一条内容为 x 的记录。补上 LF 后只输出表头。原因是 src/libs/tsv/reader.rs 的 for_each_line_legacy 在 EOF 分支先调用回调，表头回调返回 Interrupted 时跳过了后面的缓冲区清空。hxe 沿用 HelixTSV 的读取位置，两种输入都只输出表头，避免把列名计入数据和执行脚本。此项由 command.rs 单独验证。

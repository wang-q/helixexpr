# 在 Rust 中读取表格和保存跨行状态

[接入指南](README.md) · [每行独立计算](#表格输入) · [跨行累计](#连续求值环境) · [行宽变化](#行宽与列名) · [字节字段](#字节字段求值)

已有表头和拆好的字段时，可以直接交给求值器。文件读取、解压和切分记录由调用方完成。
每一行只依赖本行字段时，复用绑定后的 `Program`。需要记住上一行的结果时，用 `Session`。

## 表格输入

单行求值时，可以按[列号或列名](../language/variables.md#表格输入)读取字段。
没有表头时，`eval_row("@1", &["010"], None)` 得到整数 10。
提供表头后，`eval_row("@price*2", &["010"], Some(&["price"]))` 得到整数 20。

多行共用表头时，先用 `bind_row(headers, &[])` 绑定，再逐行调用 `Program::eval_row`。
有标准环境或其他宿主函数时，使用 `Program::eval_row_with` 传入同一个回调。

```rust
use helix_expr::{parse, Value::{Int, List, Text}};

fn main() {
    let tree = parse("[@0,@price * 2]").unwrap();
    let program = tree.bind_row(&["price"], &[]).unwrap();
    for (field, total) in [("010", 20), ("15", 30)] {
        let expected = List(vec![Text(field.into()), Int(total)]);
        assert_eq!(program.eval_row(&[field]), Ok(expected));
    }
}
```

两次调用分别返回 `["010",20]` 和 `["15",30]`。`@0` 保留原字段的拼写，`@price` 读到的是整数。
`eval_row` 只转换用到的列，规则与 `Value::parse_field` 相同。见[字段转换时机](../language/evaluation.md#字段什么时候变成值)和[输入类型](../spec/evaluation.md#表格输入)。
要保留前导零，也可以把编号作为 `Value::Text` 传给 `eval`。

已有类型明确的值时，用 `bind_row(headers, extra)` 绑定表格，调用 `eval` 时先传入第 0 项原始行文本，
再按表头顺序传入各列，最后按 `extra` 的顺序传入文件名、行号等附加值。

普通 [`bind`](README.md#一次绑定多次求值) 只接受按名字读取的输入。更换表头后重新绑定，`input_indices()` 按升序给出各分支引用的输入位置，每个位置只列一次。宿主可把没用到的输入留作 `Null`，输入总长度保持不变。

## 连续求值环境

假设两个文件的列顺序不同，要保留累计金额。把下面的程序放入[示例应用](README.md#从本地源码引入)的 `src/main.rs`。
第一条记录把累计值变成 10。换表头后，一条坏记录计算失败，下一条记录从 10 继续累加。

```rust
use helix_expr::{parse, Kind, Session, Value::{Bool, Int, Null}};

fn main() {
    let tree = parse("default(@__sum,0)+@value as @__sum; @__sum >= 30").unwrap();
    let mut rows = Session::new(&tree, &["id", "value"], &[]).unwrap();
    assert_eq!(rows.eval_fields(&[b"A", b"10"], 1, "a.tsv"), Ok(Bool(false)));
    assert_eq!(rows.get("__sum"), Some(&Int(10)));

    rows.rebind(&["value", "id"]).unwrap();
    let error = rows.eval_fields(&[b"bad", b"B"], 2, "b.tsv").unwrap_err();
    assert_eq!(error.kind, Kind::Type);
    assert_eq!(rows.get("__sum"), Some(&Int(10)));
    assert_eq!(rows.eval_fields(&[b"20", b"C"], 3, "b.tsv"), Ok(Bool(true)));
    assert_eq!(rows.get("__sum"), Some(&Int(30)));

    rows.reset();
    assert_eq!(rows.get("__sum"), Some(&Null));
}
```

上例由应用决定跳过坏记录并继续处理。[hxe 遇到错误](../cli/output.md#退出码)会停止。
`reset` 恢复会话初值，列顺序仍是 `value`、`id`。用同一个程序处理两个互不相关的数据流时，可以各建一个会话。

在浏览器中运行[首行基准示例](https://wang-q.github.io/helixexpr/#row-baseline)，可以看到后续记录怎样使用第一行保存的值。

`Session::new` 接受已解析的表达式、表头和初值。初值用 `__` 开头的名字，省略 `@`。普通名字报 `UnknownName`，重复或只读名字报 `Duplicate`。
会话识别每个分号分隔的顶层表达式末尾的 `as @__名字`，缺少初值时用 `null`。
`eval` 接收整行原文、按表头排列的已定型字段、行号和文件名。`eval_with` 还可接收宿主函数。

`@__index` 和 `@__file` 由宿主传入，绑定这两个名字报 `Duplicate`。表头和会话可以同名。`@__index` 读取行号，`@"__index"` 只读取同名列。带引号的双下划线名字不回退到会话或局部绑定，缺列报 `UnknownName`。三种输入方式下的[查找顺序](../spec/evaluation.md#名字空间)可以对照查看。
`rebind` 更换表头并保留累计值，失败时原表头仍有效。
只有整行求值成功才更新状态，详见[会话的提交规则](../spec/evaluation.md#会话)。普通 `bind` 和 `bind_row` 不启用会话。

普通绑定中未提供的名字报 `UnknownName`，包括带 `__` 前缀的名字。`default(@__sum,0)` 在宿主传入 `null` 时返回 0，
缺少 `__sum` 输入时在绑定阶段报错。hxe 通过 `Session` 为[跨行目标](../language/variables.md#跨行变量)补初值。

无数据行时，宿主可用 `Session::eval_once_with` 将 `@0` 置为空文本、`@__index` 和 `@__file` 置为 `null`，并按顶层绑定目标补初值。

### 行宽与列名

行宽固定且每列有名字时使用 `Session::new` 和 `rebind`。记录长度可变时使用 `Session::new_with_width(&expr, headers, width, initial)` 和 `rebind_with_width(headers, width)`。`width` 是当前记录的实际字段数，`headers` 只传已有的名字。无表头时传 `&[]`，用空字符串补齐会声明可由 `@""` 读取的列。

例如表头为 `["x"]`、行宽为 2 时，第二列可用 `@2` 读取。下一行只有一列时，引用 `@2` 的程序重新绑定失败。失败后旧绑定和已提交的状态保持不变，hxe 遇到此错误即停止。

### 字节字段求值

`Session::eval_fields` 接受按列分开的字节切片、全局行号和文件名。`eval_fields_with` 另外接受宿主回调。字段数必须等于绑定宽度。未引用的字段不解码，引用 `@0` 时逐列检查 UTF-8 并用制表符连接。

字节字段在求值前按绑定的列转换，包括未选分支引用的列。引用列的非法 UTF-8 报 `Type`，超范围整数报 `Overflow`。转换失败时保留上一行的会话值。

输入含非法 UTF-8 时，hxe 先按[字段转换规则](../cli/input.md#字段转换)替换，再交给上述严格接口。

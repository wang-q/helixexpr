# 在 Rust 中读取表格和保存跨行状态

[接入指南](README.md) · [选择输入](#选择输入方式) · [每行独立计算](#表格输入) · [跨行累计](#连续求值环境) · [行宽变化](#行宽与列名) · [字节字段](#字节字段求值)

已有表头和拆好的字段时，可以直接交给求值器。文件读取、解压和切分记录由调用方完成。
每一行只依赖本行字段时，复用绑定后的 `Program`。需要记住上一行的结果时，用 `Session`。

## 选择输入方式

| 已有数据 | 怎样交给程序 |
| --- | --- |
| 名字和类型都已知，只按名字取值 | [`bind` 和 `eval`](README.md#一次绑定多次求值)，直接传 `Value` |
| 表头和拆好的文本 | [`bind_row` 和 `eval_row`](#表格输入)，让求值器转换需要的列 |
| 已定型的列、原始行或额外参数 | [`bind_row` 和 `eval`](#保留字段类型和附加输入)，自己安排输入顺序 |
| 读取器能直接按列号提供文本 | 实现 [`TextRow`](#按列号提供文本)，省去每行收集全部字段的步骤 |
| 整行要作为一个值传递，可能有同名键 | [构造嵌套的 `Value::List`](#传入关联列表)，通过一个名字传入 |
| 要累计或保留前一行的值 | 为每个输入流建立一个 [`Session`](#连续求值环境)。已定型的字段用 `eval`，字节切片用 [`eval_fields`](#字节字段求值) |

## 表格输入

单行求值时，`eval_row` 用 `None` 表示没有表头，按实际字段数绑定[列号](../spec/rows.md#表格输入)。
传入 `Some(headers)` 时先按表头长度绑定，绑定成功后再核对字段数。即使只读第一列，多传或少传字段也会报 `Arity`。

```rust
use helixexpr::{eval_row, Kind, Value::Int};

fn main() {
    let fields = ["010", "2"];
    assert_eq!(eval_row("@2", &fields, None), Ok(Some(Int(2))));
    let headers = Some(["price"].as_slice());
    assert_eq!(eval_row("@2", &fields, headers).unwrap_err().kind, Kind::Bounds);
    assert_eq!(eval_row("@price", &fields, headers).unwrap_err().kind, Kind::Arity);
    assert_eq!(eval_row("@price*2", &fields[..1], headers), Ok(Some(Int(20))));
}
```

只有部分列有名字或记录长短不一时，用 [`Session::new_with_width`](#行宽与列名) 分别指定列名和行宽。

多行共用表头时，先用 `bind_row(headers, &[])` 绑定，再逐行调用 `Program::eval_row`。
有标准环境或其他宿主函数时，使用 `Program::eval_row_with` 传入同一个回调。

```rust
use helixexpr::{parse, Value::{Int, List, Text}};

fn main() {
    let tree = parse("[@0,@price * 2]").unwrap();
    let program = tree.bind_row(&["price"], &[]).unwrap();
    for (field, total) in [("010", 20), ("15", 30)] {
        let expected = List([Text(field.into()), Int(total)].into());
        assert_eq!(program.eval_row(&[field]), Ok(Some(expected)));
    }
}
```

两次调用分别返回 `["010",20]` 和 `["15",30]`。`@0` 保留原字段的拼写，`@price` 读到的是整数。
`eval_row` 只转换用到的列，规则与 `Value::parse_field` 相同。参见[字段转换的时机和顺序](../spec/rows.md#字段什么时候变成值)。
要保留前导零，也可以把编号作为 `Value::Text` 传给 `eval`。

## 保留字段类型和附加输入

如果应用已经知道类型，例如编号 `"001"` 必须是文本，还想在表达式里读取参数 `@start`，
就用 `bind_row(headers, extra)` 和 `eval`。输入第 0 项留给整行原文，接着按表头顺序放各列，最后依次放附加值。

```rust
use helixexpr::{parse, Kind, Value::{Int, List, Null, Text}};

fn main() {
    let source = "[@1, @value - @start]";
    let tree = parse(source).unwrap();
    let program = tree.bind_row(&["id", "value"], &["start"]).unwrap();
    assert_eq!(program.input_indices(), &[1, 2, 3]);

    let inputs = [Null, Text("001".into()), Int(13), Int(10)];
    assert_eq!(program.eval(&inputs), Ok(Some(List([Text("001".into()), Int(3)].into()))));
    assert_eq!(program.eval(&inputs[1..]).unwrap_err().kind, Kind::Arity);
}
```

`input_indices()` 按升序列出程序各分支引用的位置，重复的位置只列一次。这里没有引用 `@0`，第 0 项可以用 `Null` 占位，
直接删掉它却会让输入长度少 1。若表达式改读 `@0`，要在第 0 项提供 `Text("001\t13".into())`。
`Program::eval_row` 只接受没有附加输入的表格程序。

## 传入关联列表

把[关联列表](../spec/values.md#关联列表)的每项构造成包含两个值的 `Value::List`，首项为 `Value::Text`。按源顺序收集各项，保留重名键。
例如输入两次位置时，按键取到第一个，按下标仍能取到第二个。

```rust
use helixexpr::{parse, Value::{Int, List, Text}};

fn main() {
    let row = List([
        List([Text("x".into()), Int(2)].into()),
        List([Text("x".into()), Int(5)].into()),
    ].into());
    let program = parse("[@row:x,last(item(@row,1))]").unwrap().bind(&["row"]).unwrap();
    assert_eq!(program.eval(&[row]), Ok(Some(List([Int(2), Int(5)].into()))));
}
```

如果只想读某一列，使用前面的 [`bind_row`](#表格输入) 即可。

## 连续求值环境

假设两个文件的列顺序不同，要保留累计金额。把下面的程序放入[示例应用](README.md#通过-cratesio-引入)的 `src/main.rs`。
第一条记录把累计值变成 10。换表头后，一条坏记录计算失败，下一条记录从 10 继续累加。

```rust
use helixexpr::{parse, Kind, Session, Value::{Bool, Int, Null}};

fn main() {
    let tree = parse("default(@__sum,0)+@value as @__sum; @__sum >= 30").unwrap();
    let mut rows = Session::new(&tree, &["id", "value"], &[]).unwrap();
    assert_eq!(rows.eval_fields(&[b"A", b"10"], 1, "a.tsv"), Ok(Some(Bool(false))));
    assert_eq!(rows.get("__sum"), Some(&Int(10)));

    rows.rebind(&["value", "id"]).unwrap();
    let error = rows.eval_fields(&[b"bad", b"B"], 2, "b.tsv").unwrap_err();
    assert_eq!(error.kind, Kind::Type);
    assert_eq!(rows.get("__sum"), Some(&Int(10)));
    assert_eq!(rows.eval_fields(&[b"20", b"C"], 3, "b.tsv"), Ok(Some(Bool(true))));
    assert_eq!(rows.get("__sum"), Some(&Int(30)));

    rows.reset();
    assert_eq!(rows.get("__sum"), Some(&Null));
}
```

上例由应用决定跳过坏记录并继续处理。[hxe 遇到错误](../cli/output.md#退出码)会停止。
`reset` 恢复会话初值，列顺序仍是 `value`、`id`。用同一个程序处理两个互不相关的数据流时，可以各建一个会话。

在浏览器中运行[首行基准示例](https://wang-q.github.io/helixexpr/#row-baseline)，可以看到后续记录怎样使用第一行保存的值。

上面的 `Session::new` 用空切片表示不提供初值。如果初值参数是 `&[("__sum", Int(100))]`，第一行累计到 110，判断结果变为真，`reset` 也会恢复到 100。
传给 `new` 和 `get` 的名字都省略 `@`。[会话的提交规则](../spec/rows.md#会话)规定哪些名字可以保存、何时补初值和更新状态。
最外层的 `as [@__sum,@current,@__n]` 同时更新 `__sum` 和 `__n`。`current` 只在本行可见。整行求值和容量检查都成功后，才能用 `get` 读到两个新值。
普通 `bind` 和 `bind_row` 不启用会话，也不会为 `default(@__sum,0)` 自动提供 `__sum`。

以分号结束的程序也会提交跨行绑定。例如 `default(@__sum,0)+@price as @__sum;` 每行成功时返回 `Ok(None)`，仍可用 `rows.get("__sum")` 读取累计值。

字段已定型时，用 `Session::eval` 依次传入整行原文、按表头排列的值、行号和文件名。`eval_with` 还可接收宿主回调。
行号和文件名分别传给 `@__index` 和 `@__file`。表头里有同名列时，以 `@"__index"` 读取原始列，详见[查找顺序](../spec/rows.md#列名和会话变量重名时)。

无数据行时，宿主可用 `Session::eval_once_with` 将 `@0` 置为空文本、`@__index` 和 `@__file` 置为 `null`，并按顶层绑定目标补初值。
这个入口只返回本次结果，不提交跨行状态。需要在下一次调用中读取更新值时，保留同一个 `Session`。

## 行宽与列名

行宽固定且每列有名字时使用 `Session::new` 和 `rebind`。记录长度可变时使用 `Session::new_with_width(&expr, headers, width, initial)` 和 `rebind_with_width(headers, width)`。`width` 是当前记录的实际字段数，`headers` 只传已有的名字。无表头时传 `&[]`，用空字符串补齐会声明可由 `@""` 读取的列。

例如只有第一列有名字，第二列按位置读取。下一条记录只有一列时，`@2` 超出行宽。这里只检查重绑是否成功，失败后仍可以用旧布局处理下一条完整记录。

```rust
use helixexpr::{parse, Kind, Session, Value::Int};

fn main() {
    let tree = parse("default(@__sum,0) + @2 as @__sum").unwrap();
    let mut rows = Session::new_with_width(&tree, &["id"], 2, &[]).unwrap();
    assert_eq!(rows.eval_fields(&[b"A", b"4"], 1, "a.tsv"), Ok(Some(Int(4))));
    let error = rows.rebind_with_width(&["id"], 1).unwrap_err();
    assert_eq!(error.kind, Kind::Bounds);
    assert_eq!(rows.eval_fields(&[b"C", b"6"], 3, "a.tsv"), Ok(Some(Int(10))));
}
```

如果重绑成功，后续记录必须符合新宽度。保留旧宽度、直接少传一个字段会在准备输入时报 `Arity`。

## 字节字段求值

`Session::eval_fields` 接受按列分开的字节切片、全局行号和文件名。`eval_fields_with` 另外接受宿主回调。
字段数必须等于绑定宽度。想避免解码整行时，按列取值并省去 `@0`。转换失败时仍可用 `get` 读取上次提交的值。
哪些字段需要解码、何时报 `Type` 或 `Overflow`，见[字段转换](../spec/rows.md#字段什么时候变成值)。

下面两次都传入相同的非法字节。只取第二列时，求值器可以跳过第一列。改为读取整行时，错误指向 `@0`。

```rust
use helixexpr::{parse, Kind, Session, Value::Int};

fn main() {
    let fields: &[&[u8]] = &[b"\xff", b"42"];
    let headers = ["id", "value"];
    let mut column = Session::new(&parse("@value").unwrap(), &headers, &[]).unwrap();
    assert_eq!(column.eval_fields(fields, 1, "a.tsv"), Ok(Some(Int(42))));

    let mut row = Session::new(&parse("@0").unwrap(), &headers, &[]).unwrap();
    let error = row.eval_fields(fields, 1, "a.tsv").unwrap_err();
    assert_eq!((error.kind, error.span), (Kind::Type, 0..2));
}
```

上述字节入口严格检查 UTF-8。hxe 使用下文的 `TextRow`，在取字段或保留原列时按[字段转换规则](../cli/input.md#字段转换)替换非法序列。

需要逐列控制类型时，用 `eval_fields_with_parser`。字段解析函数依次接收从 1 开始的物理列号和解码后的文本，同一列只处理一次。只有 `@0` 用到的字段只解码。空字段传入空串，返回的错误指向该列的引用并阻止本行提交。

```rust
use helixexpr::{parse, Session, Value, Value::*};

fn main() {
    let expr = parse("[@id,@price+1]").unwrap();
    let mut rows = Session::new(&expr, &["id","price"], &[]).unwrap();
    let result = rows.eval_fields_with_parser(
        &[b"001", b"30"], 1, "a.tsv",
        |column, s| match column {
            1 if !s.is_empty() => Ok(Text(s.into())),
            _ => Value::parse_field(s),
        },
        &mut |_, _| unreachable!(),
    );
    assert_eq!(result, Ok(Some(List([Text("001".into()), Int(31)].into()))));
}
```

## 按列号提供文本

读取器已经知道每列的位置时，可以直接实现 `TextRow`。下面的记录有三列。脚本同时用名字和位置读取第一列，转换函数只收到一次 `1`。

```rust
use helixexpr::{parse, Session, TextRow, Value};
use std::borrow::Cow;

struct Row<'a>(&'a [&'a str]);

impl TextRow for Row<'_> {
    fn width(&self) -> usize {
        self.0.len()
    }

    fn field(&self, column: usize) -> Option<Cow<'_, str>> {
        self.0.get(column.checked_sub(1)?).copied().map(Cow::Borrowed)
    }
}

fn main() {
    let expr = parse("@price + @1").unwrap();
    let mut rows = Session::new_with_width(&expr, &["price"], 3, &[]).unwrap();
    let row = Row(&["15", "unused", ""]);
    let mut parsed = Vec::new();
    let result = rows.eval_text_with_reason(
        &row, 1, "a.tsv",
        |column, text| {
            parsed.push(column);
            Value::parse_field(text)
        },
        &mut |_, _| unreachable!(),
    );
    assert_eq!(result, Ok(Some(Value::Int(30))));
    assert_eq!(parsed, [1]);
}
```

- `width` 包括末尾空字段。求值器先核对行宽，再读取字段。`field` 从 1 开始编号，空字段返回空串。需要解码时可返回 `Cow::Owned`。返回 `None` 表示解码失败，求值器报 `Type` 并记录列号。
- 脚本引用 `@0` 时，先取整行。如果读取器能借出与所有字段按制表符连接后完全一致的文本，可以用 `as_tsv` 返回它。不要包含换行符。逗号分隔的原文不能直接用作 `@0`。
- `as_tsv` 默认返回 `None`。此时求值器先按顺序读完所有字段并拼接，再读取单独引用的列，所以 `field` 必须允许重复读取。构造 `@0` 时不会调用字段转换函数。
- 所有分支引用的列都按物理位置从小到大转换，每列一次。转换先于脚本执行。失败时可从 `EvaluationError` 查看原因，会话保留上一次成功提交的值。

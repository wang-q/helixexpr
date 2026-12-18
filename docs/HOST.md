# 在 Rust 中接入 HelixExpr

如果只想试写表达式，先运行[第一条表达式](LANGUAGE.md#第一条表达式)。本页用 Rust 把同一条表达式应用到多条输入上。

## 从本地源码引入

`helix-expr` 尚未发布。假设应用目录与 `helixexpr` 目录同级，在应用的 `Cargo.toml` 中加入下列依赖。已有 `[dependencies]` 时只添加第二行。

```toml
[dependencies]
helix-expr = { path = "../helixexpr" }
```

## 一次绑定，多次求值

把下面的代码放入应用的 `src/main.rs`，运行 `cargo run`。表达式从位置中减去起点，两个断言分别核对两次输入。

```rust
use helix_expr::{parse, Value::Int};

fn main() {
    let source = "@position - @start";
    let tree = parse(source).unwrap();
    let program = tree.bind(&["position", "start"]).unwrap().optimized();
    for (position, offset) in [(180000003, 3), (180000010, 10)] {
        let inputs = [Int(position), Int(180000000)];
        assert_eq!(program.eval(&inputs), Ok(Int(offset)));
    }
}
```

表达式里的名字带 `@`，绑定时去掉前缀。`eval` 按绑定时的顺序读取值。两列都是整数时，传反仍能求值，但偏移量会变成负数。输入顺序变化后应重新绑定。程序借用表达式源码，复用程序期间要保留源码。

## 选择输入方式

| 输入和任务 | 入口 | 复用方式 |
| --- | --- | --- |
| 已有类型明确的值 | `bind`、`eval` | 输入布局相同时复用程序 |
| 从表格读来的文本字段 | [表格输入](LANGUAGE.md#表格输入)中的 `@1`、`@列名`，配合 `bind_row`、`eval_row` | 每份表头绑定一次 |
| 结果依赖前面成功的行 | [连续求值环境](LANGUAGE.md#连续求值环境)中的 `Session` | 每个独立数据流创建一个会话 |
| 表达式需要时钟或输出 | [标准环境](LANGUAGE.md#标准环境) | 由宿主决定开放的函数和输出去向 |

## 定位输入错误

上例用 `unwrap()` 核对固定输入。处理用户输入时，保留原始字符串并分别处理解析、绑定和求值错误。
下例中 `@起点` 没有对应输入，绑定失败。用错误范围直接截取 UTF-8 字符串即可得到完整名字。

```rust
use helix_expr::{Kind, parse};

fn main() {
    let source = "@位置 - @起点";
    let tree = parse(source).unwrap();
    let error = tree.bind(&["位置"]).unwrap_err();
    assert_eq!(error.kind, Kind::UnknownName);
    assert_eq!(&source[error.span], "@起点");
}
```

更多接口见[宿主调用](LANGUAGE.md#宿主调用)。需要逐行累计时，可先在浏览器运行[首行基准示例](https://wang-q.github.io/helixexpr/#row-baseline)。

宿主可调用 `Value::expression_text()`，按表达式 `str()` 的规则输出集合和标量，超限返回错误。

无输入的脚本可调用 Session::eval_once_with(&expr, &mut host)。它只求值一次，不保留会话。输入含非法 UTF-8 时，hxe 先按 TVA 规则替换，再交给下述严格接口。

## 字节字段求值

`Session::eval_fields` 接受按列分开的字节切片、全局行号和文件名。`eval_fields_with` 另外接受宿主回调。字段数必须等于绑定宽度。未引用的字段不解码，引用 `@0` 时逐列检查 UTF-8 并用制表符连接。


## 行宽与列名

行宽固定且每列有名字时使用 `Session::new` 和 `rebind`。记录长度可变时使用 `Session::new_with_width(&expr, headers, width, initial)` 和 `rebind_with_width(headers, width)`。width 是当前记录的实际字段数，headers 只传已有的名字。无表头时传 `&[]`，用空字符串补齐会声明可由 `@""` 读取的列。

例如表头为 `["x"]`、行宽为 2 时，第二列可用 `@2` 读取。下一行只有一列时，引用 `@2` 的程序重新绑定失败。失败后旧绑定和已提交的状态保持不变，hxe 遇到此错误即停止。

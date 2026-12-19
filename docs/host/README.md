# 在 Rust 中接入 HelixExpr

[文档目录](../README.md) · [选择输入方式](#选择输入方式) · [定位输入错误](#定位输入错误) · [语法树和程序复用](programs.md) · [表格与会话](rows.md) · [宿主函数](functions.md)

[入门教程](../language/README.md#第一条表达式)把起点写在表达式里。这里由 Rust 传入起点和位置，解析一次就能处理多组数据。
下列 Rust 示例都可以单独放进 `src/main.rs` 运行。成功时断言通过，程序没有输出。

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

准备好程序之后，只有求值随输入重复。`parse` 检查源码、函数名和静态调用的参数数量。`bind` 把表达式里的名字对应到输入位置。
`eval` 用这一组值执行程序。数据变了只需再调用 `eval`，列的顺序变了从 `bind` 开始，源码变了再 `parse`。

## 选择输入方式

| 输入和任务 | Rust 入口 | 使用要点 |
| --- | --- | --- |
| [已有类型明确的值](#一次绑定多次求值) | `bind`、`eval` | 输入布局相同时复用程序 |
| [把整行作为关联列表传递](#传入关联列表) | 嵌套的 `Value::List` | 按原顺序保留重名键 |
| [按列读取文本字段](rows.md#表格输入) | `bind_row`、`eval_row` | 每份表头绑定一次 |
| [跨行累计](rows.md#连续求值环境) | `Session` | 每个独立数据流创建一个会话 |
| [按列传入字节切片](rows.md#字节字段求值) | `Session::eval_fields` | [表头或行宽变化](rows.md#行宽与列名)时重绑 |
| [提供时钟或输出](functions.md#注册标准环境) | `standard::Environment` | 宿主决定开放的函数和输出去向 |
| [注册自己的函数](functions.md#宿主调用) | `parse_with_functions`、`eval_with` | 先声明参数个数，再提供实现 |
| [检查语法或推导表头](programs.md#不执行脚本也能取得列名) | `ast::parse` | 不检查函数注册表 |
| [在多种输入布局之间复用源码](programs.md#换输入顺序时重新绑定) | `ParseCache` | 每种布局分别绑定 |

## 定位输入错误

[第一个程序](#一次绑定多次求值)用 `unwrap()` 核对固定输入。处理用户输入时，保留原始字符串并分别处理解析、绑定和求值错误。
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

`Error.kind` 给出错误类别，`Error.span` 给出原始表达式的 UTF-8 字节范围，起点从 0 计，终点不含在内。
宿主根据这两个字段生成诊断文本。程序判断错误时应读取字段，避免匹配提示文字。
想先确认错误的成因，可以[按错误名查找](../TROUBLESHOOTING.md#按错误名查找)。例如 `!true` 的 `Syntax` 指向 `!`，`"abc" / 2` 的 `Type` 指向 `/`。
`range(0,3,0)` 的步长为零，`Domain` 指向函数名 `range`。
使用 `optimized()` 后，求值结果和错误位置应与原程序相同。

[失败阶段](../spec/diagnostics.md#失败阶段)列出各入口检查的内容，[错误位置](../spec/diagnostics.md#位置)说明出错时应标出哪段源码。

## 显示求值结果

宿主可调用 `Value::expression_text()`，按表达式 [`str` 的规则](../functions/text.md#把值转成文本)输出集合和标量，超限返回错误。
函数单独出现或作为集合成员时都写成 `<lambda>`，不执行函数体。Rust 的 `Display` 对数组使用调试格式，要输出表达式里的紧凑文本请用 `expression_text()`。

## 传入关联列表

把[关联列表](../language/associations.md)的每项构造成包含两个值的 `Value::List`，首项为 `Value::Text`。按源顺序收集各项，保留重名键。
例如输入两次位置时，按键取到第一个，按下标仍能取到第二个。

```rust
use helix_expr::{parse, Value::{Int, List, Text}};

fn main() {
    let row = List(vec![
        List(vec![Text("x".into()), Int(2)]),
        List(vec![Text("x".into()), Int(5)]),
    ]);
    let program = parse("[@row:x,last(item(@row,1))]").unwrap().bind(&["row"]).unwrap();
    assert_eq!(program.eval(&[row]), Ok(List(vec![Int(2), Int(5)])));
}
```

[`bind_row`](rows.md#表格输入) 仍直接使用表头和字段。只有需要把整行作为值传递时才组装关联列表。

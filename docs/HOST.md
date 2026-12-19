# 在 Rust 中接入 HelixExpr

[文档目录](README.md) · [选择输入方式](#选择输入方式) · [定位输入错误](#定位输入错误) · [宿主调用](#宿主调用) · [语法树和解析缓存](#语法树和解析缓存)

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

| 输入和任务 | Rust 入口 | 使用要点 |
| --- | --- | --- |
| [已有类型明确的值](#一次绑定多次求值) | `bind`、`eval` | 输入布局相同时复用程序 |
| [把整行作为关联列表传递](#传入关联列表) | 嵌套的 `Value::List` | 按原顺序保留重名键 |
| [按列读取文本字段](#表格输入) | `bind_row`、`eval_row` | 每份表头绑定一次 |
| [跨行累计](#连续求值环境) | `Session` | 每个独立数据流创建一个会话 |
| [按列传入字节切片](#字节字段求值) | `Session::eval_fields` | [表头或行宽变化](#行宽与列名)时重绑 |
| [提供时钟或输出](#注册标准环境) | `standard::Environment` | 宿主决定开放的函数和输出去向 |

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

`Error.kind` 给出错误类别，`Error.span` 给出原始表达式的 UTF-8 字节范围，起点从 0 计，终点不含在内。
宿主根据这两个字段生成诊断文本。程序判断错误时应读取字段，避免匹配提示文字。
例如 `!true` 的 `Syntax` 指向 `!`，`"abc" / 2` 的 `Type` 指向 `/`。
`range(0,3,0)` 的步长为零，`Domain` 指向函数名 `range`。
使用 `optimized()` 后，求值结果和错误位置应与原程序相同。

[失败阶段](spec/08-errors.md#失败阶段)列出各入口检查的内容，[错误位置](spec/08-errors.md#位置)说明出错时应标出哪段源码。

## 显示求值结果

宿主可调用 `Value::expression_text()`，按表达式 [`str` 的规则](expr/text.md#把值转成文本)输出集合和标量，超限返回错误。
函数单独出现或作为集合成员时都写成 `<lambda>`，不执行函数体。Rust 的 `Display` 对数组使用调试格式，要输出表达式里的紧凑文本请用 `expression_text()`。

## 传入关联列表

把每项构造成包含两个值的 `Value::List`，首项为 `Value::Text`。按源顺序收集各项，保留重名键。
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

`bind_row` 仍直接使用表头和字段。只有需要把整行作为值传递时才组装关联列表。

## 表格输入

单行求值时，可以按[列号或列名](expr/variables.md#表格输入)读取字段。
没有表头时，`eval_row("@1", &["010"], None)` 得到整数 10。
提供表头后，`eval_row("@price*2", &["010"], Some(&["price"]))` 得到整数 20。

多行共用表头时，先用 `bind_row(headers, &[])` 绑定，再逐行调用 `Program::eval_row`。
有标准环境或其他宿主函数时，使用 `Program::eval_row_with` 传入同一个回调。

`@0` 用制表符连接原字段。只推断表达式引用的列，包括未选分支。
`Value::parse_field` 将空字段读为 `Null`，其余依次尝试整数、浮点数和文本。
整数字段超出 `i64` 范围时报 `Overflow`，非有限浮点字段按浮点数读取。
要保留前导零或传入额外状态，用 `eval` 传入已经确定类型的值。

已有类型明确的值时，用 `bind_row(headers, extra)` 绑定表格，调用 `eval` 时先传入第 0 项原始行文本，
再按表头顺序传入各列，最后按 `extra` 的顺序传入文件名、行号等附加值。

普通 `bind` 只接受按名字读取的输入。更换表头后重新绑定，`input_indices()` 按升序给出各分支引用的输入位置，每个位置只列一次。宿主可把没用到的输入留作 `Null`，输入总长度保持不变。

## 连续求值环境

在浏览器中运行[首行基准示例](https://wang-q.github.io/helixexpr/#row-baseline)，可以看到后续记录怎样使用第一行保存的值。

`Session::new` 接受已解析的表达式、表头和初值。初值用 `__` 开头的名字，省略 `@`。普通名字报 `UnknownName`，重复或只读名字报 `Duplicate`。
会话识别每个分号分隔的顶层表达式末尾的 `as @__名字`，缺少初值时用 `null`。
`eval` 接收整行原文、按表头排列的已定型字段、行号和文件名。`eval_with` 还可接收宿主函数。
例如对 `default(@__sum,0)+@value as @__sum; @__sum >= 30` 依次输入 10 和 20，
返回 `false` 和 `true`，此时 `get("__sum")` 读到整数 30。

`@__index` 和 `@__file` 由宿主传入，绑定这两个名字报 `Duplicate`。表头和会话可以同名。`@__index` 读取行号，`@"__index"` 只读取同名列。带引号的双下划线名字不回退到会话或局部绑定，缺列报 `UnknownName`。
`rebind` 更换表头并保留累计值，失败时原表头仍有效。`reset` 恢复创建时的初值。
只有整行求值成功才更新状态，详见[会话的提交规则](spec/10-extensions.md#会话)。普通 `bind` 和 `bind_row` 不启用会话。

普通绑定中未提供的名字报 `UnknownName`，包括带 `__` 前缀的名字。`default(@__sum,0)` 在宿主传入 `null` 时返回 0，
缺少 `__sum` 输入时在绑定阶段报错。hxe 通过 `Session` 为[跨行目标](expr/variables.md#跨行变量)补初值。

无数据行时，宿主可用 `Session::eval_once_with` 将 `@0` 置为空文本、`@__index` 和 `@__file` 置为 `null`，并按顶层绑定目标补初值。

### 行宽与列名

行宽固定且每列有名字时使用 `Session::new` 和 `rebind`。记录长度可变时使用 `Session::new_with_width(&expr, headers, width, initial)` 和 `rebind_with_width(headers, width)`。`width` 是当前记录的实际字段数，`headers` 只传已有的名字。无表头时传 `&[]`，用空字符串补齐会声明可由 `@""` 读取的列。

例如表头为 `["x"]`、行宽为 2 时，第二列可用 `@2` 读取。下一行只有一列时，引用 `@2` 的程序重新绑定失败。失败后旧绑定和已提交的状态保持不变，hxe 遇到此错误即停止。

### 字节字段求值

`Session::eval_fields` 接受按列分开的字节切片、全局行号和文件名。`eval_fields_with` 另外接受宿主回调。字段数必须等于绑定宽度。未引用的字段不解码，引用 `@0` 时逐列检查 UTF-8 并用制表符连接。

字节字段在求值前按绑定的列转换，包括未选分支引用的列。引用列的非法 UTF-8 报 `Type`，超范围整数报 `Overflow`。转换失败时保留上一行的会话值。

输入含非法 UTF-8 时，hxe 先按[字段转换规则](cli/input.md#字段转换)替换，再交给上述严格接口。

## 宿主调用

[宿主规范](spec/10-extensions.md)定义函数注册、表格和会话的共同要求。

宿主用 `parse_with_functions` 声明专用函数名和参数个数，
用 `eval_with` 提供实现。裸函数名先查显式注册的宿主函数，再查内置函数。
HelixLang [接入公共语法](DESIGN.md#符号设计与宿主语言兼容性)时应为绘图扩充使用独立的函数名。
例如 `cos` 仍按弧度计算，旧图稿中的度数要显式换算。
有可变参数时，`parse_with_registry` 按名称向宿主查询参数个数的闭区间。
例如 `print` 返回 `Some(1..=usize::MAX)`，未注册的函数返回 `None`。
`builtin_arity` 返回内置函数接受的参数个数范围，不包含宿主覆盖。

### 调用函数值

`Program::capture` 保存一元闭包时只保留函数体可能读取的外部值，返回的 `Closure` 借用程序。对普通求值返回的 `Value::Lambda`，宿主可取得 `Function`，用 `arity()` 查询参数个数，再调用 `call` 或 `call_with` 传入参数。`Function` 与程序共享代码，原程序释放后仍可调用。

表达式内的递归调用共享本次求值的[工作量预算](spec/09-limits.md#工作量和容量)。宿主通过 `Function::call` 或 `call_with` 另行调用函数时，会获得新的预算。
求值器会计入宿主函数的实参求值和返回值，但无法中断正在执行的 Rust 回调。回调内的计算、内存分配和 I/O 等待由宿主控制。

## 注册标准环境

普通 `parse` 保持纯求值，遇到未注册的环境函数报 `UnknownName`。需要[标准环境函数](expr/functions.md#标准环境)时，用 `parse_with_registry(source, standard::arity)` 注册名字和参数数量，用 `eval_with` 传入 `standard::Environment` 的 `call`。原生环境可以读取进程变量，只应向可信表达式开放。宿主也可以只注册部分函数，或在求值回调中替换时钟和输出。

```rust
use helix_expr::{parse_with_registry, standard, Value};

fn main() {
    let expr = parse_with_registry("version()", standard::arity).unwrap();
    let program = expr.bind(&[]).unwrap();
    let mut env = standard::Environment::native("demo");
    let result = program.eval_with(&[], &mut |name, args| env.call(name, args));
    assert_eq!(result, Ok(Value::Text("demo".into())));
}
```

## 语法树和解析缓存

`ast::parse` 返回独立的语法树，保留方法调用、管道、占位符和绑定名。
它只检查语法，允许宿主稍后解析函数名。`header_names` 按最后一项生成列名。直接引用跨行名字时保留 `@`，显式绑定使用去掉 `@` 的目标名。
`get_mutate_target` 读取末项的绑定名。`format` 用于显示，省略分组括号和原始字面量写法。

`ParseCache::default()` 创建调用方持有的缓存。`cache.parse(source)` 只保存成功解析的表达式，
源码在缓存使用期间须保持有效。每次绑定表头都产生独立程序。
`len` 返回已缓存的表达式数，`clear` 清空缓存。

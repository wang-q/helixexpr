# 在 Rust 中扩展函数环境

[接入指南](README.md) · [注册自己的函数](#宿主调用) · [调用函数值](#调用函数值) · [标准环境](#注册标准环境) · [接收输出](#只启用输出函数) · [控制开销](#控制调用开销)

只需要内置函数时使用 `parse`。要让表达式调用 Rust 代码，注册函数名并提供回调。
反过来，Rust 拿到表达式返回的匿名函数后也能继续调用它。

## 宿主调用

[宿主规范](../spec/10-extensions.md)定义函数注册、表格和会话的共同要求。

下面给输入的整数位置加上应用提供的偏移量。把代码放进[示例应用](README.md#从本地源码引入)，运行 `cargo run`。
解析时用 `parse_with_functions` 声明 `shift` 需要一个实参。求值时 `eval_with` 把函数名和已经求出的值交给 Rust 回调。

```rust
use helix_expr::{parse_with_functions, Kind, Value::Int};

fn main() {
    let source = "shift(@position)";
    let tree = parse_with_functions(source, &[("shift", 1)]).unwrap();
    let program = tree.bind(&["position"]).unwrap();
    let offset = 3;
    let mut shift = |name: &str, args: &[helix_expr::Value]| match (name, args) {
        ("shift", [Int(n)]) => n.checked_add(offset).map(Int).ok_or(Kind::Overflow),
        ("shift", _) => Err(Kind::Type),
        _ => Err(Kind::UnknownName),
    };
    assert_eq!(program.eval_with(&[Int(10)], &mut shift), Ok(Int(13)));
    let error = program.eval_with(&[Int(i64::MAX)], &mut shift).unwrap_err();
    assert_eq!(error.kind, Kind::Overflow);
    assert_eq!(&source[error.span], "shift");
}
```

回调返回错误类别，求值器补上调用位置。把 `shift(@position)` 写成 `shift()` 会在解析时报 `Arity`，回调没有机会执行。

裸函数名先查显式注册的宿主函数，再查内置函数。
HelixLang [接入公共语法](../design/hosts.md#符号设计与宿主语言兼容性)时应为绘图扩充使用独立的函数名。
例如 `cos` 仍按弧度计算，旧图稿中的度数要显式换算。
有可变参数时，`parse_with_registry` 按名称向宿主查询参数个数的闭区间。
例如 `print` 返回 `Some(1..=usize::MAX)`，未注册的函数返回 `None`。
`builtin_arity` 返回内置函数接受的参数个数范围，不包含宿主覆盖。

## 调用函数值

`Program::capture` 保存一元闭包时只保留函数体可能读取的外部值，返回的 `Closure` 借用程序。对普通求值返回的 `Value::Lambda`，宿主可取得 `Function`，用 `arity()` 查询参数个数，再调用 `call` 或 `call_with` 传入参数。`Function` 与程序共享代码，原程序释放后仍可调用。

```rust
use helix_expr::{parse, Value::{Int, Lambda}};

fn main() {
    let tree = parse("x => @x + @offset").unwrap();
    let program = tree.bind(&["offset"]).unwrap();
    let Lambda(add) = program.eval(&[Int(3)]).unwrap() else {
        panic!("expected a function");
    };
    drop(program);
    assert_eq!(add.arity(), 1);
    assert_eq!(add.call(vec![Int(10)]), Ok(Int(13)));
}
```

这里的 `@offset` 在创建函数时[由闭包保存](../language/lambda.md#闭包捕获)。用 `call_with` 调用依赖宿主函数的闭包时，仍须提供回调。

## 注册标准环境

普通 `parse` 保持纯求值，遇到未注册的环境函数报 `UnknownName`。需要[标准环境函数](../functions/README.md#标准环境)时，用 `parse_with_registry(source, standard::arity)` 注册名字和参数数量，用 `eval_with` 传入 `standard::Environment` 的 `call`。原生环境可以读取进程变量，只应向可信表达式开放。宿主也可以只注册部分函数，或在求值回调中替换时钟和输出。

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

### 只启用输出函数

假设应用想收集脚本输出，同时让时钟和进程信息保持不可用。解析时只注册 `print` 和 `eprint`，
求值时用 `Environment::new` 把消息交给应用。回调按顺序收到输出通道和完整的一行文本，包括行尾换行符。

```rust
use helix_expr::{parse_with_registry, standard, Kind, Value::Int};
use standard::Channel::{Stderr, Stdout};

fn main() {
    let output_only = |name: &str| match name {
        "print" | "eprint" => standard::arity(name),
        _ => None,
    };
    let error = parse_with_registry("cwd()", output_only).unwrap_err();
    assert_eq!(error.kind, Kind::UnknownName);

    let tree = parse_with_registry(r#"eprint("start"); print(21) * 2"#, output_only).unwrap();
    let program = tree.bind(&[]).unwrap();
    let mut messages = Vec::new();
    let mut env = standard::Environment::new("demo", |channel, line| {
        messages.push((channel, line.to_owned()));
        Ok(())
    });
    let result = program.eval_with(&[], &mut |name, args| env.call(name, args));
    drop(env);
    assert_eq!(result, Ok(Int(42)));
    assert_eq!(messages, [(Stderr, "start\n".into()), (Stdout, "21\n".into())]);
}
```

`print(21)` 返回整数 21，后面仍可乘以 2。已经交给回调的输出会保留，即使后续计算失败。
写出回调返回 I/O 错误时，求值器在对应函数名处报告 `Io`。

## 控制调用开销

先确定一次请求会执行几次求值，再决定哪些对象可以共享。

| 要限制的内容 | 何时重新计数 | 宿主需要做什么 |
| --- | --- | --- |
| 表达式工作量和调用深度 | 每次程序求值，或 Rust 直接执行 `Function::call`、`call_with` 时 | 同一次表达式中的递归调用共用预算。批量调用时另行限制请求的总工作量 |
| 输出字节 | 每次创建 `Environment` 时 | 两个通道共享额度。多行共用一个实例时，前面各行写出的字节也计入。hxe 为每行单独计数 |
| 跨行状态大小 | 初始化和每行提交时检查整份状态 | 需要独立累计时，为每条输入流[建立自己的会话](rows.md#连续求值环境) |

[资源限制](../spec/09-limits.md#工作量和容量)给出各项额度。求值器会计入宿主函数的实参求值和返回值，
但无法中断正在执行的 Rust 回调。回调内的计算、内存分配和 I/O 等待由宿主控制。

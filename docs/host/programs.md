# 在 Rust 中检查源码和复用程序

[接入指南](README.md) · [语法树和解析缓存](#语法树和解析缓存) · [推导列名](#不执行脚本也能取得列名) · [复用表达式](#换输入顺序时重新绑定) · [优化](#预先计算常量)

如果只运行一条规则，先按[接入示例](README.md#一次绑定多次求值)解析并绑定一次，之后重复调用 `eval`。
若应用还要显示脚本结构，或处理多条规则、不同的列布局，可以分开保存下面的对象。

## 语法树和解析缓存

| 应用需要什么 | 使用什么 | 哪些变化需要重新处理 |
| --- | --- | --- |
| 在编辑器中看表达式如何分组 | `ast::parse` 得到 `ast::Expr` | 源码变化时重新解析 |
| 检查函数调用，准备绑定 | `parse` 返回的 `Expression` | 源码或[函数注册表](functions.md#宿主调用)变化时重新解析 |
| 多条核心表达式反复出现 | 调用方持有的 `ParseCache` | 按源码查找，只缓存解析成功的表达式 |
| 同一条规则反复计算 | `bind` 或 `bind_row` 得到的 `Program` | 输入名字或位置变化时重新绑定。只改值时直接求值 |
| 沿用上一行的累计值 | [Session](rows.md#连续求值环境) | 换列布局用 `rebind`，开始另一批数据可用 `reset` |

## 不执行脚本也能取得列名

`ast::parse` 返回独立的语法树，保留方法调用、管道、占位符和绑定名。它只检查语法，允许宿主稍后解析函数名。
例如下面的应用能先预览输出的两列，再指出 `shift` 还没有注册。

```rust
use helix_expr::{ast, parse, Kind};

fn main() {
    let source = "[@1, shift(@position) as @offset]";
    let tree = ast::parse(source).unwrap();
    let headers = ["id".to_owned(), "position".to_owned()];
    assert_eq!(tree.header_names(&headers), ["id", "offset"]);
    assert_eq!(tree.get_mutate_target(), None);
    assert_eq!(parse(source).unwrap_err().kind, Kind::UnknownName);

    let update = ast::parse("@position + 1 as @position").unwrap();
    assert_eq!(update.get_mutate_target().as_deref(), Some("position"));
}
```

`header_names` 按最后一项生成列名。直接引用跨行名字时保留 `@`，显式绑定使用去掉 `@` 的目标名。
`get_mutate_target` 要求末项本身是绑定，所以数组中的 `as @offset` 只提供列名。
`format` 用于显示，可能省略分组括号和原始字面量写法。要重新执行或标出错误位置，请保留原始源码。

## 换输入顺序时重新绑定

两批数据都含有 `position` 和 `start`，只是顺序不同。缓存只保存同一段源码的解析结果，每种输入布局各自绑定。
下面故意对两个程序传入同一组值，以便看出输入顺序的影响。

```rust
use helix_expr::{Kind, ParseCache, Value::Int};

fn main() {
    let source = "@position - @start";
    let mut cache = ParseCache::default();
    let first = cache.parse(source).unwrap().bind(&["position", "start"]).unwrap();
    let second = cache.parse(source).unwrap().bind(&["start", "position"]).unwrap();
    assert_eq!(cache.len(), 1);
    assert_eq!(first.eval(&[Int(13), Int(10)]), Ok(Int(3)));
    assert_eq!(second.eval(&[Int(13), Int(10)]), Ok(Int(-3)));

    assert_eq!(cache.parse("1+").unwrap_err().kind, Kind::Syntax);
    assert_eq!(cache.len(), 1);
    cache.clear();
    assert!(cache.is_empty());
    assert_eq!(second.eval(&[Int(10), Int(13)]), Ok(Int(3)));
}
```

`ParseCache::default()` 创建空缓存。`len` 给出缓存的表达式数，`clear` 清空缓存，已经绑定的程序仍可继续使用。
缓存和程序都借用源码，请让源字符串保持有效。`cache.parse` 使用普通 `parse` 的函数环境。
应用注册过自己的函数时，用 [parse_with_registry](functions.md#宿主调用) 或 `parse_with_functions` 解析，按实际使用的函数环境保存结果。

## 预先计算常量

`Program::optimized()` 返回新程序。可以把它和原程序放在相同的输入下运行，核对结果和错误。
例如关闭换算时，未选分支中的错误不应提前出现。打开换算后，两种程序都应在 `int` 报错。

```rust
use helix_expr::{parse, Kind, Value::{Bool, Int}};

fn main() {
    let source = r#"if(@convert, int("bad"), 2 * 3)"#;
    let program = parse(source).unwrap().bind(&["convert"]).unwrap();
    for p in [&program, &program.optimized()] {
        assert_eq!(p.eval(&[Bool(false)]), Ok(Int(6)));
        let error = p.eval(&[Bool(true)]).unwrap_err();
        assert_eq!(error.kind, Kind::Type);
        assert_eq!(&source[error.span], "int");
    }
}
```

[优化约束](../spec/05-evaluation.md#优化约束)还要求保持宿主调用次数和顺序。需要读取哪些列可以查 [input_indices](rows.md#表格输入)。
完整类型和方法签名可以在仓库根目录用 `cargo doc --locked -p helix-expr --no-deps --open` 查阅。

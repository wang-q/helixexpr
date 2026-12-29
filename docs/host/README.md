# 在 Rust 中接入和复用 HelixExpr

[文档目录](../README.md) · [第一个程序](#一次绑定多次求值) · [错误处理](#定位输入错误) · [共享值](#构造和共享文本与数组) · [读取结果](#读取和比较值) · [复用与缓存](#语法树和解析缓存) · [表格与会话](rows.md) · [宿主函数](functions.md) · [嵌入 HXS](#嵌入-hxs)

[位置差示例](../spec/README.md#读懂一条管道)把起点写在表达式里。这里由 Rust 传入起点和位置。先对两组输入复用同一条规则，再试试改变输入顺序、处理错误和预览表头。
本指南的每个 Rust 代码块都可以单独作为 `src/main.rs` 运行。成功时断言通过，程序没有输出。

## 通过 crates.io 引入

HelixExpr 的 Cargo 包名和 Rust 引用名都是 `helixexpr`。同一个包还提供[命令行程序 hxe](../cli/README.md#运行第一条命令)。
只嵌入表达式引擎时，用 `default-features = false` 关闭默认特性，避免引入 `clap`、`flate2` 和 `helixtsv`。
从 0.1.2 起，宿主可以在一次求值中[读取程序结束时的绑定](#读取程序结束时的绑定)。

还没有应用时，运行 `cargo new --bin offsets`，然后进入 `offsets` 目录。
在应用的 `Cargo.toml` 中加入下列依赖。已有 `[dependencies]` 时只添加第二行。

```toml
[dependencies]
helixexpr = { version = "0.2.2", default-features = false }
```

### 从本地源码引入

联调未发布的修改时，可以把 `helixexpr` 仓库放在与应用同级的目录，将上面的依赖行替换为本地路径。

```toml
helixexpr = { path = "../helixexpr", default-features = false }
```

### 通过 Git 标签引入

复测旧版本时可按标签指定提交。例如下面的依赖固定到 `v0.1.2`，该版本还没有概率和统计函数。Cargo 会把标签对应的提交写入锁文件。

```toml
helixexpr = { git = "https://github.com/wang-q/helixexpr.git", tag = "v0.1.2", default-features = false }
```

### 选择概率和统计函数

默认开启 `cli` 和 `probability`。前者提供 hxe，后者同时启用 [`dist:`](../functions/probability.md) 和 [`stat:`](../functions/statistics.md)，不引入新依赖。已发布的 0.2.2 及更早版本没有 `probability` 特性。

使用支持该特性的版本时，若只需要库和统计函数，在[上面的 crates.io 依赖](#通过-cratesio-引入)中保留 `default-features = false`，再加上 `features = ["probability"]`。本地路径依赖使用相同的设置。

```toml
helixexpr = { path = "../helixexpr", default-features = false, features = ["probability"] }
```

| 选用的特性 | hxe | `dist:` 和 `stat:` |
| --- | --- | --- |
| 默认 | 有 | 内置 |
| 仅 `probability` | 无 | 内置 |
| 仅 `cli` | 有 | 宿主可注册 |
| 全关 | 无 | 宿主可注册 |

原先宿主若提供 `dist:normal_quantile`，启用后同一全名将调用内置函数。自定义成员也要移到应用自己的前缀，或确保依赖图中未启用 `probability`。入口、导入的库和嵌入的表达式均按[同一规则](../spec/functions.md#核心和注册表)检查函数全名。

在 HXS 中可以把 `dist:normal_quantile` 作为一元回调，固定自由度的 t 分位数写成 `p=>dist:t_quantile(@p,4)`。分组回归按各组残差自由度计算一次临界值。需要多次使用同一批数据时，先绑定 `dist:normal_sample(1000,42) as @xs`。筛选观测、概率位置和绘图坐标的有效性由宿主决定。

下面的纯表达式在普通和优化程序中都消耗 304,016 个[工作量单位](#跨程序共享工作量)，默认额度为 1,000,000。结果含 4,000 个理论分位数的项数和两端，约为 `[4000,-3.662260,3.662260]`。这个测量不含绘图库初始化或绘图开销。

```text
map(range(0,4000),i=>(@i+0.5)/4000) as @ps;
map(@ps,dist:normal_quantile) as @qs;
[count(@qs),first(@qs),last(@qs)]
```

## 核心与宿主的职责

HelixExpr 负责解析、绑定和求值。宿主负责提供输入、处理输出与诊断，以及决定是否启用[标准环境](functions.md#注册标准环境)和[会话](rows.md#连续求值环境)。
例如 hxe 用 HelixTSV 读取表格，按输入顺序求值。绘图宿主可在求值后把结果转换为坐标，需要时再检查有效范围与精度。Rust 接口不要求输入来自文件或表格。各项目的开发分工见[维护文档](../maintenance/README.md#项目分工)。

## 一次绑定，多次求值

把下面的代码放入应用的 `src/main.rs`，运行 `cargo run`。表达式从位置中减去起点，两个断言分别核对两次输入。

```rust
use helixexpr::{parse, Value::Int};

fn main() {
    let source = "@position - @start";
    let tree = parse(source).unwrap();
    let program = tree.bind(&["position", "start"]).unwrap();
    for (position, offset) in [(180000003, 3), (180000010, 10)] {
        let inputs = [Int(position), Int(180000000)];
        assert_eq!(program.eval(&inputs), Ok(Some(Int(offset))));
    }
}
```

`parse` 检查源码、函数名和静态调用的参数数量。`bind` 把表达式里的名字对应到输入位置，绑定时去掉 `@`。
`eval` 按绑定时的顺序读取值。试着把 `inputs` 里的两项调换，两列都是整数，运算仍成功，断言却会因偏移量变成负数而失败。

如果输入已经是字段，见[传入表格或整行数据](rows.md#选择输入方式)。如果规则要读取时钟、打印或调用应用的代码，解析时还要[注册函数](functions.md)。

## 跨程序共享工作量

从单个函数到多套配置，见[用函数值组合独立程序](libraries.md)。
由宿主提供源码时，见[加载静态依赖](libraries.md#加载静态依赖)。

宿主在一次操作开始时创建一份 `WorkBudget`，依次传给多个程序，让它们共用求值额度。下例先生成 600000 个数，再在另一个程序中生成同样多的数。第二次调用超过[工作量上限](../spec/diagnostics.md#工作量和容量)。

```rust
use helixexpr::{LimitReason, WorkBudget, parse};

fn main() {
    let mut work = WorkBudget::default();
    let a = parse("len(range(0,600000))").unwrap().bind(&[]).unwrap();
    let b = parse("range(0,600000)").unwrap().bind(&[]).unwrap();
    let start = work.remaining();
    a.eval_detailed_in(&[], &mut |_, _| unreachable!(), &mut work).unwrap();
    let after_a = work.remaining();
    assert!(start - after_a >= 600_000);
    let err = b.eval_bindings_in(&[], &mut |_, _| unreachable!(), &mut work).unwrap_err();
    assert_eq!(err.limit_reason, Some(LimitReason::Work));
    assert!(work.remaining() > 0 && work.remaining() <= after_a);
    assert!(b.eval(&[]).is_ok());
}
```

`eval_detailed_in` 取结果，`eval_bindings_in` 同时取可见绑定，`eval_segments_in` 在额度参数后还接收每段的回调。三者都保留失败前已扣除的工作量。各次调用有独立的局部绑定、源码位置和调用栈。

`WorkBudget::charged()` 返回从创建起累计扣除的求值工作量，包含启用统计之前的扣费。`remaining()` 返回普通求值的剩余额度。用调用前的余额减去调用后的余额，可得这次调用实际扣除的工作量。一次申请超过余额时，这笔申请不会扣除，所以超限后余额仍可能大于零。读数不含分段导出的额外额度，也无法区分同一次调用里的各个函数。

宿主可用 `WorkBudget::new(10_000_000)` 为一次操作分配 1000 万单位。普通求值和分段导出中间函数各有这么多额度，分别跨程序累计，不能互相借用。传入零时，第一笔非零扣费就会失败。额度由宿主选择，表达式无法自行提高。加大额度也会允许更大的数组和字符串，宿主应按可用内存选择上限。求值深度、导入缓存、会话保留量和标准环境输出仍按各自的规则检查。

普通求值入口仍各自创建额度，下一次独立操作也可用 `WorkBudget::default()` 重新开始。

### 按源码位置查看工作量

要按源码位置记录工作量，用 `WorkBudget::profiled()` 代替 `WorkBudget::default()`，额度相同。每次求值返回后，包括出错时，用 `sites()` 读取这份额度累计的统计。自定额度可写成 `WorkBudget::new(10_000_000).with_profile()`。中途调用 `with_profile()` 只从此时起记录，不补回已扣的额度。再次启用会保留已有记录。未启用统计时不保存位置记录。下面的 `len` 在同一位置执行三次。

```rust
use helixexpr::{WorkBudget, parse};

fn main() {
    let text = "map([1,2,3], x => len(range(0,@x)))";
    let program = parse(text).unwrap().with_source_id("main").bind(&[]).unwrap();
    let mut work = WorkBudget::new(10_000_000).with_profile();
    program.eval_detailed_in(&[], &mut |_, _| unreachable!(), &mut work).unwrap();
    let len = work.sites().find(|s| &text[s.span.clone()] == "len").unwrap();
    assert_eq!(len.visits, 3);
    let assigned: usize = work.sites().map(|s| s.exclusive).sum();
    assert_eq!(assigned, work.charged());
}
```

每条 `WorkSite` 按**来源身份和 UTF-8 字节范围**合并。循环执行同一位置只更新计数。记录数随不同位置数增长，宿主可在求值结束后按 `exclusive` 排序。

| 来源标识的用法 | 相同字节范围的统计 |
| --- | --- |
| 同一份源码分段或重复解析，向 `with_source_id` 传入同一个 `Arc<str>` 的克隆 | 合并 |
| 两次分别传入字符串 `"main"`，或重新加载同名库 | 分开，即使名字完全相同 |
| 都未设置来源标识 | 合并。分析多份源码时应逐份指定来源 |

`sites()` 按名字和范围排列，同名同范围的不同来源没有约定的先后次序。用 `Arc::ptr_eq` 核对来源身份，直接比较字符串无法区分同名外部函数。详见[导入库的来源标识](libraries.md#加载静态依赖)。

- `visits` 统计进入该复合表达式的次数，包括参数求值失败的尝试。宿主回调可能尚未执行。
- `inclusive` 包含在此位置求值期间执行的子表达式和库函数。外层和内层的这个数不能相加。递归进入同一位置时，各层都会累计内层工作，所以单条记录的 `inclusive` 也可能超过总扣费。
- `exclusive` 扣除已记录的子表达式用量。总扣费减去全部 `exclusive` 是未归入位置的用量，例如装入外部输入的开销。分段导出的独立额度不参与计算。

统计跟随实际执行。单独读取常量和变量、分组花括号不产生位置。折叠后直接取值或合并执行时，工作量归入实际执行的位置，原来各个子表达式可能不再出现。比较两份报告时应保持优化方式相同。

## 判断程序有没有返回值

`Program::eval`、`Session::eval` 和独立的 `eval_row` 都把成功的结果放在 `Option<Value>` 中。
`Ok(Some(Value::Null))` 是返回空值，`Ok(None)` 是程序执行成功、没有返回值。失败仍由 `Err` 报告。

```rust
use helixexpr::{parse, Value};

fn main() {
    let value = parse("null").unwrap().bind(&[]).unwrap();
    assert_eq!(value.eval(&[]), Ok(Some(Value::Null)));

    let steps = parse("1 as @x; @x + 2;").unwrap();
    assert!(!steps.returns_value());
    assert_eq!(steps.bind(&[]).unwrap().eval(&[]), Ok(None));
}
```

需要值的宿主可以在调用前检查 `Expression::returns_value()` 或 `Program::returns_value()`，避免先执行脚本再发现缺少结果。
这项检查依据解析后有没有[结果表达式](../spec/syntax.md#多步计算和注释)。文本和注释中的分号不影响判断，执行时仍可能出错。

## 读取程序结束时的绑定

宿主需要把一段程序里的名字传给下一段时，调用 `Program::eval_bindings`。它只执行一次，返回的 `Evaluation` 同时保存 `result` 和 `bindings`。
`result` 与 `eval` 的返回值含义相同。末尾的分号丢弃结果，仍能从 `bindings` 取出绑定。

```rust
use helixexpr::{parse, Value::Int};

fn main() {
    let setup = parse("[@width - 2, 3] as [@x, @y]; (n => @n + @y) as @shift;").unwrap();
    let program = setup.bind(&["width"]).unwrap();
    let output = program.eval_bindings(&[Int(20)]).unwrap();
    assert_eq!(output.result, None);
    assert_eq!(output.bindings.len(), 3);
    assert_eq!(output.bindings["x"], Int(18));
    assert!(!output.bindings.contains_key("width"));

    let next = parse("@shift(4) as @y; @y * 2").unwrap().bind(&["shift"]).unwrap();
    let result = next.eval_bindings(&[output.bindings["shift"].clone()]).unwrap();
    assert_eq!(result.bindings["y"], Int(7));
    assert_eq!(result.result, Some(Int(14)));
}
```

`bindings` 是 `BTreeMap<String, Value>`，键不带 `@`。它只包含程序末尾仍可见的局部名字，包括结果表达式引入的名字。
同名时取最后一次绑定。输入、函数形参和已退出的[局部作用域](../spec/evaluation.md#引入绑定)中的名字不在表中。
每次求值从新的局部作用域开始。上例第二段只接收 `shift`，函数仍能读到定义时的 `y`。

使用宿主函数时，调用 `eval_bindings_with(&inputs, &mut host)`。两个入口失败时都返回 `DetailedError`，不交付部分绑定。已经执行的宿主调用不会重放或撤销。
读取现有值无需额外构造数组。把原本可跳过的函数定义保存为闭包会使用本次求值的[工作额度](../spec/diagnostics.md#工作量和容量)。
只需要结果时用 `eval` 或 `eval_with`。跨行保留会话变量见 [Session](rows.md#连续求值环境)。

## 在绑定前查看引用

`Expression::references()` 按源码位置列出每次外部读取、顶层会话写入目标和宿主函数引用。`ReferenceKind::HostCall` 包括直接调用和以[注册全名](functions.md#注册可传递的函数)取函数值。`kind` 中的名字去掉词间空白和注释，`spelling` 与范围保留原始写法。局部名字、函数参数和内置函数全名已经排除，未选分支和字面量模板中的引用仍会列出。外部传入的函数值还可能调用其他宿主函数。

```rust
use helixexpr::{parse, ReferenceKind};

fn main() {
    let expr = parse(r#"@price as @p; [@p, @__s, @"__s"]"#).unwrap();
    let refs = expr.references();
    assert_eq!(refs.len(), 3);
    assert_eq!(refs[0].span, 0..6);
    assert_eq!(refs[1].kind, ReferenceKind::Name("__s"));
    assert_eq!(refs[2].kind, ReferenceKind::QuotedColumn("__s"));
    assert_eq!(refs[2].spelling, r#"@"__s""#);
}
```

`Name` 保留名字，由绑定方式决定来源。上例中 `bind` 可将两种写法绑定到同一个输入，`Session` 将前者解释为会话变量，后者解释为物理列。
要定位首次错误，请实际绑定。绑定顺序可能与展示顺序不同。绑定后可用 [input_indices](rows.md#保留字段类型和附加输入) 查看去重后的位置。

判断要提供哪些输入时，须使用执行时的[同一份注册表](functions.md#宿主调用)。`ast::parse` 按内置 `if` 和 `default` 划分分支。
在 `if(true,2 as @x,@x); @x` 中，语法树把后两处 `@x` 都归为列引用。宿主注册三参 `if` 后，
两个引用都能读到第二个实参引入的 `2`，`references()` 只列出宿主调用，`bind(&[])` 即可成功。

以下查询独立运行，各自按源码顺序返回提示，跳过动态值和同名宿主函数。它们也检查未选分支，无需绑定或求值。每次调用最多返回一条提示，范围包括字面量的定界符。

| 查询 | 可发现的问题 |
| --- | --- |
| `Expression::regex_warnings()` | 内置正则调用的字面量模式无法编译，返回 `Error` |
| `Expression::format_warnings()` | 内置 `fmt` 的字面量模板有误。`FormatWarning::problem` 提供原因，`template_offset` 指出解码后模板里出问题的 `%` 的字节位置 |
| `Expression::date_warnings()` | 内置 `date:parse` 或 `date:format` 的格式有误。`DateWarning::problem` 区分无效说明符 `DateFormatError::InvalidSpecifier` 和用 `%Z` 解析时区名的 `DateFormatError::TimezoneName` |

后两种提示的 `error.span` 都是原始源码中的 UTF-8 字节范围。正则和日期函数通过全名引用或普通局部别名调用时，检查调用处的字面量。例如 `str:regex_match as @f; @f("中","[")` 的提示指向 `"["`，范围为 `32..35`。从容器取出的目标和通过 `_` 传入的模式或日期格式仍是动态值。参见 [hxe 检查报告](../cli/options.md#查看引用和检查列名)。

## 定位输入错误

处理用户提供的规则时，把 `parse`、`bind`、`eval` 返回的 `Error` 交还给调用方。下面的函数用 `?` 传递首次错误。
先漏掉一个输入名，再传入类型不对的值，看看两次报错指向哪里。

```rust
use helixexpr::{parse, Error, Kind, Value, Value::{Int, Text}};

fn compute(source: &str, names: &[&str], values: &[Value]) -> Result<Option<Value>, Error> {
    parse(source)?.bind(names)?.eval(values)
}

fn main() {
    let source = "@位置 - @起点";
    let missing = compute(source, &["位置"], &[Int(13)]).unwrap_err();
    assert_eq!(missing.kind, Kind::UnknownName);
    assert_eq!(&source[missing.span], "@起点");

    let inputs = [Int(13), Text("10".into())];
    let wrong = compute(source, &["位置", "起点"], &inputs).unwrap_err();
    assert_eq!(wrong.kind, Kind::Type);
    assert_eq!(&source[wrong.span], "-");
}
```

`Error.kind` 适合程序判断，`Error.span` 用于标出原文。这里两次错误都来自同一段源码，可以直接按 [UTF-8 字节范围](../spec/diagnostics.md#位置)截取。
若实参中含有从另一段程序取得的[函数值](functions.md#把函数传给另一段程序)，函数体内的错误指向定义它的源码。应用要保留相应原文。用 [`with_source_id` 和 `eval_detailed`](functions.md#定位回调和定义源码) 可以定位定义源码和出错的回调下标。
错误所在的[阶段](../spec/diagnostics.md#失败阶段)由调用的操作确定，需要区分解析、绑定和求值时，在各步分别处理 `Result`。

## 构造和共享文本与数组

`Value::Text` 持有 `SharedText`，`Value::List` 持有 `SharedList`。两种类型都从 `helixexpr` 导出。
原来把 `String` 或 `Vec<Value>` 直接传给变体的代码，改为 `Value::Text(s.into())` 或 `Value::List(items.into())`。
字符串切片、定长数组也能用 `.into()`，把迭代器收集为数组可直接用 `.collect()`。

```rust
use helixexpr::{SharedList, SharedText, Value::{Int, Text}};

fn main() {
    let label = SharedText::from("中😀");
    assert_eq!(label.as_str().len(), 7);  // UTF-8 bytes
    assert_eq!(label.char_len(), 2);      // Unicode scalar values
    let items: SharedList = [Text(label), Int(2)].into();
    let mut edited = items.clone().into_vec();
    edited[1] = Int(3);
    assert_eq!(items.as_slice()[1], Int(2));
}
```

求值结果、闭包和宿主回调都能保留同一份内容。克隆值只复制标量或共享引用，读取用 `as_str()` 或 `as_slice()`。
要编辑文本，用 `to_string()` 取得独立的 `String`。要编辑数组，用 `to_vec()` 复制外层，或用 `into_vec()` 消费原数组。
后者在独占时复用已有存储。两种方法都保留元素内部的共享关系。

Rust 的 `.into()` 负责包装数据，可以创建超过求值深度的数组。求值器接收宿主值、构造数组或闭包时，以及 Rust 的 `Value::concat` 产生新数组时，
都检查 [`helixexpr::MAX_DEPTH` 的 96 层上限](../spec/diagnostics.md#深度)。普通标量占 0 层，每层数组和闭包各加 1，超过上限返回 `Kind::Limit`。

`Value::concat` 与脚本中的双参数 [`std:concat`](../functions/sequences.md#concat) 共用数组拼接规则。任一侧的 `Value::Null` 都略过，两侧都是 `Value::Null` 得到空数组。其他非数组值返回 `Kind::Type`。宿主可用 Rust 的 `format!` 拼接文本，脚本中用 `str:concat`。

## 读取和比较值

要确认返回的类型，用 `match` 匹配 `Value` 的变体，或用 `type_name()` 取得和 [`type`](../spec/values.md#类型判断) 相同的名字。
要把结果交给下游计算，先分清各方法会做哪些转换。

| Rust 方法 | 读取规则 |
| --- | --- |
| `as_float()` | 只读取 `Float`。对 `Int(3)` 返回 `None` |
| `as_f64()` | 接受 `Float` 和 `Int`。整数转成浮点数时可能损失精度 |
| `as_int()` | 按 [`int`](../functions/numbers.md#int-和-float) 转换，也接受布尔值和数字文本。空值、转换失败或越界都返回 `None` |
| `as_bool()` | 按[条件的真假](../spec/operators.md#真假)判断。例如文本 `"0"` 为真 |
| `pow(&exponent)` | 按表达式 [`pow` 函数](../functions/numbers.md#幂和对数)的规则计算，整数结果可能保持整数 |

Rust 的 `==` 区分 `Value` 变体，`compare` 使用[排序键的顺序](../functions/higher-order.md#排序键的顺序)。
需要表达式的[相等规则](../spec/operators.md#比较)时，直接对两个输入求值。

```rust
use helixexpr::{parse, Value::{Bool, Float, Int, Text}};
use std::cmp::Ordering;

fn main() {
    let id = Text("010".into());
    assert_eq!(id.as_int(), Some(10));
    assert_eq!(id.as_f64(), None);
    assert_eq!(Int(2).pow(&Int(3)), Ok(Int(8)));

    assert_ne!(Int(1), Float(1.0));
    assert_eq!(Int(1).compare(&Float(1.0)), Some(Ordering::Equal));
    let equal = parse("@a == @b").unwrap().bind(&["a", "b"]).unwrap();
    assert_eq!(equal.eval(&[Int(1), Float(1.0)]), Ok(Some(Bool(true))));
    assert_eq!(equal.eval(&[Float(f64::NAN), Float(f64::NAN)]), Ok(Some(Bool(false))));
}
```

## 显示求值结果

应用可以对 `Value` 直接做模式匹配。需要显示结果时，用 `expression_text()` 取得表达式 [`str` 的紧凑文本](../spec/values.md#文本表示)。
例如返回数组的场合，下例保留了文本的引号，也保留了数值的类型。

```rust
use helixexpr::parse;

fn main() {
    let program = parse(r#"["001", 1, 1.0, null]"#).unwrap().bind(&[]).unwrap();
    let value = program.eval(&[]).unwrap().expect("array result");
    assert_eq!(value.expression_text().unwrap(), r#"["001",1,1.0,null]"#);
}
```

Rust 的 `Display` 把空值写成 `null`，对数组使用调试格式。`expression_text()` 把单独的空值写成空文本，遇到函数写成 `<lambda>`，不执行函数体。
每次调用 `expression_text()` 都有独立的 1,000,000 字节额度（`Value::EXPRESSION_TEXT_LIMIT`），超限返回 `Kind::Limit`。表达式里的 `str` 使用[本次求值的剩余额度](../spec/diagnostics.md#工作量和容量)。
多个位置可以引用同一个子数组，完整展开后的文本可能很大。Rust 的 `Display` 和 `Debug` 没有这项输出上限。处理用户脚本返回的数组时，优先用 `expression_text()`。
如果要模拟 hxe 逐列写出，还要遵循[顶层数组和空值的输出规则](../cli/output.md#输出文本和各模式)。

## 语法树和解析缓存

前面的 `compute` 每次都从头开始，适合只求值一次的规则。循环处理数据时，先判断哪些东西会变。
`Expression`、`Program` 和 `ParseCache` 都借用源码，应用要让源字符串保持有效。

| 发生了什么变化 | 可以复用什么 | 要做的操作 |
| --- | --- | --- |
| 只改输入值 | 已绑定的 `Program` | 在循环里直接 `eval`，必要时提前[折叠常量](#预先计算常量) |
| 改了输入名或排列顺序 | `parse` 返回的 `Expression` | [重新绑定](#换输入顺序时重新绑定)。已有会话可用 [`rebind`](rows.md#连续求值环境) |
| 多条源码轮流出现 | 应用持有的 `ParseCache` | 按源码查找，只缓存解析成功的核心表达式 |
| 改了函数名或可接受的参数数量 | 原始源码 | 用新的[注册表](functions.md#宿主调用)重新解析，随后绑定输入 |
| 编辑器里改了源码 | 更新后的源字符串 | 只需[预览列名](#不执行脚本也能取得列名)时用 `ast::parse`。要执行则重新解析和绑定 |

## 换输入顺序时重新绑定

两批数据都含有 `position` 和 `start`，只是顺序不同。同一份解析结果可以分别绑定到两种输入布局。
下面故意对两个程序传入同一组值，以便看出输入顺序的影响。

```rust
use helixexpr::{Kind, ParseCache, Value::Int};

fn main() {
    let source = "@position - @start";
    let mut cache = ParseCache::default();
    let first = cache.parse(source).unwrap().bind(&["position", "start"]).unwrap();
    let second = cache.parse(source).unwrap().bind(&["start", "position"]).unwrap();
    assert_eq!(cache.len(), 1);
    assert_eq!(first.eval(&[Int(13), Int(10)]), Ok(Some(Int(3))));
    assert_eq!(second.eval(&[Int(13), Int(10)]), Ok(Some(Int(-3))));

    assert_eq!(cache.parse("1+").unwrap_err().kind, Kind::Syntax);
    assert_eq!(cache.len(), 1);
    cache.clear();
    assert!(cache.is_empty());
    assert_eq!(second.eval(&[Int(10), Int(13)]), Ok(Some(Int(3))));
}
```

`ParseCache::default()` 创建空缓存。`len` 给出缓存的表达式数，`clear` 清空缓存，已经绑定的程序仍可继续使用。
同一个 `Expression` 的各次绑定共享可执行代码。内置正则的字面量模式和 `fmt` 的字面量模板在首次使用时才准备。
内置 `contains(["A","B"],@key)` 也可以复用成功构造的字面量数组。更换输入布局或用 `with_source_id` 区分两处调用，仍可使用这些准备结果。
这类复用无须调用 `optimized()`。脚本不会缓存宿主传入的数组或动态正则模式。各次求值的输入、输出和错误仍各自独立。
程序、会话和返回给宿主的函数值也会持有代码。长期处理大量不同脚本时，要一起考虑这些对象和解析缓存的生存期。
`cache.parse` 使用普通 `parse` 的函数环境。
应用注册过自己的函数时，用 [parse_with_registry](functions.md#让宿主函数接受不同数量的参数) 或 [parse_with_functions](functions.md#宿主调用) 解析，按实际使用的函数环境保存结果。

## 预先计算常量

`Program::optimized()` 返回新程序，原程序继续按原表达式求值。
第一次请求优化时，常量准备共用一份独立的工作量额度。`if`、`default`、`and` 和 `or` 的第一项如果是字面量，可以跳过已确定不会执行的分支。
条件需要求值时，两侧仍可能准备常量。同名宿主函数按普通调用处理。静态检查、引用查询和字面量提示也仍会检查各个分支。
从同一个 `Expression` 绑定的程序再次请求优化，或优化后的 `Session` 更换表头时，都复用已经算好的常量和对应开销。
预计算失败或额度不足的表达式留到执行时计算。每次 `eval` 仍有完整额度，使用缓存也要扣除原表达式的开销。
可以把新程序和原程序放在相同的输入下运行，核对结果和错误。
例如关闭换算时，未选分支中的错误不应提前出现。打开换算后，两种程序都应在 `int` 报错。

```rust
use helixexpr::{parse, Kind, Value::{Bool, Int}};

fn main() {
    let source = r#"if(@convert, int("bad"), 2 * 3)"#;
    let program = parse(source).unwrap().bind(&["convert"]).unwrap();
    for p in [&program, &program.optimized()] {
        assert_eq!(p.eval(&[Bool(false)]), Ok(Some(Int(6))));
        let error = p.eval(&[Bool(true)]).unwrap_err();
        assert_eq!(error.kind, Kind::Type);
        assert_eq!(&source[error.span], "int");
    }
}
```

[优化约束](../spec/evaluation.md#优化约束)还要求保持宿主调用次数和顺序。需要读取哪些列可以查 [input_indices](rows.md#保留字段类型和附加输入)。

## 不执行脚本也能取得列名

如果应用既要检查并执行脚本，也要按原写法生成表头，用 `parse_with_result_ast` 一次取得可绑定的程序和结果表达式。
前面的语句仍然参与检查和执行。[源码树深度](../spec/diagnostics.md#深度)只检查返回的树，包括结果块里的语句。
只有语句时第二项为 `None`，最后写了 `null` 则为 `Some(ast::Expr::Null)`。
`{ 1; }` 有结果表达式，第二项是 `Some(ast::Expr::Compound(…))`，求值得到 `Some(Value::Null)`。把分号移到块外，`{ 1 };` 的这两项结果都是 `None`。

```rust
use helixexpr::{parse_with_result_ast, Value::Int};

fn main() {
    let source = "@price * 2 as @cost; @cost | abs() as @total";
    let (expr, result) = parse_with_result_ast(source, |_| None).unwrap();
    let result = result.unwrap();
    assert_eq!(result.header_names(&[]), ["total"]);
    assert_eq!(result.get_mutate_target().as_deref(), Some("total"));
    let program = expr.bind(&["price"]).unwrap();
    assert_eq!(program.eval(&[Int(-4)]), Ok(Some(Int(8))));
}
```

这里的 `|_| None` 表示只启用内置函数。也可像 `parse_with_registry` 一样传入宿主的注册表。两项结果使用同一套作用域规则，包括宿主覆盖 `if` 或 `default` 时的规则。
需要完整的语句树或在函数注册之前预览源码时，改用下面的 `ast::parse`。

`ast::parse` 返回独立的语法树，区分普通调用和管道，保留占位符、绑定名和 `Expr::NamedArgument`。
它检查实参顺序、重复名称等写法，允许宿主稍后解析函数名。即使函数已知，`abs(-2,x=1)` 也能生成语法树。
需要在编辑器中报告未声明的 `x` 时，用 `parse` 或带[宿主签名](functions.md#宿主的命名参数)的解析入口。

[文本比较](../functions/text.md#文本比较)使用普通函数调用。构造 `str:lt(@a,@b)` 对应的树时写 `Expr::call("str:lt", vec![Expr::col_name("a"), Expr::col_name("b")])`。访问时匹配 `Expr::Call { name, args }`。`ast::BinaryOp` 已移除 `StrEq`、`StrNe`、`StrLt`、`StrLe`、`StrGt` 和 `StrGe`。

语法树用 `ast::Expr::FunctionRef(String)` 表示[注册函数值](../spec/functions.md#注册函数的全名)。穷举匹配 `Expr` 时要处理这一分支。`std:abs` 是保存完整名字的叶子，`std:abs(-2)` 是 `Expr::Call`，`(std:abs)(-2)` 是以这个叶子作目标的 `Expr::Apply`。管道右侧 `std:abs()` 和 `std:abs(_)` 分别用 `PipeRight::Call` 和 `PipeRight::CallWithPlaceholder`，两者的 `name` 都是 `"std:abs"`。

[管道调用字段中的函数](../spec/functions.md#调用字段中的函数)时，右侧用 `ast::PipeRight::Apply { callee, args, has_placeholder }` 表示。穷举匹配 `PipeRight` 时要处理这一分支。遍历 `2 | @lib:math:add(1)` 时，先访问 `Expr::Pipe` 的左侧 `2`，再访问 `callee` 中以 `@lib` 为根的两层 `Expr::Field` 和 `args` 中的 `1`。`has_placeholder` 为假时补首参，真时按当前管道的 `_` 传值。裸名字调用与引用调用使用 `Call` 或 `CallWithPlaceholder`。

下面的应用能先预览输出的两列，再指出 `shift` 还没有注册。

```rust
use helixexpr::{ast, parse, Kind};

fn main() {
    let source = "[@1, shift(@position,offset=3) as @offset]";
    let tree = ast::parse(source).unwrap();
    let headers = ["id".to_owned(), "position".to_owned()];
    assert_eq!(tree.header_names(&headers), ["id", "offset"]);
    assert_eq!(ast::input_header_name("a\tb\r", false), "a\\tb\r");
    assert_eq!(ast::input_header_name("a\tb\r", true), r"a\tb\r");
    assert_eq!(tree.get_mutate_target(), None);
    assert_eq!(parse(source).unwrap_err().kind, Kind::UnknownName);

    let grouped = ast::parse("pow(-@x,2)").unwrap();
    assert_eq!(grouped.format(), "pow(-@x, 2)");
    assert_eq!(ast::parse(&grouped.format()).unwrap(), grouped);
    let sizes = ast::parse(r#"[1e0, str:len("\n"), str:len("\\n")]"#).unwrap();
    assert_eq!(sizes.format(), r#"[1.0, str:len("\n"), str:len("\\n")]"#);
    assert_eq!(sizes.header_names(&[]), ["1.0", r#"str:len("\n")"#, r#"str:len("\\n")"#]);

    let pair = ast::parse("[2,5] as [@price,@qty]").unwrap();
    let ast::Expr::Bind { target, .. } = &pair else { panic!() };
    assert!(matches!(target, ast::Pattern::List(_)));
    assert_eq!(target.names(), ["price", "qty"]);
    assert_eq!(pair.header_names(&headers), ["price", "qty"]);
    assert_eq!(pair.get_mutate_target(), None);

    let update = ast::parse("@position + 1 as @position").unwrap();
    assert_eq!(update.get_mutate_target().as_deref(), Some("position"));

    let statement = ast::parse("@position + 1 as @position;").unwrap();
    assert_eq!(statement.last_expr(), &update);
    assert_eq!(statement.statements(), &[update]);
    assert_eq!(statement.result_expr(), None);
    assert!(statement.header_names(&headers).is_empty());
    assert_eq!(statement.get_mutate_target(), None);

    let program = ast::parse("@position + 1 as @position; null").unwrap();
    assert_eq!(program.statements(), statement.statements());
    assert_eq!(program.result_expr(), Some(&ast::Expr::Null));
}
```

`statements()` 按源码顺序列出每条语句中的表达式，`result_expr()` 单独给出可选的结果表达式。`last_expr()` 则取源码中最后一个顶层表达式，它可能属于一条语句。
只有语句时，语法树是 `Expr::Statements`。语句后还有结果表达式时是 `Expr::Block`。只有结果表达式时，直接返回它的语法树。

花括号在语法树中保留为 `Expr::Compound(Box<Expr>)`，内部程序也按这三种形式表示。穷举匹配 `Expr` 的代码需要增加 `Expr::Compound(body)` 分支。
例如 `{ 1; 2 }` 的外层没有前置语句。对 `body` 调用 `statements()` 得到整数 1 对应的语句，调用 `result_expr()` 得到整数 2 对应的结果表达式。
块内绑定只在这层程序中可见，分析外部依赖时可以直接用 `Expression::references()`。

`header_names` 和 hxe 一样[按结果表达式生成列名](../cli/output.md#表头怎样生成)，[实际结果的列数](../cli/output.md#让结果列数和表头一致)仍取决于值。
`get_mutate_target` 要求结果最外层是 `as @name`。数组中的 `as @offset` 和最外层的 `as [@price,@qty]` 只提供列名。

`Expr::Bind` 的 `target` 和 `Expr::Lambda` 的每个 `params` 元素都是 `ast::Pattern`。`Pattern::Name` 绑定整个值，`Pattern::List` 要求实参或左侧值是[定长数组](../spec/evaluation.md#定长数组解构)。`names()` 按声明顺序返回名字，均省略 `@`。统计实参时用 `params.len()`，统计引入的名字时再逐个展开。

`format()` 显示最后一个表达式，保留影响分组的括号。例如 `1+(2*3)` 显示为 `1 + 2 * 3`，`(1+2)*3` 则显示为 `(1 + 2) * 3`。
若最后一项是语句，显示时保留末尾分号。花括号内的语句全部保留，例如 `0; { 1; 2; };` 显示为 `{ 1; 2; };`。字面量保留类型和值，写法可能改变。例如 `1e0` 显示为 `1.0`，`q(a"b)` 显示为 `'a"b'`。

`header_name()` 和 `header_names()` 还会转义表达式列名里的控制字符。比如同时含有两种引号和换行的文本，`format()` 在 `q(...)` 中保留实际换行，列名则用可见的 `\n` 替代它。
直接投影表头中已有的名字时，只转义制表符、换行和整行末尾的回车。单独调用 `header_name()` 时按最后一列处理。
宿主自行保留输入列时，用 `ast::input_header_name(name, last)` 生成同样的 TSV 列名。仅在该列是输出表头的最后一列时传入 `true`。无需转义时，返回的 `Cow<str>` 直接借用原名。
表达式里的引号名字按原文解析，`format()` 保留其中的反斜杠，生成表头时才把一个写成两个。直接沿用的输入列名保留原有反斜杠。
显示文本省略此前的语句和注释。要重新执行或标出错误位置，请保留原始源码。

要让刚才的 `shift` 真正参与计算，继续[注册自己的函数](functions.md#宿主调用)。需要按表头读取位置时，见[表格输入](rows.md#表格输入)。
要查完整的类型和方法签名，在 HelixExpr 仓库根目录运行 `cargo doc --locked -p helixexpr --no-deps --open`。

## 从宿主文档读取表达式

`embed::Source` 可以从同一份宿主文档的不同字节位置分别读取表达式。
下面的文档中有一对坐标，`max` 的两个实参和两个坐标分量都用逗号分隔。

```rust
use helixexpr::{embed::Source, Value::Int};

fn main() {
    let text = "点(max(1,2), 3) #abcdef";
    let input = Source::new(text);
    let (x, comma) = input.prefix("点(".len()).unwrap();
    let (y, close) = input.prefix(comma + 1).unwrap();
    assert_eq!(&text[comma..close], ", 3");
    assert_eq!(&text[close..], ") #abcdef");
    assert_eq!(x.bind(&[]).unwrap().eval(&[]), Ok(Some(Int(2))));
    assert_eq!(y.bind(&[]).unwrap().eval(&[]), Ok(Some(Int(3))));
}
```

`Source::new` 只分词。用 `tokens()` 依次取得每个词的起始字节和原文，空白与注释不在其中。
不属于公共文法的宿主字符也保留各自的位置。`prefix` 从给定的字节位置开始，跳过空白和注释，
返回检查过的 `Expression` 和最后一个词的末尾。引用、错误范围和返回的位置都相对于整份文档。
起点在词中间、在一个字符中间或超出源码时返回 `Syntax`。

需要注册函数时调用 `prefix_with(start, lookup, stop)`。`lookup` 的签名查找规则与
[`parse_with_registry`](functions.md) 相同。遇到可能接在最外层操作数后面的运算符时，
解析器把它的起始字节传给 `stop`。返回 `true` 表示将这个词留给宿主。例如 `@a:20` 中，
宿主在冒号处结束角度表达式。括号、数组或块里的冒号仍由公共文法解释。
`str:len(@s):30` 的第一个冒号属于函数全名，只有第二个冒号可交还宿主。`@str:len(@s)` 的 `@str` 本身就是完整操作数，若要读取字段，应让边界判断保留后续字段，或写成 `(@str:len(@s)):30`。
`embed::field_key(word)` 接收 `Source::tokens()` 给出的一个词，按字段文法判断它能否跟在冒号后。
`x` 和 `"x"` 都得到 `Some("x")`。裸写的 `null`、数字和 `q(文本)` 得到 `None`。
引号内的内容原样保留。冒号处能否结束表达式还取决于宿主所处的语法位置。
`1+,2` 在逗号处缺少右操作数，报错时不能退回到 `1`。调用方还要检查留下的词是否符合外层文法。
整份输入就是公共程序时可用 `parse` 或 `parse_with_registry`，它们要求读完所有词。
宿主同时接受完整程序和扩展语句时，可以先在同一份 `Source` 上调用
`program_with_registry(lookup)`，它要求读完文档，遇到宿主符号时由读取器报错。
按扩展语句读取时，`embed::is_infix(word)` 识别中缀运算符、管道和绑定。
`eq`、`ne`、`lt`、`le`、`gt`、`ge` 都是普通名字。读到 `"a" lt "b"` 时，`prefix` 在 `"a"` 后结束，完整程序解析则在 `lt` 报 `Syntax`。
循环等语句若沿用公共绑定目标，可用 `binding_target(start)` 从 `as` 之后开始读，
返回一个 `ast::Pattern` 和目标末尾的字节位置。重复名字和非法解构与普通绑定一样报错。

宿主的外层作用域已有局部名字时，用 `Expression::bind_scoped(headers, extra, locals)` 绑定。
传入 `Some(headers)` 时，求值的输入从原行、各列开始，接着放额外输入和局部值。
传入 `None` 时，输入只含后两组。每组按绑定时给出的名字顺序排列。
普通名字先查局部，再查表头，最后查额外输入。列号只按原行的列序读取。
带引号的 `@"__x"` 只查同名列，无表头布局时只查同名额外输入。

```rust
use helixexpr::{parse, Value::*};

fn main() {
    let expr = parse(r#"[@__x, @"__x", @1]"#).unwrap();
    let bound = expr.bind_scoped(Some(&["__x"]), &[], &["__x"]).unwrap();
    let row = [Null, Int(2), Int(9)];
    assert_eq!(bound.eval(&row), Ok(Some(List([Int(9), Int(2), Int(2)].into()))));
}
```

### 在公共语句间插入宿主语句

`Source::sequence_with(ranges, lookup)` 将同一层的几段计算解析为一个程序。
每个范围按原文字节计，包含起点，不含终点。各段按书写次序排列，不能重叠、截断记号或拆开一条表达式。
每段至少有一条表达式，只有最后一段可以省略末尾的分号。宿主负责检查和处理范围之间的文字。

```rust
use helixexpr::{embed::Source, Value::Int};

fn main() {
    let text = "7 as @x; draw; 9 as @x; @x * 2";
    let ranges = [0..text.find("draw").unwrap(), text.find("9 as").unwrap()..text.len()];
    let expr = Source::new(text).sequence_with(&ranges, |_| None).unwrap();
    let p = expr.bind(&[]).unwrap();
    let mut parts = Vec::new();
    p.eval_segments_with(&[], &mut |_, _| unreachable!(), |part| parts.push(part)).unwrap();
    assert_eq!(parts[0].bindings["x"], Int(7));
    assert_eq!(parts[0].result, None);
    assert_eq!(parts[1].bindings["x"], Int(9));
    assert_eq!(parts[1].result, Some(Int(18)));
}
```

`Program::eval_segments_with` 每执行完一段就把这段新增或替换的绑定交给宿主，上例的
`draw` 可以读到 7。同名绑定在这一段内多次出现时只交出最后一个。普通程序只报告一次。
各段共用词法作用域、输入和工作量。输入绑定覆盖所有段，后段的未定义名字会在前段执行前报错。
运行中出错时，已经交出的值和已经执行过的宿主调用保留。

中间各段交出局部函数时，捕获环境共用一份额外的[工作额度](../spec/diagnostics.md#工作量和容量)。
同一个函数的别名和直接返回的函数共用一次捕获。程序结束时，仍可见的函数按
`eval_bindings` 的顺序从程序额度中扣除捕获开销。在后文被覆盖的函数只占用中间各段
共用的额度。中途读取 `@f` 不会挤占后续计算的额度，也不会让后续计算多出一份额度。

在求值前可调用 `Expression::declarations(i)` 读取第 `i` 段结束时新增或替换的名字。
段号从 0 开始，每个名字同时带有可选的函数参数个数。`(x => @x) as @f;` 的 `f` 对应
`Some(1)`，后续 `@f as @g;` 也使 `g` 对应 `Some(1)`。解构、条件表达式的结果、
以 `__` 开头的绑定和普通值均为 `None`，遇到同名绑定时要用它覆盖旧记录。

读取下层程序或单个参数时，用 `Source::sequence_in` 或 `Source::prefix_in`。
在范围或起点之后加一个闭包，按不含 `@` 的名字查询外层静态参数个数。内部的参数与绑定仍优先。
例如上面的 `@f` 已知只收一个实参，`if(true, 1, @f())` 在解析时就报 `Arity`。
只知道运行时值是函数时应返回 `None`，由实际执行的调用检查参数个数。
`declarations`、`sequence_in` 和 `prefix_in` 的数量只计位置参数。例如 `((x,step=1)=>@x+@step) as @f;` 导出 `Some(1)`。同一程序中的已知定义可静态检查选项名。若嵌入入口只传来外层定义的位置参数数量，选项名由调用时取得的函数检查。

## 嵌入 HXS

HelixLang 是绘图宿主，HXS 在 HelixExpr 表达式之外还接受绘图语句。宿主用 [`eval_bindings_with`](#读取程序结束时的绑定) 取得一条表达式语句引入的名字，供后续绘图语句使用。`helixlang::expr` 重新导出 HelixExpr，两个入口可以直接传递同一类型的值和闭包。

在 HXS 的表达式位置按[同一签名](../functions/collections.md#范围生成)计算位置参数数量。例如 `each range(0,@n) as @i` 用 0 作起点，`@x | range(3)` 用管道传入的值作起点，等价于 `range(@x,3)`。

宿主若先根据起始词区分表达式和绘图语句，要识别[以函数全名开头的语句](../maintenance/test-sources.md#以函数全名开头的语句)。`Source::tokens()` 分别保留 `标识符 : 标识符` 的两个名字和冒号。`str:lt("10","2")` 以调用开头，`str:lt as @cmp` 以函数值开头，两者都交给表达式解析器。见[跨绘图语句的分段测试](../../tests/hosts/embedding.rs)和[全名与宿主分隔符测试](../../tests/hosts/namespaces.rs)。

绘图函数可以通过 [`Source::with_named_arguments`](functions.md#宿主的命名参数) 声明选项。标准环境也用同一接口登记 `print` 和 `eprint` 的 `sep`、`end`，见[注册标准环境](functions.md#注册标准环境)。
例如 `circle([0,0],12,fill="warm")` 的两个位置参数给出圆心和半径，`fill` 由绘图宿主解释。
等号右侧与其他参数共用一份语法和词法作用域。
例如在 `图 2 | @m:convert(步长=4) width=30` 中，`prefix_in` 从 `2` 读到右括号末尾。`步长` 属于字段中的函数，外层的 `width` 仍交给宿主解析。见[嵌入用例](../../tests/hosts/named_arguments.rs)。

1. **从表达式位置读完整的表达式。** 坐标、属性和绑定中的表达式可包含调用、数组、Lambda、管道、`as` 和块。先识别文本、注释和配对符号，再判断分隔符归属。例如 `{ [["x",2]] as @r; @r:x } as @v;` 的第一个分号结束块内语句，第二个结束整条语句。后续图稿能读到 `@v` 的整数值 2，块内的 `@r` 已退出作用域。`q(a,b)` 中的逗号属于文本。对 `2 | @库:转换:加(3):30` 用 `prefix_in` 在冒号处请求结束，函数实参尚未读完时路径中的冒号属于表达式，宿主从 `:30` 继续。
2. **由语法位置区分绘图符号。** 坐标修饰可以用方括号，绘图组可以用花括号。表达式位置的 `[x,y] => @x*@y` 是[数组形参](../spec/functions.md#数组形参)，`{ 1; 2 }` 是[复合语句](../spec/evaluation.md#复合语句)。`!`、`++`、`--` 和 `..` 可供绘图语法使用，表达式用 `not` 表示逻辑非，`!=` 是一个比较运算符。
3. **先保留语义，再转换宿主值。** 用同一输入、函数环境和资源条件，比较独立求值与嵌入求值的[分组、结果和首次错误](../spec/README.md#如何判定一致)。位置量纲和精度由宿主判断。例如公共 `sin` 用弧度，要按度计算可用 [`sin_deg`](../functions/numbers.md#三角函数)。
4. **按源码片段转换诊断位置。** 将相对于表达式的 [UTF-8 字节范围](../spec/diagnostics.md#位置)平移到宿主源码。表达式起始字节为 12 时，`"中文" + 1` 的错误 `9..10` 对应宿主源码的 `21..22`。跨片段调用用[源码标识](functions.md#定位回调和定义源码)区分各层范围。

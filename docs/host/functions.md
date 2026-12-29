# 在 Rust 中扩展函数环境

[接入指南](README.md) · [注册自己的函数](#宿主调用) · [位置参数范围](#让宿主函数接受不同数量的参数) · [命名参数](#宿主的命名参数) · [调用函数值](#调用函数值) · [详细诊断](#定位回调和定义源码) · [标准环境](#注册标准环境) · [单独注册时钟](#只启用时钟) · [接收输出](#只启用输出函数) · [控制开销](#控制调用开销)

只需要内置函数时使用 `parse`。要让表达式调用 Rust 代码，注册函数名并提供回调。
反过来，Rust 也能调用表达式返回的匿名函数或[按全名取得的函数](../spec/functions.md#注册函数的全名)。

## 宿主调用

[函数注册规则](../spec/functions.md#核心和注册表)规定同名函数的选择顺序，以及签名检查和实际调用各自发生的时机。

下面给输入的整数位置加上应用提供的偏移量。把代码放进[示例应用](README.md#通过-cratesio-引入)，运行 `cargo run`。
解析时用 `parse_with_functions` 声明 `shift` 需要一个实参。求值时 `eval_with` 把函数名和已经求出的值交给 Rust 回调。

```rust
use helixexpr::{parse_with_functions, Kind, Value::Int};

fn main() {
    let source = "shift(@position)";
    let tree = parse_with_functions(source, &[("shift", 1)]).unwrap();
    let program = tree.bind(&["position"]).unwrap();
    let offset = 3;
    assert_eq!(program.eval(&[Int(10)]).unwrap_err().kind, Kind::UnknownName);
    let mut shift = |name: &str, args: &[helixexpr::Value]| match (name, args) {
        ("shift", [Int(n)]) => n.checked_add(offset).map(Int).ok_or(Kind::Overflow),
        ("shift", _) => Err(Kind::Type),
        _ => Err(Kind::UnknownName),
    };
    assert_eq!(program.eval_with(&[Int(10)], &mut shift), Ok(Some(Int(13))));
    let error = program.eval_with(&[Int(i64::MAX)], &mut shift).unwrap_err();
    assert_eq!(error.kind, Kind::Overflow);
    assert_eq!(&source[error.span], "shift");
}
```

回调返回错误类别，求值器补上调用位置。把 `shift(@position)` 写成 `shift()` 会在解析时报 `Arity`，回调没有机会执行。

只注册签名却调用 `program.eval` 时，程序在执行到 `shift` 时报 `UnknownName`。要保存函数实现所需的配置，可以像上例一样让 Rust 闭包捕获 `offset`。
如果要对一批数据求值，可以让多次 `eval_with` 调用共用同一个回调。

### 让宿主函数接受不同数量的参数

宿主函数通常固定位置参数的数量，把可省略的配置声明为[命名选项](#宿主的命名参数)。若位置参数数量可变，在 `parse_with_registry` 中声明一个闭区间。
例如把 `shift` 的参数数量声明为 `1..=2`，调用 `shift(@position,5)` 时偏移量为 5，省略第二个参数时偏移量为 3。
注册表只回答参数数量，回调负责处理实参的值和类型。去掉第二个调用中的 `,5`，并把下面断言里的 `Int(15)` 改为 `Int(13)`，再运行一次。

```rust
use helixexpr::{parse_with_registry, Kind, Value, Value::{Int, List}};

fn main() {
    let registry = |name: &str| (name == "shift").then_some(1..=2);
    let source = "[shift(@position),shift(@position,5)]";
    let tree = parse_with_registry(source, registry).unwrap();
    let program = tree.bind(&["position"]).unwrap();
    let mut shift = |name: &str, args: &[Value]| {
        let (n, offset) = match (name, args) {
            ("shift", [Int(n)]) => (*n, 3),
            ("shift", [Int(n), Int(offset)]) => (*n, *offset),
            ("shift", _) => return Err(Kind::Type),
            _ => return Err(Kind::UnknownName),
        };
        n.checked_add(offset).map(Int).ok_or(Kind::Overflow)
    };
    assert_eq!(program.eval_with(&[Int(10)], &mut shift), Ok(Some(List([Int(13), Int(15)].into()))));
    let error = parse_with_registry("shift()", registry).unwrap_err();
    assert_eq!(error.kind, Kind::Arity);
}
```

对其他短名，`registry` 返回 `None`，解析器会继续查内置函数。要避免意外覆盖，应用可以先用 `builtin_arity(name)` 查看内置签名。
每处调用只查询一次签名，示例中的两个 `shift` 会分别查询。`if` 和 `default` 的答复还影响[实参中绑定的可见范围](README.md#在绑定前查看引用)。

覆盖 `default` 也会改变求值顺序。假设 `emit(9)` 记录并返回 9。`1 | default(emit(9))` 选中内置函数时跳过记录，选中宿主函数时先记录 9，再把 1 和 9 交给回调。换成 `emit(9) | default(1,_)`，两种情况下都会先记录 9，因为管道左侧先执行。需要固定使用内置短路规则时写 `1 | std:default(emit(9))`。

需要开放标准环境中的部分函数时，见[只启用输出函数](#只启用输出函数)。

### 注册可传递的函数

短名由宿主优先解析。`std:`、`str:` 和 `date:` 是保留的名字空间，只有时钟入口 `date:now` 会查询宿主的签名和选项。[启用 `probability`](README.md#选择概率和统计函数) 时，`dist:` 和 `stat:` 也保留给内置函数，包括尚未登记的成员。此时 `builtin_named_arguments("dist:normal_quantile")` 按声明顺序给出 `mean`、`sd`、`upper_tail`。例如宿主覆盖 `len` 后，脚本仍可用 `std:len` 数项，用 `str:len` 数字符。`builtin_arity` 和 `builtin_named_arguments` 都接受内置函数的全名，对 `date:now` 都返回 `None`。

时钟的位置参数范围必须是 `Some(0..=0)`，命名选项必须是 `None`。已耗尽的范围不接受任何参数数量，`Some(&[])` 会让回调多收到一个空列表，两种声明都不能启用时钟。缺少注册或签名不符时，调用和函数值都在解析阶段报 `UnknownName`，指向全名 `date:now`。普通 `parse("date:now()")` 也报这个错误，不会回退到短名 `now`。见[只启用时钟](#只启用时钟)。

字符串库必须按全名查签名。`builtin_arity("str:substr")` 返回 `Some(2..=2)`，`builtin_named_arguments("str:substr")` 给出 `length`。两项查询传入 `"substr"` 或 `"std:substr"` 都得 `None`。宿主若自行注册短名 `substr`，只能用宿主声明的签名，`str:substr` 仍按内置规则执行。

要把 Rust 函数直接传给 `map`，在其他名字空间显式注册固定签名。下面的 `app:shift` 接受一个位置参数。解析只查询一次 `app:shift`，执行时每项调用一次。短名 `shift` 需要另行注册。

```rust
use helixexpr::{parse_with_functions, Kind, Value::{Int, List}};

fn main() {
    let expr = parse_with_functions("map([1,2],app:shift)", &[("app:shift", 1)]).unwrap();
    let program = expr.bind(&[]).unwrap();
    let result = program.eval_with(&[], &mut |name, args| match (name, args) {
        ("app:shift", [Int(n)]) => n.checked_add(3).map(Int).ok_or(Kind::Overflow),
        _ => Err(Kind::Type),
    });
    assert_eq!(result, Ok(Some(List([Int(4), Int(5)].into()))));
}
```

全名在定义处选定实现种类和签名。宿主函数值传到另一段程序后，由实际调用方提供实现。没有提供时，在定义处的全名报 `UnknownName`。传递 `std:abs` 等内置函数值时，调用方注册的同名函数不参与选择。只有短名或位置参数数量可变时，用 `x=>shift(@x)` 这类转发函数给出固定签名。

### 宿主的命名参数

`embed::Source::with_named_arguments` 给指定的宿主函数登记可用的参数名。
下面的 `shift` 接受一个位置参数和可选的 `offset`。回调收到 `10` 和 `[["offset",3]]`。
写 `shift(10)` 时，回调收到 `10` 和 `[]`。

```rust
use helixexpr::{embed::Source, Kind, Value::{Int, List}};

fn main() {
    let source = Source::new("10 | shift(offset=1+2)")
        .with_named_arguments(|name| match name {
            "shift" => Some(&["offset"]),
            _ => None,
        });
    let tree = source.program_with_registry(|name| (name == "shift").then_some(1..=1)).unwrap();
    let program = tree.bind(&[]).unwrap();
    let answer = program.eval_with(&[], &mut |_, args| {
        let [Int(n), List(options)] = args else { return Err(Kind::Type) };
        let offset = match options.as_slice() {
            [] => 0,
            [List(pair)] => pair[1].as_int().ok_or(Kind::Type)?,
            _ => return Err(Kind::Type),
        };
        n.checked_add(offset).map(Int).ok_or(Kind::Overflow)
    });
    assert_eq!(answer, Ok(Some(Int(13))));
}
```

`program_with_registry`、`program_with_result_ast`、`prefix_with` 和 `sequence_with` 等入口共用这份登记。
位置参数跟在选项后面报 `Syntax`，重复选项在第二个名字处报 `Duplicate`。
检查签名时，先检查实参里的调用，再核对位置参数数量，最后逐字匹配登记的选项名。
例如 `shift(by=3)` 在 `shift` 报 `Arity`，`shift(10,by=3)` 才会在 `by` 报 `UnknownName`。
这些检查也覆盖未执行的分支。实际调用时，参数值按书写顺序求出，回调收到的最后一项保留这一顺序。

`3 | shift(10,offset=_)` 与 `shift(10,offset=3)` 等价。有 `_` 时，左值只在占位处使用。
`offset=` 不会创建同名绑定。参数中的 `as @n` 和后面对 `@n` 的引用沿用[调用的作用域](../spec/functions.md#调用约定)。
`builtin_arity("window")` 返回 `Some(2..=2)`，`builtin_named_arguments("window")` 返回含 `"step"` 的切片。没有命名选项或找不到该内置函数时，后者返回 `None`。
宿主只登记选项名，且位置数量查询返回 `None` 时，仍采用内置签名。位置数量查询返回 `Some` 时，宿主覆盖整个签名，须单独登记自己的选项。
hxe 和在线演示用 [`standard::source`](#注册标准环境) 启用 `print` 和 `eprint` 的 `sep`、`end`。
普通 `parse` 已支持内置函数和匿名函数自己声明的选项。它们不需要宿主回调拆分列表。
只需在注册前预览调用时，可用 [`ast::parse`](README.md#不执行脚本也能取得列名)。要同时检查签名并取得结果的语法树，用 `Source::program_with_result_ast`。两者都通过 `Expr::NamedArgument` 保留名字和右侧表达式。

## 调用函数值

反过来，表达式可以生成供 Rust 调用的函数。下例让表达式捕获偏移量 3，等程序释放后再从 Rust 传入位置 10。
从 `Value::Lambda` 取出的 `Function` 持有共享代码和[捕获的值](../spec/functions.md#闭包)。捕获文本或数组时共享定义处的内容，后续同名绑定不影响这个函数。先用 `arity()` 查询位置参数个数，再用 `call` 传入参数。`[price,qty] => @price * @qty` 的 `arity()` 是 1，调用时传入一个含两项的 `Value::List`。`(total,[price,qty]) => …` 则需要两个实参。

```rust
use helixexpr::{parse, Value::{Int, Lambda}};

fn main() {
    let tree = parse("(x, by=@offset) => @x + @by").unwrap();
    let program = tree.bind(&["offset"]).unwrap();
    let Some(Lambda(add)) = program.eval(&[Int(3)]).unwrap() else {
        panic!("expected a function");
    };
    drop(program);
    assert_eq!(add.arity(), 1);
    assert_eq!(add.option_names().collect::<Vec<_>>(), ["by"]);
    assert_eq!(add.call(vec![Int(10)]), Ok(Int(13)));
    let options = [("by", Int(5))];
    let answer = add.call_with_options(vec![Int(10)], &options, &mut |_, _| unreachable!());
    assert_eq!(answer, Ok(Int(15)));
}
```

结果表达式是一元 Lambda、一元注册函数全名或直接指向它们的普通局部名字，且调用期间能保留 `Program` 时，也可以通过 `capture` 取得借用程序的 `Closure`。
`Function::call`、`Closure::call` 和宿主回调成功时始终返回一个 `Value`。只有[整段程序](README.md#判断程序有没有返回值)可以没有返回值。
例如 `(x=>@x+1) as @f; @f` 可以用 `capture`。末尾再加分号就没有可取出的函数，`capture` 直接报 `Type`。通过条件、容器或跨行变量取得的函数要用 `eval`，直接 `capture` 会报 `Type`。
`Closure::call` 直接接受一个值。下例用同一个程序创建两个闭包，各自保留自己的偏移量。

```rust
use helixexpr::{parse, Value::Int};

fn main() {
    let program = parse("x => @x + @offset").unwrap().bind(&["offset"]).unwrap();
    let first = program.capture(&[Int(3)]).unwrap();
    let second = program.capture(&[Int(5)]).unwrap();
    assert_eq!(first.call(Int(10)), Ok(Int(13)));
    assert_eq!(second.call(Int(10)), Ok(Int(15)));
}
```

`Function` 和 `Closure` 都可以用 `option_names()` 按声明顺序查看选项，用 `call_with_options` 或 `call_detailed_with_options` 传入一组名字和值。两种方法的最后一个参数都是宿主回调。`Closure` 的第一个参数仍是单个 `Value`。
不传选项时沿用 `call`、`call_with` 或相应的详细诊断入口。传入 `Value::Null` 会覆盖默认值。
Rust 调用没有实参源码，未知名、重名或数量错误的范围指向定义中的函数体。来自默认表达式的错误则保留该表达式中的出错位置。

对同一个静态可知的一元 Lambda，`capture` 和 `eval` 按相同的规则计算创建闭包的开销，保存默认表达式和函数体可能读取的外部值。
若函数体内还要调用宿主函数，使用 `call_with` 在调用时提供回调。
程序有结果表达式时，`capture` 先执行顶层的前置语句，再检查结果能否静态确定为一元 Lambda。没有结果表达式时直接报 `Type`，不执行语句。要在前置语句中调用宿主函数，用 `eval_with` 取得 `Value::Lambda`。

`{ x => @x+1 }` 和 `x => { 0; @x+1 }` 都可以用 `capture`。前者只包住一个已知函数，后者在调用时才进入块。
`{ (x => @x+1) as @f }` 也能直接取得函数。若改用 `@__f`，该绑定需要执行，应用应改用 `eval`。
`{ 0; x => @x+1 }` 则需要执行整个块才能得到函数，应使用 `eval`。例如 `{ item([],0); x => @x }` 用 `eval` 会在 `item` 报 `Bounds`，用 `capture` 会直接在 `{` 报 `Type`。

每次从 Rust 直接调用函数值都会获得[新的求值额度](../spec/diagnostics.md#工作量和容量)，先检查全部位置实参和选项值。即使数组里多个位置共享同一段文本，接收参数时也按出现次数计。
例如 `x=>nth(@x,1)` 只读第二项，但数组中的大文本也计入输入。实参超限时返回 `Limit`，函数体内的回调不会执行。
只需要一项时，可以先在 Rust 取出该项，再传给处理单个值的函数。

### 把函数传给另一段程序

**定义处的注册表决定调用目标，执行时由调用方提供宿主实现。** 假设宿主覆盖 `abs`，让 `abs(-2)` 返回 12。第一段程序返回 `x=>abs(@x)`，第二段通过输入 `@f` 接收这个闭包。两段程序可以使用不同的注册表。

| 定义处的 `abs` | 调用处的 `abs` | 调用处执行 `abs(-2)` | 调用处执行 `@f(-2)` | 用 `eval` 执行 `@f(-2)`，不提供回调 |
| --- | --- | --- | --- | --- |
| 内置 | 宿主 | 12 | 2 | 2 |
| 宿主 | 内置 | 2 | 12 | 在定义处的 `abs` 报 `UnknownName` |

把 `@f` 存进字段、接在管道后面或传给 `map`，闭包体里的 `abs` 都沿用定义时的选择。宿主实现缺失时不会回退到内置函数。

下例的调用方只用普通 `parse` 解析 `@f(10)`。
传入的函数仍会请求 `shift`。使用 `eval` 时找不到实现，改用 `eval_with` 就能传入偏移量。

```rust
use helixexpr::{parse, parse_with_functions, Kind, Value::Int};

fn main() {
    let definition = "值 => shift(@值)";
    let tree = parse_with_functions(definition, &[("shift", 1)]).unwrap();
    let inputs = [tree.bind(&[]).unwrap().eval(&[]).unwrap().expect("function")];
    let caller = parse("@f(10)").unwrap().bind(&["f"]).unwrap();

    let error = caller.eval(&inputs).unwrap_err();
    assert_eq!(error.kind, Kind::UnknownName);
    assert_eq!(definition.get(error.span), Some("shift"));

    let result = caller.eval_with(&inputs, &mut |name, args| match (name, args) {
        ("shift", [Int(n)]) => n.checked_add(3).map(Int).ok_or(Kind::Overflow),
        _ => Err(Kind::UnknownName),
    });
    assert_eq!(result, Ok(Some(Int(13))));
}
```

`Error` 只给出类别和[字节范围](../spec/diagnostics.md#位置)，不带源码标识。这里的 `7..12` 属于定义，已经超过调用方源码的总长度。
应用需要记录函数来源，并在回调中检查允许执行的函数和实参。需要自动关联定义和调用位置时，可以开启详细诊断。

### 定位回调和定义源码

应用同时运行多份规则时，先用 `with_source_id` 为每份源码指定标识，再绑定输入。下面的转换函数定义在 `convert` 中，由 `prices` 里的 `map` 逐项调用。第一个文本能转为整数，第二个文本转换失败。

```rust
use helixexpr::{parse, Kind};

fn main() {
    let definition = "x=>int(@x)";
    let convert = parse(definition).unwrap().with_source_id("convert")
        .bind(&[]).unwrap().eval(&[]).unwrap().expect("function");
    let source = r#"map(["1","bad"],@f)"#;
    let prices = parse(source).unwrap().with_source_id("prices")
        .bind(&["f"]).unwrap();
    let detail = prices.eval_detailed(&[convert]).unwrap_err();

    assert_eq!(detail.error.kind, Kind::Type);
    assert_eq!(detail.source_id.as_deref(), Some("convert"));
    assert_eq!(&definition[detail.error.span], "int");
    let frame = &detail.frames[0];
    assert_eq!(frame.source_id.as_deref(), Some("prices"));
    assert_eq!(&source[frame.span.clone()], "map");
    let step = frame.callback.as_ref().unwrap();
    assert_eq!((step.name.as_str(), step.index), ("map", 1));
}
```

标识随函数值保存，源码原文由应用保留。标识可以用文件名或规则编号，应用应能从它查到唯一一份原文。没有标识的定义返回 `None`，即使调用方有标识也是如此。

`DetailedError.error` 是普通入口返回的首次错误。`frames` 从内向外记录函数值调用和高阶函数的处理步骤，每层都用该调用方的 UTF-8 字节范围。最多保留 16 层，省略外层时 `truncated` 为真。普通函数值调用的 `callback` 为 `None`，数组操作则给出函数名和从 0 开始的原数组下标。构造输入失败时，尚未进入的迭代不会出现在路径里。分组键或排序键返回后才被拒绝时，错误指向数组操作本身，路径仍标出出错的项。

| 调用对象 | 详细诊断入口 | 传入宿主回调 |
| --- | --- | --- |
| 已绑定的程序和[已定型的会话输入](rows.md#连续求值环境) | `eval_detailed` | `eval_detailed_with` |
| Rust 直接调用 `Function` 或 `Closure` | `call_detailed` | `call_detailed_with` |

直接选择所需入口即可。每次调用只执行一次，不收集实参和字段内容。失败的会话行不提交，已发生的宿主输出仍会保留。

发生 `Kind::Limit` 时，可查 `limit_reason`。求值器能区分深度（`Depth`）、工作量（`Work`）、会话保留量（`Retained`）、正则编译大小（`RegexSize`）、浮点格式精度（`Precision`）和数值算法迭代上限（`Iterations`）。宿主函数只返回 `Kind::Limit` 时原因是 `None`。具体限额见[资源限制](../spec/diagnostics.md#资源限制)。

### 取得失败原因

`Session::eval_once_with_reason` 和 `Session::eval_fields_with_reason` 返回 `EvaluationError`。其中 `error` 保留普通入口的类别和源码范围，`reason` 可按 `EvaluationReason` 区分模板、数值转换、调用目标、字段准备和资源限制。没有已知原因时为 `None`。
例如 `2(3+4)` 在左括号报 `Type`，原因是 `Some(EvaluationReason::NotCallable("int"))`。高阶函数检查回调时也会报告实际类型。
解构标量时，`ExpectedList` 给出实际类型名。数组项数不符时，`ListLength { expected, actual }` 给出要求和实际的项数。两种错误都指向[完整的方括号范围](../spec/diagnostics.md#位置)。
这两个入口不收集调用路径或实参内容。字段入口像 `eval_fields_with_parser` 一样接收字段解析回调，列号按当前输入的物理顺序从 1 开始。

模板错误可以附上 `template_offset`，表示求值后的模板中该占位符的百分号位置，从零按 UTF-8 字节计数。这个偏移可用于定位模板值。脚本源码仍由 `error.span` 定位。

## 注册标准环境

普通 `parse` 在检查源码里的环境函数调用时会报 `UnknownName`。需要[标准环境函数](../functions/README.md#标准环境)时，用 `parse_with_registry(source, standard::arity)` 注册名字和参数数量，用 `eval_with` 传入 `standard::Environment` 的 `call`。原生环境可以读取进程变量，只应向可信表达式开放。宿主也可以只注册部分函数，或在求值回调中替换时钟和输出。

```rust
use helixexpr::{parse_with_registry, standard, Value};

fn main() {
    let expr = parse_with_registry("version()", standard::arity).unwrap();
    let program = expr.bind(&[]).unwrap();
    let mut env = standard::Environment::native("demo");
    let result = program.eval_with(&[], &mut |name, args| env.call(name, args));
    assert_eq!(result, Ok(Some(Value::Text("demo".into()))));
}
```

### 只启用时钟

用 `parse_with_functions` 单独注册 `date:now`，求值时通过 `eval_with` 提供固定时刻。取函数值时不会读钟，每次调用才执行回调，实参列表为空。

```rust
use helixexpr::{parse_with_functions, Value::{DateTime, Text}};

fn main() {
    let source = "date:now as @clock; date:format(@clock(),'%F')";
    let expr = parse_with_functions(source, &[("date:now", 0)]).unwrap();
    let program = expr.bind(&[]).unwrap();
    let fixed = DateTime("2024-02-29T17:00:00Z".parse().unwrap());
    let result = program.eval_with(&[], &mut |name, args| {
        assert_eq!(name, "date:now");
        assert!(args.is_empty());
        Ok(fixed.clone())
    });
    assert_eq!(result, Ok(Some(Text("2024-02-29".into()))));
}
```

### 只启用输出函数

假设应用想收集脚本输出，同时让时钟和进程信息保持不可用。解析时只注册 `print` 和 `eprint`，
求值时用 `Environment::new` 把消息交给应用。回调按顺序收到输出通道和完整消息，包括分隔文本和结束文本（默认以 LF 结束）。

```rust
use helixexpr::{parse_with_registry, standard, Kind, Value::Int};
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
    assert_eq!(result, Ok(Some(Int(42))));
    assert_eq!(messages, [(Stderr, "start\n".into()), (Stdout, "21\n".into())]);
}
```

`print(21)` 返回整数 21，后面仍可乘以 2。已经交给回调的输出会保留，即使后续计算失败。
写出回调返回 I/O 错误时，求值器在对应函数名处报告 `Io`。

`Environment::call` 始终按位置解释全部实参，适合 `parse_with_registry`。要接受 `sep` 和 `end`，
用 `standard::source` 准备文档，再用 `Environment::call_with_options` 求值：

```rust
use helixexpr::{standard, Value::Int};

fn main() {
    let tree = standard::source(r#"print("a", 42, sep="|", end="!")"#)
        .unwrap()
        .program_with_registry(standard::arity)
        .unwrap();
    let program = tree.bind(&[]).unwrap();
    let mut messages = Vec::new();
    let mut env = standard::Environment::new("demo", |channel, line| {
        messages.push((channel, line.to_owned()));
        Ok(())
    });
    let result = program.eval_with(&[], &mut |name, args| env.call_with_options(name, args));
    drop(env);
    assert_eq!(result, Ok(Some(Int(42))));
    assert_eq!(messages, [(standard::Channel::Stdout, "a|42!".to_owned())]);
}
```

`standard::source(text)` 先按普通脚本的规则分词，返回一个 `Source`，再用 `with_named_arguments(standard::named_arguments)` 登记选项名；需要结果语法树时对它调用 `program_with_result_ast(standard::arity)`。
`call_with_options` 只把 `print` 和 `eprint` 的最后一项当作解析器附带的选项列表，其他函数交给 `call`。
两个约定都不根据末参形状猜测：`print([["sep", ","]])` 和 `print([])` 在两边都返回原数组。解析器不写命名选项时附带的空列表不增加求值深度或工作量，回调仍按约定收到空列表。

## 控制调用开销

假设一次请求需要逐行运行 100 次，并允许脚本输出调试信息。三个[资源上限](../spec/diagnostics.md#工作量和容量)的计数周期不同，应用要分别选择复用哪些对象。

- 在每行上调用 `Program::eval_with`，每次都有新的求值额度。递归调用共用本次额度。要限制整次请求，还需由应用控制记录数和总用时。
- 把[上例](#只启用输出函数)的 `Environment::new` 放在行循环外，所有行共享输出额度。放在循环内，每行重新计数。hxe 采用后一种做法。
- 不同数据流需要独立累计时，分别[建立会话](rows.md#连续求值环境)。每个会话提交时检查整份状态，换行或重绑不会清空累计值。

求值器计入宿主函数的实参求值和返回值，但无法中断正在执行的 Rust 回调。回调内的计算、内存分配和 I/O 等待由宿主控制。

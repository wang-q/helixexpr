# 用函数值组合独立程序

[宿主接入](README.md) · [设计取舍](../design/libraries.md) · [详细诊断](functions.md#定位回调和定义源码)

下面把两段源码当作库和入口。Rust 负责选择源码、给它们取名，并把第一段的结果传给第二段。两个程序共用一份 [`WorkBudget`](README.md#跨程序共享工作量)，无需文件加载器。

## 先传一个函数

库的倍率是 3。入口即使也绑定了 `@r`，调用 `@scale` 时仍用库里的倍率。用同一个程序处理两次输入，检查每次的读数都由调用方传入。

```rust
use helixexpr::{parse, Value, WorkBudget};

fn main() {
    let library = parse("3 as @r; x => @x * @r").unwrap()
        .with_source_id("units").bind(&[]).unwrap();
    let entry = parse("99 as @r; @scale(@reading)").unwrap()
        .with_source_id("table").bind(&["scale", "reading"]).unwrap();

    let mut work = WorkBudget::default();
    let mut host = |_: &str, _: &[Value]| unreachable!();
    let scale = library.eval_detailed_in(&[], &mut host, &mut work)
        .unwrap().expect("library must return a value");
    for (reading, expected) in [(4, 12), (7, 21)] {
        let inputs = [scale.clone(), Value::Int(reading)];
        let result = entry.eval_detailed_in(&inputs, &mut host, &mut work).unwrap();
        assert_eq!(result, Some(Value::Int(expected)));
    }
}
```

`bind(&[])` 让库在没有外部输入的条件下绑定。若把 `@reading` 直接写进库里的函数体，库绑定时就会失败。函数参数 `x` 则在每次调用时取得读数。传递时保留原来的 `Value`，显示文本无法还原捕获值和函数体。

这里的 `expect` 表示示例要求库返回值。实际加载时，应把 `None` 报给库作者，明确指出文件和缺少结果的位置。`Some(Value::Null)` 表示程序确实返回了空值。详见[判断程序有没有返回值](README.md#判断程序有没有返回值)。

## 返回一组相关操作

把[单程序示例](../design/libraries.md#从一个函数到两套配置)中的构造函数单独求值。入口接收一个 `make`，调用两次得到两套配置。这里用 `eval_bindings_in` 同时核对结果和入口能观察到的名字。

```rust
use helixexpr::{parse, Value, Value::Int, WorkBudget};

fn main() {
    let source = r#"r => {
        (x => @x * @r) as @scale;
        [["scale", @scale], ["next", x => @scale(@x) + 1]]
    }"#;
    let library = parse(source).unwrap().with_source_id("units").bind(&[]).unwrap();
    let entry = parse("
        @make(3) as @a;
        @make(6) as @b;
        99 as @r;
        [@a:scale(4), @b:scale(4), @a:next(4), @r]
    ").unwrap().with_source_id("table").bind(&["make"]).unwrap();

    let mut work = WorkBudget::default();
    let mut host = |_: &str, _: &[Value]| unreachable!();
    let make = library.eval_detailed_in(&[], &mut host, &mut work).unwrap().unwrap();
    let out = entry.eval_bindings_in(&[make], &mut host, &mut work).unwrap();
    assert_eq!(out.result, Some(Value::List([Int(12), Int(24), Int(13), Int(99)].into())));
    assert_eq!(out.bindings.get("r"), Some(&Int(99)));
    assert!(!out.bindings.contains_key("scale"));
}
```

调用者从 `@a:scale` 取得函数，不能直接读取块里的 `@scale`。要组合多个库，可以再写一个入口，把各自的结果绑定到不同的输入名，只挑需要的字段组成新的返回值。中间程序只需传递函数，不必重新包装每个函数。

## 把错误定位回定义处

下面让库返回一个转换函数，入口传入非法文本。保留两段原始源码，分别用错误和调用帧的来源标识选择文本，再按 UTF-8 字节范围截取。库里特意用了中文参数名。

```rust
use helixexpr::{parse, Kind, Value, WorkBudget};

fn main() {
    let definition = "数 => int(@数)";
    let caller = r#"@convert("bad")"#;
    let library = parse(definition).unwrap().with_source_id("numbers").bind(&[]).unwrap();
    let entry = parse(caller).unwrap().with_source_id("table").bind(&["convert"]).unwrap();
    let mut work = WorkBudget::default();
    let mut host = |_: &str, _: &[Value]| unreachable!();
    let convert = library.eval_detailed_in(&[], &mut host, &mut work).unwrap().unwrap();
    let err = entry.eval_detailed_in(&[convert], &mut host, &mut work).unwrap_err();

    assert_eq!(err.error.kind, Kind::Type);
    assert_eq!(err.source_id.as_deref(), Some("numbers"));
    assert_eq!(&definition[err.error.span], "int");
    let frame = &err.frames[0];
    assert_eq!(frame.source_id.as_deref(), Some("table"));
    assert_eq!(&caller[frame.span.clone()], "@convert");
}
```

来源标识由宿主指定。若函数经另一个库转交，仍应保存最初的定义源码。来源缺失时不要拿当前文件解释别处的偏移。

## 选择一次操作的边界

上面把库初始化和入口求值放在同一份额度内。若入口需要在宿主语句之间停下来，用 `eval_segments_in` 传入同一份额度。已完成段的回调可能已经执行，后段超限不会撤回这些回调。要求整份结果成功才写出时，宿主可以先暂存各段结果。

把多行视作一次操作时，各行也累计计费。若业务要求每行独立计费，应在对应边界新建额度，并单独决定库初始化的计费周期。直接从 Rust 调用 `Function::call` 或 `call_with` 会开始新的额度。要让函数调用与入口共享工作量，可像上例一样把函数交给入口程序调用。

## 实验一　普通回调能看到哪些导入

下面的宿主自己注册了名为 `import` 的函数。回调只记录收到的值，完全不读文件。前三个程序分别用固定路径、未选分支和管道传值。最后两个程序用同名的参数和局部绑定，检查名字是否互相影响。

```rust
use helixexpr::{parse_with_registry, ReferenceKind, Value};

fn main() {
    for (text, expected, references, calls) in [
        (r#"import("a") as @a; @a"#, Value::Text("a".into()), 1, 1),
        (r#"if(false, import("missing"), 1)"#, Value::Int(1), 1, 0),
        (r#""a" | import()"#, Value::Text("a".into()), 1, 1),
        ("(import => @import)(3)", Value::Int(3), 0, 0),
        ("1 as @import; @import", Value::Int(1), 0, 0),
    ] {
        let expr = parse_with_registry(text, |name| {
            (name == "import").then_some(1..=1)
        }).unwrap();
        assert_eq!(expr.references().iter().filter(|r| {
            r.kind == ReferenceKind::HostCall("import")
        }).count(), references);
        let program = expr.bind(&[]).unwrap();
        for p in [&program, &program.optimized()] {
            let mut seen = Vec::new();
            let result = p.eval_with(&[], &mut |_, args| {
                seen.push(args[0].clone());
                Ok(args[0].clone())
            }).unwrap();
            assert_eq!(result.as_ref(), Some(&expected));
            assert_eq!(seen.len(), calls);
        }
    }
}
```

`references()` 可以指出哪里调用了宿主函数，不能直接给出路径字面量、绑定的别名或调用所在的语法层次。前两段的静态查询都有一次命中，第二段的回调却一次也没执行。已有宿主可以按需使用这种普通函数。若要提前发现依赖，需要另行识别声明，见[为什么把声明限制在开头](../design/libraries.md#为什么把声明限制在开头)。

## 实验二　两个库共用第三个库

先把导入关系写在 Rust 里，排除文件查找和新语法对实验的影响。入口使用 A 和 B，两者都要用 C。C 返回的函数在调用时才接收倍率和读数。用宿主函数 `observe` 记录初始化和调用，检查复用的是哪一个结果。

```rust
use helixexpr::{parse, parse_with_registry, Value, Value::Int, WorkBudget};

fn main() {
    let c = parse_with_registry(
        "observe(0); (r, x) => observe(@r * @x)",
        |name| (name == "observe").then_some(1..=1),
    ).unwrap().with_source_id("C").bind(&[]).unwrap();
    let a = parse("x => @units(3, @x)").unwrap()
        .with_source_id("A").bind(&["units"]).unwrap();
    let b = parse("x => @units(6, @x)").unwrap()
        .with_source_id("B").bind(&["units"]).unwrap();
    let entry = parse("[@a(4), @b(4)]").unwrap()
        .with_source_id("entry").bind(&["a", "b"]).unwrap();

    let mut work = WorkBudget::default();
    let mut events = Vec::new();
    let mut host = |name: &str, args: &[Value]| {
        assert_eq!(name, "observe");
        events.push(args[0].clone());
        Ok(args[0].clone())
    };
    let units = c.eval_detailed_in(&[], &mut host, &mut work).unwrap().unwrap();
    let left = a.eval_detailed_in(std::slice::from_ref(&units), &mut host, &mut work)
        .unwrap().unwrap();
    let right = b.eval_detailed_in(&[units], &mut host, &mut work).unwrap().unwrap();
    let result = entry.eval_detailed_in(&[left, right], &mut host, &mut work).unwrap();
    assert_eq!(result, Some(Value::List([Int(12), Int(24)].into())));
    assert_eq!(events, [Int(0), Int(12), Int(24)]);
}
```

第一个事件来自 C 的顶层语句，后两个来自入口调用时执行的函数体。这里由 Rust 明确安排 C 只求值一次。把同一份 `WorkBudget` 传给两个程序只会共享计费，不能自动识别重复依赖。下面的加载器也可以用相同的事件序列检查初始化次数和调用顺序。

## 加载静态依赖

[语言规范](../spec/libraries.md)规定加载顺序和库的可见名字。宿主负责决定哪些源码可以读取、哪些函数可以调用，以及何时开始一次新的加载。文件入口应在初始化和打开输出前保护所有直接和间接依赖，见 [hxe 的输出保护](../cli/output.md#结果文件和退出码)。

只需要拆分声明和宿主正文时，用 `embed::Source::imports()` 取得声明、路径与别名的字节范围以及正文范围。用完整源码和原始范围解析宿主语句，避免截取正文后丢失位置。

下面在内存中提供一个函数库。第一个回调根据导入者和路径返回稳定身份，第二个只在首次遇到该身份时读取源码。这里的路径就是身份。文件宿主还要处理相对目录、路径别名、访问权限和读取上限。

```rust
use helixexpr::imports::{Graph, Limits};
use helixexpr::{Value, WorkBudget};

fn main() {
    let graph = Graph::load(
        "main",
        "import('scale') as @make; @make(3)(4)",
        Limits::default(),
        |_, path| Ok(path.to_owned()),
        |id| match id {
            "scale" => Ok("r => (x => @x * @r)".into()),
            _ => Err(format!("unknown library {id}")),
        },
    ).unwrap();
    let plan = graph.check(|_| None, |_| None).unwrap();
    let (entry, _) = graph.entry_program(|_| None, |_| None).unwrap();
    let program = entry.bind(&graph.aliases()).unwrap();

    let mut work = WorkBudget::default();
    let mut host = |_: &str, _: &[Value]| unreachable!();
    let inputs = plan.initialize(&mut host, &mut work).unwrap();
    let result = program.eval_detailed_in(&inputs, &mut host, &mut work).unwrap();
    assert_eq!(result, Some(Value::Int(12)));
}
```

`check` 只检查库。宿主应先检查入口的所有分段和输入冲突，再调用 `initialize`。每次调用都会重新初始化，返回值按入口声明排列。库和入口使用同一套回调权限，不能同时注册名为 `import` 的函数。加载或初始化失败时用 `Failure::source` 和 `error.span` 定位，`chain` 记录首次到达路径。初始化期间若错误来自图外闭包，主诊断指向最近能确认的图内调用处。若调用帧被截断，找不到图内位置，主诊断使用正在初始化的库末尾的空范围，消息说明调用位置不可用。`Failure` 的文本只列出核实过的图内调用帧，已作为主位置的帧不再重复显示。`detail` 保留原始错误和调用帧，其中的范围可能属于图外源码。

入口和每个库各有一份来源标识。同一张图反复调用 `check` 或 `entry_program` 时复用这份标识。宿主自行解析入口分段时，可把 `graph.source_id(graph.entry_id()).unwrap().clone()` 传给 `Expression::with_source_id`。

外部函数可能与库同名。对错误或调用帧中的标识 `id`，先用 `graph.source_id(id)` 查找，再用 `Arc::ptr_eq` 确认两者指向同一份标识。确认后才能按该文件的源码解释字节范围。缺少标识或身份不符时，只报告能够核对的调用位置。重新加载同名文件会生成新的标识。

使用[按源码位置统计的额度](README.md#按源码位置查看工作量)时，`WorkSite::source_id` 也按上述方式核对。库初始化和 `Session::eval_once_with_budget` 共用同一份统计。要按阶段计费，可以在初始化前后和入口执行后分别读取 `remaining()`。要查热点，再按来源汇总 `exclusive`。入口调用库闭包时，函数体的工作量仍归定义它的库，所以按来源汇总与按阶段计费可能得到不同的数值。

逐行处理时先用 `Plan::check_session` 检查输入。首行用 `Plan::session` 建立会话，后续重绑保留导入值。无数据源时可用零列会话和 `Session::eval_once_with_budget`，将初始化用过的额度继续传给入口。库结果的保留量由 `Limits::retained` 单独限制，同一身份的多个别名只计一次。

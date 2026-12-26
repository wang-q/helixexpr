# HelixExpr 与其他语言

[设计原则](README.md) · [语言规范与示例](../spec/README.md) · [hxe 命令行](../cli/README.md) · [宿主接入](../host/README.md) · [库与导入对照](libraries.md#其他语言怎样组织库)

要筛出价格至少为 2500 的商品，表格工具可以逐行写出结果，JSON 接口可能要求始终返回一个数组，结算页面则只需要知道当前商品是否达标。
选择语言时，先看数据放在哪里，谁负责遍历和保存状态，以及下游需要什么结果。

## 从任务出发

| 语言 | 适合从什么任务入手 | 输入和结果怎样交接 |
| --- | --- | --- |
| [HelixExpr](../host/README.md) | 在应用里计算一个值，或用 [hxe](../cli/README.md) 给 TSV 筛行、添列、做累计 | 核心接收命名输入，按顺序执行语句，有结果表达式时返回它的值。hxe 负责表头、逐行调用和写出，顶层数组可拆成多列 |
| [CEL](https://github.com/cel-expr/cel-spec/blob/master/doc/langdef.md#evaluation-environment) | 在多个应用中复用校验或准入规则 | 宿主声明变量和函数，可提前检查类型。每次传入一组值，例如把一条请求交给返回布尔值的规则 |
| [Starlark](https://github.com/bazelbuild/starlark/blob/master/spec.md#overview) | 用配置脚本描述构建目标和依赖 | 脚本可定义函数、加载模块、构造列表和字典。应用提供创建目标等领域操作，决定如何使用脚本建立的配置 |
| [Luau](https://luau.org/) | 让脚本响应事件、更新应用中的状态 | 宿主把对象和函数暴露给虚拟机，可以保存脚本函数并在事件到来时调用。脚本可修改表，也可返回多个值 |
| [JSONata](https://docs.jsonata.org/processing) | 从嵌套 JSON 中投影字段，重组为下游需要的文档 | 路径可以穿过数组，得到零项、一项或多项。构造数组或对象时要考虑匹配数 |
| [jq](https://jqlang.org/manual/v1.7/#basic-filters) | 在命令行拆分、筛选、重组 JSON | 每个过滤器接收一个输入，可以产生零个、一个或多个输出。管道右侧对每个输出分别执行 |
| [Perl](https://perldoc.perl.org/5.34.3/perlrun#Command-Switches) | 逐行处理文本，还要自定义拆列、读写或调用模块 | 可以用 `-n` 提供行循环、`-a` 拆列。脚本决定打印什么、何时跳过记录、何时结束 |

- 处理[同一批数据](#筛出价格至少为-2500-的记录)时，可以先对照[输出形式](#一个数组还是多次输出)、[大文件处理](#处理大文件时要保留多少数据)和[跨行状态](#跳过输出会改变累计值吗)。
- 迁移脚本时，重点检查[缺字段](#缺字段和空值能否区分)、[类型转换](#数字文本和零怎么处理)、[文本长度](#商品名有多长)和[报错时机](#错误在哪一步发现)。
- 把规则放进应用时，先看[输入怎样传给脚本](#把筛选条件放进应用)、[调高门槛后旧规则会变吗](#调高门槛后旧规则会变吗)和[脚本权限与执行限制](#嵌入脚本时谁负责中止计算)。

## 筛出价格至少为 2500 的记录

[diamonds-example.tsv](../data/diamonds-example.tsv) 有三行数据。先只取价格列，把三条记录放进一个数组。要求按原顺序取达标的价格，结果也必须是数组。下面是 JSONata 和 jq 使用的输入。

```json
{"rows":[{"price":2880},{"price":2000},{"price":3600}]}
```

其他语言按各自的写法传入相同的三条记录。七种写法都得到 `[2880,3600]`。可以在浏览器中[编辑筛选条件](https://wang-q.github.io/helixexpr/#price-filter)。

| 语言 | 输入中的记录 | 筛选并取出价格 |
| --- | --- | --- |
| [HelixExpr](../examples/totals.md#按记录的字段筛选) | `@rows` 中每行是关联列表 | `@rows \| filter(r => @r:price >= 2500) \| map(r => @r:price)` |
| [CEL](https://github.com/cel-expr/cel-spec/blob/master/doc/langdef.md#macros) | `rows` 中每行是映射 | `rows.filter(r, r.price >= 2500).map(r, r.price)` |
| [Starlark](https://github.com/bazelbuild/starlark/blob/master/spec.md#comprehensions) | `rows` 中每行是字典 | `[r["price"] for r in rows if r["price"] >= 2500]` |
| [Luau](https://luau.org/syntax/#generalized-iteration) | `rows` 中每行是表 | `local out = {}; for _, r in rows do if r.price >= 2500 then table.insert(out, r.price) end end; return out` |
| [JSONata](https://docs.jsonata.org/predicate#predicates) | 输入对象的 `rows` 是对象数组 | `[rows[price >= 2500].price]` |
| [jq](https://jqlang.org/manual/v1.7/#select) | 输入对象的 `rows` 是对象数组 | `[.rows[] \| select(.price >= 2500) \| .price]` |
| [Perl](https://perldoc.perl.org/5.34.3/functions/grep) | `@rows` 存放哈希引用 | `[map { $_->{price} } grep { $_->{price} >= 2500 } @rows]` |

### 一个数组还是多次输出

把门槛依次改成 3000 和 4000。上表的写法都得到 `[3600]` 和 `[]`。去掉 JSONata 和 jq 最外层的方括号再看。

| 写法 | 门槛 2500 | 门槛 3000 | 门槛 4000 |
| --- | --- | --- | --- |
| HelixExpr 的 `filter` 接 `map` | `[2880,3600]` | `[3600]` | `[]` |
| JSONata 路径 `rows[price >= 2500].price` | 两项序列，显示为 `[2880,3600]` | 数值 `3600` | 无结果 |
| jq 过滤器 `.rows[] \| select(.price >= 2500) \| .price` | 依次输出 `2880` 和 `3600` | 输出一次 `3600` | 没有输出 |

门槛为 2500 时，HelixExpr 在 `map` 后接 `| count()` 得到 2。jq 的 `.rows[]` 已把数组拆开，要数出两项，可以先用方括号收集结果，再接 `| length`。
JSONata 路径的[单项序列](https://docs.jsonata.org/processing#sequences)会变成那一项本身。下游按数组读取时，保留外层方括号。

处理同一份 TSV 时，hxe 可以边读边写，省去构造 `@rows` 和收集结果这两步。`-H` 读取表头，`-s` 跳过结果为 `null` 的行。

```console
$ hxe -HsE 'if(@price >= 2500, @price, null) as @price' docs/data/diamonds-example.tsv
price
2880
3600
```

要保留达标的整行，用 `hxe -HfE '@price >= 2500' docs/data/diamonds-example.tsv`。要保留所有行并标明是否达标，给同一个条件加上列名，用 `-a` [追加一列](../cli/README.md#extend-追加一列或多列)。

```console
$ hxe -HaE '@price >= 2500 as @eligible' docs/data/diamonds-example.tsv
carat	cut	price	eligible
1.2	Premium	2880	true
0.8	Ideal	2000	false
1.5	Premium	3600	true
```

### 处理大文件时要保留多少数据

筛选一份 TSV 时，hxe 和 Perl 的 `-n` 都可以逐行处理。即使要同时计算累计价格，也只需额外保存一个数。若要按价格对整份文件排序，就得保留记录或借助外部排序工具。hxe 不会自动把各行交给数组函数 `sort`。

对 [jq](https://jqlang.org/manual/v1.7/#invoking-jq) 来说，一份包含 `rows` 数组的 JSON 文档是一个输入值。上面的 `.rows[]` 逐项产生输出，默认读取时仍要先解析整个文档。如果上游可以每行发一个 JSON 对象，直接用 `select(.price >= 2500) | .price` 就能逐个对象处理。

上游传来嵌套 JSON 时，JSONata 或 jq 可以直接沿路径取值。使用 HelixExpr 时，宿主要先把对象转换成数组、[关联列表](../host/rows.md#传入关联列表)或命名输入。

### 映射结果保留几层

给每个价格附上两倍的值。只用一个数 `2` 测试，能看到下游收到的是一对数，还是两个独立的数。

```console
$ hxe -E 'str(map([2], x => [@x, @x * 2]))'
[[2,4]]
$ hxe -E 'str(flat_map([2], x => [@x, @x * 2]))'
[2,4]
```

HelixExpr 的 [map](../functions/higher-order.md#高阶函数) 为每一项保留一个位置，`flat_map` 展开一层。这里用 `str` 显示完整数组，避免 hxe 将顶层数组拆成多列。[jq](https://jqlang.org/manual/v1.7/#map-map_values) 的 `[2] | map(., . * 2)` 和 [Perl](https://perldoc.perl.org/5.34.3/functions/map) 的 `[map { ($_, $_ * 2) } (2)]` 都得到 `[2,4]`。

如果只要两倍的值，HelixExpr 的 `map([2], x => @x * 2)` 得 `[4]`。[JSONata](https://docs.jsonata.org/higher-order-functions#map) 的 `$map([2], function($x){$x * 2})` 得 `4`，对空数组则没有结果。

## 把筛选条件放进应用

假设用户能在界面上修改门槛。把门槛作为输入传入，同一段规则就能反复使用。价格为 2880 时，门槛从 2500 调到 3000，结果从真变成假。

| 接入方式 | 交给用户写的部分 | 应用负责的部分 |
| --- | --- | --- |
| [HelixExpr](../host/README.md#一次绑定多次求值) | `@price >= @minimum` | 解析一次，按 `["price","minimum"]` 绑定，逐次按该顺序传入值。绑定检查名字，比较时检查值的类型 |
| [CEL](https://cel.dev/overview/cel-overview) | `price >= minimum` | 可以预先声明两个输入都是 `int`，在保存规则时检查表达式和结果类型，使用时按名字传值 |
| [Luau](https://luau.org/api/) | `return function(price, minimum) return price >= minimum end` | 在虚拟机中加载并运行这段脚本，保留返回的函数，收到价格或门槛变化的事件时调用 |

如果应用只接受布尔结果，HelixExpr 调用方可以检查返回值是否为 `Value::Bool`。例如，用户把规则写成常量 `1`，这样的应用会拒绝它。hxe 的 `-f` 按[真假规则](../spec/operators.md#真假)判断，结果为 `1` 时会保留每一行。

如果只让用户配置判断条件，应用可以保留更新界面的代码，只向表达式传入两个数。如果希望脚本决定接下来更新哪个控件，可以让 Luau 脚本调用应用提供的界面函数。

当规则多到需要分文件维护时，[Starlark](https://github.com/bazelbuild/starlark/blob/master/spec.md#load-statements) 可以用 `load` 从其他模块导入函数和常量，宿主负责查找模块。HelixExpr 的 `as` 绑定只在当前程序的作用域中可见。要让多条独立表达式共用门槛，可以让宿主传入同一个 `minimum` 值。要共用领域操作，可以[注册宿主函数](../host/functions.md#宿主调用)。

## 缺字段和空值能否区分

上游有两个同名的 `price` 列，还有一个留空的 `note` 列，没有 `tax` 列。hxe 按列名读到第一个价格，按位置仍能取第二个。空字段读作 `null`，直接引用缺少的 `@tax` 会在绑定时报 `UnknownName`。

```console
$ hxe -n price,price,note -r 2880,3600, -E '[@price,@2,is_null(@note)]'
2880	3600	true
```

把字段作为值传递时，HelixExpr 的[关联列表](../spec/values.md#关联列表)能保留顺序和重名键。`@r:price` 取第一项匹配，`item(@r,1)` 取第二对。按值读 `@r:note` 和 `@r:tax` 都得到 `null`，用 `assoc` 才能看出有没有这一对。

```console
$ hxe -E '[["price",2880],["price",3600]] as @r; [@r:price,item(@r,1)]'
2880	["price",3600]
$ hxe -E '[["note",null]] as @r; str([@r:note,@r:tax,assoc(@r,"note"),assoc(@r,"tax")])'
[null,null,["note",null],null]
```

如果要在其他语言里保留两个同名价格，也可以传一组有序的键值对，或在一个键下存价格数组。用单个对象表示一行时，检查字段是否存在的写法各不相同。

| 记录里有空值字段 `note`，没有 `tax` | 检查 `note` 是否存在 | 把键换成 `tax` |
| --- | --- | --- |
| HelixExpr | `not is_null(assoc(@r,"note"))` 得真 | 假 |
| CEL、Starlark 的映射或字典 | `"note" in r` 得真 | 假 |
| [JSONata](https://docs.jsonata.org/boolean-functions#exists) | `$exists(note)` 得真 | 假 |
| [jq](https://jqlang.org/manual/v1.7/#has) | `has("note")` 得真 | 假 |
| [Perl](https://perldoc.perl.org/5.34.3/functions/exists) | `exists $r->{note}` 对值为 `undef` 的键也得真 | 假 |
| Luau 的普通表 | `r.note = nil` 会删除键。若须区分两种情况，可另存一个标记值 | 读取同样得到 `nil` |

CEL 也可用 `has(r.note)` 检查映射键，有键且值为 `null` 时得真。直接读取缺少的键会报错。
启用 [CEL-Go 的可选值库](https://github.com/cel-expr/cel-go/blob/114eca5ad73444ab645be93792b3f25a56dd857b/cel/library.go)后，`{"note":dyn(null)}.?note.orValue("fallback")` 得到 `null`，`{}.?note.orValue("fallback")` 得到 `"fallback"`。`optional.of(0).orValue(int("bad"))` 得到 0，备用表达式未执行。
HelixExpr 的 [`default`](../spec/operators.md#选择备用值) 仅在原值为 `null` 时求备用值。`default(@r:note,9)` 对缺键和显式 `null` 都返回 9。若要区分两者，先用 `assoc` 查询键值对。

### 缺失值怎样影响求值和筛选

缺失输入可能影响三个环节。先看是否求出其他实参，再看是否检查参数类型，最后看怎样处理无结果。HelixExpr 的普通函数仍求出实参。[数组缺失](../functions/collections.md#数组与空值)时，合法的位置、组长和分隔符仍允许传递 `null`。用 `if` 可显式跳过整个调用。

| 操作 | 缺失输入上的结果 |
| --- | --- |
| CEL-Go 可选索引 | `[][?int("bad")]` 求下标并报转换错误。令 `xs` 为无值的可选整数列表，`xs[?int("bad")]` 跳过下标求值，`xs[?"0"]` 仍在静态检查时报错。`optMap` 同样只在有值时执行变换 |
| [JSONata `join`](https://github.com/jsonata-js/jsonata/blob/8be5a9b5156c7daeb6f57da299a92ec3b067d565/src/functions.js#L820) | 输入 `{}` 时，`$join(missing,",")` 无结果，`$join(missing,1)` 仍报分隔符类型错误。`$join(null,",")` 对显式 `null` 报错 |
| [jq 索引与切片](https://github.com/jqlang/jq/blob/jq-1.7.1/src/jv_aux.c#L129-L135) | `null[0]` 得 `null`，`null[true]` 报类型错误。`null[0:"x"]` 跳过端点检查，`[1][0:"x"]` 报错 |
| [R 提取](https://svn.r-project.org/R/tags/R-4-4-2/src/main/subset.c)和 [SQLite JSON 路径](https://github.com/sqlite/sqlite/blob/version-3.49.0/src/json.c#L3827-L3853) | `NULL[[list()]]` 和 `json_extract(NULL,'bad')` 都返回空值。下标或路径表达式本身出错时仍会报告，例如 `NULL[[stop("bad")]]` |
| [Luau 表函数](https://github.com/luau-lang/luau/blob/0.751/VM/src/ltablib.cpp#L321)和 [JavaScript 可选链](https://tc39.es/ecma262/multipage/ecmascript-language-expressions.html#sec-optional-chains) | `table.concat(nil,",")` 拒绝首参，`table.concat(nil,fail())` 先报告 `fail()` 的错误。JavaScript 的 `null?.[fail()]` 返回 `undefined`，跳过 `fail()` |

在上表的 CEL-Go 可选值库中，`[null][?0]` 有值，`[][?0]` 无值。普通 CEL 列表索引用 [`list(A)[int] -> A`](https://github.com/cel-expr/cel-spec/blob/18643d305660e8db1c6f13d6d176c33b5241edda/doc/langdef.md#list-operators) 检查下标类型。即使在开启可选值库后，`dyn(null)[?int("bad")]` 仍会求下标。这与一个明确无值的可选列表不同。

子串查找还要考虑反向筛选。[CEL 的文本查找](https://github.com/cel-expr/cel-spec/blob/18643d305660e8db1c6f13d6d176c33b5241edda/doc/langdef.md#string-functions)要求原文和子串都是文本。JSONata 的 `$contains` 对缺项返回无结果，对显式 `null` 报签名错误。R 的 `grepl` 在原文为 `NA` 时返回假，取反会选中该项。SQLite 的 `instr` 在任一侧为 `NULL` 时返回 `NULL`，取反仍是 `NULL`，两种 `WHERE` 条件都会跳过该行。

HelixExpr 的 `not null` 为真，所以仅把查找结果改为 `null` 无法得到 SQLite 的筛选行为。现行[`str:contains`](../functions/sequences.md#contains)对缺失的原文或子串报错。需要正反两次筛选都跳过缺失时，在查找前显式检查 `is_null`。数组成员查找仍支持 `contains([null],null)`。

## 数字文本和零怎么处理

把字符串字面量 `"2"` 加 1，再分别把数值 `0` 和文本 `"0"` 放到条件位置。最后一列从 2 的 53 次方开始加 1，检查运算能否保留个位。这里用下文列出的实现直接运行，输入没有经过 TSV 字段推断。

| 语言 | `"2" + 1` | 条件 `0` | 条件 `"0"` | `9007199254740992 + 1` |
| --- | --- | --- | --- | --- |
| [HelixExpr](../spec/operators.md#真假) | `Type` | 假 | 真 | `9007199254740993` |
| [CEL](https://github.com/cel-expr/cel-spec/blob/master/doc/langdef.md#gradual-type-checking) | 类型检查失败 | 要求布尔值 | 要求布尔值 | `9007199254740993` |
| [Starlark](https://github.com/bazelbuild/starlark/blob/master/spec.md#booleans) | 求值报错 | 假 | 真 | `9007199254740993` |
| [Luau](https://luau.org/types/#type-inference-modes) | 运行得 `3`，严格检查报错 | 真 | 真 | `9007199254740992` |
| [JSONata](https://docs.jsonata.org/boolean-functions#boolean) | 求值报错 | 假 | 真 | `9007199254740992` |
| [jq](https://jqlang.org/manual/v1.7/#if-then-else-end) | 求值报错 | 真 | 真 | `9007199254740992` |
| [Perl](https://perldoc.perl.org/5.34.3/perldata#Scalar-values) | `3` | 假 | 假 | `9007199254740993` |

填补缺失价格时，jq 的 `0 // 9` 和 HelixExpr 的 `default(0,9)` 都保留零。两者对布尔值的处理有区别。jq 的 `false // 9` 得 9，HelixExpr 的 `default(false,9)` 保留 `false`。

保留编号时，要同时考虑输入转换和算术精度。HelixExpr 的 `"001"` 保持文本。hxe [按列读字段](../cli/input.md#字段转换)时会把 `001` 推断成整数 1，读整行则能保留前导零。

```console
$ hxe -r 001,0 -E '[@1,type(@1),@0]'
1	int	001	0
```

HelixExpr 的[整数加法](../spec/operators.md#算术)保留有符号 64 位精度，越界报 `Overflow`。若上游已把两个不同编号舍入为同一个浮点数，之后再转整数也无法恢复编号。跨系统传递编号时可保留原始文本。

## 商品名有多长

商品名 `"钻石💎"` 有 3 个 Unicode 标量，编码成 UTF-8 后占 10 个字节。要取出中间的“石”，先看截取函数用哪种单位。

```console
$ hxe -E '"钻石💎" as @s; [str:len(@s),str:substr(@s,1,length=1)]'
3	石
```

HelixExpr 用 [str:substr](../functions/sequences.md#strsubstr) 截取文本。起点从 0 开始，选项 `length` 指定长度。[JSONata](https://docs.jsonata.org/string-functions#substring) 的 `$substring($s,1,1)` 和 [Perl](https://perldoc.perl.org/5.34.3/functions/substr) 对已解码文本的 `substr($s,1,1)` 也得到“石”。jq 的 `.[1:2]` 指定起点和终点，截取时不包括终点。

[Luau](https://luau.org/library/#utf8-library) 的 `#s` 得 10，`utf8.len(s)` 得 3。`string.sub` 按字节截取，从 1 开始，两端都包括。这里可以写 `string.sub(s,4,6)`。商品名会变时，可以用 `utf8.offset` 找到每个字符的起始字节。
[Starlark](https://github.com/bazelbuild/starlark/blob/master/spec.md#strings) 的 Go 实现中，`len(s)` 同样得 10，按码点取第二项可写 `list(s.codepoints())[1]`。

[CEL](https://github.com/cel-expr/cel-spec/blob/master/doc/langdef.md#string-functions) 用 `size(s)` 得到 3，`size(bytes(s))` 得到 10。表单限制字符数和接口限制传输字节数时，需要分别检查。一个显示符号还可能包含多个码点，例如 HelixExpr 的 `str:len("👩‍💻")` 得 3。

## 错误在哪一步发现

CEL 的可选类型检查能在声明输入类型后拒绝不匹配的运算。对 `print("2" + 1)`，Luau 的 `luau-analyze` 在 `--!strict` 下报告类型错误，解释器直接执行仍会打印 3。
hxe 的 `-c` 检查语法、静态函数名和参数数量。用它检查 `"2" + 1` 会通过，实际求值才在 `+` 处报 `Type`。

假设表头只有 `price`。把三个不同的错误都放在未选分支，能看出 HelixExpr 的[检查、绑定和求值](../spec/diagnostics.md#失败阶段)各负责什么。

| 表达式 | `hxe -c` | 带输入执行 |
| --- | --- | --- |
| `if(true, 1, missing())` | `UnknownName` | 调用检查失败 |
| `if(true, 1, @prcie)` | 通过 | 拼错了 `price`，绑定时报 `UnknownName` |
| `if(true, 1, int("bad"))` | 通过 | 得 1，未选分支不做转换 |

因此，检查表格脚本时还要用实际表头和代表性的行试算。即使从未执行到 `@prcie` 所在的分支，绑定仍然需要这个名字。

迁移规则时，还要检查左右两个条件中有一个报错的情况。[CEL 的逻辑与](https://github.com/cel-expr/cel-spec/blob/master/doc/langdef.md#logical-operators)只要有一边为假，就能确定结果。`int("bad") > 0 && false` 和 `false && int("bad") > 0` 都得到 `false`。
HelixExpr 的[逻辑与](../spec/operators.md#条件选择与短路)从左向右求值。`int("bad") > 0 and false` 在 `int` 处报 `Type`，`false and int("bad") > 0` 则跳过转换。要用一个条件保护后面的转换，就把它写在左边。

## 跳过输出会改变累计值吗

仍用这三行，改为累计所有价格，只在当前价格至少为 2500 时写出累计值。第二行的 2000 应计入总数，所以最后一次要写出 8480。

```console
$ hxe -HsE 'default(@__total, 0) + @price as @__total; if(@price >= 2500, @__total, null) as @total' docs/data/diamonds-example.tsv
total
2880
8480
```

[在浏览器逐行运行](https://wang-q.github.io/helixexpr/#running-prices)能看到三个返回值 `[2880,null,8480]`。第二行已经把累计值更新到 4880。hxe 在[会话提交](../spec/rows.md#会话)后才跳过空结果。
如果需求改为只累计达标价格，就把累加式里的 `@price` 换成 `if(@price >= 2500, @price, 0)`，最后一次得到 6480。

Perl 的 `-n` 提供行循环。下面跳过表头，先更新变量，再决定是否打印。第三列在 `@F` 中的下标是 2。两行输出为 2880 和 8480。

```sh
perl -nla -F'\t' -e 'next if $. == 1; $total += $F[2]; print $total if $F[2] >= 2500' docs/data/diamonds-example.tsv
```

jq 的 [foreach](https://jqlang.org/manual/v1.7/#foreach) 可把更新和输出写在不同位置。对前面的 JSON 输入，`foreach .rows[].price as $p (0; . + $p; select($p >= 2500))` 也输出这两个数。

在应用里，价格可能随事件逐个到来。下面的 Luau 脚本返回一个处理函数。宿主保留它，依次传入 2880、2000 和 3600，收到 `2880`、`nil` 和 `8480`。

```luau
local total = 0
return function(price: number): number?
    total += price
    if price >= 2500 then return total end
    return nil
end
```

两个购物车要分开累计时，每个购物车各运行一次脚本，分别保存返回的函数。HelixExpr 宿主则为每个购物车创建一个 [Session](../host/rows.md#连续求值环境)，清空购物车时调用 `reset`。

例如甲车已累计到 4880，乙车刚创建。同一件 3600 的商品分别加入两车，甲车得到 8480，乙车得到 3600。重置甲车后再加入这件商品，甲车也得到 3600，乙车的累计值不受影响。
如果某一行计算失败，`Session` 保留上次成功的状态。宿主可以决定是否继续，hxe 遇错停止。已经写出的内容不会随一次失败自动撤回。

## 调高门槛后旧规则会变吗

价格是 2880。创建筛选函数时门槛是 2500，调用前把门槛改成 3000。下例分别用保存的函数和当前门槛做判断。

```console
$ hxe -E '2500 as @minimum; (p => @p >= @minimum) as @ok; 3000 as @minimum; [@ok(2880),2880 >= @minimum]'
true	false
```

HelixExpr 的 `as` 引入[新绑定](../spec/evaluation.md#引入绑定)。旧函数保留创建时的 2500，直接比较则读到 3000。

Luau 中，`local minimum = 2500; local function ok(p) return p >= minimum end; minimum = 3000; return ok(2880)` 返回 `false`，因为赋值改了同一个局部变量。把第二次赋值改成 `local minimum = 3000`，新变量就会[遮蔽](https://luau.org/lint/#localshadow-4)旧变量，函数仍用 2500，返回 `true`。

要让函数始终使用调用时的门槛，可以像[前面的规则](#把筛选条件放进应用)那样，直接传入价格和门槛两个参数。

## 嵌入脚本时谁负责中止计算

脚本能访问什么，取决于宿主开放的接口。HelixExpr 的普通 `parse` 只启用核心函数，时钟、环境变量和输出要由宿主[显式注册](../spec/functions.md#核心和注册表)。原生 hxe 开启了标准环境，能读取进程环境变量，只应运行可信脚本。浏览器中 `env` 和 `cwd` 返回 `null`。

限制脚本权限后，仍要考虑它能运行多久。Luau 的 `while true do end` 不访问文件，也不增加调用深度，却能一直执行。宿主可以用[沙箱](https://luau.org/sandbox/#environment)限制脚本能访问的对象，另用[中断回调](https://luau.org/sandbox/#interrupts)在循环和函数调用等位置检查是否超时。

即便用保证终止的 CEL，给每条记录遍历一遍全部记录也会做大量工作。`rows.map(r, rows.map(s, r.price - s.price))` 比较每对价格，3 条记录产生 9 个差值，1000 条就有 100 万个。CEL 规范专门说明了[嵌套宏的代价](https://github.com/cel-expr/cel-spec/blob/master/doc/langdef.md#macro-performance)。[cel-go](https://github.com/cel-expr/cel-go/blob/114eca5ad73444ab645be93792b3f25a56dd857b/cel/options.go#L1011-L1019) 可以限制求值成本，[cel-rust](https://github.com/cel-rust/cel-rust/blob/bf9d201c4d80292872830b5e57a5c0544d9850d9/example/src/budget.rs) 可以限制集合迭代次数。

HelixExpr 的 Rust 求值器每次求值都有[深度和工作量限制](../spec/diagnostics.md#资源限制)。用 hxe 逐行计算时，每行重新获得预算，整份文件的耗时还取决于行数。预算单位不能换算成毫秒，也无法中断正在执行的 [Rust 回调](../host/functions.md#宿主调用)。回调要访问外部服务时，宿主需要单独处理超时。

## 函数能否调用自己

在不设资源上限的计算模型中，HelixExpr 的公共核心是[图灵完备的](README.md#计算能力与终止性)。[CEL](https://github.com/cel-expr/cel-spec#common-expression-language) 和 [Starlark](https://github.com/bazelbuild/starlark/blob/master/spec.md#functions) 的规范明确指出它们图灵不完备。
下表假定输入有限，宿主提供的函数都会结束。“保证自然终止”指按语言规则，求值一定会返回或报错，无需依靠超时或耗尽预算来中断。

| 语言 | 如何重复计算 | 语言是否保证自然终止 |
| --- | --- | --- |
| [CEL](https://github.com/cel-expr/cel-spec/blob/master/doc/langdef.md#overview) | `map`、`all` 等宏遍历给定的集合，表达式不能定义递归函数 | 是 |
| [Starlark](https://github.com/bazelbuild/starlark/blob/master/spec.md#functions) | `for` 遍历有限集合。调用栈中已有同一声明的函数时，再次进入会报错 | 按规范保证。部分实现允许关闭递归检查 |
| [HelixExpr](../spec/functions.md#用匿名函数递归) | 把函数显式传给自身，例如 `@fact(@fact, 5)` | 否。Rust 求值器在深度或工作量超限时报 `Limit` |
| [Luau](https://luau.org/grammar/) | `local function` 定义的函数可以按名字调用自己，也能用 `while` 写循环 | 否。宿主可以通过虚拟机的中断回调停止脚本 |
| [JSONata](https://docs.jsonata.org/programming#recursive-functions) | 用 `:=` 把函数绑定到 `$fact`，函数体可以直接调用 `$fact` | 否。JavaScript 实现可分别限制[栈深度和执行时间](https://docs.jsonata.org/guardrails) |
| [jq](https://jqlang.org/manual/v1.7/#recursion) | 用 `def` 定义过滤器，定义体可以按名字调用自身 | 否。满足条件的尾调用可以复用栈空间 |
| [Perl](https://perldoc.perl.org/5.34.3/functions/__SUB__) | 具名子程序可按名字递归。启用 `use v5.16` 后，匿名子程序也可用 `__SUB__` 取得自身 | 否。还可用 `while` 等循环语句 |

### 从 100 倒数到 0

每步把整数减一，到 0 就返回。递归调用是分支的最后一步，这叫作尾调用。先看 HelixExpr。

```helixexpr
((self,n) => if(@n == 0, 0, @self(@self, @n - 1))) as @down;
@down(@down, 100)
```

[在浏览器中从 5 开始倒数](https://wang-q.github.io/helixexpr/#countdown)，结果是 0。把 5 改成 100，Rust 求值器在到达 0 之前报 `Limit`。
每次进入函数体都会增加[运行时深度](../spec/diagnostics.md#深度)，条件和实参也占深度。
按 Starlark 的递归检查规则，即使从 5 开始，第一次递归调用也会报错。

Luau 用 `local function down(n) if n == 0 then return 0 end return down(n - 1) end` 定义同样的函数，`down(100)` 得 0。由于 Luau [不做尾调用优化](https://luau.org/compatibility/)，本文使用的解释器执行 `down(100000)` 会报 `stack overflow`。JSONata 的 JavaScript 实现可以把这种[尾递归](https://docs.jsonata.org/programming#tail-call-optimization-tail-recursion)改写成循环。

在 HelixExpr 里，已知要遍历哪些项时，可用 [reduce](../functions/higher-order.md#高阶函数) 逐项更新累计值。例如 `reduce(range(0,100), 100, (n,i) => @n - 1)` 也得到 0。每次调用都在下一项开始前返回，调用深度不会随项数增长。构造数组和逐项计算仍消耗工作量预算。

## 编程题里哪些写法更直接

同一道题可以有不同的输入、顺序和出错约定。先固定这些条件，再比较程序实际做了哪些工作。下表以[主题示例](../examples/README.md#按主题选示例)为准。

| 任务 | 对照写法 | HelixExpr 的取舍 |
| --- | --- | --- |
| [变位词](../examples/text-and-groups.md#anagrams) | [Python](https://rosettacode.org/wiki/Anagrams#Python)按排序后的字符收集原词 | `collect_by` 直接用字符数组作键，并保留全部原词和首次出现顺序 |
| [游程编码](../examples/text-and-groups.md#run-length-encoding) | [Haskell](https://rosettacode.org/wiki/Run-length_encoding#Haskell)用 `group` 切出相邻段 | `chunk_by` 也保留连续段边界。需要汇总全部同名项时，改用 `frequency` 或 `collect_by` |
| [向量点积](../examples/sequences-and-matrices.md#dot-product) | [Python](https://rosettacode.org/wiki/Dot_product#Python)在生成器中解开数对，[Haskell](https://rosettacode.org/wiki/Dot_product#Haskell)用 `zipWith` 配对相乘 | `zip`、`map` 和 `sum` 可独立组合。长度不同由脚本明确处理，因为 `zip` 只生成完整的数对 |
| [矩阵转置](../examples/sequences-and-matrices.md#matrix-transposition) | [Python](https://rosettacode.org/wiki/Matrix_transposition#Python)把各行展开成 `zip` 的实参 | 可以先检查行宽，再遍历列号。要恢复空矩阵的两维形状，须另外保留原列数 |
| [每月最后一个星期五](../examples/records-and-statistics.md#last-friday-of-each-month) | [Python](https://rosettacode.org/wiki/Last_Friday_of_each_month#Python)从各月末倒推 | 对已有按日排列的数据，可按年月切段并取末项。由年份生成日历时，从月末倒推会少生成日期 |

这里比较表达方式和工作量，未测量不同语言的运行时间。

## 对照范围

示例使用本仓库的 HelixExpr、[Luau 0.751](https://github.com/luau-lang/luau/tree/0.751) 的命令行解释器和 C API、[JSONata JavaScript 2.3.3](https://github.com/jsonata-js/jsonata/tree/8be5a9b5156c7daeb6f57da299a92ec3b067d565)、jq 1.7.1 和使用 64 位整数的 Perl 5.34.3。
CEL 和 Starlark 分别用 C++ 实现的 Python 绑定 `cel-expr-python` 0.1.4 和 Go 实现的 Python 绑定 `starlark-go` 1.0.1 核对。缺失值一节另测 CEL-Go `114eca5`、R 4.4.2、SQLite 3.49.0 和 JavaScript（Node.js 24.22.2）。
这些实现只用于对照。HelixExpr 的行为以[语言规范](../spec/README.md)为准，常规构建和测试无需安装其他解释器。

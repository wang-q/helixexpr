# 列表转换与缺失值

[设计原则](README.md) · [现行值类型](../spec/values.md#空值空文本和空数组) · [现行函数签名](../functions/README.md) · [缺失数据对照](comparison.md)

[未命中时的返回值](#函数没有找到结果时返回什么) · [管道中的缺失判断](#管道怎样减少缺失判断) · [表达式和输出行](#表达式程序和输出行) · [参考实现](#参考实现的取舍)

**开发版已实现[显式转换 `list(x)`](../functions/collections.md#list)。** `reverse` 已支持文本。`first`、`last`、`item`、`nth` 和 `slice` 保留原有类型检查。经[航班样本验证](#航班样本验证)，建议继续显式调用 `list`，暂不增加自动转换。

## 一个输入，三种形状

一段脚本要把正数翻倍后求和。上游可能没给读数，可能只给一个数，也可能给一列数。希望读数的个数变化时，计算公式仍能复用。

```text
@data
  | list()
  | filter(x => @x > 0)
  | map(x => @x * 2)
  | sum()
```

| 输入 | 转换后 | 结果 |
| --- | --- | --- |
| `null` | `[]` | `0` |
| `3` | `[3]` | `6` |
| `-1` | `[-1]` | `0` |
| `[]` | `[]` | `0` |
| `[-1,2,3]` | `[-1,2,3]` | `10` |

这段脚本有一个业务决定，缺少读数时也按零项求和。如果没有检测和检测结果为空必须区分，应先判断 `is_null(@data)`。转换之后无法恢复这一区别。

## 只转换最外层

> `list(x)` 将 `null` 转为空列表，原样返回列表，把其他值放入一个单元素列表。

沿用语言里的 `list` 类型和 `[]` 写法。无需另设一种表示零项、单项或多项的类型。手册中的“数组”和这里的“列表”指同一种值。

| `x` | `list(x)` | `[x]` |
| --- | --- | --- |
| `null` | `[]` | `[null]` |
| `0`、`false`、`""` | 分别为 `[0]`、`[false]`、`[""]` | 同左 |
| `"abc"` | `["abc"]` | `["abc"]` |
| `[]` | `[]` | `[[]]` |
| `[null]` | `[null]` | `[[null]]` |
| `[1,2]` | `[1,2]` | `[[1,2]]` |
| `[[1,2]]` | `[[1,2]]` | `[[[1,2]]]` |

`[x]` 总是增加一层，适合明确要求“把这个值作为一项”的场景。`list(x)` 确保结果为列表，重复转换不会再加一层。判断依据是类型，不能用真假或 `default` 代替。日期时间和函数也各占一项，包装函数不会执行函数体。幂等性指结果的类型、结构和内容保持不变，不要求用 `==` 比较函数或 `NaN`。

若一个点用 `[3,4]` 表示，`list(@point)` 仍然给出两个坐标。要传入只有一个点的点集，应写 `[@point]`。同理，一份关联列表不会自动变成只含一条记录的表。宿主需要明确约定输入层次，不能靠列表长度猜测图元或记录的边界。

### 为什么保留 null

`null` 表示一个位置上的缺失值，`[]` 表示空集合，`[null]` 有一个位置。下面两个现行表达式展示了在错误的层次上消除缺失值的后果。

```console
$ hxe -E 'str(zip(["a","b","c"],flatten([1,null,3])))'
[["a",1],["b",null],["c",3]]
$ hxe -E 'str(zip(["a","b","c"],flatten([1,[],3])))'
[["a",1],["b",3]]
```

第二行把原来属于 c 的 3 配给了 b。只转换最外层，就不会在遍历前丢掉数组里的空字段。需要保留位置时用 `map`，需要省略某项时可以让 `flat_map` 的回调返回 `[]`。回调返回 `null` 仍贡献一项。

### 为什么保留单元素列表

`3`、`[3]`、`[[3]]` 的层次决定了下标、解构和窗口操作能取到什么。将标量用于列表计算，不需要让它和单元素列表相等。保留 `3 == [3]` 为假，`if(0,1,2)` 得 2，`if([0],1,2)` 得 1。结果也不按长度自动拆包，`map([3],x=>@x*2)` 仍得 `[6]`。

## 函数没有找到结果时返回什么

建议先确定调用者要的是一个值、一批结果，还是一次必须成功的读取。相同的数据可以支持三种要求。下面假定输入是数组。

| 调用者的要求 | 写法 | 输入 `[]` | 输入 `[null]` | 输入 `[[1,2]]` |
| --- | --- | --- | --- | --- |
| 取首项，允许缺失 | `first(@xs)` | `null` | `null` | `[1,2]` |
| 取至多一项，保留是否命中 | `take(@xs,1)` | `[]` | `[null]` | `[[1,2]]` |
| 首项必须存在 | `item(@xs,0)` | `Bounds` | `null` | `[1,2]` |
| 先取首项，再把它作为列表输入 | `list(first(@xs))` | `[]` | `[]` | `[1,2]` |

**是否命中必须在取出值之前保留。** 一旦 `first` 返回 `null`，后续调用就无法判断原数组是否有第一项。把未命中的结果统一改成 `[]`，又会与 `first([[]])` 冲突。即使允许嵌套任意层，空数组也可以是合法的业务值。

用现有数组就能表达零项或一项。约定 `[]` 表示未命中，`[x]` 表示命中，哪怕 `x` 本身是 `null` 或数组。这里的外层由产生结果的操作构造。对已经取出的任意值调用 `list` 无法补回这一层。

### 缺少输入和没有命中

还要区分输入本身是否存在。`take(null,1)` 得 `null`，`take([],1)` 得 `[]`，`take([null],1)` 得 `[null]`。这三种结果经过 `map` 仍有可见的区别，依次是传递缺失、执行零次回调、对空值执行一次回调。需要把前两种情况合并时，先对输入调用 `list`。

对新函数建议按以下顺序确定结果。已有函数各自的例外仍以手册为准。

1. **先检查输入契约。** 允许缺失的数组操作可传递 `null`。不接受该类型时报告 `Type`。例如 `nth(null,0)` 得 `null`，`item(null,0)` 报 `Type`。合法数组上的强制读取越界才报 `Bounds`。
2. **再看返回值代表什么。** 查一个值且允许把未命中与空值合并时，可以返回 `null`。返回匹配项集合时，零项返回 `[]`，一项也保留外层。返回真假时直接给出判断结果。
3. **归约按运算定义处理空输入。** `sum([])` 是 0，`mean([])` 是 `null`，`any([],x=>true)` 是 `false`，`all([],x=>false)` 是 `true`。把它们都改成空值会丢掉运算本来可以给出的答案。

### 查字段时保留命中信息

[关联列表](../spec/values.md#重名键和缺键)允许字段值为任意值。`lookup` 适合直接读值。`assoc` 命中时给出整对，未命中时给出 `null`，因此能单独判断键是否存在。下面的 `@fetch` 是脚本里的匿名函数。

```console
$ hxe -E '((r,k)=>assoc(@r,@k) | list() | drop(1)) as @fetch; [[],[["x",null]],[["x",[]]],[["x",[1,2]]]] as @rows; str([map(@rows,r=>@fetch(@r,"x")),flat_map(@rows,r=>@fetch(@r,"x"))])'
[[[],[null],[[]],[[1,2]]],[null,[],[1,2]]]
```

[去掉键](../functions/higher-order.md#flat_map)利用了键值对的固定长度。缺键时从空数组去掉一项仍为空，命中时去掉键恰好剩一项。对合法记录，这与显式写 `assoc(@r,@k) | if(is_null(_),[],[last(_)])` 得到的值相同。

第一组用 `map` 保留每行的位置。第二组用 `flat_map` 只省略缺键的行，命中的 `null`、空数组和坐标对仍各占一项。若把回调改为 `list(@r:x)`，第二组会变成 `[1,2]`，连坐标对也拆开了。

[订单数量](../examples/grouping.md#只给缺少数量的订单补一件)展示了补值顺序的影响。先取值再补值，`default(@r:qty,1)` 会把缺键和显式 `null` 都补成 1。只给缺键补值时，先判断整对字段是否存在，再用 `last` 取值。管道中的两个 `_` 共用一次查找结果，省去了临时绑定。`assoc(@r,"qty") | default(["qty",1]) | last()` 也能得到相同结果，但要重复写键名并在缺键时构造一对字段。

### 沿一组键逐层查找

固定字段可以直接写[嵌套访问](../spec/values.md#读取可缺省的嵌套字段)。如果键名和层数由输入决定，可以用 `reduce` 依次处理路径中的文本键。下面的脚本约定，缺键返回 `[]`，命中返回 `[值]`。只有继续查下一层时，才把 `null` 当作空记录。

```console
$ hxe -E '((r,path)=>reduce(@path,[@r],(xs,k)=>flat_map(@xs,x=>assoc(default(@x,[]),@k) | list() | drop(1)))) as @fetch; [["address",[["city",null],["pt",[1,2]]]]] as @r; str(map([["address","zip"],["address","city"],["address","pt"],["address","city","name"]],p=>@fetch(@r,@p)))'
[[],[null],[[1,2]],[]]
```

初值 `[@r]` 把整条记录作为一项，空路径直接返回它。每一步都用 `flat_map` 展开本次查找的外层数组。地址里缺少邮编，结果为 `[]`。城市字段存在，所以查到城市时得到 `[null]`。坐标对也完整保留。最后一条路径还要在城市里查名字，这时 `default` 才将空值换成空记录，结果为 `[]`。

[路径测试](../../tests/functions/higher_order.rs)也检查了格式错误。若地址是文本，继续查找城市时 `assoc` 仍报 `Type`。如果业务要求中间的 `null` 也报错，直接写 `assoc(@x,@k)` 即可。

**缺键后仍会遍历剩余的路径。** 累计值变成 `[]` 后，`flat_map` 不再调用查找函数，但 `reduce` 仍逐项运行。路径数组本身也在归约前求值。[调用顺序测试](../../tests/conformance/evaluation.rs)分别记录了归约和查找的次数。

### 管道怎样减少缺失判断

先区分要填的是空值还是缺键。下列写法都只求一次管道左侧，内置 `if` 只求选中的分支。

| 业务约定 | 现行写法 |
| --- | --- |
| 只给空值补 9，保留 0、假、空文本和空数组 | `@v \| default(9)` |
| 只有缺键才补 9，字段值可以是 `null` | `assoc(@r,"x") \| if(is_null(_),9,last(_))` |
| 地址缺失或为空值时跳过下一次读取 | `@r:address \| if(is_null(_),null,_:city)` |
| 映射后只略去空值，数组结果保留为一项 | `flat_map(@rows,r=>@r:x \| if(is_null(_),[],[_]))` |

在[航班样本](#航班样本验证)上运行 `hxe -HE '@arr_delay | default("NA")' docs/data/nyc-flights-2013-01.tsv`，27,004 行中只有 606 个空字段变成 `NA`，505 个零都保留。

给数量和邮箱[补空字段](../examples/fields.md#只填空字段保留零)都能用 `default`。下面几种输入说明短路发生在哪一步。

| 现行表达式 | 应保留的行为 |
| --- | --- |
| `print(0) \| default(print(9))` | 左侧只打印一次 0，备用分支不打印，hxe 再显示结果 0 |
| `0 \| default(int("bad"))` | 得 0，跳过未选分支的转换 |
| `0 \| default(unknown())` | 检查阶段仍报 `UnknownName` |
| `int("bad") \| default(9)` | 在左侧报 `Type`，求值错误不能当作空值 |

### 跳过一次调用后，管道继续执行

从订单读取城市时，地址缺失就跳过字段读取，城市缺失则补 `"NA"`。这两步在不同条件下执行。以下程序依次处理缺地址、地址为空值、缺城市、城市为空文本、城市有值五种记录。

```console
$ hxe -E 'str(map([[],[["address",null]],[["address",[]]],[["address",[["city",""]]]],[["address",[["city","北京"]]]]],r=>@r:address | if(is_null(_),null,_:city) | default("NA")))'
["NA","NA","NA","","北京"]
```

第一步遇到 `null` 就返回 `null`，第二步仍须运行。若地址是 `"oops"`，字段访问应报 `Type`，不能用 `"NA"` 掩盖数据错误。若把整个管道改成一遇到 `null` 就停止，连补值也会被跳过。

固定字段还可以写成 [`default(@r:address,[]):city | default("NA")`](../spec/values.md#读取可缺省的嵌套字段)。这里允许把缺失的地址当作空记录。它对上面五条输入给出相同结果，但仍执行查找。换成动态键时，[调用顺序测试](../../tests/conformance/evaluation.rs)可以观察到区别。

| 表达式 | 宿主收到的 `emit` 参数 | 结果 |
| --- | --- | --- |
| `lookup(default(null,[]),str(emit(1))) \| default(emit(2))` | 1、2 | 2 |
| `null \| if(is_null(_),null,lookup(_,str(emit(1)))) \| default(emit(2))` | 2 | 2 |

**跳过调用会改变错误和副作用。** 例如 `nth(null,1.5)` 仍检查下标并报 `Domain`。写成 `null | if(is_null(_),null,nth(_,1.5))` 才会跳过整个调用。类似地，`map(null,int("bad"))` 在求回调实参时失败，外层显式分支可以跳过这次求值。保留普通管道和各函数现有的检查顺序。

补值的位置也决定结果。先补值，9 会成为数组中的一项。先转成空数组，后续就没有空值可补。

```console
$ hxe -E 'str([null | default(9) | list(),null | list() | default(9)])'
[[9],[]]
```

### 为什么只保留 default

用 `default` 表达“缺失时才补值”，用 `if` 表达业务条件。若零、空串等假值也要替换，写 `@v | if(_,_,9)` 即可。保留旧的真假回退再增加 `if_null`，会让调用者同时记住两个相近名字的判断规则和求值顺序。复用 `default` 也省去了为 `??` 规定优先级的需要。需要跳过调用及其实参求值时，沿用上一节的显式 `if` 分支。

普通函数在进入函数体前已经求出了所有实参。若用匿名函数封装补值，还要把备用表达式包装成零参函数。内置 `default` 和 `if` 共用分支机制，直接检查空值，不受宿主覆盖 `is_null` 的影响。宿主覆盖 `default` 时按[普通调用](../spec/functions.md#核心和注册表)执行。

[分支回归](../../tests/language/branches.rs)覆盖普通调用、管道和绑定。备用分支的绑定只在分支内可见，未选中时仍检查调用和输入，不执行输出。管道左侧总是先求值，`print(9) | default(0,_)` 仍打印 9，`0 | default(print(9))` 则跳过打印。详见[管道传参](../spec/functions.md#管道)。

### 表达式、程序和输出行

[一次求值](../spec/evaluation.md#一次求值)中，表达式成功时总有一个值。零个或多个匹配项可以放在这一个数组值里。只有整个程序能成功结束而没有返回值。下表按 hxe 无数据源、无额外打印的单次运行记录。

| 程序 | 宿主收到的结果 | `hxe -E` | `hxe -sE` |
| --- | --- | --- | --- |
| `1;` | `Ok(None)` | 无输出 | 无输出 |
| `{1;}` 或 `null` | `Ok(Some(Value::Null))` | 一个空行 | 无输出 |
| `[]` | 空数组 | 一行 `[]` | 一行 `[]` |
| `[null]` | 含一个空值的数组 | 一个空行 | 一个空行 |
| `item([],0)` | `Err`，类别为 `Bounds` | 失败 | 失败 |

因此，表格空字段可以与查找未命中共用 `null`，前提是后续计算无需追溯来源。需要区分时，在读取处保留原字段或命中信息。跳过整条记录由输出模式决定。不能从显示出来的空行反推表达式的类型。

## 参考实现的取舍

**直接借鉴的是 [Elixir 的 `List.wrap/1`](https://github.com/elixir-lang/elixir/blob/e35ffc5a903bff3b595e323eb1ac12c4ecd515ad/lib/elixir/lib/list.ex#L603-L634)**。它原样返回列表，把 `nil` 转为空列表，把其他值包成一项。本稿将这三个分支用于 `list(x)`，以 HelixExpr 的 `null` 对应 `nil`。是否让 `map` 等已有函数自动转换输入，是本项目另行评估的兼容性问题。

| 设计问题 | 来源与做法 | 本稿的取舍 |
| --- | --- | --- |
| 何时省略缺项 | Dhall 的 [`Optional/toList`](https://github.com/dhall-lang/dhall-lang/blob/56b0997a4800bfc815ea221529a6bb2bfd6723dc/Prelude/Optional/toList.dhall#L1-L12) 把 `None` 转为零项，把 `Some x` 转为一项。[`List/filterMap`](https://github.com/dhall-lang/dhall-lang/blob/56b0997a4800bfc815ea221529a6bb2bfd6723dc/Prelude/List/filterMap.dhall#L12-L17) 对回调结果显式做这一步再合并 | 借鉴显式选择转换位置的做法。若 `x` 本身是列表，Dhall 的 `Some x` 转换后仍包一层，HelixExpr 的 `list(x)` 则保留原列表 |
| 怎样保留命中信息 | Clojure [`find`](https://github.com/clojure/clojure/blob/252cd3d4efa06f5d9e4086603dbbeef4078c0e13/src/clj/clojure/core.clj#L1553-L1557) 返回键值条目或 `nil`。Elixir [`Map.fetch/2`](https://github.com/elixir-lang/elixir/blob/e35ffc5a903bff3b595e323eb1ac12c4ecd515ad/lib/elixir/lib/map.ex#L281-L299) 用成功标记包住值 | 现有 `assoc` 已能保留条目。需要参与数组计算时再转成零项或一项 |
| 跳过哪些值 | Clojure [`keep`](https://github.com/clojure/clojure/blob/252cd3d4efa06f5d9e4086603dbbeef4078c0e13/src/clj/clojure/core.clj#L7528-L7544) 略过 `nil`，保留假值。[反复检查空值的管道 `some->`](https://github.com/clojure/clojure/blob/252cd3d4efa06f5d9e4086603dbbeef4078c0e13/src/clj/clojure/core.clj#L7799-L7812) 遇到 `nil` 停止 | 先用现有管道、`if` 和 `flat_map` 验证哪些步骤应跳过 |
| 能否不产出值 | jq [`empty`](https://github.com/jqlang/jq/blob/4467af7068b1bcd7f882defff6e7ea674c5357f4/src/builtin.c#L2005) 触发回溯，[`map`](https://github.com/jqlang/jq/blob/4467af7068b1bcd7f882defff6e7ea674c5357f4/src/builtin.jq#L3) 收集各次输出 | HelixExpr 用 `flat_map` 的回调返回 `[]` 省略一项，保留表达式求值成功时总有值的约定 |
| 能否用同一个值表示空表和缺失 | [PicoLisp 手册中的 NIL](https://software-lab.de/doc/ref.html#nilSym) 同时表示空表、假、空字符串和无值 | 保留表格中的缺失位置，只有明确调用转换时才把顶层 `null` 视为零项 |
| 标量是否等于只含它的一项 | [XPath/XQuery 数据模型 3.1 §2.5](https://www.w3.org/TR/xpath-datamodel-31/#sequences) 将单项序列等同于该项。序列不能嵌套，数组却可作为其中一项 | 只借鉴按零项、一项、多项考虑输入的思路。保留可嵌套的列表，无需另设序列，`3` 和 `[3]` 仍不同 |
| 是否按结果数量拆包 | [JSONata 的求值器](https://github.com/jsonata-js/jsonata/blob/8be5a9b5156c7daeb6f57da299a92ec3b067d565/src/jsonata.js#L136-L146) 对结果序列单独处理。零项变为无结果，单项通常拆包，`keepSingleton` 可保留外层 | 保持 `map` 结果的列表层次，需要单项时显式用 `first` 或 `item` 取出 |

源码链接固定到本次核对的提交，本地检出分别在 `ref/elixir/`、`ref/dhall-lang/`、`ref/clojure/`、`ref/jq/` 和 `ref/jsonata/`。PicoLisp 手册也可在 `ref/picolisp/doc/ref.html` 的 `nilSym` 小节查阅。

## 字符串何时算一项

一个城市名 `"上海"` 有两个字符，在城市名单里占一项。最早的实现（提交 `7a57f68`，`src/value.rs`）已经让 `len` 按输入类型分别计算字符数和列表长度，同时让 `count` 只接受列表。沿用这种做法，函数可以直接处理文本和列表，无需先把文本转换为列表。

### 现有函数怎样区分文本和列表

下表的 `x` 分别取文本和只含这段文本的列表。文本中的字符按 Unicode 标量计算。

| 现行调用 | `x` 为 `"上海"` | `x` 为 `["上海"]` |
| --- | --- | --- |
| `len(x)` | `2` | `1` |
| `char_len(x)` | `2` | `Type` |
| `count(x)` | `Type` | `1` |
| `take(x,1)` | `"上"` | `["上海"]` |
| `drop(x,1)` | `"海"` | `[]` |
| `contains(x,"上")` | `true` | `false` |

保留 [`len`、`count` 和 `char_len` 的分工](../functions/sequences.md#lencount-和-char_len)。例如上游漏掉了名单的外层列表，`count("上海")` 报 `Type` 能暴露这个错误。若业务允许单个城市名，写 `count(list("上海"))` 得 1。要逐字处理，现版已有 [`split("上海","")`](../functions/sequences.md#split)，得 `["上","海"]`。

空文本也能说明区别。现版 `len("")` 得 0，`split("","")` 得 `[]`。`list("")` 得 `[""]`，保留一个内容为空的字段。只有 `list(null)` 才把缺失的字段转成零项。

### 反转与首尾取值

`reverse` 保留输入的类型。对文本按 Unicode 标量反转，对数组只反转最外层的元素。`reverse("上海")` 得 `"海上"`，`reverse(["上海"])` 仍得 `["上海"]`。反转空文本得到空文本。直接反转文本与 `join(reverse(split(@s,"")),"")` 的结果一致，省去了中间数组，也同样可能拆开组合重音或多码位表情。

`first` 和 `last` 与 `item` 和 `nth` 一样用于取数组元素。直接传入文本一律报 `Type`，包括空文本。要取首尾字符，用 `substr(@s,0,1)` 和 `substr(@s,-1)`，空文本得到 `""`。若希望空文本得到 `null`，可用 `first(split(@s,""))` 和 `last(split(@s,""))`。

### 下标和切片保留数组检查

[`item` 和 `nth`](../functions/collections.md#itemnth-和-replace_nth) 以及 [`slice`](../functions/sequences.md#slice) 继续拒绝文本输入。这样可以发现上游误传单个字段的情况。`item("上海",-1)`、`nth("上海",2)` 和 `slice("abcd",1,3)` 都报 `Type`，下标是否越界不改变这个结果。

要按字符取一项，先用 `split` 拆开。例如 `item(split("上海",""),-1)` 得 `"海"`，`nth(split("上海",""),2)` 得 `null`。截取文本用 [`substr`](../functions/sequences.md#substr)，从下标 1 取到下标 3 之前写 `substr("abcd",1,2)`，第三个参数是长度。

## 显式转换的兼容性

HelixExpr 0.1.7 的普通入口对 `list(3)` 在 `0..4` 报 `UnknownName`，开发版返回 `[3]`。普通调用 `list(x)`、管道 `x | list()` 和 `x | list(_)` 结果相同。实参只求值一次，未选分支照常检查签名。

按[注册表优先级](../spec/functions.md#核心和注册表)，已有同名宿主回调仍优先。用 `builtin_arity` 拒绝重名的宿主需检查新增的名字。局部绑定 `@list` 和字段 `:list` 保持原义。

## 航班样本验证

[航班样本](../examples/flights.md)的 27,004 条记录中，606 条缺少到达延误，505 条正好准点。下面用同一列构造可缺失的数组，比较保留缺失和在 `map` 入口按零项处理的结果。两条命令只差一次 `list` 调用。

```sh
input=docs/data/nyc-flights-2013-01.tsv
hxe -HsE 'if(is_null(@arr_delay),null,[@arr_delay]) as @xs; @xs | map(x=>@x)' "$input"
hxe -HsE 'if(is_null(@arr_delay),null,[@arr_delay]) as @xs; list(@xs) | map(x=>@x)' "$input"
```

扣除表头，第一条输出 26,398 行，第二条输出 27,004 行。第二条多出 606 行 `[]`，其余各行逐行相同。`-s` 跳过 `null`，保留空数组。两条命令都能运行，改变转换规则会直接改变已有脚本的输出行数。

统计时也要决定如何解释缺失。对每行取 `sum(list(@arr_delay))`，结果为 0 的记录从实际准点的 505 条增加到 1,111 条。若要计算每趟航班的正延误分钟数，且约定缺失也计 0，可以在管道入口写一次 `list`，后续筛选和求和直接使用数组。

```sh
hxe -HE 'list(@arr_delay) | filter(x=>@x>0) | sum()' "$input"
```

[倒排索引](../examples/records-and-statistics.md#inverted-index)在同一条管道中用了两次 `list`，两处分别处理查询条件和每个词的命中结果。没有查询词时返回所有文件，有查询词但查不到时返回空数组。即使 `map` 自动转换输入，回调里的 `lookup` 仍可能返回 `null`，还需要显式转换查询结果。

[矩阵示例](../examples/sequences-and-matrices.md)中的 `is_list` 用来检查行结构，[中位数示例](../examples/records-and-statistics.md)中的筛选要去掉数组内部的缺失项，自动包装最外层都无法替代这些检查。现有示例中没有发现对同一个输入重复转换的需求。

## 为什么暂不自动转换

自动转换的候选规则是，仅对指定的列表参数按 `list(x)` 的结果处理。它不改变参数个数、求值次数或其他参数的职责。自动转换只附加在裸名字解析到内置函数的调用上：宿主注册同名函数后，普通调用、管道和命名参数都按宿主签名处理，不套用内置转换；通过绑定、形参、容器或调用结果取得的函数值调用也不转换。`window` 的 `step=` 仍只对裸名字的内置 `window` 生效。下面按[函数索引](../functions/README.md)分组，供逐组审核。

| 参数或操作 | 建议 | 判断依据 |
| --- | --- | --- |
| `map`、`filter`、`filter_index`、`flat_map` 的输入 | 保留显式转换 | 入口转换一次即可。自动包装标量会让原本报错的调用执行回调，缺失转为空数组还会改变跳行行为 |
| `reduce`、`scan` 的输入 | 保留显式转换 | 初值和回调不转换。`reduce` 仍必须给初值，零项返回初值；`scan` 零项返回 `[]`。输入由 `null` 改为空列表后，回调也要按空列表检查 |
| `any`、`all`、`take_while`、`take_until`、`partition` | 暂用显式转换 | 空集合的判断结果会影响筛选，须区分缺失和谓词未命中 |
| `sum`、`mean` | 保留显式转换 | 缺失变为零项会改变统计口径。转换不放宽元素类型检查 |
| `min`、`max` | 保持现状 | 已接受多个值并展开一层，逐个包装会与现有展开规则重叠 |
| `reverse` | 不自动转换 | [直接反转文本](#反转与首尾取值)，包装成一项会改变操作的单位 |
| `first`、`last`、`nth`、`item`、`slice` | 不自动转换 | [保留数组检查](#下标和切片保留数组检查)，误传文本仍报 `Type` |
| `replace_nth` | 暂用显式转换 | 越界、缺失和传错类型有不同的诊断价值 |
| `flatten`、`unique`、`sort`、`sort_by`、`frequency` | 暂用显式转换 | 需确认调用者是否依赖缺失传播，`flatten` 本身仍只展开一层 |
| `grouped`、`window`、`chunk_by`、`group_by`、`collect_by` | 暂用显式转换 | 分组结果有明确层次，避免掩盖上游漏写的一层列表 |
| `zip` 的每一列 | 暂用显式转换 | 单项列会把结果截短到最多一行，不能当作广播 |
| `join` 的首参 | 暂用显式转换 | 缺失变为空文本会影响输出和后续判断 |
| `concat` 的首参 | 保持现状 | 首参为列表才连接数组，否则按文本拼接；把 `null` 转成 `[]` 会让 `concat(null,"x")` 改走数组路径并报 `Type` |
| `count`、`char_len` | 保持严格检查 | 分别验证列表和文本，允许单项输入时显式写 `count(list(x))` |
| `len`、`is_empty`、`contains`、`take`、`drop` | 保持现状 | 保留文本与列表各自的长度、查找和截取含义 |
| `assoc`、`lookup`、字段访问、定长解构 | 保持现状 | 需要验证键值对或实际列表结构 |

`concat(null,"x")` 得文本 `"x"`，而 `concat([],"x")` 报 `Type`。首参类型决定文本或数组路径，所以 `concat` 不参与自动转换。

其余函数沿用原签名。算术和比较不自动逐项执行，不引入广播。表格字段解析、会话初值、库的结果要求和宿主的“没有返回值”都不变。

### 同一输入的行为对照

右栏是假设相应实参开启自动转换后的结果，也可以在现版用 `list` 显式转换来验证。表中 `Type` 表示求值阶段的类型错误。

静态调用检查照常进行，求值时仍按原顺序计算各实参。回调表达式求值后，`null` 当前直接返回 `null`（`reduce` 返回初值），不检查回调值；自动转换后按空列表路径检查回调。`map(null,1)` 只是其中一例，`filter(null,1)`、`reduce(null,9,1)`、`scan(null,0,1)` 都会改报 `Type`。`scan(null,0,(a,x)=>@a+@x)` 本身则从 `null` 变为 `[]`。

| 输入 | 现行 | 若自动转换 |
| --- | --- | --- |
| `map(3,x=>@x*2)` | `Type` | `[6]` |
| `map(null,x=>@x)` | `null` | `[]` |
| `filter(null,x=>true)`、`filter_index(null,x=>true)`、`flat_map(null,x=>[@x])` | 都是 `null` | 都是 `[]` |
| `filter_index(3,x=>@x>0)` | `Type` | `[0]`，单项输入也会产生下标 |
| `map(null,1)` | `null` | `Type`，空列表仍检查回调 |
| `flat_map([1],x=>null)` | `[null]` | `[null]` |
| `reduce(null,9,(a,x)=>@a+@x)` | `9` | `9` |
| `scan(null,0,(a,x)=>@a+@x)` | `null` | `[]` |
| `any(null,x=>@x)`、`all(null,x=>@x)` | 都是 `null` | 分别为 `false`、`true` |
| `sum(null)`、`mean(null)` | 都报 `Type` | 分别为 `0`、`null` |
| `sum(3)`、`mean(3)` | 都报 `Type` | 分别为 `3`、`3.0` |
| `sum("3")` | `Type` | `Type`，文本成为一项，仍不满足数值要求 |
| `map("上海",x=>@x)` | `Type` | `["上海"]`，回调只执行一次 |
| `join(3,",")`、`join(null,",")` | `Type`、`null` | `"3"`、`""` |
| `zip(1,[2,3])` | `Type` | `[[1,2]]` |

`len("abc")` 继续得到 3。若想知道转换后有几项，写 `count(list("abc"))`，结果为 1。已经是列表的输入保持原有元素检查，例如 `mean([1,null,3])` 得 `2.0`，`mean([1,[],3])` 报 `Type`。

### 旧脚本怎样保留原意

- **保留缺失**。若将来 `map` 自动转换，纯回调场景可把 `map(@xs,@f)` 改写成 `if(is_null(@xs),null,map(@xs,@f))`。若回调表达式有输出或会失败，先按原顺序把输入和回调表达式各绑定一次，再分支。直接把回调表达式放进未选分支会跳过原本应当发生的求值。`reduce` 和 `scan` 还要保留初值表达式的求值；例如 `reduce(null,print(9),(a,x)=>@a+@x)` 当前会打印 9 再返回初值，改写时先求输入、初值和回调再分支。
- **保留跳行**。hxe 的 `-s` 会跳过 `null`，但保留结果为 `[]` 的记录。上面的显式分支也能保留输出行数。若输入中有缺失字段，`all` 从 `null` 变为 `true` 还会改变过滤结果。
- **保留类型错误**。自动包装后，原先传错标量的脚本可能成功并执行回调。需要严格列表的调用者可先用 `is_list` 分支处理异常输入。这个检查无法还原原有错误位置和错误顺序。如需原样保留这一契约，应继续要求显式转换。

## 实现与验证

显式转换沿用 `Value::List` 和共享存储。调用节点计 1 单位工作量，包装单个值再计 1 个数组位置。`null` 转为空数组时没有元素写入，已有数组直接复用。新建数组检查结果深度，已有数组保持原深度。

- [调用测试](../../tests/functions/dispatch.rs)核对普通调用、两种管道写法、未选分支的参数数量和同名宿主函数优先级。
- [转换测试](../../tests/functions/sequences.rs)覆盖嵌套数组、空字段、闭包捕获和达到深度上限的数组。[深度测试](../../tests/language/limits.rs)检查包装已达深度上限的闭包时在 `list` 处报 `Limit`。
- [共享存储测试](../../tests/hosts/sharing.rs)检查实参只求值一次且复用数组存储。[工作量测试](../../tests/hosts/work_budget.rs)核对普通程序和 `optimized()` 的扣费。

若以后重新评估自动转换，先找出显式调用造成重复工作的实际脚本，再按上表核对结果、诊断和副作用。实现时还要保留 `range`、`window` 和 `zip` 按需生成元素的路径，避免为了统一输入而提前构造整个数组。

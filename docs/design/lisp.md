# 五个 Lisp 实现怎样组织数据

[设计原则](README.md) · [复合数据类型的讨论](collections.md#发展方向) · [复跑方法](#怎样复跑)

**如果只给 HelixExpr 留一种容器，能走多远？** 试着把一行订单拆给两个名字，再把有重名列的表格按字段名读取。对照五个实现，看看各自在什么地方检查数据，又保留了哪些信息。

最有用的发现是，给位置命名、检查行宽、按键加速查找可以分别实现。给普通列表加上前两种操作已有先例。若要忽略字段顺序来判断两条记录相等，就要另定比较规则。
下面的源码链接固定到所测版本。每项结论只涉及列出的操作。文末的[设计建议](#对-helixexpr-的建议)仍待讨论。

## 用列表能搭出什么

PicoLisp 最接近这个设想。它的[虚拟机](https://github.com/picolisp/pil21/blob/1c085ec4b17c726c8eb655d2f55e9815d5a8925b/doc/ref.html#L215-L226)区分数、符号和点对（cons）三种基本类型，底层共用一种存储单元。[列表](https://github.com/picolisp/pil21/blob/1c085ec4b17c726c8eb655d2f55e9815d5a8925b/src/subr.l#L186-L195)把点对串起来。用这些单元可以组织出几种查找方式。

- **关联列表**。用 `mapcar` 和 `cons` 把 `(x x note)` 和 `(1 2 NIL)` 配对。[assoc](https://github.com/picolisp/pil21/blob/1c085ec4b17c726c8eb655d2f55e9815d5a8925b/src/subr.l#L1159-L1170) 返回第一个 `(x . 1)`，倒序后查到 `(x . 2)`。查 `note` 得到 `(note)`，查不存在的 `qty` 得到 `NIL`。
- **符号的属性**。对同一符号的 `x` 先后[写入](https://github.com/picolisp/pil21/blob/1c085ec4b17c726c8eb655d2f55e9815d5a8925b/src/sym.l#L1474-L1496) 1 和 2，读到 2。再写 `NIL` 会删除属性。这里无法用一个值为 `NIL` 的属性表示“这一列存在但为空”。
- **树索引**。[idx](https://github.com/picolisp/pil21/blob/1c085ec4b17c726c8eb655d2f55e9815d5a8925b/src/sym.l#L1276-L1357) 用点对连接左右子树。依次插入 2、1、3，脚本中的树为 `(2 (1) 3)`，按序取出得到 `(1 2 3)`。换成依次插入 `(x . 2)`、`(x . 1)`、`(x . 2)`，整对相同的只留一份。[lup](https://github.com/picolisp/pil21/blob/1c085ec4b17c726c8eb655d2f55e9815d5a8925b/src/sym.l#L1405-L1449) 在这棵树上单查 `x` 命中 `(x . 2)`，按区间从 `x` 查到 `x` 得到 `((x . 1) (x . 2))`。

三种操作都能回答“查一下 x”，却分别保留了输入顺序、当前属性值、按比较规则排列的不同项。PicoLisp 的属性和树还会原地修改。HelixExpr 的 [SharedList](../../src/shared.rs) 用共享的 `Vec<Value>` 保存不可变数组，按下标直接取元素。可以借鉴同一容器的多种用法，保留现有存储。

## 一列整数要不要限制元素类型

把同一个列表 `(100 2)` 交给 SBCL 的 [map](https://github.com/sbcl/sbcl/blob/fc9f5a9d14cb923eb31dbe7ef443b134137819d2/src/code/seq.lisp#L1643-L1701)，让回调原样返回每个值。指定结果为 `vector`，得到能放任意值的向量。指定结果为 `(vector (unsigned-byte 8))`，[构造结果](https://github.com/sbcl/sbcl/blob/fc9f5a9d14cb923eb31dbe7ef443b134137819d2/src/code/seq.lisp#L1620-L1638)时要求每项都能放进一个无符号字节。将第二项换成 255 仍然成功，换成 256 或 `NIL` 都报类型错误。

Clojure 则允许列表 `(1 2)` 和向量 `[1 2]` 按[元素顺序比较](https://github.com/clojure/clojure/blob/252cd3d4efa06f5d9e4086603dbbeef4078c0e13/src/jvm/clojure/lang/ASeq.java#L39-L55)，实测相等。对 HelixExpr 而言，`[100,2]` 当前恰好全是整数。若要限制后续计算的结果也只能是整数，需要说明由哪一步提出要求，以及怎样接收缺失值。

## 两个名字能不能保证恰好两项

分别传入 `[100,2]`、`[100]` 和 `[100,2,3]`，尝试拆出单价和数量。表中统一用方括号表示读出的两个值，第一行输入都得到 `[100,2]`。

| 实现和源码入口 | 只有单价 | 多一项 |
| --- | --- | --- |
| PicoLisp 在 [mapcar](https://github.com/picolisp/pil21/blob/1c085ec4b17c726c8eb655d2f55e9815d5a8925b/src/apply.l#L176-L205) 的回调中[绑定列表形参](https://github.com/picolisp/pil21/blob/1c085ec4b17c726c8eb655d2f55e9815d5a8925b/src/main.l#L946-L967) | `[100,NIL]` | `[100,2]` |
| SBCL 用 [destructuring-bind 检查固定长度](https://github.com/sbcl/sbcl/blob/fc9f5a9d14cb923eb31dbe7ef443b134137819d2/src/compiler/parse-lambda-list.lisp#L997-L1031) | 报参数数量错误 | 报参数数量错误 |
| Racket 用 [match 匹配二元向量](https://github.com/racket/racket/blob/657a006747c199241b2569b56e07f26585eb0437/racket/collects/racket/match/compiler.rkt#L119-L151) | 走备用分支 | 走备用分支 |
| Clojure 把[向量解构](https://github.com/clojure/clojure/blob/252cd3d4efa06f5d9e4086603dbbeef4078c0e13/src/clj/clojure/core.clj#L4431-L4469)展开为带默认值的 `nth` | `[100,nil]` | `[100,2]` |
| Janet 为元组[生成下标读取指令](https://github.com/janet-lang/janet/blob/b80a5a9d941028f20b87d22905c2bc8276f6b634/src/core/specials.c#L256-L266)，由[虚拟机取值](https://github.com/janet-lang/janet/blob/b80a5a9d941028f20b87d22905c2bc8276f6b634/src/core/vm.c#L1291-L1300) | `[100,nil]` | `[100,2]` |

再让 Clojure 把同样三行逐个当作键值对插入空映射。[into](https://github.com/clojure/clojure/blob/252cd3d4efa06f5d9e4086603dbbeef4078c0e13/src/clj/clojure/core.clj#L7052-L7063) 通过 [conj!](https://github.com/clojure/clojure/blob/252cd3d4efa06f5d9e4086603dbbeef4078c0e13/src/clj/clojure/core.clj#L3388-L3396) 调用临时映射的 [conj](https://github.com/clojure/clojure/blob/252cd3d4efa06f5d9e4086603dbbeef4078c0e13/src/jvm/clojure/lang/ATransientMap.java#L25-L39)，后者要求向量恰有两项。只有第一行成功，键为 100，值为 2。短行和长行都报错。

这两组实验把解构和行宽检查分开了。SBCL 能在普通列表上要求恰好两项。Janet 已有独立的元组类型，解构时仍会放过长行和短行。

## 字段名要不要随每行保存

SBCL 支持显式选择列表作为结构的表示。执行下面两行，第二行得到普通列表 `(100 2)`。

```lisp
(defstruct (order (:type list)) price qty)
(make-order :qty 2 :price 100)
```

[构造函数](https://github.com/sbcl/sbcl/blob/fc9f5a9d14cb923eb31dbe7ef443b134137819d2/src/code/defstruct.lisp#L1923-L1952)按照字段定义排列值。[生成的读取函数](https://github.com/sbcl/sbcl/blob/fc9f5a9d14cb923eb31dbe7ef443b134137819d2/src/code/defstruct.lisp#L577-L595)把字段名换成固定下标，交给 [elt](https://github.com/sbcl/sbcl/blob/fc9f5a9d14cb923eb31dbe7ef443b134137819d2/src/code/seq.lisp#L329-L345)。直接调用 `(order-qty '(100 9 8))` 也会返回 9。读得出第二项，不能证明这行经过了订单构造函数。

HelixExpr 现在就能给一批顺序固定的订单共用两个读取函数。

```helixexpr
(r => item(@r,0)) as @price;
(r => item(@r,1)) as @qty;
map([[100,2],[50,3]], r => @price(@r) * @qty(@r))
```

结果为 `[200,150]`。列顺序改变时要同时调整读取函数。hxe 按[表头绑定列](../host/rows.md#表格输入)已能处理这种对应关系。

Clojure 的 [defrecord](https://github.com/clojure/clojure/blob/252cd3d4efa06f5d9e4086603dbbeef4078c0e13/src/clj/clojure/core_deftype.clj#L192-L243) 则把记录类型也纳入比较。脚本里的 `Order` 能用映射操作读取，却和同字段、同值的普通映射不相等。加上 `note` 仍是记录，去掉声明过的 `qty` 就变成普通映射。若要保留记录身份，增删字段也要有明确规则。

## 重名键和空值能不能保留

用两个同名字段 `x → 1`、`x → 2` 检查从配对到查询的全过程。即使都说“查第一项”，也要看构造时把哪一项放在最前面。

| 具体操作 | 实际保留的 x 值 | 查 x 的结果 |
| --- | --- | --- |
| SBCL 用 `mapcar` 和 `cons` 逐项配对 | 1、2 | `assoc` 得到 `(x . 1)` |
| 同一版 SBCL 用 [pairlis](https://github.com/sbcl/sbcl/blob/fc9f5a9d14cb923eb31dbe7ef443b134137819d2/src/code/list.lisp#L1231-L1246) 逐项插到开头 | 2、1 | [assoc](https://github.com/sbcl/sbcl/blob/fc9f5a9d14cb923eb31dbe7ef443b134137819d2/src/code/list.lisp#L1413-L1426) 得到 `(x . 2)` |
| Racket 直接把关联列表交给 [dict-ref](https://github.com/racket/racket/blob/657a006747c199241b2569b56e07f26585eb0437/racket/collects/racket/private/dict.rkt#L66-L76) | 1、2 | 1，[删除首项](https://github.com/racket/racket/blob/657a006747c199241b2569b56e07f26585eb0437/racket/collects/racket/private/dict.rkt#L135-L145)后读到 2 |
| Clojure 用 `into` 建立映射，[更新已有键](https://github.com/clojure/clojure/blob/252cd3d4efa06f5d9e4086603dbbeef4078c0e13/src/jvm/clojure/lang/PersistentArrayMap.java#L507-L521) | 2 | 2 |
| Janet 调用 [struct](https://github.com/janet-lang/janet/blob/b80a5a9d941028f20b87d22905c2bc8276f6b634/src/core/corelib.c#L524-L539)，[替换同名值](https://github.com/janet-lang/janet/blob/b80a5a9d941028f20b87d22905c2bc8276f6b634/src/core/struct.c#L116-L128) | 2 | 2 |
| HelixExpr 用 [zip](../functions/collections.md#zip) 配对后按名读 | 1、2 | 1，按下标 1 仍能读到 `["x",2]` |

再加一个空备注。Clojure 的 [find](https://github.com/clojure/clojure/blob/252cd3d4efa06f5d9e4086603dbbeef4078c0e13/src/jvm/clojure/lang/RT.java#L879-L890) 能取回 `[:note nil]`。Janet 的 [struct 跳过值为 nil 的项](https://github.com/janet-lang/janet/blob/b80a5a9d941028f20b87d22905c2bc8276f6b634/src/core/struct.c#L62-L71)。SBCL 的 [gethash](https://github.com/sbcl/sbcl/blob/fc9f5a9d14cb923eb31dbe7ef443b134137819d2/src/code/target-hash-table.lisp#L2011-L2017) 另外返回键是否存在。HelixExpr 用 [assoc](../spec/values.md#重名键和缺键) 取整对，能区分 `["note",null]` 和缺键返回的 `null`。

点对和两项列表也有区别。PicoLisp 的 [get](https://github.com/picolisp/pil21/blob/1c085ec4b17c726c8eb655d2f55e9815d5a8925b/src/sym.l#L1584-L1601) 和 Racket 的 `dict-ref` 按符号 `x` 查找时取点对的尾部。`(x . 1)` 的尾部是 1，`(x 1)` 的尾部是列表 `(1)`。HelixExpr 约定取两项数组的第二项，`[["x",1]]:x` 得到 1。

## 同一个接口保留哪些差异

### 按键读和检查整行

Racket 的 [dict-ref](https://github.com/racket/racket/blob/657a006747c199241b2569b56e07f26585eb0437/racket/collects/racket/private/dict.rkt#L353-L448) 可读哈希表、向量和关联列表。对 `((x . 1) 99)`，直接用 [assoc](https://github.com/racket/racket/blob/657a006747c199241b2569b56e07f26585eb0437/racket/collects/racket/private/list.rkt#L157-L184) 查 `x` 成功，公开的 [dict-ref 要求输入符合字典约定](https://github.com/racket/racket/blob/657a006747c199241b2569b56e07f26585eb0437/racket/collects/racket/dict.rkt#L105-L108)，因此拒绝了末尾的 99。它用[弱引用表](https://github.com/racket/racket/blob/657a006747c199241b2569b56e07f26585eb0437/racket/collects/racket/private/dict.rkt#L10-L22)记住哪些列表已经通过检查，查键仍要逐项找。HelixExpr 的 [lookup](../../src/value.rs) 即使已经命中也会检查剩余项，`lookup([["x",1],99],"x")` 报 `Type`。

数字还可能同时指位置和键。把 `((2 . 99) (1 . 88))` 交给 PicoLisp，`get` 用数字 1 作下标，拿到第一项 `(2 . 99)`。用 `assoc` 查数字键 1 才拿到 `(1 . 88)`。HelixExpr 已用 `item` 和 `lookup` 分开表达按位置和按键读取。

### 回调收到什么

给只含 `x → 2` 的映射做一次 `map`。Clojure [遍历序列](https://github.com/clojure/clojure/blob/252cd3d4efa06f5d9e4086603dbbeef4078c0e13/src/clj/clojure/core.clj#L2766-L2776)，回调收到可按[二元向量](https://github.com/clojure/clojure/blob/252cd3d4efa06f5d9e4086603dbbeef4078c0e13/src/jvm/clojure/lang/AMapEntry.java#L17-L44)读取的键值项。Janet 的 [map](https://github.com/janet-lang/janet/blob/b80a5a9d941028f20b87d22905c2bc8276f6b634/src/boot/boot.janet#L1186-L1228) 通过 [each](https://github.com/janet-lang/janet/blob/b80a5a9d941028f20b87d22905c2bc8276f6b634/src/boot/boot.janet#L532-L546) 把值 2 交给回调，调用 [pairs](https://github.com/janet-lang/janet/blob/b80a5a9d941028f20b87d22905c2bc8276f6b634/src/boot/boot.janet#L1970-L1987) 才取出键值对。HelixExpr 的 `map([["x",2]],p=>@p)` 得到 `[["x",2]]`，回调每次看到完整的一行。

### 键怎样比较

两张表只交换不同键的先后，Racket 的关联列表不再相等，哈希表仍然相等。Clojure 的[普通映射](https://github.com/clojure/clojure/blob/252cd3d4efa06f5d9e4086603dbbeef4078c0e13/src/jvm/clojure/lang/APersistentMap.java#L76-L96)按键值比较。从空 `array-map` 逐次调用 [assoc](https://github.com/clojure/clojure/blob/252cd3d4efa06f5d9e4086603dbbeef4078c0e13/src/jvm/clojure/lang/PersistentArrayMap.java#L247-L267)，第八个不同键仍用数组，第九个转为哈希表。删掉第九个键，得到的映射与原来八项的映射相等。这个切换点只针对所测版本和构造方式。

Janet 的数组和元组能[共用下标操作](https://github.com/janet-lang/janet/blob/b80a5a9d941028f20b87d22905c2bc8276f6b634/src/core/util.c#L870-L880)，[相等规则](https://github.com/janet-lang/janet/blob/b80a5a9d941028f20b87d22905c2bc8276f6b634/src/core/value.c#L249-L300)却会影响查键。用元组 `[1 2]` 作键，新建一个内容相同的元组能查到原值。换成可变数组 `@[1 2]`，另建同内容数组就查不到。

Clojure 的 [group-by](https://github.com/clojure/clojure/blob/252cd3d4efa06f5d9e4086603dbbeef4078c0e13/src/clj/clojure/core.clj#L7317-L7329) 可以直接把两个相同的向量键 `[1 2]` 归为一组。但 [frequencies](https://github.com/clojure/clojure/blob/252cd3d4efa06f5d9e4086603dbbeef4078c0e13/src/clj/clojure/core.clj#L7374-L7383) 对整数 `1`、浮点数 `1.0` 和文本 `"1"` 数出三组。HelixExpr 的 [frequency](../functions/collections.md#frequency) 将两个数合并，得到 `[[1,2],["1",1]]`。[按航线分组](collections.md#按数组键分组)用的 [collect_by](../functions/higher-order.md#collect_by) 也按这套[集合比较规则](../spec/operators.md#集合比较)逐项比较数组键。

## 对 HelixExpr 的建议

1. **保留一种公开容器。** 给位置命名和限制行宽可以一起做。[定长数组解构草案](collections.md#定长数组解构)让形参 `[price,qty]` 和普通绑定 `as [@price,@qty]` 都要求数组恰好有两项。需要容忍缺项时已有 `nth`。
2. **保留表格原貌。** 固定表头可共用列绑定，字段顺序各异的行可携带名字。只要需要重名、按列遍历和区分缺键与空值，就保留有序的键值对。要把它变成键唯一的字典，先明确如何处理第二个同名键。
3. **单独评估查找成本。** [计数](../../src/builtin/sequences.rs)和[分组](../../src/higher_order.rs)已在内部用 `BTreeMap` 保存次数和组员，输出时恢复首次出现顺序。重复查询同一行时，可以分别测量记住结构检查结果、建立键索引两种做法。先核对[已有实测](../maintenance/README.md#哪些优化还需要实际负载)，两种优化都要保持原来的错误和工作量计量。

## 怎样复跑

脚本逐项打印并核对结果。以下版本用于本次对照，常规构建和测试不需要安装它们。复跑某一行时，从仓库根目录进入 `tools/probes/collections/`，只需准备对应运行时。

| 实现和脚本 | 版本 | 命令 |
| --- | --- | --- |
| [PicoLisp](../../tools/probes/collections/picolisp.l) | 25.12.21 | `picolisp picolisp.l -bye` |
| [SBCL](../../tools/probes/collections/sbcl.lisp) | 2.6.0.debian | `sbcl --script sbcl.lisp` |
| [Racket CS](../../tools/probes/collections/racket.rkt) | 8.18 | `racket racket.rkt` |
| [Clojure](../../tools/probes/collections/clojure.clj) | 1.12.8 | `java -cp "$CLOJURE_CP" clojure.main clojure.clj` |
| [Janet](../../tools/probes/collections/janet.janet) | 1.43.1 | `janet janet.janet` |

PicoLisp 直接运行解释器，不加载启动库。Clojure 使用 Java 17，`CLOJURE_CP` 指向包含 Clojure、`spec.alpha` 0.5.238 和 `core.specs.alpha` 0.4.74 三个 JAR 的类路径。

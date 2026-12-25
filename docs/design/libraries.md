# 为什么用函数值组织程序库

[设计原则](README.md) · [语言规范](../spec/libraries.md) · [Rust 宿主接口](../host/libraries.md) · [hxe 用法](../cli/options.md#试用静态导入)

一个文件要给调用方提供两套换算公式，需要增加模块参数、导出表和模块实例吗？HelixExpr 用已有的闭包保存配置，用返回值公开操作。静态导入只增加一项能力，让宿主在执行代码前找齐依赖。

## 从一个函数到两套配置

只做换算时，`r => (x => @x * @r)` 就够了。外层函数接收倍率，返回的函数接收读数。要让几个操作共用倍率，可以把它们放进同一个[关联列表](../spec/values.md#关联列表)。

```helixexpr
(r => {
    (x => @x * @r) as @scale;
    [["scale", @scale], ["next", x => @scale(@x) + 1]]
}) as @make;

@make(3) as @a;
@make(6) as @b;
99 as @r;
[@a:scale(4), @b:scale(4), @a:next(4), @r]
```

结果是 `[12,24,13,99]`。按 A、B、A 的顺序调用，可以同时检查第二次构造有没有改变第一套配置，以及辅助函数有没有读到调用处的 99。

这里有三种改名成本。块内的 `@scale` 可以连同引用一起改名。返回值中的键 `"scale"` 是双方的约定，改名就得改调用处的 `@a:scale(4)`。入口的 `@a` 由调用方自行命名，同名操作可以并存。

沿用[关联列表](../spec/values.md#关联列表)也有代价。重复键取第一项，缺键得到 `null`，直到调用时才报 `Type`。语言不把所有键值对数组都当作导出表检查。只需要换算一列时，直接传 `@a:scale` 给 `map`，遍历代码无需知道倍率和库路径。

## 为什么单独绑定每份源码

| 组织方式 | 可以读取哪些名字 | 适合的用途 |
| --- | --- | --- |
| 同一程序中的块 | 定义处可见的外层名字和块内绑定 | 隐藏中间计算 |
| 同一程序分段执行 | 前段仍在作用域中的绑定 | 在表达式之间插入宿主操作 |
| 独立解析、绑定和求值 | 本程序的绑定及宿主明确提供的输入 | 隔离库与调用方，显式传入依赖 |

拼接源码会把前一个文件的绑定带入后一个文件，还要把错误偏移映射回原文件。独立求值能保留各自的源码和词法边界。想让表格的每行使用同一套换算规则，可以初始化一次，把每行的读数传给函数。把读数捕获在初始化结果里则会一直使用当时的值。

这里的“匿名”只说明函数可以作为值构造和传递。函数仍可能调用宿主注册的操作。闭包保存定义程序和捕获值，执行时使用调用处提供的宿主回调。隔离局部变量不能隔离输出或环境访问。若宿主要求库无副作用，必须同时约束初始化和随后调用时提供的能力。

## 其他语言怎样组织库

只保留[换算示例](#从一个函数到两套配置)中的 `scale` 操作。把倍率传给库返回的构造函数，再用两套配置分别换算读数 4。下列三种语言的代码按各自的规范和实现编写，预期都得到 12 和 24。文末列出[参考源码](#源码复核)。

### Nix 把文件结果当作函数调用

将下式保存为 `units.nix`。

```nix
r: { scale = x: x * r; }
```

入口表达式如下。

```nix
let
  make = import ./units.nix;
  a = make 3;
  b = make 6;
in [ (a.scale 4) (b.scale 4) ]
```

[Nix 的 import 实现](https://github.com/NixOS/nix/blob/ee87bd6f9a465efa8df04d47cbda5c1109c00d36/src/libexpr/primops.cc#L358-L391)把它登记为普通内置函数。普通导入的文件不能引用调用处的局部名字。即使入口已经定义了 `r`，库也得自己声明这个参数。把 `import ./units.nix` 绑定到 `make` 后，`make 3` 和 `make 6` 分别建立两套绑定。

这解释了为什么导入接口无需再增加一套“模块参数”。文件的返回值已经可以接收参数。若只想共享常量，文件也可以直接返回一份属性集。

### Dhall 在导入边界检查自由变量

将下式保存为 `units.dhall`。

```dhall
λ(r : Natural) → { scale = λ(x : Natural) → x * r }
```

入口表达式如下。

```dhall
let make = ./units.dhall
let a = make 3
let b = make 6
in  [ a.scale 4, b.scale 4 ]
```

这里的相对路径本身就是导入表达式。[Dhall 导入规则](https://github.com/dhall-lang/dhall-lang/blob/56b0997a4800bfc815ea221529a6bb2bfd6723dc/standard/imports.md#L654-L670)要求解析完依赖的表达式能在空上下文中通过类型检查。删掉外层的 `λ(r : Natural) →`，即使入口绑定了同名的 `r`，库里的乘法也找不到它。

标准库展示了另一种组合方式。[List/map.dhall](https://github.com/dhall-lang/dhall-lang/blob/56b0997a4800bfc815ea221529a6bb2bfd6723dc/Prelude/List/map.dhall)逐层接收类型、函数和列表，[List/package.dhall](https://github.com/dhall-lang/dhall-lang/blob/56b0997a4800bfc815ea221529a6bb2bfd6723dc/Prelude/List/package.dhall#L77-L80)把它放进 `map` 字段。使用者可以只依赖一个函数，也可以取一组操作。对 HelixExpr 有用的是这种组织方式，类型参数和静态记录检查不在现有语言能力之内。

### Jsonnet 把函数放进对象字段

将下式保存为 `units.libsonnet`。

```jsonnet
function(r) { scale: function(x) x * r }
```

入口表达式如下。

```jsonnet
local make = import 'units.libsonnet';
local a = make(3), b = make(6);
[a.scale(4), b.scale(4)]
```

[Jsonnet 规范](https://github.com/google/jsonnet/blob/2ef32abf3d5b83c24863949e8413b810d54c7f2a/doc/ref/spec.html#L924-L936)把导入的文件单独解析和静态检查。路径在语法上是字符串字面量，加载却可以推迟到运行时。这里最终输出的是数字数组，函数只在计算期间流转。若要把含有函数的对象交给另一个程序，先输出 JSON 就丢掉了需要传递的能力。

### HelixExpr 如何表达相同的计算

把构造函数直接写在入口中，用 hxe 即可核对两套倍率。

```console
$ hxe -E '(r => [["scale", x => @x * @r]]) as @make; @make(3) as @a; @make(6) as @b; [@a:scale(4), @b:scale(4)]'
12	24
```

要把构造函数移出去，宿主可以先对 `r => [["scale", x => @x * @r]]` 求值，再把所得的 `Value` 绑定为入口的 `make`。这条路径已有[可运行的 Rust 示例](../host/libraries.md#返回一组相关操作)。库内名称由词法作用域约束。字段仍按关联列表查找，调用不存在的字段会在尝试调用空值时失败。

### 未使用的依赖缺失时会怎样

假设当前目录没有 `missing` 文件。以下三个程序都把一个依赖绑定到 `unused`，最后只取整数 1。表中预期按各语言规则推导，假设没有可用的缓存或替代来源。

| 语言 | 入口 | 预期和原因 |
| --- | --- | --- |
| Nix | `let unused = import ./missing; in 1` | 得 1。[惰性求值](https://github.com/NixOS/nix/blob/ee87bd6f9a465efa8df04d47cbda5c1109c00d36/doc/manual/source/language/evaluation.md)使这次函数调用没有发生 |
| Dhall | `let unused = ./missing in 1` | 导入失败。解析依赖要处理绑定右侧的导入，随后才有可供求值的完整表达式 |
| Jsonnet | `local unused = import 'missing'; 1` | 得 1。检查入口时能看到文件名，运行时没有请求该文件 |

可见，**路径是否固定**和**是否检查未使用的依赖**是两个独立决定。Jsonnet 恰好展示了固定路径和按需加载可以同时成立。循环也要单独决定。Dhall 在解析依赖时拒绝闭环，Jsonnet 允许递归导入，但强制求出相互依赖的值仍可能失败。

HelixExpr 的普通调用还有另一种行为。若宿主登记了名为 `import` 的普通函数，`import("missing") as @unused; 1` 会执行调用，`if(false, import("missing"), 1)` 则只静态检查调用签名，不执行回调。要在运行前检查所有依赖，宿主必须能在求值之前取得导入声明。仅靠回调无法区分“没有依赖”和“依赖所在分支未执行”。

### 缓存什么

假设入口经 A 和 B 两条路径取得同一份 C。可以分别统计源码读取次数、C 的初始化次数和返回函数的调用次数。减少前两项不应把最后两次不同倍率的调用合并。

| 参考实现 | 可以从源码确认的做法 | 对照时要注意 |
| --- | --- | --- |
| [Nix 的 evalFile](https://github.com/NixOS/nix/blob/ee87bd6f9a465efa8df04d47cbda5c1109c00d36/src/libexpr/eval.cc#L1221-L1255) | 先查路径解析缓存，再按解析后的路径复用文件求值对象 | 文件求值可以复用，返回函数仍接受不同实参 |
| [Dhall 的 Haskell 实现](https://github.com/dhall-lang/dhall-haskell/blob/c6d9b24fbef29b0710edd7972d336db31ebf4ea4/dhall/src/Dhall/Import.hs#L563-L568) | 查询已解析导入时，结合导入栈中的当前位置构造查找键 | 这是一次解析中的查找。规范另有[带完整性校验的持久缓存规则](https://github.com/dhall-lang/dhall-lang/blob/56b0997a4800bfc815ea221529a6bb2bfd6723dc/standard/imports.md#L851-L867) |
| [Jsonnet 的 C++ 实现](https://github.com/google/jsonnet/blob/2ef32abf3d5b83c24863949e8413b810d54c7f2a/core/vm.cpp#L820-L855) | 调用加载回调前，用导入者目录和路径字符串查缓存 | 不能据此断言 `./c` 和 `lib/../c` 必然只触发一次读取 |

### HelixExpr 的取舍

沿用现有的函数值和字段调用，像 Nix 示例那样把配置交给返回的函数。借鉴 Dhall 对自由变量和循环依赖的限制，在初始化前检查所有声明。借鉴 Jsonnet 在一次执行中保持文件内容稳定的做法，暂不引入惰性递归导入。读取一次库文件、初始化一次库和多次调用函数应分别验证。

## 为什么把声明限制在开头

| 做法 | 能否在求值前找齐依赖 | 如何解释未选分支里的缺文件 |
| --- | --- | --- |
| 现有宿主普通函数 | 仅靠回调不能，实参还可以是运行期值 | 不执行回调，缺文件不会被发现 |
| 在任意表达式位置识别固定路径的导入 | 可以，解析时须遍历函数体、分支和所有语句 | 若静态检查全部依赖，永远不执行的函数也可能使入口加载失败 |
| 开头连续声明，正文只引用名字 | 可以，宿主解析正文前就能拿到完整的直接依赖清单 | 分支内写导入本身就不符合声明规则 |

在任意表达式中导入能写 `import("./units")(3)`，代价是必须分别解释文件何时检查、初始化何时执行，以及同一表达式在循环或回调里执行多次意味着什么。开头声明多写一个名字，换来初始化顺序在文件开头可见。普通函数调用、字段选择、管道和高阶函数仍能组合导入值。

宿主也可以先读声明，再按自己的文法处理正文。例如 HXS 入口可在导入图元函数后使用 `draw`。若允许把导入藏在表达式里，宿主必须遍历每种语句才能找齐依赖。单独读取文件开头还能保留完整源码的字节位置。

## 为什么需要显式启用

普通宿主可能已经注册了名为 `import` 的单参函数。假设它原样返回实参，直接改成静态声明会改变以下脚本的结果、失败阶段和副作用。

| 输入 | 默认 hxe | 普通宿主 | 静态入口 |
| --- | --- | --- | --- |
| `import("a") as @a; @a` | `UnknownName`，字节 0..6 | 文本 `a` | 返回文件 a 的结果 |
| `if(false, import("missing"), 1)` | `UnknownName`，字节 10..16 | 整数 1，无回调 | 在分支内的 `import` 处拒绝 |
| `"a" \| import()` | `UnknownName` | 文本 `a` | 拒绝管道传路径 |
| `(import => @import)(3)` | 整数 3 | 整数 3 | 整数 3 |
| `1 as @import; @import` | 整数 1 | 整数 1 | 整数 1 |

因此只在[显式启用的入口](../spec/syntax.md#静态导入声明)识别声明，保留参数名、字段名和 `@import`。依赖运行期条件的旧回调不能机械地改为多条静态声明。即使最后只调用一个函数，其他库仍会初始化。两种行为可对照[普通回调实验](../host/libraries.md#实验一普通回调能看到哪些导入)和[共享依赖实验](../host/libraries.md#实验二两个库共用第三个库)。

## 源码复核

以上链接固定到本次阅读的提交。本地参考目录分别为 `ref/nix`、`ref/dhall-lang`、`ref/dhall-haskell` 和 `ref/jsonnet`。可从 Dhall 的 `tests/import/failure/unit/VarAcrossImportBoundary.dhall`、`Cycle.dhall` 和 Jsonnet 的 `test_suite/error.parse.import_not_literal.jsonnet` 开始核对失败路径。常规构建和测试无需这些检出。

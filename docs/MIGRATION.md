# tva 表达式迁移

基线为 tva `5cd509f` 的 `src/libs/expr/functions/mod.rs`。P4.5 从 81 个注册名开始核对。
“已有”只表示能调用同名函数，仍须核对参数、类型、空值与错误。“宿主”表示调用方提供环境、时钟或输出。
旧版示例保存在 [tva 资料](../reference/tva/)，公共语法见[语言手册](LANGUAGE.md)。

| tva 函数 | 进度 |
| --- | --- |
| `abs` | 已有 |
| `base64` | 待迁移 |
| `ceil` | 待迁移 |
| `char_len` | 数组与文本 |
| `concat` | 数组第一批 |
| `contains` | 数组与文本 |
| `cos` | 待迁移 |
| `cwd` | 宿主 |
| `default` | 待迁移 |
| `drop` | 数组第一批 |
| `ends_with` | 数组与文本 |
| `env` | 宿主 |
| `eprint` | 宿主 |
| `exp` | 待迁移 |
| `filter` | 已有 |
| `filter_index` | 数组第一批 |
| `first` | 已有 |
| `flat_map` | 数组第一批 |
| `flatten` | 数组第一批 |
| `float` | 待迁移 |
| `floor` | 待迁移 |
| `fmt` | 已有 |
| `grouped` | 数组第一批 |
| `if` | 已有 |
| `int` | 待迁移 |
| `is_bool` | 类型判断 |
| `is_empty` | 数组第一批 |
| `is_float` | 类型判断 |
| `is_int` | 类型判断 |
| `is_list` | 类型判断 |
| `is_null` | 类型判断 |
| `is_numeric` | 类型判断 |
| `is_string` | 类型判断 |
| `join` | 已有 |
| `last` | 已有 |
| `len` | 已有 |
| `ln` | 待迁移 |
| `log10` | 待迁移 |
| `lower` | 已有 |
| `map` | 已有 |
| `max` | 已有 |
| `md5` | 待迁移 |
| `min` | 已有 |
| `now` | 宿主 |
| `nth` | 数组第一批 |
| `partition` | 数组第一批 |
| `platform` | 宿主 |
| `pow` | 待迁移 |
| `print` | 宿主 |
| `range` | 已有 |
| `reduce` | 已有 |
| `regex_extract` | 待迁移 |
| `regex_match` | 待迁移 |
| `regex_replace` | 待迁移 |
| `replace` | 数组与文本 |
| `replace_nth` | 数组第一批 |
| `reverse` | 已有 |
| `round` | 待迁移 |
| `sha256` | 待迁移 |
| `sin` | 待迁移 |
| `slice` | 已有 |
| `sort` | 已有 |
| `sort_by` | 已有 |
| `split` | 已有 |
| `sqrt` | 已有 |
| `starts_with` | 数组与文本 |
| `strftime` | 待迁移 |
| `strptime` | 待迁移 |
| `substr` | 数组与文本 |
| `take` | 数组第一批 |
| `take_while` | 数组第一批 |
| `tan` | 待迁移 |
| `trim` | 已有 |
| `truncate` | 数组与文本 |
| `type` | 类型判断 |
| `unbase64` | 待迁移 |
| `unique` | 数组与文本 |
| `upper` | 已有 |
| `version` | 宿主 |
| `wordcount` | 数组与文本 |
| `zip` | 数组第一批 |

## 数组第一批

[速查表](QUICK.md#functions)前 13 例分别用 tva CLI 和网页求值器核对过。tva 的
Lambda 参数引用去掉 `@`，比较数组时按元素核对，忽略 CLI 的制表符和调试格式。
[原生测试](../tests/tva.rs)还核对短路、外层变量捕获、空数组和错误位置。

公共库沿用严格类型。tva 部分函数会把浮点下标或数量取整、把空值当空数组或传回空值、
把其他值转成文本，或接受非布尔谓词。公共库对这些输入报 `Type`。
`take` 和 `drop` 用 Unicode 标量计数，tva 旧实现按字节切分。
`replace_nth` 越界报 `Bounds`，tva 旧实现报类型错误。

## 数组与文本

tva 的 `unique` 和数组版 `contains` 按显示文本比较。公共库区分数字与文本，
保留文本编号；整数和浮点数按数值比较。数组与记录逐层比较。
`substr` 和 `truncate` 与 `take` 一样按 Unicode 标量计数。负的起点和长度报
`Bounds`。`truncate` 接受两个或三个参数，后缀长于上限时仍完整保留。
文本函数要求文本输入。与 tva 的隐式转换有关的旧脚本需单独核对。

## 类型判断

`type` 和七个类型判断函数沿用 tva 对共同值类型的命名和判据。
公共库另有记录，`type({x:1})` 得 `"record"`。日期值与可作为普通值传递的函数尚未迁移。

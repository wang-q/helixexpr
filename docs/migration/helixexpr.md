# 升级早期 HelixExpr 脚本

[迁移指南](README.md) · [绑定和函数名](#绑定和函数名) · [记录和关联列表](#从早期记录改用关联列表) · [回调实参](#高阶函数的回调实参) · [负号和 q 文本](#两处语法边界的决定)

这里按旧脚本里的写法查改法。来自 TVA `5cd509f` 的表达式另见[改写 TVA 表达式](expressions.md)。下列提交标明曾复现该行为的版本。

## 绑定和函数名

把 `3 as @a as @b` 改成 `3 as @a; @a as @b`。用 `as @f` 给函数取名后，调用从 `f(3)` 改为 `@f(3)`。
裸调用只查内置和宿主函数。若有同名函数，旧脚本可能仍能执行，却调用了另一个函数。

```console
$ hxe -E '3 as @a; @a as @b; [@a,@b]'
3	3
$ hxe -E '(x=>@x*2) as @f; @f(3)'
6
```

## 从早期记录改用关联列表

TVA `5cd509f` 不接受 `{}` 或 `{x:1}`，也没有 `record` 类型。
HelixExpr `f7c7ea4` 及此前的记录写法按下表迁移。设计理由见[用数组表示关联列表](../design/README.md#用数组表示关联列表)。

| 早期 HelixExpr | 现在的写法或结果 |
| --- | --- |
| `{id:"001",x:2} as @r` | `[["id","001"],["x",2]] as @r`。旧字面量在左花括号处报 `Syntax`，字符串和格式模板中的花括号不变 |
| `type({})` 为 `"record"`，空记录为真 | `type([])` 为 `"list"`，空数组为假。检查 `if`、`default` 和筛选条件 |
| `{x:1,x:2}` 报 `Duplicate` | `[["x",1],["x",2]]` 两项都保留，按键取第一项 |
| `@r:x`、`@r:"unit price"` | 固定键写法不变。动态键写 `lookup(@r,@key)` |
| 缺键报 `UnknownName` | 缺键返回 `null`。用 `is_null(assoc(@r,"x"))` 判断键是否缺失。未绑定的 `@r` 仍报 `UnknownName` |
| 比较和去重忽略字段顺序，记录不能作排序键 | 按数组顺序逐项比较，换序后可以不相等。按指定字段排序仍写 `sort_by(@rows,r=>@r:x)` |
| `str` 按字段名排序，hxe 把记录写入一列 | 保留键值对的顺序，hxe 会展开最外层数组。要把一行写入一列，用 `str(@r)` |
| Rust 的 `Value::Record`、`ast::Expr::Record` | 改用嵌套的 `Value::List` 和数组语法树。`Expr::Field` 保留，见[宿主接入](../host/rows.md#传入关联列表) |

如果下游同时读取字段值和整行内容，分别核对重名键和缺键，再检查整行仍只占一列。

```console
$ hxe -E '[["x",1],["x",2]] as @r; [@r:x,assoc(@r,"missing"),str(@r)]'
1	null	[["x",1],["x",2]]
```

## 高阶函数的回调实参

检查 `map`、`reduce` 等调用中，产生回调的表达式是否可能报错、打印或建立绑定。下面两个版本曾提前跳过后面的实参。

| 旧版本 | 受影响的写法 | 现在的结果 |
| --- | --- | --- |
| [`daec3ca`](../maintenance/conformance.md#回调实参求值与绑定) | `map(null,print(8) as @x); @x` 以前没有输出，返回 `null` | 打印并返回 8。动态回调和直接写出的 Lambda 都能留下绑定。嵌套遍历不会再读到上一次迭代的闭包 |
| [`fd12bdc`](../maintenance/conformance.md#首参类型与实参求值顺序) | `reduce(1,print(2),print(3))` 以前立即在 `reduce` 报错 | 先打印 2、3，随后 `reduce` 报 `Type`。失败行不提交状态，输出仍保留 |

这两项恢复了 TVA 的实参求值顺序。用下面的输入复查错误位置。第一条以前返回 `null`，第二条以前在 `map` 报错。现在都指向 `int`。

```console
$ hxe -E 'map(null,int("bad"))'
hxe: Type at bytes 9..12
$ hxe -E 'map(1,int("bad"))'
hxe: Type at bytes 6..9
```

若业务上只处理数组，其他输入一律返回空值，可写 `if(is_list(@xs),map(@xs,first(@fs)),null)`。

只想跳过 `null` 输入时写 `if(is_null(@xs),null,map(@xs,first(@fs)))`。
归约时可先把初值绑定为 `@init`，再写 `if(is_null(@xs),@init,reduce(@xs,@init,first(@fs)))`。
要在条件外继续引用回调，应在条件之前绑定它。只想延后逐项转换时，把转换写进 Lambda 体即可。
仍要核对回调的参数个数。静态已知的回调和空数组的动态检查分别见 [S14、S26](../maintenance/tva/differences.md#调用管道和匿名函数)，
现行规则见[高阶函数](../functions/higher-order.md#实参和回调何时执行)。

## 两处语法边界的决定

### 最小整数和乘方

早期版本会提前合并最小整数的负号，下面两种写法都得 1。现在[乘方和方法调用先于前缀负号](../spec/operators.md#乘方和前缀)，
正的 `9223372036854775808` 会超出整数范围。对负整数本身乘方时要加括号。

```console
$ hxe -E '-9223372036854775808**0'
hxe: Overflow at bytes 1..20
$ hxe -E '(-9223372036854775808)**0'
1
```

单独写 `-9223372036854775808`、用它参与加减或取余仍然有效。

### q 文本和同名函数

早期 `q(1+(2))` 可回退到普通函数调用。现在紧邻的 `q(` 直接引出[文本](../spec/syntax.md#文本)，未转义的内层左括号会报错。
要保留括号，在左右括号前都加反斜杠。

```console
$ hxe -E 'q(1+(2))'
hxe: Syntax at bytes 4..5
$ hxe -E 'q(1+\(2\))'
1+(2)
```

要调用宿主注册的一元函数 `q`，在函数名后留空格，写成 `q (1+(2))`。完整的 `q(key)` 也属于文本，不能占用字段标识符、形参或方法名的位置。
要读取名为 `q(key)` 的键可写 `@r:"q(key)"`。历史输入和版本见[语法边界核验](../maintenance/conformance.md#已确认的语法边界)。

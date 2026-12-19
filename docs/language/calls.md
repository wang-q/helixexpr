# 用管道串联函数

[语言入门](README.md) · [函数索引](../functions/README.md) · [传参位置](#管道调用) · [分组](#管道和分组) · [脚本](#多步计算和注释)

拿到一段文本，先去掉两端的空白，再取开头五个字符。第二步直接使用第一步的结果，可以用管道把它们连起来。
如果还想同时输出清理后的全文，就用 `as` 给第一步的结果取名。

## 函数调用

先对照三种写法。第一条从内向外读，后两条从左往右读。`substr` 收到的三个参数依次是清理后的文本、起点 0 和长度 5。

```console
$ hxe -E 'substr(trim("  hello world  "),0,5)'
hello
$ hxe -E '"  hello world  ".trim().substr(0,5)'
hello
$ hxe -E '"  hello world  " | trim() | substr(0,5)'
hello
```

方法调用把点号左边的值放在第一个参数位置。管道 `|` 默认也这样传值。
把下面三种调用中的 `sum` 都换成 `count`，每一项都会从 6 变成 3。[试算](https://wang-q.github.io/helixexpr/#calls)

```helixexpr
[1,2,3] as @a;
[sum(@a), @a | sum(), @a.sum()]
```

## 管道调用

要把 `["A","B"]` 拼成 `"A-B"`，[`join`](../functions/collections.md#用分隔符拼接) 的第一个参数是数组，第二个是分隔符。
上一步得到数组时，直接接 `join("-")`。如果上一步得到分隔符，用占位符 `_` 把它放在第二个位置。

```console
$ hxe -E '["A","B"] as @xs; [@xs | join("-"),"-" | join(@xs,_)]'
A-B	A-B
```

两种写法都相当于 `join(@xs,"-")`。遇到 `Arity`，先按[函数签名](../functions/README.md#内置函数)还原成普通调用。
例如 `@xs | join(@xs,"-")` 没有占位符，管道会自动补上首参，变成 `join(@xs,@xs,"-")`，多传了一项。

可以多次使用同一个输入。下面两个 `_` 都读到 3，`print` 只打印一次，`max` 在 4 和 6 中选出 6。

```console
$ hxe -E 'print(3) | max(_+1,_*2)'
3
6
```

求每项占总数的比例时，可以写 `[2,3,5] | map(_,x=>@x/sum(_))`。第一个 `_` 给 `map` 提供数组，第二个把整个数组交给 `sum`。
这会为每一项重新求和。把总数提到外面只算一次，回调就只剩下除法。

```console
$ hxe -E '[2,3,5] as @xs; sum(@xs) as @total; map(@xs,x=>@x/@total)'
0.2	0.3	0.5
```

这里已知总数是 10。总和可能为零时，先[检查分母](operators.md#逻辑运算)。多层管道中的 `_` 指什么，见[占位符规则](../spec/evaluation.md#管道)。

### 管道和分组

第一条命令把清理好的文本继续传给 `upper`。第二条用 `_` 把 2 放在指数的位置，计算 3 的平方。
第三条要给整个管道的结果加一，先用括号把管道括起来。写成 `-2 | abs() + 1` 会在 `+` 处报 `Syntax`。

```console
$ hxe -E '"  abc " | trim() | upper()'
ABC
$ hxe -E '2 | pow(3,_)'
9
$ hxe -E '(-2 | abs()) + 1'
3
```

`as` 也可以接在管道后面。要给两个阶段的结果分别取名，用分号隔开，例如 `@1 | trim() as @clean; @clean | lower() as @key`。
同一层写两个 `as` 不能通过[语法检查](../spec/syntax.md#管道和绑定)。

## 表达式组合

读一条长管道时，可以从末尾逐行删去调用，看每一步的结果。下面先留下 `[3,4]`，再得到 `[6,8]`，最后才拼成文本 `"6, 8"`。[试算](https://wang-q.github.io/helixexpr/#pipeline)

```helixexpr
[1,2,3,4]
  | filter(x => @x > 2)
  | map(x => @x * 2)
  | join(", ")
```

第一条命令清理邮件地址，再检查结尾。第二条把一段文本拆开，逐项转为整数并翻倍，最后拼接。引号内的 `"|"` 是输入中的分隔符。

```console
$ hxe -n email -r Test@Example.COM -E '@email | trim() | lower() | regex_match(".*@.*[.]com$")'
true
$ hxe -E '"1|2|3|4|5" | split("|") | map(x => int(@x) * 2) | join("-")'
2-4-6-8-10
```

现在要把翻倍后的数同时用于求和与拼接。把 `as @doubled` 放在 `join` 之前，保存的就是数组。在 `join` 之后取名只能保存拼好的文本。

```console
$ hxe -E '"1|2|3|4|5" | split("|") | map(x => int(@x) * 2) as @doubled; [sum(@doubled),join(@doubled,"-")]'
30	2-4-6-8-10
```

如果某一项可能无法转为数字，先[找出失败的那一步](../TROUBLESHOOTING.md#找到管道中出错的一步)。
用 `if` 跳过无效输入时，把转换写在对应有效输入的分支里。放在[管道左边](evaluation.md#为什么没选中的分支也会报错)会先执行转换。

## 多步计算和注释

回到开头的文本。要同时看清理后的原文和前五个字符，可以用 `as` 保存第一步的值。

```console
$ hxe -E '"  hello world  " | trim() as @clean; [@clean,substr(@clean,0,5)]'
hello world	hello
```

步骤多了，可以把每一步写在单独一行。用分号隔开各步，最后一项后面不加分号。`//` 后到行尾是注释。
把下面四行保存为 `invoice.hxe`，执行 `hxe -n price,qty,tax -r 10,5,0.1 invoice.hxe`，得到 `55.00`。

```text
@price * @qty as @subtotal;
// Round only for display.
@subtotal * (1 + @tax) as @total;
fmt("%(@total:.2)")
```

脚本中每次读到的 `@price` 由[当前输入和已有绑定](variables.md#名字和作用域)决定。怎样让同一份脚本处理多个文件，见[脚本和输入](../cli/input.md#顺序执行与多文件)。

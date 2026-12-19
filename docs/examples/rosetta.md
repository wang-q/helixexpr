# Rosetta Code

[示例索引](README.md#rosetta-code) · [函数索引](../functions/README.md) · [匿名函数与递归](../spec/functions.md#lambda-参数)

本章沿用 TVA 选取的九道 [Rosetta Code](https://rosettacode.org/) 编程题。点击题目可在浏览器中运行和修改。也可以把任一 `helixexpr` 代码块保存为 `task.hxe`，在终端执行 `hxe task.hxe`。浏览器保留数组结构，hxe 默认把最外层数组写成一行多列。

## 九个任务

### [Hello World](https://wang-q.github.io/helixexpr/#hello)

最后一个表达式就是返回值。

```helixexpr
"Hello world!"
```

双引号内的文本就是结果。保存这段源码为 `hello.hxe`，执行 `hxe hello.hxe`，终端显示 `Hello world!`。不必额外调用 `print`。

### [99 Bottles of Beer](https://wang-q.github.io/helixexpr/#bottles)

从 99 倒数到 1。每节四行，空行分隔各节。

```helixexpr
range(99, 0, -1) | map(n =>
  concat(@n, " bottles of beer on the wall,
", @n, " bottles of beer!
Take one down, pass it around,
", @n - 1, " bottles of beer on the wall!")
) | join("

")
```

`range(99,0,-1)` 不含 0。最后一节从 1 减到 0，程序按原示例统一使用复数形式。`concat` 在每节内连接计数和文本，`join` 在两节之间插入两个换行。结果是一段文本，开头两行如下。

```text
99 bottles of beer on the wall,
99 bottles of beer!
```

### [FizzBuzz](https://wang-q.github.io/helixexpr/#fizzbuzz)

先检查 15 的倍数，再检查 3 和 5 的倍数。

```helixexpr
range(1,101) | map(n =>
  if(@n % 15 == 0, "FizzBuzz",
    if(@n % 3 == 0, "Fizz",
      if(@n % 5 == 0, "Buzz", @n))))
| join("\n")
```

`map` 处理 1 到 100，同时被 3 和 5 整除的数换成 `"FizzBuzz"`，只被其中一个整除的数换成 `"Fizz"` 或 `"Buzz"`。
`join("\n")` 把这 100 项连接成文本。hxe 写出最后一个换行，终端得到 100 行，第 15 行是 `FizzBuzz`。

去掉最后一行可以保留数组，继续用 `take`、`filter` 等函数处理。下面只取前六项，hxe 将它们写成一行六列。

```console
$ hxe -E 'range(1,101) | map(n=>if(@n%15==0,"FizzBuzz",if(@n%3==0,"Fizz",if(@n%5==0,"Buzz",@n)))) | take(6)'
1	2	Fizz	4	Buzz	Fizz
```

### [Factorial](https://wang-q.github.io/helixexpr/#factorial)

从 0! 算到 10!。空数组归约返回初值 1。

```helixexpr
range(11) | map(n =>
  reduce(range(1, @n + 1), 1, (p,x) => @p * @x))
```

正整数 n 的阶乘是 1 到 n 的乘积。`range(1,1)` 为空，`reduce` 返回初值，恰好给出 0!。输出依次为 `[1,1,2,6,24,120,720,5040,40320,362880,3628800]`。

单算 5! 或改写为方法调用时，可以在终端这样验证。

```console
$ hxe -E 'reduce(range(1,6),1,(acc,n) => @acc * @n)'
120
$ hxe -E 'range(6).map(n => reduce(range(1,@n+1),1,(acc,x) => @acc * @x)).join(", ")'
1, 1, 2, 6, 24, 120
```

### [Fibonacci sequence](https://wang-q.github.io/helixexpr/#fib)

用相邻两项组成状态，每一步向前移动一项。

```helixexpr
map(range(20), n =>
  first(reduce(range(@n), [0,1],
    (a,i) => [last(@a), first(@a) + last(@a)])))
```

第 0 项为 0，第 1 项为 1，以后每项是前两项之和。状态从 `[0,1]` 变为 `[1,1]`、`[1,2]`，第 n 步取第一项。每次独立从初值开始，便于观察递推过程。前 20 项为 `[0,1,1,2,3,5,8,13,21,34,55,89,144,233,377,610,987,1597,2584,4181]`。

### [Palindrome detection](https://wang-q.github.io/helixexpr/#palindrome)

本例只保留英文小写字母与数字，忽略标点和空格。

```helixexpr
"A man, a plan, a canal: Panama" as @phrase;
@phrase | lower() | split("") | filter(c =>
  (@c ge "a" and @c le "z") or (@c ge "0" and @c le "9")) as @chars;
join(@chars,"") eq join(reverse(@chars),"")
```

规范化后的文本是 `amanaplanacanalpanama`，与反转结果相同，返回 `true`。`reverse` 接受数组，因此先将文本拆开。也可以用正则一次删除所有非目标字符。

```console
$ hxe -E '"A man, a plan, a canal: Panama" | lower() | regex_replace("[^a-z0-9]","") as @s; @s eq @s.split("").reverse().join("")'
true
```

### [Word frequency](https://wang-q.github.io/helixexpr/#words)

排序后仅取每个词第一次出现的位置。按频数降序稳定排序，同频时保留字母顺序。

```helixexpr
"the quick brown fox jumps over the lazy dog the quick brown fox" as @text;
@text | lower() | split(" ") | sort() as @ws;
range(len(@ws)) | filter(i =>
  @i == 0 or item(@ws,@i) ne item(@ws,@i - 1)) as @starts;
map(@starts, i => item(@ws,@i)) as @words;
map(@words,w => [@w,count(filter(@ws,x => @x eq @w))])
  | sort_by(pair => -last(@pair))
```

示例输入用单个空格分词。排序后，每组相同单词的起点都满足“下标为 0 或与前一项不同”。计数后用负数作为排序键，频数大的排在前面。结果为 `[["the",3],["brown",2],["fox",2],["quick",2],["dog",1],["jumps",1],["lazy",1],["over",1]]`。

另一种写法用 `unique` 得到候选词，用复合键指定同频时的顺序，最后取前三项并逐行输出。

```console
$ hxe -E '"the quick brown fox jumps over the lazy dog the quick brown fox" | split(" ") as @ws; unique(@ws) | map(w => [@w,count(filter(@ws,x => @x eq @w))]) | sort_by(p => [-last(@p),first(@p)]) | take(3) | map(p => join(@p,": ")) | join("\n")'
the: 3
brown: 2
fox: 2
```

### [Sieve of Eratosthenes](https://wang-q.github.io/helixexpr/#sieve)

从每个素数的平方起筛掉它的倍数。只遍历平方不大于上限的因子。

```helixexpr
100 as @limit;
range(2,@limit + 1) as @xs;
filter(@xs,p => @p * @p <= @limit) as @factors;
reduce(@factors,@xs,(a,p) =>
  if(count(filter(@a,x => @x == @p)) > 0,
    filter(@a,x => @x < @p * @p or @x % @p != 0), @a))
```

初始候选数是 2 到 100。若 p 已被筛掉，就保留当前数组。否则只移除不小于 p² 的倍数，更小的合数已有较小因子。最后得到 25 个素数。

```text
[2,3,5,7,11,13,17,19,23,29,31,37,41,43,47,53,59,61,67,71,73,79,83,89,97]
```

### [Greatest common divisor](https://wang-q.github.io/helixexpr/#gcd)

枚举两个正整数的公因数，取最大的一个。

```helixexpr
48 as @a;
18 as @b;
range(1,min(@a,@b) + 1)
  | filter(d => @a % @d == 0 and @b % @d == 0)
  | last()
```

候选因数从 1 到较小的输入 18，保留能同时整除两个输入的 `[1,2,3,6]`。数组按升序生成，最后一项就是 6。这个枚举方法用于演示正整数的取余、过滤和取末项。输入为 0 时需要另行定义边界。

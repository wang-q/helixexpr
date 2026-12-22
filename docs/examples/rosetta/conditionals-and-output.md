# Rosetta Code：条件与输出

[Rosetta Code 题目索引](README.md) · [全部示例](../README.md#rosetta-code)

## 条件与输出

[一句问候](conditionals-and-output.md#hello-world)直接返回文本。[FizzBuzz](conditionals-and-output.md#fizzbuzz) 把一百项连成一列，[99 节歌词](conditionals-and-output.md#99-bottles-of-beer)则把每一节先排成四行，再在节与节之间留出空行。

### [Hello World](https://wang-q.github.io/helixexpr/#hello)

只写一个文本表达式，不加分号，就能返回这段文本。

```helixexpr
"Hello world!"
```

双引号内的文本就是结果。保存这段源码为 `hello.hxe`，执行 `hxe hello.hxe`，终端显示 `Hello world!`。不必额外调用 `print`。

### [FizzBuzz](https://wang-q.github.io/helixexpr/#fizzbuzz)

从 1 数到 100。遇到 3 的倍数写 `Fizz`，遇到 5 的倍数写 `Buzz`，两个条件都满足就把两段文字连起来。

```helixexpr
range(1, 101)
  | map(n =>
      concat(if(@n % 3 == 0, "Fizz", ""),
             if(@n % 5 == 0, "Buzz", ""))
        | default(@n))
  | join("\n")
```

遇到 15 时，`concat` 拼出 `"FizzBuzz"`。遇到 16 时，两段文字都是空串，[default](../../spec/operators.md#条件选择与短路) 就返回原来的整数 16。去掉最后的 `join("\n")` 可以看到这个混合数组。保留它时，hxe 在终端输出 100 行。

也可以用嵌套的 `if` 依次选择结果。这时要先检查 15 的倍数，否则 15 会在检查 3 的倍数时就返回 `"Fizz"`。下面用四个数各走一条分支。

```console
$ hxe -E '[2, 3, 5, 15] | map(n => if(@n % 15 == 0, "FizzBuzz", if(@n % 3 == 0, "Fizz", if(@n % 5 == 0, "Buzz", @n))))'
2	Fizz	Buzz	FizzBuzz
```

### [99 Bottles of Beer](https://wang-q.github.io/helixexpr/#bottles)

从 99 倒数到 1。每节四行，空行分隔各节。

```helixexpr
"%(1) bottles of beer on the wall,
%(1) bottles of beer!
Take one down, pass it around,
%(2) bottles of beer on the wall!" as @verse;

range(99, 0, -1)
  | map(n => fmt(@verse, @n, @n - 1))
  | join("\n\n")
```

[fmt](../../functions/fmt.md#占位符) 用同一个模板生成每一节。前两行的 `%(1)` 都填入当前瓶数，末行的 `%(2)` 填入少一瓶后的数量。`range(99, 0, -1)` 不含 0，所以最后一节从 1 减到 0。这里沿用原示例的复数形式。

`join("\n\n")` 在两节之间留一个空行。结果是一段文本，开头两行如下。

```text
99 bottles of beer on the wall,
99 bottles of beer!
```

export const examples = [
  {name: "Offsets", section: "LANGUAGE.md#对每个位置做同一件事", source: `180000000 as @start;
[180000000, 180000003, 180000010] as @positions;

@positions | map(p => @p - @start)`},
  {name: "Sort rows", section: "expr/higher-order.md#稳定排序", source: `[
  [["id", "003"], ["x", 2]],
  [["id", "002"], ["x", 1]],
  [["id", "001"], ["x", 1]]
] as @rows;

@rows | sort_by(r => @r:x) | map(r => @r:id)`},
  {name: "Reduce", section: "expr/higher-order.md#reduce", source: `[1, 2, 3] as @xs;

@xs | reduce(0, (sum, x) => @sum + @x ** 2)`},
  {name: "Precision", section: "expr/numbers.md#sum-和-mean", source: `[9007199254740993, -9007199254740992] as @xs;

mean(@xs)`},
  {name: "Format text", section: "expr/fmt.md#占位符", source: `"001" as @id;

fmt("%[2] %{1} %()", @id, "中文")`},
  {name: "Output", section: "expr/functions.md#输出和返回值", source: `eprint("Doubling each value");
[1, 2, 3]
  | map(x => print(@x * 2))
  | sum()`},
];

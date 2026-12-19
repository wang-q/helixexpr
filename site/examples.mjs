export const examples = [
  {name: "Offsets", source: `180000000 as @start;
[180000000, 180000003, 180000010] as @positions;

@positions | map(p => @p - @start)`},
  {name: "Sort rows", source: `[
  [["id", "003"], ["x", 2]],
  [["id", "002"], ["x", 1]],
  [["id", "001"], ["x", 1]]
] as @rows;

@rows | sort_by(r => @r:x) | map(r => @r:id)`},
  {name: "Reduce", source: `[1, 2, 3] as @xs;

@xs | reduce(0, (sum, x) => @sum + @x ** 2)`},
  {name: "Precision", source: `[9007199254740993, -9007199254740992] as @xs;

mean(@xs)`},
  {name: "Format text", source: `"001" as @id;

fmt("%[2] %{1} %()", @id, "中文")`},
  {name: "Output", source: `eprint("Doubling each value");
[1, 2, 3]
  | map(x => print(@x * 2))
  | sum()`},
];

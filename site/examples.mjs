export const examples = [
  {name: "Offsets", source: `let start = 180000000;
let positions = [180000000, 180000003, 180000010];

@positions | map(p => @p - @start)`},
  {name: "Sort records", source: `let rows = [
  {id: "003", x: 2},
  {id: "002", x: 1},
  {id: "001", x: 1}
];

@rows | sort_by(r => @r:x) | map(r => @r:id)`},
  {name: "Reduce", source: `let xs = [1, 2, 3];

@xs | reduce(0, (sum, x) => @sum + @x ** 2)`},
  {name: "Precision", source: `let xs = [9007199254740993, -9007199254740992];

mean(@xs)`},
  {name: "Format text", source: `let id = "001";

fmt("%[2] %{1} %()", @id, "中文")`},
];

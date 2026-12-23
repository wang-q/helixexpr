rows = [["B", "05"], ["A", "5"], ["C", "2"], ["D", "2"]]
score = fn [id, n] ->
  Process.put(:calls, Process.get(:calls) <> id)
  String.to_integer(n)
end

for {name, expected, order} <- [
      {:sort_by, [["C", "2"], ["D", "2"], ["B", "05"], ["A", "5"]], "BACD"},
      {:min_by, ["C", "2"], "BACD"},
      {:max_by, ["B", "05"], "BACD"},
      {:group_by, %{5 => Enum.take(rows, 2), 2 => Enum.drop(rows, 2)}, "DCAB"}
    ] do
  Process.put(:calls, "")
  ^expected = apply(Enum, name, [rows, score])
  ^order = Process.get(:calls)
  IO.inspect({name, expected, order})
end

xs = [1, 2, 99]
step = fn x, s ->
  t = x + s
  Process.put(:calls, [{:step, t} | Process.get(:calls)])
  t
end
keep = fn s ->
  Process.put(:calls, [{:test, s} | Process.get(:calls)])
  s < 3
end

two_steps = [step: 1, test: 1, step: 3, test: 3]
for {label, run, expected, trace} <- [
      {:enum, fn -> xs |> Enum.scan(0, step) |> Enum.take_while(keep) end,
       [1], [step: 1, step: 3, step: 102, test: 1, test: 3]},
      {:stream, fn -> xs |> Stream.scan(0, step) |> Stream.take_while(keep) |> Enum.to_list() end,
       [1], two_steps},
      {:stream_enum, fn -> xs |> Stream.scan(0, step) |> Enum.take_while(keep) end, [1], two_steps},
      {:terminal, fn ->
        Enum.reduce_while(xs, 0, fn x, s ->
          t = step.(x, s)
          if keep.(t), do: {:cont, t}, else: {:halt, t}
        end)
      end, 3, two_steps}
    ] do
  Process.put(:calls, [])
  ^expected = run.()
  ^trace = Enum.reverse(Process.get(:calls))
  IO.inspect({label, expected, trace})
end

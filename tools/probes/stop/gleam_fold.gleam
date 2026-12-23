import gleam/io
import gleam/list.{Continue, Stop}

pub fn main() {
  let input = [1, 2, 99]
  let assert 3 =
    list.fold_until(input, 0, fn(state, item) {
      case item, state + item {
        99, _ -> panic as "unexpected tail"
        _, next if next >= 3 -> Stop(next)
        _, next -> Continue(next)
      }
    })
  let assert 1 =
    list.fold_until(input, 0, fn(state, item) {
      case item, state + item {
        99, _ -> panic as "unexpected tail"
        _, next if next > 2 -> Stop(state)
        _, next -> Continue(next)
      }
    })
  let assert [1, 3, 102] = list.scan(input, 0, fn(state, item) { state + item })
  io.println(
    "fold_until keeps the chosen state; scan updates over the whole list",
  )
}

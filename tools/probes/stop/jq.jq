def source: 1, 2, error("unexpected tail");

def check($expected):
  if . == $expected then . else error({expected: $expected, actual: .}) end;

{
  while: ([0 | while(. < 3; . + 1)] | check([0, 1, 2])),
  until: (0 | until(. >= 3; . + 1) | check(3)),
  first_state: (0 | first(while(true; error("unexpected update"))) | check(0)),
  exclusive: ([
    label $out |
    foreach source as $item (0; . + $item; if . < 3 then . else break $out end)
  ] | check([1])),
  limited: ([limit(2; foreach source as $item (0; . + $item))] | check([1, 3])),
  inclusive: ([
    label $out |
    foreach source as $item (0; . + $item; ., if . >= 3 then break $out else empty end)
  ] | check([1, 3])),
  break_in_reduce: ([
    label $out |
    reduce source as $item (0; . + $item | if . >= 3 then break $out else . end)
  ] | check([]))
}

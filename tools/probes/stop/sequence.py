"""Compare built-in prefixes with a scripted sequence and Python."""

import argparse
from itertools import accumulate, chain, islice, product, takewhile
from pathlib import Path

from rosetta import ROOT, check_batches, exhausts_work, expect, expect_error, expect_trace


def check_python():
    seen = []

    def add(state, item):
        seen.append(item)
        return state + item

    for count in (0, 2):
        seen.clear()
        states = accumulate([1, 2, 99], add, initial=0)
        next(states)
        assert list(islice(states, count)) == [1, 3][:count]
        assert seen == [1, 2][:count]

    seen.clear()
    states = accumulate([1, 2, 99], add, initial=0)
    next(states)
    assert list(takewhile(lambda n: n < 3, states)) == [1]
    assert seen == [1, 2]
    assert next(states) == 102
    print("Python: islice stops on demand; takewhile consumes the first rejected item")


def prefix(limit, costs, inclusive):
    result = []
    state = 0
    for cost in costs:
        state += cost
        if state > limit:
            if inclusive:
                result.append(state)
            break
        result.append(state)
    return result


def expanded_prefix(limit, costs, inclusive):
    values = (value * 2 - 1 for value in costs)
    chunks = ([value, value + 1] if value % 3 == 0 else [value]
              for value in values if value > 0)
    return prefix(limit, chain.from_iterable(chunks), inclusive)


def hailstone(n):
    states = [n]
    while n != 1:
        n = n // 2 if n % 2 == 0 else 3 * n + 1
        states.append(n)
    return states


def check_scan_prefixes(binary, library):
    scan = 'scan([1,2,"bad"],0,(s,x)=>@s+int(@x))'
    for name, test, result in (
        ("take_while", "s=>@s<3", [1]),
        ("take_until", "s=>@s>=3", [1, 3]),
    ):
        for source in (
            f"{scan} | {name}({test})",
            f"{name}({scan},{test})",
            f"{scan} | {name}(_,{test})",
        ):
            expect(binary, source, result)
        expect_error(binary, f"{scan} as @states; @states | {name}({test})", "Type", "int")
        expect_error(binary, f'[1,2,int("bad")] | scan(0,(s,x)=>@s+@x) | {name}({test})',
                     "Type", "int")
        model = '@scan(@stream([1,2,"bad"]),0,(s,x)=>@s+int(@x))'
        expect(binary, library + f"@{name}({model},{test})", result)

    expect_error(binary, library + """
        [1,2,int("bad")] | @stream() | @scan(0,(s,x)=>@s+@x)
          | @take_while(s=>@s<3)
    """, "Type", "int")

    args = '[1,2,99],print(0),(s,x)=>print(@s+@x)'
    keep = '{ print(9); s=>print(-@s)>-3 }'
    expect_trace(binary, f"scan({args}) as @states; take_while(@states,{keep})",
                 ["0", "1", "3", "102", "9", "-1", "-3"], "[1]")
    expect_trace(binary, f"take_while(scan({args}),{keep})",
                 ["0", "9", "1", "-1", "3", "-3"], "[1]")
    source = """@scan(@stream([1,2,99]),print(0),(s,x)=>print(@s+@x))"""
    expect_trace(binary, library + f"@take_while({source},{keep})",
                 ["0", "9", "1", "-1", "3", "-3"], "[1]")


def check_linked_prefixes(binary):
    source = """[1,2,99] | map(x=>print(@x)) | filter(_,x=>print(-@x)%2==0)
      | flat_map(x=>[@x,@x*10]) | scan(0,(s,x)=>@s+@x)"""
    stop = "take_until(_,x=>print(10*@x)>=20)"
    expect_trace(binary, f"{source} | {stop}", ["1", "-1", "2", "-2", "20"], "[2]")
    expect_trace(binary, f"{source} as @states; @states | {stop}",
                 ["1", "2", "99", "-1", "-2", "-99", "20"], "[2]")


def check_edges(binary, library):
    for items, before_stop, through_stop in (
        ("[]", [], []),
        ("[3,1]", [], [3]),
        ("[1,3,2]", [1], [1, 3]),
        ("[1,2]", [1, 2], [1, 2]),
    ):
        expect(binary, library + f"""
            {items} as @xs;
            @xs | @stream() as @source;
            [@xs | take_while(x=>@x<3),
             @xs | take_until(x=>@x>=3),
             @source | @take_while(x=>@x<3),
             @source | @take_until(x=>@x>=3)]
        """, [before_stop, through_stop, before_stop, through_stop])

    expect(binary, library + """
        [1,null,2] | @stream() as @source;
        [@source | @take_while(x=>@x),
         @source | @take_until(x=>if(@x,"","stop"))]
    """, [[1], [1, None]])

    for stop, result in (("@take_while(s=>print(-@s)>-3)", "[1]"),
                         ("@take_until(s=>print(-@s)<=-3)", "[1, 3]")):
        source = library + f"""
          [1,2,99] | @stream() | @scan(0,(s,x)=>print(@s+@x))
            | {stop}
        """
        expect_trace(binary, source, ["1", "-1", "3", "-3"], result)

    expect_trace(binary, library + """
        [1,2,99] | @stream() | @scan(print(0),(s,x)=>print(@s+@x)) as @s;
        print(99);
        [@s | @take(1), @s | @take(2)]
    """, ["0", "99", "1", "1", "3"], "[[1], [1, 3]]")
    expect_trace(binary, library + """
        [1] | @stream() | @scan(print(0),(s,x)=>int('bad'))
          | @take(0)
    """, ["0"], "[]")
    expect(binary, library + """
        [] | @stream() | @scan(7,(s,x)=>int('bad'))
          | @take_until(s=>int('bad'))
    """, [])
    expect(binary, library + """
        [1,9,'bad'] | @stream() | @scan(0,(s,x)=>@s+int(@x))
          | @take_until(s=>@s>=3)
    """, [1, 10])
    expect(binary, library + """
        [1,9,'bad'] | @stream() | @scan(0,(s,x)=>@s+int(@x))
          | @take_while(s=>@s<3)
    """, [1])
    expect_trace(binary, library + """
        [1,2,99] | @stream() | @scan(0,(s,x)=>print(@s+@x))
          | @take_until(s=>@s>=3) | take(1)
    """, ["1", "3"], "[1]")
    expect_trace(binary, library + """
        [1,2,99] | @stream() | @scan(0,(s,x)=>print(@s+@x))
          | @take(3) | take_while(s=>@s<3)
    """, ["1", "3", "102"], "[1]")
    expect(binary, library + "[1,2] | @stream() | @take_until(x=>false) | sum()", 3, "Int")
    expect_error(binary, library + "'甲'; [int('bad')] | @stream() | @take(0)",
                 "Type", "int")
    expect_error(binary, library + """
        '甲'; [1,'bad'] | @stream() | @scan(0,(s,x)=>@s+int(@x))
          | @take(2)
    """, "Type", "int")
    expect_error(binary, library + """
        '甲'; [1] | @stream() | @scan(0,(s,x)=>@unknown)
          | @take(0)
    """, "UnknownName", "@unknown")
    expect(binary, library + """
        [null,[],3] | @stream() | @take_until(x=>@x==3)
    """, [None, [], 3])
    expect(binary, library + "null | @iterate(n=>10) | @take(2)", [None, 10])
    expect(binary, library + "0 | @iterate(n=>int('bad')) | @take(1)", [0])
    expect_trace(binary, library + """
        1 | @iterate(n=>int('bad')) | @take_until(n=>print(@n)==1)
    """, ["1"], "[1]")
    exhausts_work(binary, library + "0 | @iterate(n=>@n) | @take_until(n=>false)")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--playground", action="append", type=lambda p: Path(p).resolve())
    args = parser.parse_args()
    binaries = args.playground or [
        ROOT / "target/debug/examples/playground",
        ROOT / "target/pages/playground.wasm",
    ]
    check_python()
    library = Path(__file__).with_name("sequence.hxe").read_text(encoding="utf-8")
    for binary in binaries:
        check_scan_prefixes(binary, library)
        check_linked_prefixes(binary)
        check_edges(binary, library)
    print(f"prefix compatibility, sequence boundaries and replay: {len(binaries)} evaluator(s)")

    inputs = [
        (limit, costs)
        for count in range(5)
        for costs in product((0, 1, 2, 5), repeat=count)
        for limit in range(5)
    ]
    check_batches(binaries, "built-in and scripted budget prefixes", inputs,
                  lambda row: [prefix(*row, False), prefix(*row, True)] * 2, """
        [limit,xs] => {
          @xs | @stream() | @scan(0,(s,x)=>@s+@x) as @s;
          [@xs | scan(0,(s,x)=>@s+@x) | take_while(n=>@n<=@limit),
           @xs | scan(0,(s,x)=>@s+@x) | take_until(n=>@n>@limit),
           @s | @take_while(n=>@n<=@limit),
           @s | @take_until(n=>@n>@limit)]
        }
    """, library)
    check_batches(binaries, "mapped, filtered and expanded prefixes", inputs,
                  lambda row: [expanded_prefix(*row, False), expanded_prefix(*row, True)], """
        [limit,xs] => [
          @xs | map(x=>@x*2-1) | filter(_,x=>@x>0)
            | flat_map(x=>if(@x%3==0,[@x,@x+1],[@x])) | scan(0,(s,x)=>@s+@x)
            | take_while(s=>@s<=@limit),
          @xs | map(x=>@x*2-1) | filter(x=>@x>0)
            | flat_map(_,x=>if(@x%3==0,[@x,@x+1],[@x])) | scan(_,0,(s,x)=>@s+@x)
            | take_until(_,s=>@s>@limit)]
    """)
    check_batches(binaries, "sequence hailstone", list(range(1, 129)), hailstone, """
        n => @n | @iterate(n=>if(@n%2==0,floor(@n/2),3*@n+1))
          | @take_until(n=>@n==1)
    """, library, batch_size=32)


if __name__ == "__main__":
    main()

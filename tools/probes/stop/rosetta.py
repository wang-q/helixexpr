"""Check early termination against Python models and record callback counts."""

import argparse
from itertools import product
import json
from pathlib import Path
import subprocess


ROOT = Path(__file__).resolve().parents[3]
FOLD = Path(__file__).with_name("fold.hxe").read_text(encoding="utf-8")
PULL = Path(__file__).with_name("pull.hxe").read_text(encoding="utf-8")


def run(binary, source):
    command = [binary]
    if binary.suffix == ".wasm":
        command = ["node", "--no-warnings", ROOT / "tools/wasi.mjs", binary]
    result = subprocess.run(command, input=source, encoding="utf-8", capture_output=True, check=True)
    if result.stderr:
        raise RuntimeError(f"{binary}: {result.stderr}")
    return result.stdout.rstrip("\n")


def expect(binary, source, wanted, kind="List"):
    actual_kind, _, actual = run(binary, source).partition("\n")
    if actual_kind != kind or json.dumps(json.loads(actual)) != json.dumps(wanted):
        raise ValueError(f"{binary}\n{source}\nexpected {wanted!r}\ngot {actual_kind} {actual}")


def expect_error(binary, source, kind, token):
    start = source.encode().index(token.encode())
    wanted = f"Error {kind} {start} {start + len(token.encode())}"
    actual = run(binary, source)
    if actual != wanted:
        raise ValueError(f"{binary}\n{source}\nexpected {wanted}\ngot {actual}")


def expect_trace(binary, source, lines, value):
    if binary.suffix == ".wasm":
        lines = [f"stdout {len(line.encode('utf-16-le')) // 2 + 1}\n{line}" for line in lines]
    wanted = "\n".join([*lines, "List", value])
    actual = run(binary, source)
    if actual != wanted:
        raise ValueError(f"{binary}\n{source}\nexpected {wanted!r}\ngot {actual!r}")


def exhausts_work(binary, source):
    # This probe compares how far the two algorithms run. The operation
    # at which work runs out can change when billing is revised.
    actual = run(binary, source)
    if not actual.startswith("Error Limit "):
        raise ValueError(f"{binary}\n{source}\nexpected exhaustion\ngot {actual}")


def check_pull_sources(binary):
    source = PULL + """
    @scan_source([1,2,99],0,(s,x)=>print(@s+@x))
      | @prefix_source(s=>print(-@s)>-3)
      | @collect_source(10)
    """
    expect_trace(binary, source, ["1", "-1", "3", "-3"], "[1]")
    expect(binary, PULL + """
        @scan_source([1,2,"bad"],0,(s,x)=>@s+int(@x))
          | @prefix_source(s=>@s<3)
          | @collect_source(10)
    """, [1])
    expect(binary, PULL + """
        @scan_source([1,2],null,(s,x)=>if(@x==1,null,@x)) | @collect_source(10)
    """, [None, 2])
    expect(binary, PULL + """
        @scan_source(["bad"],0,(s,x)=>int(@x)) | @collect_source(0)
    """, [])
    expect(binary, PULL + """
        @scan_source([1,2,99],0,(s,x)=>@s+@x)
          | @prefix_source(s=>@s<10) as @source;
        [@collect_source(@source,1),@collect_source(@source,3)]
    """, [[1], [1, 3]])


def check_take_scan(binary):
    expect_trace(binary, "[1,2,99] | scan(0,(s,x)=>print(@s+@x)) | take(2)",
                 ["1", "3", "102"], "[1, 3]")
    expect_trace(binary, "[1,2,99] | take(2) | scan(0,(s,x)=>print(@s+@x))",
                 ["1", "3"], "[1, 3]")
    expect_error(binary, '[1,2,"bad"] | scan(0,(s,x)=>@s+int(@x)) | take(2)',
                 "Type", "int")
    expect(binary, PULL + """
        @scan_source([1,2,"bad"],0,(s,x)=>@s+int(@x)) | @collect_source(2)
    """, [1, 3])


def check_batches(binaries, label, rows, calculate, body, prefix="", *, batch_size=64):
    for lo in range(0, len(rows), batch_size):
        batch = rows[lo:lo + batch_size]
        array = json.dumps(batch, ensure_ascii=False)
        wanted = [calculate(row) for row in batch]
        for binary in binaries:
            expect(binary, prefix + f"map({array}, {body})", wanted)
    print(f"{label}: {len(rows)} inputs on {len(binaries)} evaluator(s)")


def brackets(value):
    depth = checked = 0
    for char in value:
        depth += (1 if char == "[" else -1)
        checked += 1
        if depth < 0:
            break
    return [depth == 0, checked]


def gcd(pair):
    a, b = pair
    steps = 0
    while b:
        a, b = b, a % b
        steps += 1
    return [a, b, steps]


def hailstone(params):
    n, limit = params
    out = [n]
    for _ in range(limit):
        if n == 1:
            break
        n = n // 2 if n % 2 == 0 else 3 * n + 1
        out.append(n)
    return out


def budget_prefix(params):
    limit, costs = params
    state = 0
    out = []
    for cost in costs:
        next_state = state + cost
        if next_state > limit:
            break
        state = next_state
        out.append(state)
    return state, out


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--playground", action="append", type=lambda p: Path(p).resolve())
    parser.add_argument("--candidate", action="append", type=lambda p: Path(p).resolve(), default=[])
    args = parser.parse_args()
    current = args.playground or [
        ROOT / "target/debug/examples/playground",
        ROOT / "target/pages/playground.wasm",
    ]

    brackets_in = ["".join(chars) for size in range(9) for chars in product("[]", repeat=size)]
    gcd_in = [(a, b) for a, b in product(range(17), repeat=2) if a or b]
    gcd_in.append((20365011074, 12586269025))
    hailstone_in = list(product(range(1, 41), (0, 1, 2, 20, 120)))
    budget_in = [
        (limit, costs)
        for count in range(5)
        for costs in product((0, 1, 2, 5), repeat=count)
        for limit in range(5)
    ]

    bracket_fold = """
      s => {
        @FOLD(str:split(@s,""), [0,0],
          ([depth,n],ch) => [@depth + if(@ch=="[",1,-1), @n+1],
          [depth,n] => @depth>=0) as [@d,@k];
        [@d==0,@k]
      }
    """
    gcd_fold = """
      [a,b] => @FOLD(range(0,100), [@a,@b,0],
        ([a,b,n],i) => [@b,@a%@b,@n+1], [a,b,n] => @b!=0)
    """
    budget_step = """
      (limit => ([s,ok],x) => {
        @s + int(@x) as @next;
        if(@next<=@limit,[@next,true],[@s,false])
      }) as @budget_step;
    """
    budget_fold = """
      [limit,xs] => first(@fold(@xs,[0,true],@budget_step(@limit),[s,ok]=>@ok))
    """
    budget_guarded = """
      [limit,xs] => {
        @budget_step(@limit) as @step;
        [first(reduce(@xs,[0,true],@step,[s,ok]=>@ok)),
         scan(@xs,[0,true],@step,[s,ok]=>@ok)
           | take_while([s,ok]=>@ok) | map([s,ok]=>@s)]
      }
    """
    for binary in current:
        expect(binary, '[1,2,0,"bad"]|take_while(x=>int(@x)>0)|reduce(0,(s,x)=>@s+@x)', 3, "Int")
        scan = 'scan([1,2,"bad"],0,(s,x)=>@s+int(@x))'
        expect(binary, f"{scan}|take_while(s=>@s<3)", [1])
        expect_error(binary, f"{scan} as @s; @s|take_while(s=>@s<3)", "Type", "int")
        expect(binary, FOLD + "@fold(range(0,1000),0,(s,x)=>@s+1,s=>true)", 1000, "Int")
        exhausts_work(binary, FOLD + "@fold(range(0,10000),0,(s,x)=>@s+1,s=>true)")
        expect(binary, "range(0,10000)|reduce(0,(s,x)=>@s+1)", 10000, "Int")
        check_pull_sources(binary)
        check_take_scan(binary)
        trace = hailstone((27, 120))
        expect_trace(binary, """
            range(0,120) | scan(27,(n,i)=>print(if(@n%2==0,floor(@n/2),3*@n+1)))
              | take_until(n=>@n==1) | concat([27],_)
        """, [str(n) for n in trace[1:]], json.dumps(trace))
    print(f"pull sources and take/scan traces: {len(current)} evaluator(s)")
    check_batches(current, "script brackets", brackets_in, brackets, bracket_fold.replace("@FOLD", "@fold"), FOLD)
    check_batches(current, "built-in brackets", brackets_in, brackets, """
      s => {
        str:split(@s,"") | map(ch=>if(@ch=="[",1,-1)) | scan(0,(n,step)=>@n+@step)
          | take_until(n=>@n<0) as @depth;
        [is_empty(@depth) or last(@depth)==0, count(@depth)]
      }
    """)
    check_batches(current, "script GCD", gcd_in, gcd, gcd_fold.replace("@FOLD", "@fold"), FOLD)
    check_batches(current, "script budget", budget_in, lambda row: budget_prefix(row)[0],
                  budget_fold, FOLD + budget_step)
    check_batches(current, "built-in hailstone", hailstone_in, hailstone, """
      [n,k] => if(@n==1, [@n],
        range(0,@k) | scan(@n,(v,i)=>if(@v%2==0,floor(@v/2),3*@v+1))
          | take_until(v=>@v==1) | concat([@n],_))
    """)
    if args.candidate:
        check_batches(args.candidate, "guarded budget", budget_in, budget_prefix,
                      budget_guarded, budget_step)
        check_batches(args.candidate, "guarded brackets", brackets_in, brackets, bracket_fold.replace("@FOLD", "reduce"))
        check_batches(args.candidate, "guarded GCD", gcd_in, gcd, gcd_fold.replace("@FOLD", "reduce"))
        check_batches(args.candidate, "guarded hailstone", hailstone_in, hailstone, """
          [n,k] => range(0,@k)
            | scan(@n,(v,i)=>if(@v%2==0,floor(@v/2),3*@v+1),v=>@v!=1)
            | concat([@n],_)
        """)
        for binary in args.candidate:
            expect(binary, 'scan([1,2,"bad"],0,(s,x)=>@s+int(@x),s=>@s<=2)', [1, 3])
            expect(binary, budget_step + f"({budget_guarded})([2,[1,2,'bad']])", [1, [1]])
            expect(binary, '[1,2,"bad"]|scan(0,(s,x)=>@s+int(@x),s=>@s<3)', [1, 3])
            expect(binary, 'scan([1,9,"bad"],0,(s,x)=>@s+int(@x),s=>@s<3)', [1, 10])
            expect(binary, "[1]|scan(0,(s,x)=>@s+@x,s=>if(@s==0,true,int('bad')))", [1])
            expect(binary, "range(0,200000)|scan(0,(s,x)=>@s+1,s=>@s<3)", [1, 2, 3])
            expect(binary, "range(0,10000)|reduce(0,(s,x)=>@s+1,s=>true)", 10000, "Int")
            expect_error(binary, "'甲'; reduce([1,int('bad')],1,(s,x)=>@s+@x,s=>@s<1)", "Type", "int")
            expect_error(binary, "range(0,1000001)|reduce(0,(s,x)=>@s+1,s=>false)", "Limit", "range")


if __name__ == "__main__":
    main()

"""Check batched key lookups against independently assigned matches."""

import argparse
from pathlib import Path

from playgrounds import evaluate, expect, playgrounds

BATCH = Path(__file__).with_name("lookup-batch.hxe").read_text(encoding="utf-8")


def check_edges(binary):
    for code, values in [
        ("([],[])", []),
        ('([],["A","B","A",null])', [None, None, None, None]),
        ('([["A",1]],[])', []),
        ('([["B",1],["A",null],["B",3]],["A","B","C","B"])',
         [["A", None], ["B", 1], None, ["B", 1]]),
        # Compare the values separately from their numeric or NaN keys.
        ('''([[1,1],["1",2],[1.0,3],[NaN,4],[null,5],["",6],
              [[1,[NaN,null]],7],[[1.0,[NaN,null]],8],[[1,[null,NaN]],9],
              [true,10],[9007199254740993,11],[9007199254740992.0,12]],
             [1.0,"1",NaN,null,"",NaN,[1.0,[NaN,null]],[1,[null,NaN]],
              true,9007199254740993,9007199254740992.0,1,[[1]],false])
              | map(p=>if(is_null(@p),null,last(@p)))''',
         [1, 2, 4, 5, 6, 4, 7, 9, 10, 11, 12, 1, None, None]),
    ]:
        expect(binary, BATCH + "@lookup_batch" + code, values)
    # A recorded null does not hide a later malformed pair or invalid key.
    for code in ['([["A",null],["X"]],["A"])', '([["A",null],[x=>@x,0]],["A"])',
                 '([["A",null]],["A",[x=>@x]])']:
        result = evaluate(binary, BATCH + "@lookup_batch" + code)
        if not result.startswith("Error Type "):
            raise ValueError(f"{binary}: expected Type for {code}, got {result}")


def check_capacity(binary):
    common = """map(range(0,4096), i=>[str:concat("route/",str(@i)),@i]) as @rows;
        range(255,-1,step=-1) | map(i=>str:concat("route/",str(@i*16)))
          as @queries;"""
    control = common + "map(@queries,q=>lookup(@rows,@q))"
    result = evaluate(binary, control)
    if not result.startswith("Error Limit "):
        raise ValueError(f"{binary}: expected the repeated lookup to exceed work, got {result}")
    expect(binary, BATCH + common + "@lookup_batch(@rows,@queries) | map(p=>last(@p))",
           list(range(4080, -1, -16)))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--playground", type=Path, action="append", default=[])
    binaries = playgrounds(parser, parser.parse_args().playground)
    for binary in binaries:
        check_edges(binary)
        check_capacity(binary)
    print(f"Batch lookup edges and 4096 keys / 256 requests checked on {len(binaries)} evaluator(s)")


if __name__ == "__main__":
    main()

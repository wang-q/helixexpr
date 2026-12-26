"""Compare flat and chunked immutable array growth with Hamming numbers."""

import argparse
import json
from pathlib import Path

from playgrounds import PAGES, evaluate, expect, playgrounds

CHUNKED = Path(__file__).with_name("chunked-hamming.hxe").read_text(encoding="utf-8")


def powers(base, limit):
    value = 1
    while value <= limit:
        yield value
        value *= base


def hamming_below(limit):
    return sorted(a * b * c for a in powers(2, limit) for b in powers(3, limit // a)
                  for c in powers(5, limit // (a * b)))


def source(width, tail):
    return f"{width} as @width;\n" + CHUNKED + tail


def flat_code(program, n):
    old = "reduce(range(0,19),"
    if program.count(old) != 1:
        raise ValueError("The published Hamming example must provide one iteration count")
    return program.replace(old, f"reduce(range(0,{n - 1}),")


def check_snapshots(binaries):
    append_and_read = source(4, """
      reduce([1,2,3], [[],[]], @append) as @short;
      (unused => [@at(@short,0),@at(@short,2)]) as @read;
      @append(@short,4) as @full;
      @append(@full,5) as @long;
      @append(@full,6) as @other;
      [@short,@full,@long,@other,@read(null),
       @at(@full,3),@at(@long,4),@at(@other,4)]
    """)
    values = [[[], [1, 2, 3]], [[[1, 2, 3, 4]], []],
              [[[1, 2, 3, 4]], [5]], [[[1, 2, 3, 4]], [6]],
              [1, 3], 4, 5, 6]
    for binary in binaries:
        expect(binary, append_and_read, values)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--playground", type=Path, action="append", default=[],
                        help="also check a native or WASI playground")
    args = parser.parse_args()
    binaries = playgrounds(parser, args.playground)
    catalog = PAGES / "catalog.json"
    if not catalog.is_file():
        parser.error("run python3 tools/pages.py first to build the example catalog")
    (program,) = [e["source"] for e in json.loads(catalog.read_bytes()) if e["id"] == "hamming-numbers"]
    # Enumerate products independently of the three-index recurrence.
    expected = hamming_below(10**18)
    if len(expected) < 8192:
        raise ValueError("Hamming reference bound is too small")
    check_snapshots(binaries)
    print("old array values and a captured prefix survive appends across a chunk boundary")
    for n in (1, 20, 500, 1000):
        for binary in binaries:
            expect(binary, flat_code(program, n), expected[:n])
        print(f"flat: first {n} terms end at {expected[n - 1]}")
    for binary in binaries:
        if not evaluate(binary, flat_code(program, 1500)).startswith("Error Limit "):
            raise ValueError(f"{binary}: expected the flat array to exceed the work budget at 1500")
    print("flat: first 1500 terms exceed the work budget")
    for width, sizes in ((4, (0, 3, 4, 5)), (32, (1500, 1691, 6144)),
                         (64, (20, 1500, 1691, 4096, 6144))):
        for n in sizes:
            for binary in binaries:
                expect(binary, source(width, f"@hamming({n})"), expected[:n])
            print(f"chunks of {width}: first {n} terms end at {expected[n - 1] if n else 'none'}")
    for width in (32, 64):
        for binary in binaries:
            if not evaluate(binary, source(width, "@hamming(8192)")).startswith("Error Limit "):
                raise ValueError(f"{binary}: expected chunks of {width} to exceed work at 8192")
    print("chunks of 32 and 64: first 8192 terms exceed the work budget")


if __name__ == "__main__":
    main()

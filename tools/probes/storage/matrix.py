"""Check matrix shape through chained products and transposition."""

import argparse
from itertools import product
import json
from pathlib import Path
import random

from playgrounds import expect, playgrounds

SCRIPT = Path(__file__).with_name("matrix-shape.hxe").read_text(encoding="utf-8")


def matmul(left, right):
    inner, a = left
    width, b = right
    if inner != len(b):
        return None
    return [width, [[sum(row[k] * b[k][j] for k in range(inner)) for j in range(width)]
                    for row in a]]


def transpose(matrix):
    width, rows = matrix
    return [len(rows), [[row[j] for row in rows] for j in range(width)]]


def check_products(binaries):
    rng = random.Random(170211)

    def matrix(height, width):
        return [width, [[rng.randint(-3, 3) for _ in range(width)] for _ in range(height)]]

    triples = [(matrix(a, b), matrix(b, c), matrix(c, d)) for a, b, c, d in product(range(4), repeat=4)]
    body = """[a,b,c] => {
      @multiply(@check(@a), @check(@b)) as @ab;
      @check(@c) as @right;
      @multiply(@ab, @right) as @abc;
      [@ab, @abc, @transpose(@transpose(@abc)),
       @multiply(@transpose(@right), @transpose(@ab))]
    }"""
    for start in range(0, len(triples), 32):
        batch = triples[start:start + 32]
        source = SCRIPT + f"\nmap({json.dumps(batch)}, {body})"
        wanted = []
        for a, b, c in batch:
            pair = matmul(a, b)
            result = matmul(pair, c)
            wanted.append([pair, result, result, transpose(result)])
        for binary in binaries:
            expect(binary, source, wanted)
    print(f"{len(triples)} chains with dimensions from 0 to 3")


def check_boundaries(binaries):
    invalid = [None, 0, [], [0], [0, [], 1], [None, []], [1.0, []], [-1, []], [2, None],
               [2, [None]], [2, [[1]]], [1, [[1], [2, 3]]], [1, [["2"]]], [1, [[False]]]]
    test = f"\nmap({json.dumps(invalid)}, @check)"
    for binary in binaries:
        expect(binary, SCRIPT + test, [None] * len(invalid))
        expect(binary, SCRIPT + """
          @check([0,[[],[]]]) as @left;
          @check([3,[]]) as @right;
          [@transpose(@left), @transpose(@right), @multiply(@left,@right),
           @multiply(@right,@left), @multiply(@check([1,[[1.5]]]),@check([1,[[2]]]))]
        """, [[2, []], [0, [[], [], []]], [3, [[0, 0, 0], [0, 0, 0]]], None, [1, [[3.0]]]])
    print(f"{len(invalid)} malformed inputs, incompatible dimensions and a mixed numeric product")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--playground", type=Path, action="append", default=[],
                        help="also check a native or WASI playground")
    args = parser.parse_args()
    binaries = playgrounds(parser, args.playground)
    check_products(binaries)
    check_boundaries(binaries)


if __name__ == "__main__":
    main()

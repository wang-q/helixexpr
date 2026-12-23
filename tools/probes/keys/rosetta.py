"""Check four revised selection examples and stable key ordering against independent answers."""

import argparse
from itertools import combinations, product
import json
import os
from pathlib import Path
import random
import re
import subprocess

ROOT = Path(__file__).resolve().parents[3]
PAGES = ROOT / "target/pages"


def evaluate(binary, source):
    command = [binary]
    if binary.suffix == ".wasm":
        command = ["node", "--no-warnings", ROOT / "tools/wasi.mjs", binary]
    result = subprocess.run(command, input=source.encode(), capture_output=True, check=True)
    if result.stderr:
        raise RuntimeError(f"{binary}: {result.stderr!r}")
    return result.stdout.decode().strip()


def expect(binaries, source, wanted):
    # Python equality alone would identify integers with booleans and floats.
    expected = json.dumps(wanted)
    for binary in binaries:
        actual = evaluate(binary, source)
        if not actual.startswith("List\n") or json.dumps(json.loads(actual[5:])) != expected:
            raise ValueError(f"{binary}\n{source}\nexpected {wanted!r}\ngot {actual}")


def longest_increasing(xs):
    # Ties prefer the earliest end, then the earliest predecessor, and so on.
    for size in range(len(xs), 0, -1):
        paths = [idx for idx in combinations(range(len(xs)), size)
                 if all(xs[i] < xs[j] for i, j in zip(idx, idx[1:]))]
        if paths:
            return [xs[i] for i in min(paths, key=lambda idx: idx[::-1])]
    return None


def greatest_sum(xs):
    segments = [[]] + [xs[i:j] for i in range(len(xs)) for j in range(i + 1, len(xs) + 1)]
    best = max(segments, key=sum)
    return [sum(best), best]


def longest_common(pair):
    a, b = pair
    return next((a[i:i + n] for n in range(len(a), 0, -1)
                 for i in range(len(a) - n + 1) if a[i:i + n] in b), None)


def distances(graph):
    infinity = float("inf")
    # Floyd-Warshall keeps distances for all pairs, including unreachable ones.
    d = [[0 if i == j else infinity if x is None else x for j, x in enumerate(row)]
         for i, row in enumerate(graph)]
    for k, i, j in product(range(len(d)), repeat=3):
        d[i][j] = min(d[i][j], d[i][k] + d[k][j])
    return [None if x == infinity else x for x in d[0]] if d else []


def graphs():
    rng = random.Random(39117)
    for _ in range(64):
        g = [[0 if i == j else None for i in range(6)] for j in range(6)]
        for i in range(1, 6):
            for j in range(i):
                if j == i - 1 or rng.random() < 0.5:
                    g[i][j] = g[j][i] = rng.randint(0, 8)
        yield g


def extra_graphs():
    yield []
    yield [[0]]
    yield [[0, 0, None], [0, 0, None], [None, None, 0]]
    yield [[None, 15001, None], [None, None, 4], [None, None, None]]
    rng = random.Random(29171)
    for _ in range(64):
        n = rng.randint(2, 8)
        # Keep the last vertex unreachable. A directed edge may have weight zero.
        yield [[0 if i == j else rng.randint(0, 8)
                if j < n - 1 and rng.random() < 0.4 else None for j in range(n)]
               for i in range(n)]


def tasks():
    arrays = [list(xs) for n in range(7) for xs in product((-1, 0, 1), repeat=n)]
    words = ["".join(xs) for n in range(4) for xs in product("ab", repeat=n)]
    pairs = list(product(words, repeat=2)) + [("abxxcd", "abyycd"), ("中😃a中", "😃a中")]
    yield "lis", "xs", "p => -count(@p)", 2, longest_increasing, arrays
    yield "greatest-subsequence", "xs", "segment => -sum(@segment)", 1, greatest_sum, arrays
    yield "longest-common-substring", "[a,b]", "s => -len(@s)", 1, longest_common, pairs
    yield "dijkstra", "graph", "v => item(@dist,@v)", 1, distances, list(graphs())


def example(chapter, marker):
    notes = (ROOT / f"docs/design/{chapter}.md").read_text(encoding="utf-8")
    blocks = re.findall(r"^```helixexpr\n(.*?)^```", notes, re.M | re.S)
    (match,) = [code for code in blocks if marker in code]
    return match


def split_input(source, param):
    pattern = r" as @\w+;\s*"
    *values, body = re.split(pattern, source, maxsplit=2 if param == "[a,b]" else 1)
    inputs = [json.loads(value) for value in values]
    return (inputs if param == "[a,b]" else inputs[0]), body


def check_cases(binaries, param, body, cases, oracle, size, prefix=""):
    for start in range(0, len(cases), size):
        batch = cases[start:start + size]
        head = "map(" + json.dumps(batch, ensure_ascii=False) + "," + param + "=> {\n"
        expect(binaries, prefix + head + body + "\n})", [oracle(x) for x in batch])


def check_lis_predecessors(binaries, body, cases, size):
    path = ROOT / "tools/probes/storage/lis-predecessors.hxe"
    predecessor = path.read_text(encoding="utf-8")
    check_cases(binaries, "xs", "@lis(@xs)", cases, longest_increasing, size, predecessor)
    for count in (300, 320):
        original = f"range({count}) as @xs;\n" + body
        alternate = predecessor + f"@lis(range({count}))"
        values = list(range(count))
        expect(binaries, original, values)
        if count == 300:
            expect(binaries, alternate, values)
        else:
            for binary in binaries:
                actual = evaluate(binary, alternate)
                if not actual.startswith("Error Limit "):
                    raise ValueError(f"{binary}: expected the 320-entry table to exceed work, got {actual}")
    print(f"lis-predecessors: {len(cases)} cases and increasing inputs of 300 and 320 items")


def check_legacy(current, binaries, sources):
    path = Path(__file__).with_name("selection-sort.hxe")
    _, *parts = re.split(r"^// ([a-z-]+)\s*\n", path.read_text(encoding="utf-8"), flags=re.M)
    originals = dict(zip(parts[::2], parts[1::2], strict=True))
    program = example("collections", "as @pick_by;")
    prelude, stop, _ = program.partition("as @max_by;")
    if not stop:
        raise ValueError("Missing @max_by definition in collections.md")
    prefix = prelude + stop + "\n"
    for name, param, selector, count, oracle, extras in tasks():
        initial, _ = split_input(sources[name], param)
        cases = [initial, *extras]
        size = 15 if name == "dijkstra" else 35
        original = originals[name]
        order = "max_by" if "=> -" in selector else "min_by"
        call = order + "(" + selector.replace("=> -", "=> ") + ")"
        pattern = re.escape("sort_by(" + selector + ")") + r"\s*\| first\(\)"
        candidate, replaced = re.subn(pattern, call, original)
        if replaced != count:
            raise ValueError(f"{name}: expected {count} selections, found {replaced}")
        closure = candidate.replace(call, "@" + call)
        check_cases(current, param, original, cases, oracle, size)
        check_cases(current, param, closure, cases, oracle, size, prefix)
        if binaries:
            check_cases(binaries, param, candidate, cases, oracle, size)
        print(f"{name} with sorting and oracles for min_by/max_by: {len(cases)} cases")
        if name == "greatest-subsequence":
            init = "[-9223372036854775808] as @xs;\n"
            source = init + original
            pos = source.index("-sum(")
            check_error(current, source, "Overflow", pos)
            expect(current, prefix + init + closure, [0, []])
            expect(binaries, init + candidate, [0, []])


def check_error(binaries, source, kind, pos):
    for binary in binaries:
        actual = evaluate(binary, source)
        if actual != f"Error {kind} {pos} {pos + 1}":
            raise ValueError(f"{binary}: expected {kind} at byte {pos}, got {actual}")


def check_order(binaries):
    # Give each equivalence class its own position, independently of host sorting.
    classes = [
        ["null"], ["false"], ["true"], ["-9223372036854775808"], ["-1"],
        ["-0.0", "0"], ["1.0", "1"], ["9007199254740992.0"], ["9007199254740993"],
        ["Inf"], ["NaN"], ['"2"'], ['"中"'], ["[]"], ["[null]"],
        ["[1,NaN]", "[1.0,NaN]"], ['strptime("2024-01-01 00:00","%F %R")'],
    ]
    keys = [(source, rank) for rank, group in enumerate(classes) for source in group]
    tied = [entry for entry in keys if entry[1] in (0, 1, 5, 9, 10, 15, 16)]
    cases = [()] + [(k,) for k in keys] + list(product(keys, repeat=2))
    cases.extend(product(tied, repeat=3))
    # Return only original indices, so NaN and other non-JSON values stay in hxe.
    query = """rows => {
      sort_by(@rows,[id,k]=>@k) | first() | first() as @low;
      sort_by(@rows,[id,k]=>@k) | last() | first() as @high;
      collect_by(@rows,[id,k]=>@k) | sort_by([k,g]=>@k) | last() | last() as @all;
      reduce(@rows,null,(best,row)=>{
        [last(@row),@row] as @entry;
        if(is_null(@best),[@entry],[@entry,@best]) | sort_by([k,r]=>@k) | last()
      }) | last() | first() as @picked;
      [@low,@high,first(first(@all)),@picked,map(@all,[id,k]=>@id)]
    }"""
    for start in range(0, len(cases), 25):
        rows, wanted = [], []
        for row in cases[start:start + 25]:
            rows.append("[" + ",".join(f"[{i},{key}]" for i, (key, _) in enumerate(row)) + "]")
            if not row:
                wanted.append([None] * 5)
                continue
            ranks = [rank for _, rank in row]
            winners = [i for i, rank in enumerate(ranks) if rank == max(ranks)]
            wanted.append([ranks.index(min(ranks)), winners[-1], winners[0], winners[0], winners])
        expect(binaries, "map([" + ",".join(rows) + "]," + query + ")", wanted)
    print(f"key order: {len(cases)} cases")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--playground", type=Path, action="append", default=[],
                        help="also check the existing language on this native or WASI playground")
    parser.add_argument("--compare-sort", action="store_true",
                        help="also check the older examples and their closure replacements")
    parser.add_argument("--candidate", type=Path, action="append", default=[],
                        help="also check a native or WASI playground with min_by and max_by")
    args = parser.parse_args()
    native = ROOT / "target/debug/examples" / ("playground.exe" if os.name == "nt" else "playground")
    current = [native, PAGES / "playground.wasm", *args.playground]
    catalog = PAGES / "catalog.json"
    if not catalog.is_file() or not all(binary.is_file() for binary in [*current, *args.candidate]):
        parser.error("run python3 tools/pages.py first to build the examples and both playgrounds")
    sources = {e["id"]: e["source"] for e in json.loads(catalog.read_bytes())}
    expect(current, example("collections", "as @lead;"), [["B", "05"], ["C", "B", "B", "B"]])
    expect(current, example("collections", "([lo,hi],row)"), [["C", "2"], ["B", "05"]])
    check_order(current)
    for name, param, _, _, oracle, extras in tasks():
        initial, body = split_input(sources[name], param)
        cases = [initial, *extras]
        if name == "dijkstra":
            cases.extend(extra_graphs())
        # One evaluation per batch keeps the workload inside the normal work limit.
        size = 15 if name == "dijkstra" else 35
        check_cases(current, param, body, cases, oracle, size)
        print(f"{name}: {len(cases)} cases")
        if name == "lis":
            check_lis_predecessors(current, body, cases, size)
        if name == "greatest-subsequence":
            init = "[-9223372036854775808] as @xs;\n"
            expect(current, init + body, [0, []])
            source = "[9223372036854775807,1] as @xs;\n" + body
            check_error(current, source, "Overflow", source.index(" + item(") + 1)
            _, linear = split_input(sources["greatest-subsequence-linear"], param)
            check_cases(current, param, linear, cases, oracle, size)
            expect(current, init + linear, [0, []])
            print(f"{name}-linear: {len(cases)} cases, including the same tie rules")
    if args.compare_sort or args.candidate:
        check_legacy(current, args.candidate, sources)


if __name__ == "__main__":
    main()

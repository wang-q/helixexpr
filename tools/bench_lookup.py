"""Compare repeated, sorted, and batched lookups on checked input."""

import argparse
import csv
import json
from pathlib import Path
import random
from statistics import median
import subprocess
import sys

from bench_cases import Case
from bench_rows import check_output, run

ROOT = Path(__file__).resolve().parents[1]
FLIGHTS = ROOT / "docs/data/nyc-flights-2013-01.tsv"
BATCH = (ROOT / "tools/probes/storage/lookup-batch.hxe").read_text(encoding="utf-8")
GROUPS = """
str:split(@1, ",") as @origins;
zip(range(0,count(@origins)), @origins, str:split(@2, ","))
  | group_by([i,o,d] => str:concat(@o, "/", @d))
  | map([route,rows] => [@route, map(@rows, [i,o,d] => @i)]) as @routes;
str:split(@3, ",") as @queries;
"""
BINARY = """
sort_by(@routes, [key,rows] => @key) as @ordered;
((find, key, lo, end) => if(@lo >= @end, null, {
  floor((@lo + @end) / 2) as @mid;
  item(@ordered, @mid) as [@route,@rows];
  if(str:eq(@key,@route), @rows,
    if(str:lt(@key,@route), @find(@find,@key,@lo,@mid), @find(@find,@key,@mid + 1,@end)))
})) as @find;
str(map(@queries, key => @find(@find, @key, 0, count(@ordered))))
"""


def lookup_cases(name, setup, columns, queries, groups):
    data = ("\t".join([*columns, ",".join(queries)]) + "\n").encode()
    expected = json.dumps([groups.get(key) for key in queries], separators=(",", ":"))
    for method, source in (
        ("lookup", "str(map(@queries, k => lookup(@routes,@k)))"),
        ("binary", BINARY),
        ("batch", BATCH + "str(@lookup_batch(@routes,@queries) | map(p=>last(@p)))"),
    ):
        yield Case(f"{name}/{len(queries)}/{method}", setup + source, group=data,
                   expected=(expected + "\n").encode(), stdin=True)


def flight_cases():
    with FLIGHTS.open(encoding="utf-8", newline="") as stream:
        week = [(r["origin"], r["dest"]) for r in csv.DictReader(stream, delimiter="\t")
                if int(r["day"]) <= 7]
    origins, destinations = zip(*week)
    groups = {}
    for i, (origin, dest) in enumerate(week):
        # This encoding is specific to fixed three-letter airport codes.
        if any(len(key) != 3 or not key.isascii() or not key.isalpha() for key in (origin, dest)):
            raise ValueError(f"unexpected airport code: {origin!r}, {dest!r}")
        groups.setdefault(f"{origin}/{dest}", []).append(i)
    rng = random.Random(9321)
    routes = list(groups)
    rng.shuffle(routes)
    pool = ["ZZZ/ZZZ", *routes]
    columns = [",".join(origins), ",".join(destinations)]
    for queries in ([routes[0]], pool[:64], (pool * 3)[:512]):
        yield from lookup_cases("flights", GROUPS, columns, queries, groups)


def synthetic_cases():
    setup = """
str:split(@1, ",") as @keys;
zip(@keys, range(0,count(@keys))) as @routes;
str:split(@2, ",") as @queries;
"""
    rng = random.Random(4023)
    for keys, count in ((256, 256), (1024, 128), (4096, 48)):
        routes = [f"r{i:05}" for i in range(keys)]
        rng.shuffle(routes)
        queries = [rng.choice(routes) if i % 16 else "miss" for i in range(count)]
        groups = {key: i for i, key in enumerate(routes)}
        yield from lookup_cases(f"keys-{keys}", setup, [",".join(routes)], queries, groups)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    default = ROOT / "target/release" / ("hxe.exe" if sys.platform == "win32" else "hxe")
    parser.add_argument("--hxe", type=Path, default=default)
    args = parser.parse_args()
    if not args.hxe.is_file():
        parser.error(f"missing {args.hxe}. Build hxe with cargo build --locked --release --bin hxe")
    tests = [*flight_cases(), *synthetic_cases()]
    commands = {case.name: [args.hxe.resolve(), *case.flags, case.source, "stdin"]
                for case in tests}
    for case in tests:
        check_output(case, {case.name: commands[case.name]}, case.group, 1)
    print("run\tcase\tbytes\tmedian_ms")
    order = tests.copy()
    for trial, seed in enumerate((496, 927), 1):
        samples = {case.name: [] for case in tests}
        rng = random.Random(seed)
        for i in range(24):
            rng.shuffle(order)
            for case in order:
                _, ns = run(commands[case.name], case.group, subprocess.DEVNULL)
                if i >= 3:
                    samples[case.name].append(ns)
        for case in tests:
            print(trial, case.name, len(case.expected), f"{median(samples[case.name]) / 1e6:.3f}", sep="\t")


if __name__ == "__main__":
    main()

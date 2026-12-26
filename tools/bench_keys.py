"""Compare key reuse in stable sorting and counting. Run after a release build of hxe."""

import argparse
from collections import Counter
import csv
from datetime import datetime
import json
from pathlib import Path
import random
import shutil
from statistics import median
import subprocess
import sys
from tempfile import TemporaryDirectory

from bench_cases import Case
from bench_rows import adapt_source, check_output, measure_heap, run, source_replacements

ROOT = Path(__file__).resolve().parents[1]


def cases():
    # Each output contains every original index, so reordered ties are observable.
    with (ROOT / "docs/data/nyc-flights-2013-01.tsv").open(encoding="utf-8", newline="") as stream:
        times = [row["time_hour"] for row in csv.DictReader(stream, delimiter="\t")
                 if int(row["day"]) <= 7]
    data = (",".join(times) + "\n").encode()
    keys = [datetime.fromisoformat(t.replace("Z", "+00:00")).isoformat() for t in times]
    order = sorted(range(len(times)), key=keys.__getitem__)
    indices = ("\t".join(map(str, order)) + "\n").encode()
    counts = list(Counter(keys).items())
    fields = (json.dumps(v, separators=(",", ":")) for v in (order, counts))
    both = ("\t".join(fields) + "\n").encode()

    raw = "range(0,count(@times)) | sort_by(i=>date:parse(item(@times,@i),'%FT%TZ'))"
    parsed = "map(@times,t=>date:parse(@t,'%FT%TZ'))"
    save = parsed + " as @keys; "
    cached = "range(0,count(@keys)) | sort_by(i=>item(@keys,@i))"
    pairs = "zip(@keys,range(0,count(@keys))) | sort() | map([k,i]=>@i)"
    closure = ("((xs,key)=>{map(@xs,@key) as @ks; use=>@use(@xs,@ks)}) as @by; "
               "@by(@times,t=>date:parse(@t,'%FT%TZ')) as @hours; "
               f"[@hours((xs,keys)=>{cached}),@hours((xs,keys)=>frequency(@keys))]")
    for name, source, expected in [
        ("sort", raw, indices),
        ("sort/keys", save + cached, indices),
        ("sort/pairs", save + pairs, indices),
        ("both", f"[{raw},{parsed} | frequency()]", both),
        ("both/keys", save + f"[{cached},frequency(@keys)]", both),
        ("both/pairs", save + f"[{pairs},frequency(@keys)]", both),
        ("both/closure", closure, both),
    ]:
        yield Case(name, "str:split(@1,',') as @times; " + source, group=data, expected=expected, stdin=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    default = ROOT / "target/release" / ("hxe.exe" if sys.platform == "win32" else "hxe")
    parser.add_argument("--hxe", type=Path, default=default)
    parser.add_argument("--heap", action="store_true", help="also measure allocations using heaptrack")
    args = parser.parse_args()
    if not args.hxe.is_file():
        parser.error(f"missing {args.hxe}. Build hxe with cargo build --locked --release --bin hxe")
    if args.heap and not all(map(shutil.which, ("heaptrack", "heaptrack_print"))):
        parser.error("--heap needs heaptrack and heaptrack_print on PATH")
    tests = list(cases())
    exe = args.hxe.resolve()
    replacements = source_replacements(exe)
    commands = {case.name: [exe, *case.flags, adapt_source(case.source, replacements), "stdin"]
                for case in tests}
    for case in tests:
        check_output(case, {case.name: commands[case.name]}, case.group, 1)

    # Interleave variants to reduce the effect of changing machine load.
    print("run\tcase\tbytes\tmedian_ms" + ("\tallocations\tpeak_heap" if args.heap else ""))
    order = tests.copy()
    with TemporaryDirectory(prefix="hxe-keys-") as tmp:
        for trial, seed in enumerate((446, 537), 1):
            rng = random.Random(seed)
            samples = {case.name: [] for case in tests}
            for i in range(34):
                rng.shuffle(order)
                for case in order:
                    _, ns = run(commands[case.name], case.group, subprocess.DEVNULL)
                    if i >= 3:
                        samples[case.name].append(ns)
            for case in tests:
                ms = median(samples[case.name]) / 1e6
                heap = measure_heap(commands[case.name], case.group, Path(tmp)) if args.heap else ()
                print(trial, case.name, len(case.expected), f"{ms:.3f}", *heap, sep="\t")


if __name__ == "__main__":
    main()

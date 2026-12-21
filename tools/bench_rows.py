"""Check hxe output bytes, then measure complete release processes on TSV data."""

import argparse
from pathlib import Path
import random
import statistics
import subprocess
import sys
from tempfile import TemporaryDirectory
import time


def cases():
    # Repeat a small group of rows, including the last newline in each group.
    short = b"42\tabc123\n"
    medium = short[:-1] + b"\t7" * 62 + b"\n"
    wide = short[:-1] + b"\t7" * 1022 + b"\n"
    for width, row, n in [(2, short, 160_000), (64, medium, 50_000), (1024, wide, 16_000)]:
        yield f"column/{width}", n, row, b"43\n", ["-E", "@1+1"]
    yield "whole/1024", 3500, wide, f"{len(wide)-1}\n".encode(), ["-E", "len(@0)"]
    yield "retain/1024", 14_000, wide, wide, ["-fE", "@1==42"]
    yield "discard/1024", 14_000, wide, b"", ["-fE", "@1!=42"]
    bad = short[:-1] + b"\t7" * 1020 + b"\t\xff\t\n"
    decoded = bad.decode("utf-8", errors="replace").encode()
    yield "invalid/skip", 3500, bad, b"43\n", ["-E", "@1+1"]
    yield "invalid/retain", 3500, bad, decoded, ["-fE", "@1==42"]
    yield "invalid/whole", 3500, bad, decoded, ["-E", "@0"]
    pattern = b"^[a-z]+[0-9]+$"
    three = short[:-1] + b"\t" + pattern + b"\n"
    literal = ["-E", f"regex_match(@2,'{pattern.decode()}')"]
    yield "regex/fixed", 14_000, short, b"true\n", literal
    yield "regex/rebind", 7000, short + three, b"true\ntrue\n", literal
    yield "regex/dynamic", 14_000, three, b"true\n", ["-E", "regex_match(@2,@3)"]
    yield "regex/whole", 72_000, short, b"abc123\n", [
        "-E", "regex_extract(@2,'([a-z]+)([0-9]+)')"]
    yield "regex/replace", 72_000, short, b"X\n", [
        "-E", "regex_replace(@2,'([a-z]+)([0-9]+)','X')"]
    labels = b",".join([b"abc12", b"xyz", b"def99", b"465"] * 6)
    yield "regex/traversal", 520, labels + b"\t" + pattern + b"\n", b"12\n", [
        "-E", "len(filter(split(@1,','),x=>regex_match(@x,@2)))"]
    yield "filter/simple", 170_000, short, short, ["-fE", "@1>0"]
    yield "filter/members", 90_000, short, short, [
        "-fE", "contains(['abc123','xyz','foo'],@2)"]
    yield "output/mixed", 120_000, short, b"42\tabc123\t84\t\ttrue\n", [
        "-E", "[@1,@2,@1*2,null,true]"]
    yield "output/nested", 90_000, short, b'42\t[42,"abc123"]\tabc123\n', [
        "-E", "[@1,[@1,@2],@2]"]
    fields = "\t".join(map(str, range(100))) + "\n"
    yield "output/wide", 7000, short, fields.encode(), ["-E", "range(100)"]


def run(exe, args, path, stdout):
    start = time.perf_counter_ns()
    proc = subprocess.run([exe, *args, path], stdout=stdout, stderr=subprocess.PIPE)
    elapsed = (time.perf_counter_ns() - start) / 1e6
    if proc.returncode or proc.stderr:
        raise RuntimeError(f"{exe} {args} exited {proc.returncode}, stderr {proc.stderr!r}")
    return proc.stdout, elapsed


def main():
    default = Path(__file__).resolve().parents[1] / "target" / "release"
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--hxe", type=Path,
                        default=default / ("hxe.exe" if sys.platform == "win32" else "hxe"))
    parser.add_argument("--baseline", type=Path, help="also check and time this binary")
    parser.add_argument("--rounds", type=int, default=7)
    opts = parser.parse_args()
    if opts.rounds < 1:
        parser.error("--rounds must be positive")
    binaries = {"current": opts.hxe.resolve()}
    if opts.baseline:
        binaries = {"baseline": opts.baseline.resolve(), **binaries}
    for path in binaries.values():
        if not path.is_file():
            parser.error(f"missing executable {path}")
    rng = random.Random(405)
    print("case", "rows", *(f"{name}_median_ms" for name in binaries), sep="\t")
    with TemporaryDirectory() as folder:
        path = Path(folder) / "input.tsv"
        for name, repeats, group, expected, args in cases():
            path.write_bytes(group * repeats)
            for exe in binaries.values():
                data, _ = run(exe, args, path, subprocess.PIPE)
                if data != expected * repeats:
                    raise RuntimeError(f"Unexpected output from {exe} on {name}")
                del data
            samples = {key: [] for key in binaries}
            order = list(binaries)
            for _ in range(opts.rounds):
                rng.shuffle(order)
                for key in order:
                    _, ms = run(binaries[key], args, path, subprocess.DEVNULL)
                    samples[key].append(ms)
            medians = (f"{statistics.median(times):.3f}" for times in samples.values())
            print(name, repeats * group.count(b"\n"), *medians, sep="\t", flush=True)


if __name__ == "__main__":
    main()

"""Check hxe output bytes, then measure process time or allocations."""

import argparse
from contextlib import nullcontext
import csv
from fnmatch import fnmatchcase
from hashlib import sha256
import os
from pathlib import Path
import random
import shutil
import statistics
import subprocess
import sys
from tempfile import TemporaryDirectory
import time

from bench_cases import Case, heap_cases, matrix_cases

HISTORICAL_MATRIX_SIZE = 185


def sequences():
    # Keep the consumers, saved lists, and unrelated controls in the same build.
    row = b"alpha12\tabc123\n"
    yield "range/sum", 2600, row, b"499500\n", ["-E", "sum(range(0,1000))"]
    yield "range/saved", 4200, row, b"249.5\n", ["-E", "range(0,500) as @x; mean(@x)"]
    yield "callback/identity", 1500, row, b"1000\n", [
        "-E", "count(map(range(0,1000),x=>@x))"]
    yield "callback/all", 3000, row, b"199\n", [
        "-E", "last(filter(range(0,200),x=>true))"]
    yield "callback/half", 2700, row, b"64\n", [
        "-E", "count(filter(range(0,128),x=>@x%2==0))"]
    yield "concat/small", 30_000, row, b"1\t2\t3\t4\n", ["-E", "concat([1,2],[3,4])"]
    yield "concat/reduce", 520, row, b"100\n", [
        "-E", "len(reduce(range(0,100),[],(a,i)=>concat(@a,[@i])))"]
    yield "concat/scan", 490, row, b"90\n", [
        "-E", "len(scan(range(0,90),[],(a,i)=>concat(@a,[@i])))"]
    pieces = b"a,b,c,d,e,f\n"
    yield "split/direct", 18_000, pieces, b"6\n", ["-E", "len(str:split(@1,','))"]
    yield "split/saved", 18_000, pieces, b"6\n", [
        "-E", "str:split(@1,',') as @v; len(@v)"]
    yield "split/output", 14_000, pieces, b"a\tb\tc\td\te\tf\n", ["-E", "str:split(@1,',')"]
    yield "split/count", 4000, b"abc1," * 127 + b"abc1\n", b"128\n", [
        "-E", "len(str:split(@1,','))"]
    yield "split/last", 220, b"abc1," * 4095 + b"last\n", b"last\n", [
        "-E", "last(str:split(@1,','))"]
    yield "split/scalars", 1800, "Aé中🦊".encode() * 150 + b"\n", b"600\n", [
        "-E", "len(str:split(@1,''))"]
    yield "control/unicode", 480, "中😄Ωa".encode() * 2000 + b"\n", b"4700\n", [
        "-E", "str:len(str:substr(@1,1000,length=4700))"]
    yield "control/text", 75_000, b"42\t-123.5\tword\n", b"a42-123.5\n", [
        "-E", "str:concat('a',str(@1),str(@2))"]
    date = b"2026-03-12T09:21:43+07:00\t%Y-%m-%dT%H:%M:%S%:z\t86400\n"
    yield "control/date", 26_000, date, b"2026-03-12T02:21:43+00:00\n", [
        "-E", "date:parse(@1,@2)"]


def cases():
    # Repeat a small group of rows, including the last newline in each group.
    short = b"42\tabc123\n"
    medium = short[:-1] + b"\t7" * 62 + b"\n"
    wide = short[:-1] + b"\t7" * 1022 + b"\n"
    for width, row, n in [(2, short, 160_000), (64, medium, 50_000), (1024, wide, 16_000)]:
        yield f"column/{width}", n, row, b"43\n", ["-E", "@1+1"]
    yield "whole/1024", 3500, wide, f"{len(wide)-1}\n".encode(), ["-E", "str:len(@0)"]
    yield "retain/1024", 14_000, wide, wide, ["-fE", "@1==42"]
    yield "discard/1024", 14_000, wide, b"", ["-fE", "@1!=42"]
    bad = short[:-1] + b"\t7" * 1020 + b"\t\xff\t\n"
    decoded = bad.decode("utf-8", errors="replace").encode()
    yield "invalid/skip", 3500, bad, b"43\n", ["-E", "@1+1"]
    yield "invalid/retain", 3500, bad, decoded, ["-fE", "@1==42"]
    yield "invalid/whole", 3500, bad, decoded, ["-E", "@0"]
    pattern = b"^[a-z]+[0-9]+$"
    three = short[:-1] + b"\t" + pattern + b"\n"
    literal = ["-E", f"str:regex_match(@2,'{pattern.decode()}')"]
    yield "regex/fixed", 14_000, short, b"true\n", literal
    yield "regex/rebind", 7000, short + three, b"true\ntrue\n", literal
    yield "regex/dynamic", 14_000, three, b"true\n", ["-E", "str:regex_match(@2,@3)"]
    yield "regex/whole", 72_000, short, b"abc123\n", [
        "-E", "str:regex_extract(@2,'([a-z]+)([0-9]+)')"]
    yield "regex/replace", 72_000, short, b"X\n", [
        "-E", "str:regex_replace(@2,'([a-z]+)([0-9]+)','X')"]
    labels = b",".join([b"abc12", b"xyz", b"def99", b"465"] * 6)
    yield "regex/traversal", 520, labels + b"\t" + pattern + b"\n", b"12\n", [
        "-E", "len(filter(str:split(@1,','),x=>str:regex_match(@x,@2)))"]
    yield "filter/simple", 170_000, short, short, ["-fE", "@1>0"]
    yield "filter/members", 90_000, short, short, [
        "-fE", "contains(['abc123','xyz','foo'],@2)"]
    yield "output/mixed", 120_000, short, b"42\tabc123\t84\t\ttrue\n", [
        "-E", "[@1,@2,@1*2,null,true]"]
    yield "output/nested", 90_000, short, b'42\t[42,"abc123"]\tabc123\n', [
        "-E", "[@1,[@1,@2],@2]"]
    fields = "\t".join(map(str, range(100))) + "\n"
    yield "output/wide", 7000, short, fields.encode(), ["-E", "range(0,100)"]
    yield from sequences()


def run(command, data, stdout):
    start = time.perf_counter_ns()
    proc = subprocess.run(command, input=data, stdin=subprocess.DEVNULL if data is None else None,
                          stdout=stdout, stderr=subprocess.PIPE)
    elapsed = time.perf_counter_ns() - start
    if proc.returncode or proc.stderr:
        raise RuntimeError(f"{command[0]} exited {proc.returncode}, stderr {proc.stderr[:500]!r}")
    return proc.stdout, elapsed


def source_replacements(exe):
    # Probe each binary outside the timed run. Historical comparisons can
    # involve two older revisions with different syntax and function names.
    def accepts(source, expected):
        proc = subprocess.run([exe, "-E", source], capture_output=True, check=False)
        return proc.returncode == 0 and proc.stdout == expected

    replacements = []
    if accepts("range(0,2,1)", b"0\t1\n"):
        replacements.extend((f",{name}=", ",") for name in ("step", "length", "end"))
    if not accepts("str:take('abc',1)", b"a\n"):
        replacements.extend((f"str:{name}(", f"{name}(") for name in ("take", "drop", "concat"))
    if not accepts("str:upper('a')", b"A\n"):
        # Keep regex literal spans identical in --inspect output.
        replacements.extend((f"str:{name}(", f"    {name}(") for name in (
            "regex_extract", "regex_match", "regex_replace", "replace", "split",
            "substr", "truncate", "upper",
        ))
    if not accepts("str:len('ab')", b"2\n"):
        replacements.append(("str:len(", "char_len("))
    if not accepts("str:eq('a','a')", b"true\n"):
        replacements.extend([
            ('str:eq(@origin,"JFK")', '@origin eq "JFK"'),
            ('str:eq(@color,"D")', '@color eq "D"'),
        ])
    if not accepts("date:format(date:parse('0','%s'),'%F')", b"1970-01-01\n"):
        # Legacy strftime reads RFC 3339 columns directly. Handle those
        # before renaming calls that format an already parsed datetime.
        replacements.extend(
            (f"date:format(date:from_rfc3339({column}),", f"strftime({column},")
            for column in ("@1", "@time_hour")
        )
        replacements.extend([("date:parse(", "strptime("), ("date:format(", "strftime(")])
    return replacements


def adapt_source(source, replacements):
    for current, old in replacements:
        source = source.replace(current, old)
    return source


def prepare(case, directory, tables):
    source = case.source
    if "-F" in case.flags:
        script = directory / "input.hxe"
        script.write_bytes(source.encode("utf-8"))
        source = script
    args = [*case.flags, source]
    if case.table:
        path, rows = tables[case.table]
        return [*args, path], None, rows
    if case.group is None:
        return args, None, 0
    data = case.group * case.repeats
    rows = case.group.count(b"\n") * case.repeats
    if case.stdin:
        return [*args, "stdin"], data, rows
    path = directory / "input.tsv"
    path.write_bytes(data)
    return [*args, path], None, rows


def check_output(case, commands, data, rows):
    expected = case.expected * case.repeats if case.expected is not None else None
    reference = "the independent expectation"
    for tag, command in commands.items():
        answer, _ = run(command, data, subprocess.PIPE)
        if expected is not None and answer != expected:
            offset = next((i for i, (a, b) in enumerate(zip(answer, expected)) if a != b),
                          min(len(answer), len(expected)))
            raise RuntimeError(f"{tag} output differs from {reference} at byte {offset}: "
                               f"{answer[offset:offset + 50]!r} != {expected[offset:offset + 50]!r} "
                               f"({len(answer)} vs {len(expected)} bytes)")
        expected = answer
        reference = tag
    if case.expected is None and rows and "-fE" not in case.flags:
        actual = answer.count(b"\n")
        wanted = rows + int("-H" in case.flags)
        if actual != wanted:
            raise RuntimeError(f"{case.name}: got {actual} output lines, expected {wanted}")
    return len(answer), sha256(answer).hexdigest()


HEAP_STATS = ("calls to allocation functions", "peak heap memory consumption")


def measure_heap(command, data, directory):
    prefix = directory / "heap"
    env = {**os.environ, "LC_ALL": "C", "DEBUGINFOD_URLS": ""}
    subprocess.run(["heaptrack", "-o", prefix, *command], input=data,
                   stdin=subprocess.DEVNULL if data is None else None, env=env,
                   capture_output=True, check=True, timeout=120)
    records = list(directory.glob("heap.*"))
    if len(records) != 1:
        raise RuntimeError(f"Expected one heaptrack record, found {len(records)}")
    record = records[0]
    report = subprocess.check_output(["heaptrack_print", "-f", record],
                                     text=True, env=env, timeout=120)
    record.unlink()
    stats = dict(line.strip().split(": ", 1) for line in report.splitlines() if ": " in line)
    if not all(stats.get(key) for key in HEAP_STATS):
        raise RuntimeError("Missing heaptrack summary counters")
    calls = stats[HEAP_STATS[0]].split()[0]
    return calls, stats[HEAP_STATS[1]]


def measure_time(commands, data, rounds, rng, samples, case, rows, size, digest, matrix):
    times = {key: [] for key in commands}
    order = list(commands)
    for round_number in range(1, rounds + 1):
        rng.shuffle(order)
        for position, key in enumerate(order):
            _, ns = run(commands[key], data, subprocess.DEVNULL)
            times[key].append(ns)
            if samples:
                samples.writerow((case.name, key, round_number, position, rows, ns, size, digest))
        if matrix:
            # Keep the sampling order of the historical matrix.
            order = list(commands)
    return [f"{statistics.median(values) / 1e6:.3f}" for values in times.values()]


def main():
    root = Path(__file__).resolve().parents[1]
    default = root / "target" / "release"
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--hxe", type=Path,
                        default=default / ("hxe.exe" if sys.platform == "win32" else "hxe"))
    parser.add_argument("--baseline", type=Path, help="also check and time this binary")
    parser.add_argument("--rounds", type=int, default=7, help="timing rounds for each case")
    parser.add_argument("--suite", choices=("rows", "matrix", "heap"), default="rows",
                        help="independent row expectations, cross-version matrix, or heaptrack")
    parser.add_argument("--case", action="append", default=[], metavar="GLOB",
                        help="select matching cases and repeat to include more")
    parser.add_argument("--list", action="store_true", help="list case names without running hxe")
    parser.add_argument("--diamonds", type=Path,
                        help=f"run the original {HISTORICAL_MATRIX_SIZE}-case matrix with this diamonds TSV")
    parser.add_argument("--check-only", action="store_true", help="compare bytes and report hashes")
    parser.add_argument("--samples", type=Path, help="save timing samples to a new CSV file")
    opts = parser.parse_args()
    if opts.rounds < 1:
        parser.error("--rounds must be positive")
    if opts.diamonds is not None and opts.suite != "matrix":
        parser.error("--diamonds requires --suite matrix")
    if opts.samples is not None and (opts.suite == "heap" or opts.check_only or opts.list):
        parser.error("--samples requires a timed run")
    if opts.suite == "matrix":
        workloads = list(matrix_cases(historical=opts.diamonds is not None))
        # Check the full historical selection before applying any --case filters.
        if opts.diamonds is not None and len(workloads) != HISTORICAL_MATRIX_SIZE:
            raise RuntimeError(f"Expected {HISTORICAL_MATRIX_SIZE} historical cases, found {len(workloads)}")
    elif opts.suite == "heap":
        workloads = heap_cases()
    else:
        workloads = (Case(name, args[-1], tuple(args[:-1]), group, repeats, expected)
                     for name, repeats, group, expected, args in cases())
    available = [case for case in workloads
                 if not opts.case or any(fnmatchcase(case.name, pattern) for pattern in opts.case)]
    names = {case.name for case in available}
    if len(names) != len(available):
        raise RuntimeError("Duplicate benchmark case name")
    for pattern in opts.case:
        if not any(fnmatchcase(name, pattern) for name in names):
            parser.error(f"no available case matches {pattern!r}. See --list and --diamonds.")
    if opts.list:
        print(*(case.name for case in available), sep="\n")
        return
    if opts.suite == "matrix" and opts.baseline is None:
        parser.error("--suite matrix requires --baseline for output comparison")
    if opts.suite == "heap" and not opts.check_only:
        for program in ("heaptrack", "heaptrack_print"):
            if shutil.which(program) is None:
                parser.error(f"--suite heap needs {program} on PATH")
    paths = {
        "diamonds": opts.diamonds or root / "docs/data/diamonds.tsv",
        "flights": root / "docs/data/nyc-flights-2013-01.tsv",
    }
    tables = {}
    for name in dict.fromkeys(case.table for case in available if case.table):
        path = paths[name].resolve()
        if not path.is_file():
            parser.error(f"missing TSV file {path}")
        with path.open("rb") as file:
            rows = sum(1 for _ in file) - 1
        if rows < 1:
            parser.error(f"{path} must contain a header and at least one record")
        tables[name] = path, rows
    binaries = {"current": opts.hxe.resolve()}
    if opts.baseline:
        binaries = {"baseline": opts.baseline.resolve(), **binaries}
    for path in binaries.values():
        if not path.is_file():
            parser.error(f"missing executable {path}")
    replacements = {tag: source_replacements(exe) for tag, exe in binaries.items()}
    rng = random.Random(182337 if opts.suite == "matrix" else 405)
    if opts.check_only:
        headings = ("bytes", "sha256")
    elif opts.suite == "heap":
        headings = ("variant", "allocation_calls", "peak_heap", "bytes", "sha256")
    else:
        headings = tuple(f"{name}_median_ms" for name in binaries)
    records = (opts.samples.open("x", newline="", encoding="utf-8") if opts.samples
               else nullcontext())
    with TemporaryDirectory(prefix="hxe-bench-") as folder, records as file:
        directory = Path(folder)
        writer = csv.writer(file) if file else None
        if writer:
            writer.writerow(("case", "variant", "round", "position", "rows", "ns", "bytes", "sha256"))
        print("case", "rows", *headings, sep="\t", flush=True)
        for case in available:
            args, data, rows = prepare(case, directory, tables)
            commands = {tag: [exe, *args] for tag, exe in binaries.items()}
            if "-F" not in case.flags:
                for tag, command in commands.items():
                    command[1 + len(case.flags)] = adapt_source(case.source, replacements[tag])
            try:
                size, digest = check_output(case, commands, data, rows)
                if opts.check_only:
                    result = [(size, digest)]
                elif opts.suite == "heap":
                    result = [(tag, *measure_heap(command, data, directory), size, digest)
                              for tag, command in commands.items()]
                else:
                    result = [measure_time(commands, data, opts.rounds, rng, writer,
                                           case, rows, size, digest, opts.suite == "matrix")]
            except (OSError, subprocess.SubprocessError, RuntimeError) as error:
                raise SystemExit(f"{case.name}: {error}") from error
            for fields in result:
                print(case.name, rows, *fields, sep="\t", flush=True)


if __name__ == "__main__":
    main()

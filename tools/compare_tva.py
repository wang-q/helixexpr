"""Compare the CLI against TVA 5cd509f. See docs/maintenance/test-sources.md."""

import argparse
from collections import namedtuple
import gzip
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

Case = namedtuple("Case", "args data dest expected", defaults=(b"", None, None))


def diagnostic(stderr):
    # Compare categories across the two diagnostic formats. Unknown failures
    # must be inspected, even if both commands have the same exit status.
    for category, markers in [
        ("syntax", (b"Failed to parse expression", b"Syntax at bytes")),
        ("bounds", (b"Column index ", b"Bounds at bytes")),
        ("column", (b"Column '", b"UnknownName at bytes")),
        ("header", (b"Incompatible header",)),
        ("width", (b"Row width differs",)),
        ("target", (b"mutate target column", b"Unknown mutation target", b"Missing mutation field")),
        ("missing_header", (b"Missing header for mutation target",)),
        ("type", (b"Type error:", b"Type at bytes")),
        ("delimiter", (b"delimiter must be", b"Expected a single-byte delimiter")),
        ("open", (b"No such file or directory", b"os error 2")),
    ]:
        if any(marker in stderr for marker in markers):
            return category
    raise RuntimeError(f"Unclassified error: {stderr!r}")


def run(cmd, data, dest):
    if dest is not None:
        dest.unlink(missing_ok=True)
        cmd = [*cmd, "-o", str(dest)]
    proc = subprocess.run(cmd, input=data, capture_output=True, timeout=10)
    if proc.returncode not in (0, 1):
        raise RuntimeError(f"{cmd}: {proc.returncode}: {proc.stderr!r}")
    result = dest.read_bytes() if dest and dest.exists() else None
    status = diagnostic(proc.stderr) if proc.returncode else proc.stderr
    return proc.returncode, proc.stdout, result, status


def appended_empty_field(header, rows):
    return (
        (0, header + rows, None, b""),
        (0, header + rows.replace(b"\n\n", b"\n\t\n"), None, b""),
    )


MISSING_MUTATION_HEADER = ((0, b"", None, b""), (1, b"", None, "missing_header"))


def expressions():
    empty_labels = {
        "@0": b"@0", "@0 as @x": b"x", "@0 as @z; @z": b"z",
        'if(true,@0,"")': b'if(true, @0, "")',
    }
    inputs = [
        ([], b""),
        (["-r", "1,2", "-n", "x,y"], b""),
        (["-H", "stdin"], b"x\ty\n1\t2\n"),
        (["-H", "stdin"], b"x\ty\n\xff\t02\n"),
        (["-H", "stdin"], b"x\ty\n1\n\n3\t4\n"),
    ]
    for opts, data in inputs:
        for mode in "efaus":
            for expr in [
                "@0", "@0 as @x", "[@0,@1]", "@0 as @z; @z", 'if(true,@0,"")',
                "@1", "@2", "@x", "@y", "true", "null", "[1,2]", "[]",
                "[[1,2],3]", '["a","b"]', r'"a\tb"', r'"a\nb"', "@__file",
                "@__index", "default(@__sum,0)+1 as @__sum", "@1+1", "print(1); 2",
            ]:
                if mode == "u":
                    expr += " as @x"
                expected = None
                if data == b"x\ty\n1\n\n3\t4\n" and mode == "a" and expr in empty_labels:
                    expected = appended_empty_field(
                        b"x\ty\t" + empty_labels[expr] + b"\n",
                        b"1\t1\n\n3\t4\t3\t4\n",
                    )
                yield Case([*opts, "-m", mode, "-E", expr], data, expected=expected)


def files(root):
    a, b = root / "a", root / "b"
    for left, right in [
        (b"x\ty\n1\t02\n", b"y\tx\n3\t4"),
        (b"x\tx\ty\n1\t2\t3", b"x\ty\tx\n4\t5\t6"),
        (b"x\ty\n1\t2", b"x\tz\n3\t4"),
        (b"x\ty\n1\t2", None),
        (b"x\ty\n", b""),
        (b"", b""),
        (b"\nx\ty\n\n1\t2\n", b"\n"),
        (b"x\ty\n1\t2", b"y\tx\n3"),
        (b"x\ty\n1\t2", b"x\ty\n003\t4\t5"),
        (b"x\ty\n\t\n\t2\n3\t", b"x\ty\n4\t5\n"),
        (b"__index\ty\n1\t2", b"__index\ty\n3\t4"),
        (b"x\ty\r\n1\t2\r\n", b"y\tx\r\n4\t3\r\n"),
    ]:
        a.write_bytes(left)
        if right is None:
            b.unlink(missing_ok=True)
        else:
            b.write_bytes(right)
        for mode in "efasu":
            for expr in ["@1", "@2", "@0", "@x", "@y", "@__index", "[@1,@2]",
                         "true", "@1 as @z; @z", "if(true,1,@3)"]:
                expected = None
                if mode == "u":
                    if left == right == b"":
                        expected = MISSING_MUTATION_HEADER
                    elif left in (b"\nx\ty\n\n1\t2\n", b"__index\ty\n1\t2"):
                        reason = "target"
                        if expr == "@x" or (expr == "@y" and left.startswith(b"\n")):
                            reason = "column"
                        elif expr == "if(true,1,@3)":
                            reason = "bounds"
                        written = left.split(b"\n", 1)[0] + b"\n"
                        expected = ((1, written, None, reason), (1, b"", None, "target"))
                    elif right == b"y\tx\n3":
                        differing_errors = {
                            "@2": (b"2\t2\n", "bounds"),
                            "@x": (b"1\t2\n", "column"),
                            "[@1,@2]": (b"1\t2\t2\n", "bounds"),
                        }
                        if expr in differing_errors:
                            row, reason = differing_errors[expr]
                            written = b"x\ty\n" + row
                            expected = ((1, written, None, reason), (1, written, None, "target"))
                    expr += " as @x"
                elif mode == "a" and expr == "@0" and left == b"\nx\ty\n\n1\t2\n":
                    expected = appended_empty_field(b"\t@0\n", b"x\ty\tx\ty\n\n1\t2\t1\t2\n")
                yield Case(["-H", "-m", mode, "-E", expr, str(a), str(b)], expected=expected)


def redirected(root):
    script = root / "script.hxe"
    script.write_bytes(b"print(@1); @1 as @x\n")
    data = root / "data.tsv.gz"
    data.write_bytes(gzip.compress(b"x\ty\n1\t2\n") + gzip.compress(b"3\t04\n"))
    for mode in "efasu":
        for opts, stdin in [
            (["-H", str(data)], b""),
            (["-H", "-d", ",", "stdin"], b"x,y\n1,2\n"),
            (["-H", "stdin", "stdin"], b"x\ty\n1\t2\n"),
            (["-n", "x,y", "-r", "1,2", str(data)], b""),
            (["-E", "print(7); 8 as @x"], b""),
        ]:
            yield Case(["-m", mode, "-F", str(script), *opts], stdin, root / "out")


def boundaries():
    for name in ("__index", "__file", "__sum", "__x"):
        for quote in ("'", '"'):
            expr = f"@{quote}{name}{quote}"
            for header in (name, "other"):
                yield Case(["-H", "-E", expr, "stdin"], f"{header}\n41\n".encode())
            yield Case(["-n", name, "-r", "41", "-E", expr])
    for delim in ("", "::", "中", "\r", "\n", "\\t", ","):
        for opts in ([], ["-r", "1,2"], ["stdin"]):
            yield Case(["-d", delim, "-E", "1", *opts], b"a\tb\n")
    for delim in ("\r", "\n"):
        for data in (b"", b"\n", b"a\nb", b"a\nb\n", b"a\rb\r\nc\td\n", b"a\r"):
            yield Case(["-d", delim, "-E", "[@__index,@0]", "stdin"], data)
    yield Case(["-m", "u", "-E", "print(1) as @x", "stdin"], expected=MISSING_MUTATION_HEADER)
    for opts, data, before in [
        (["stdin"], b"x\n", b"1\n"),
        (["-r", "1"], b"", b"1\n"),
        (["-n", "y", "-r", "1"], b"", b"1\n"),
        (["-H", "stdin"], b"y\n1\n", b"1\ny\n"),
        (["-H", "stdin"], b"y\n", b"y\n"),
    ]:
        old = (0, before, None, b"") if data == b"y\n" else (1, before, None, "target")
        yield Case(
            ["-m", "u", "-E", "print(1) as @x", *opts], data,
            expected=(old, (1, b"", None, "target")),
        )
    yield Case(
        ["-m", "u", "-n", "a,x", "-r", "1", "-E", "print(8) as @x"],
        expected=((0, b"8\n1\n", None, b""), (1, b"", None, "target")),
    )
    yield Case(
        ["-E", "[pow(2,60),1e20,-0.0]"],
        expected=(
            (0, b"1152921504606847000\t100000000000000000000\t-0\n", None, b""),
            (0, b"1.152921504606847e18\t1e20\t-0.0\n", None, b""),
        ),
    )
    for expr in ("3 as @a as @b", "3 as @a | abs() as @b", "(3 as @a) as @b",
                 "3 as @a; @a as @b", '7 as @__sum; [@__sum,@"__sum",@2]'):
        yield Case(["-H", "-E", expr, "stdin"], b"x\t__sum\n1\t42\n")


def combinations(root):
    for expr in ('@""', "@''"):
        for opts, data in [
            (["stdin"], b"1\n"),
            (["-H", "stdin"], b"x\n1\t2\n"),
            (["-H", "stdin"], b"x\t\n1\t2\n"),
            (["-r", "1,2", "-n", "x"], b""),
            (["-r", "1,2", "-n", "x,"], b""),
        ]:
            yield Case(["-E", expr, *opts], data)
    for expr in ["@1 as @x + 1", "@1 as @x > 0", "@1 as @x.upper()",
                 "@1 | abs() + 1", "(@1 as @x) + 1", "(@1 | abs()) + 1",
                 "@1 as @x | abs()", "print(1); @2", "print(1); @x"]:
        yield Case(["-E", expr, "stdin"], b"1\n")
    a, b = root / "a", root / "b"
    a.write_bytes(b"x\ty\n1\t2\n")
    for right in [b"y\tz\n3\t4\n", b"y\tx\n3\n", b"y\tx\n3\t4\n"]:
        b.write_bytes(right)
        for dest in (None, root / "out"):
            expected = None
            if right == b"y\tx\n3\n":
                written = b"x\ty\n1\t2\n"
                result = written if dest else None
                following = b"" if dest else written
                expected = (
                    (1, b"1\n3\n" + following, result, "target"),
                    (1, b"1\n" + following, result, "target"),
                )
            yield Case(
                ["-H", "-m", "u", "-E", "print(@1); @1 as @x", str(a), str(b)],
                dest=dest, expected=expected,
            )


def language_difference(args, old, new):
    # Session binds the entire program before executing the first print.
    if args[1] in ("print(1); @2", "print(1); @x"):
        reason = "bounds" if args[1].endswith("@2") else "column"
        return old == (1, b"1\n", None, reason) and new == (1, b"", None, reason)
    # Only the compact nested-list representation may differ.
    if args[-1] not in ("[[1,2],3]", "[[1,2],3] as @x"):
        return False
    text = old[1].replace(b"[Int(1), Int(2)]", b"[1,2]")
    return old[0] == 0 and not old[3] and text != old[1] and new == (0, text, None, b"")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--tva", default="tva")
    parser.add_argument("--hxe", default="target/debug/hxe")
    opts = parser.parse_args()
    failed = 0
    with TemporaryDirectory() as tmp:
        root = Path(tmp)
        for name, group in [("expressions", expressions()), ("files", files(root)),
                            ("redirected", redirected(root)), ("boundaries", boundaries()),
                            ("combinations", combinations(root))]:
            success = errors = known = 0
            for args, data, dest, expected in group:
                old = run([opts.tva, "expr", *args], data, dest)
                new = run([opts.hxe, *args], data, dest)
                if expected is not None and (old, new) == expected:
                    known += 1
                elif expected is not None:
                    failed += 1
                    print(f"{args} stdin={data!r} TVA={old!r} hxe={new!r} expected={expected!r}")
                elif old == new:
                    if old[0]:
                        errors += 1
                    else:
                        success += 1
                elif language_difference(args, old, new):
                    known += 1
                else:
                    failed += 1
                    print(f"{args} stdin={data!r} TVA={old!r} hxe={new!r}")
            print(f"{name}: {success} matching successes, {errors} matching failures, {known} expected differences")
    if failed:
        raise SystemExit(f"{failed} unexpected differences")


if __name__ == "__main__":
    main()

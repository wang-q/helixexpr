"""Compare the CLI against TVA 5cd509f. See docs/TVA.md."""

import argparse
import gzip
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory


def run(cmd, data, dest):
    if dest is not None:
        dest.unlink(missing_ok=True)
        cmd = [*cmd, "-o", str(dest)]
    proc = subprocess.run(cmd, input=data, capture_output=True, timeout=10)
    if proc.returncode not in (0, 1):
        raise RuntimeError(f"{cmd}: {proc.returncode}: {proc.stderr!r}")
    return proc.returncode, proc.stdout, dest.read_bytes() if dest else None


def expressions():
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
                yield [*opts, "-m", mode, "-E", expr], data, None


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
                if mode == "u":
                    expr += " as @x"
                yield ["-H", "-m", mode, "-E", expr, str(a), str(b)], b"", None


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
            yield ["-m", mode, "-F", str(script), *opts], stdin, root / "out"


def boundaries():
    for name in ("__index", "__file", "__sum", "__x"):
        for quote in ("'", '"'):
            expr = f"@{quote}{name}{quote}"
            for header in (name, "other"):
                yield ["-H", "-E", expr, "stdin"], f"{header}\n41\n".encode(), None
            yield ["-n", name, "-r", "41", "-E", expr], b"", None
    for delim in ("", "::", "中", "\r", "\n", "\\t", ","):
        for opts in ([], ["-r", "1,2"], ["stdin"]):
            yield ["-d", delim, "-E", "1", *opts], b"a\tb\n", None
    for delim in ("\r", "\n"):
        for data in (b"", b"\n", b"a\nb", b"a\nb\n", b"a\rb\r\nc\td\n", b"a\r"):
            yield ["-d", delim, "-E", "[@__index,@0]", "stdin"], data, None
    for opts, data in [(["stdin"], b""), (["stdin"], b"x\n"), (["-r", "1"], b""),
                       (["-n", "y", "-r", "1"], b""), (["-H", "stdin"], b"y\n1\n")]:
        yield ["-m", "u", "-E", "print(1) as @x", *opts], data, None
    for expr in ("3 as @a as @b", "3 as @a | abs() as @b", "(3 as @a) as @b",
                 "3 as @a; @a as @b", '7 as @__sum; [@__sum,@"__sum",@2]'):
        yield ["-H", "-E", expr, "stdin"], b"x\t__sum\n1\t42\n", None


def language_difference(args, old, new):
    # Only the compact nested-list representation may differ.
    if args[-1] not in ("[[1,2],3]", "[[1,2],3] as @x"):
        return False
    text = old[1].replace(b"[Int(1), Int(2)]", b"[1,2]")
    return old[0] == 0 and text != old[1] and new == (0, text, None)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--tva", default="tva")
    parser.add_argument("--hxe", default="target/debug/hxe")
    opts = parser.parse_args()
    failed = 0
    with TemporaryDirectory() as tmp:
        root = Path(tmp)
        for name, group in [("expressions", expressions()), ("files", files(root)),
                            ("redirected", redirected(root)), ("boundaries", boundaries())]:
            equal = known = 0
            for args, data, dest in group:
                old = run([opts.tva, "expr", *args], data, dest)
                new = run([opts.hxe, *args], data, dest)
                if old == new:
                    equal += 1
                elif language_difference(args, old, new):
                    known += 1
                else:
                    failed += 1
                    print(f"{args} stdin={data!r} TVA={old!r} hxe={new!r}")
            print(f"{name}: {equal} identical, {known} language differences")
    if failed:
        raise SystemExit(f"{failed} unexpected differences")


if __name__ == "__main__":
    main()

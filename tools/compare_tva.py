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


def language_difference(args, data, old, new):
    # Check exact outputs for both languages, including errors after a header.
    expr = args[-1]
    if expr in ("[[1,2],3]", "[[1,2],3] as @x"):
        text = old[1].replace(b"[Int(1), Int(2)]", b"[1,2]")
        return old[0] == 0 and text != old[1] and new == (0, text, None)
    if old != (1, b"", None):
        return False
    if expr == "@0 as @x as @x":
        if data:
            rows = data.decode(errors="replace").splitlines()[1:]
            text = "x\ty\n" + "".join(row + row[len(row.split("\t")[0]):] + "\n"
                                       for row in rows)
        else:
            text = "1\t2\t2\n" if "-r" in args else "\n"
        return new == (0, text.encode(), None)
    if expr == "default(@__sum,0)+1 as @__sum as @x" and data:
        return new == (1, b"x\ty\n", None)
    return False


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--tva", default="tva")
    parser.add_argument("--hxe", default="target/debug/hxe")
    opts = parser.parse_args()
    failed = 0
    with TemporaryDirectory() as tmp:
        root = Path(tmp)
        for name, group in [("expressions", expressions()), ("files", files(root)),
                            ("redirected", redirected(root))]:
            equal = known = 0
            for args, data, dest in group:
                old = run([opts.tva, "expr", *args], data, dest)
                new = run([opts.hxe, *args], data, dest)
                if old == new:
                    equal += 1
                elif language_difference(args, data, old, new):
                    known += 1
                else:
                    failed += 1
                    print(f"{args} stdin={data!r} TVA={old!r} hxe={new!r}")
            print(f"{name}: {equal} identical, {known} language differences")
    if failed:
        raise SystemExit(f"{failed} unexpected differences")


if __name__ == "__main__":
    main()

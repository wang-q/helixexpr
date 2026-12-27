"""Compare the CLI against TVA 5cd509f. See docs/maintenance/test-sources.md."""

import argparse
from collections import namedtuple
import gzip
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

# Keep the original TVA expression when the same operation has a new signature.
Case = namedtuple("Case", "args data dest expected hxe_args", defaults=(b"", None, None, None))


def diagnostic(stderr):
    # Compare categories across the two diagnostic formats. Unknown failures
    # must be inspected, even if both commands have the same exit status.
    for category, markers in [
        ("syntax", (b"Failed to parse expression", b"Syntax at bytes")),
        ("arity", (b"Arity at bytes",)),
        ("bounds", (b"Column index ", b"Bounds at bytes")),
        ("domain", (b"Domain at bytes",)),
        ("overflow", (b"Overflow at bytes",)),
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


def label_difference(old, new, rows):
    # Only the label changes. Check both outputs down to the final data byte.
    return (0, old + b"\n" + rows, None, b""), (0, new + b"\n" + rows, None, b"")


def null_field_difference(layout, *, redirected=False):
    # Only explicit placeholders in the expected output represent null values.
    # Text fields, column names, and nested values may contain the same letters.
    old, new = (layout.replace(b"{null}", field) for field in (b"null", b""))
    if redirected:
        return (0, b"", old, b""), (0, b"", new, b"")
    return (0, old, None, b""), (0, new, None, b"")


def expression_null_layout(opts, data, mode, expr):
    if expr == "null" and mode in "eau":
        if not opts:
            return b"{null}\n"
        if not data:
            return {"e": b"{null}\n", "a": b"1\t2\t{null}\n", "u": b"{null}\t2\n"}[mode]
        if data == b"x\ty\n1\n\n3\t4\n":
            return {
                "e": b"null\n{null}\n{null}\n{null}\n",
                "a": b"x\ty\tnull\n1\t{null}\n\t{null}\n3\t4\t{null}\n",
                "u": b"x\ty\n{null}\n{null}\n{null}\t4\n",
            }[mode]
        first, second = data.decode("utf-8", errors="replace").splitlines()[1].encode().split(b"\t")
        return {
            "e": b"null\n{null}\n",
            "a": b"x\ty\tnull\n" + first + b"\t" + second + b"\t{null}\n",
            "u": b"x\ty\n{null}\t" + second + b"\n",
        }[mode]
    if not opts and mode in "eau" and expr in ("@__file", "@__index"):
        return b"{null}\n"
    if data == b"x\ty\n1\n\n3\t4\n":
        if expr == "[@0,@1]":
            return {
                "e": b"@0\tx\n1\t1\n\t{null}\n3\t4\t3\n",
                "s": b"@0\tx\n1\t1\n\t{null}\n3\t4\t3\n",
                "a": b"x\ty\t@0\tx\n1\t1\t1\n\t\t{null}\n3\t4\t3\t4\t3\n",
                "u": b"x\ty\n1\t1\n\t{null}\n3\t4\t3\t4\n",
            }.get(mode)
        if expr in ("@1", "@x"):
            return {
                "e": b"x\n1\n{null}\n3\n",
                "a": b"x\ty\tx\n1\t1\n\t{null}\n3\t4\t3\n",
                "u": b"x\ty\n1\n{null}\n3\t4\n",
            }.get(mode)
    return None


def file_null_layout(left, mode, expr):
    if left == b"\nx\ty\n\n1\t2\n" and expr in ("@1", "@1 as @z; @z"):
        name = b"z" if expr.endswith("@z") else b""
        return {
            "e": name + b"\nx\n{null}\n1\n",
            "a": b"\t" + name + b"\nx\ty\tx\n\t{null}\n1\t2\t1\n",
        }.get(mode)
    if left != b"x\ty\n\t\n\t2\n3\t":
        return None
    if expr == "[@1,@2]":
        projected = b"x\ty\n{null}\t{null}\n{null}\t2\n3\t{null}\n4\t5\n"
        return {
            "e": projected,
            "s": projected,
            "a": b"x\ty\tx\ty\n\t\t{null}\t{null}\n\t2\t{null}\t2\n3\t\t3\t{null}\n4\t5\t4\t5\n",
            "u": b"x\ty\n{null}\t{null}\t\n{null}\t2\t2\n3\t{null}\t\n4\t5\t5\n",
        }.get(mode)
    if expr in ("@1", "@x", "@1 as @z; @z"):
        name = b"z" if expr.endswith("@z") else b"x"
        return {
            "e": name + b"\n{null}\n{null}\n3\n4\n",
            "a": b"x\ty\t" + name + b"\n\t\t{null}\n\t2\t{null}\n3\t\t3\n4\t5\t4\n",
            "u": b"x\ty\n{null}\t\n{null}\t2\n3\t\n4\t5\n",
        }.get(mode)
    if expr in ("@2", "@y"):
        return {
            "e": b"y\n{null}\n2\n{null}\n5\n",
            "a": b"x\ty\ty\n\t\t{null}\n\t2\t2\n3\t\t{null}\n4\t5\t5\n",
            "u": b"x\ty\n{null}\t\n2\t2\n{null}\t\n5\t5\n",
        }.get(mode)
    return None


MISSING_MUTATION_HEADER = ((0, b"", None, b""), (1, b"", None, "missing_header"))


def expressions():
    controls = {r'"a\tb"': b"a\tb", r'"a\nb"': b"a\nb"}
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
                layout = expression_null_layout(opts, data, mode, expr)
                expected = null_field_difference(layout) if layout is not None else None
                if data and mode in "eas" and expr in controls:
                    value = controls[expr]
                    prefix = b"x\ty\t" if mode == "a" else b""
                    rows = b"".join(
                        (line + b"\t" if mode == "a" else b"") + value + b"\n"
                        for line in data.decode("utf-8", errors="replace").encode().splitlines()[1:]
                    )
                    expected = label_difference(
                        prefix + b'"' + value + b'"', prefix + expr.encode(), rows
                    )
                if mode == "u":
                    expr += " as @x"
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
                layout = file_null_layout(left, mode, expr)
                expected = null_field_difference(layout) if layout is not None else None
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
    for dest in (None, root / "out"):
        for expr, layout in [
            ("null", b"{null}\n"),
            ("[@1,@2]", b"A\t{null}\nB\tnull\n"),
        ]:
            opts, data = ([], b"") if expr == "null" else (["stdin"], b"A\t\nB\tnull\n")
            yield Case(
                ["-E", expr, *opts], data, dest,
                expected=null_field_difference(layout, redirected=dest is not None),
            )


def boundaries():
    # Project the first group to avoid differences in nested list formatting.
    yield Case(
        ["-E", "first(partition([true,1,false],x=>@x))"],
        expected=((0, b"true\n", None, b""), (0, b"true\t1\n", None, b"")),
    )
    yield Case(["-E", "first(partition([true,1,false],x=>is_bool(@x) and @x))"])
    # A known two-argument callback is invalid for map even in a skipped branch.
    yield Case(
        ["-E", "if(false,((a,b)=>@a) | map([],_),7)"],
        expected=((0, b"7\n", None, b""), (1, b"", None, "arity")),
    )
    # Keep one identical script to distinguish byte counts from item counts.
    yield Case(
        ["-E", '[len("上海"),len(""),len(123),len(true),len(null),len([null]),len(x=>@x)]'],
        expected=((0, b"6\t0\t3\t4\t0\t1\t8\n", None, b""),
                  (0, b"1\t1\t1\t1\t0\t1\t1\n", None, b"")),
    )
    # Preserve both TVA text measurements on the same mixed-width input.
    yield Case(
        ["-E", '[len("A中😀"),char_len("A中😀")]'],
        hxe_args=["-E", '[str:byte_len("A中😀"),str:len("A中😀")]'],
    )
    # Direct projections retain the difference between CR and backslash-r.
    yield Case(["-H", "-E", "[@1,@2]", "stdin"], b"a\rb\ta\\rb\n1\t2\n")
    # TVA emitted the tab inside the first input name as an extra TSV separator.
    for mode, expr, suffix, row in [
        ("filter", "true", b"", b"1\t2\n"),
        ("extend", "3 as @z", b"\tz", b"1\t2\t3\n"),
        ("mutate", "8 as @c", b"", b"1\t8\n"),
    ]:
        yield Case(
            ["-H", "-d", ",", "--mode", mode, "-E", expr, "stdin"], b"a\tb,c\n1,2\n",
            expected=label_difference(b"a\tb\tc" + suffix, b"a\\tb\tc" + suffix, row),
        )
    # Generated labels must preserve grouping and literals in one TSV field.
    # The result bytes after the header stay identical.
    yield Case(
        ["-H", "-E", "[-@x**2,(-@x)**2]", "stdin"], b"x\n3\n",
        hxe_args=["-H", "-E", "[-pow(@x,2),pow(-@x,2)]", "stdin"],
        expected=label_difference(
            b"-@x ** 2\t-@x ** 2",
            b"-pow(@x, 2)\tpow(-@x, 2)",
            b"-9\t9\n",
        ),
    )
    for expr, old, new, row in [
        ("[(1+2)*3,1+2*3]", b"1 + 2 * 3\t1 + 2 * 3", b"(1 + 2) * 3\t1 + 2 * 3", b"9\t7"),
        ("1-(2-3)", b"1 - 2 - 3", b"1 - (2 - 3)", b"2"),
        ("(5 | abs()) + 1", b"5 | abs() + 1", b"(5 | abs()) + 1", b"6"),
        ("(1<2)==true", b"1 < 2 == true", b"(1 < 2) == true", b"true"),
        ("[type(1.0),type(1)]", b"type(1)\ttype(1)", b"type(1.0)\ttype(1)", b"float\tint"),
        ("type(-0.0)", b"type(-0)", b"type(-0.0)", b"float"),
        ("type(1e20)", b"type(100000000000000000000)", b"type(1e20)", b"float"),
        ("""len('a"b')""", b'len("a"b")', b"""len('a"b')""", b"3"),
        (r"""len(q(a'"\(x\)))""", b"""len("a'"(x)")""", rb"""len(q(a'"\(x\)))""", b"6"),
        (r'len("\\n")', rb'len("\n")', rb'len("\\n")', b"2"),
        (r'len("\n")', b'len("\n")', rb'len("\n")', b"1"),
        (r'len("\r")', b'len("\r")', rb'len("\r")', b"1"),
        (r'len("\t")', b'len("\t")', rb'len("\t")', b"1"),
    ]:
        # These literal cases measure text length, including escaped characters.
        prefix = "str:" if expr.startswith("len(") else ""
        yield Case(
            ["-H", "-E", expr, "stdin"], b"x\n3\n",
            hxe_args=["-H", "-E", prefix + expr, "stdin"],
            expected=label_difference(old, prefix.encode() + new, row + b"\n"),
        )
    yield Case(
        ["-H", "-E", r'[(-@x)**2 as @square,len("\n") as @n]', "stdin"],
        b"x\n3\n",
        hxe_args=["-H", "-E", r'[pow(-@x,2) as @square,len("\n") as @n]', "stdin"],
    )
    yield Case(
        ["-H", "-E", r'[(1+2)*3,len("\t")]', "stdin"], b"x\n",
        expected=label_difference(b'1 + 2 * 3\tlen("\t")', b'(1 + 2) * 3\tlen("\\t")', b""),
    )
    # TVA displayed both signed forms with the same header, despite their
    # different values. Check the old grouping and the two supported rewrites.
    data = b"x\n abc \n"
    for expr, output in [
        ("-1.abs()", b"-1.abs()\n-1\n"),
        ("(-1).abs()", b"-1.abs()\n1\n"),
        ("@x.trim().upper()", b"@x.trim().upper()\nABC\n"),
    ]:
        yield Case(
            ["-H", f"-E={expr}", "stdin"], data,
            expected=((0, output, None, b""), (1, b"", None, "syntax")),
        )
    for expr in ["-abs(1)", "abs(-1)", "-1 | abs()", "0.25 | abs()"]:
        yield Case(["-H", f"-E={expr}", "stdin"], data)
    for old, new in [
        ("upper(trim(@x))", "str:upper(str:trim(@x))"),
        ("@x | trim() | upper()", "@x | str:trim() | str:upper()"),
    ]:
        yield Case(
            ["-H", f"-E={old}", "stdin"], data,
            hxe_args=["-H", f"-E={new}", "stdin"],
            expected=label_difference(old.encode(), new.encode(), b"ABC\n"),
        )
    for expr, previous in [("upper(true)", b"TRUE\n"), ("trim(123)", b"123\n"),
                           ("lower(null)", b"null\n")]:
        yield Case(
            ["-E", expr], hxe_args=["-E", "str:" + expr],
            expected=((0, previous, None, b""), (1, b"", None, "type")),
        )
    yield Case(["-E", "1 as @x; @x+1"])
    for expr, stdout in [("1 as @x; @x+1;", b""), ("null;", b""), ("print(42);", b"42\n")]:
        yield Case(
            ["-E", expr],
            expected=((1, b"", None, "syntax"), (0, stdout, None, b"")),
        )
    for expr, old in [("1++2", b"12\n"), ("1--2", b"3\n")]:
        yield Case(
            ["-E", expr],
            expected=((0, old, None, b""), (1, b"", None, "syntax")),
        )
    yield Case(
        ["-E", "1 + +2"],
        expected=((1, b"", None, "syntax"), (0, b"3\n", None, b"")),
    )
    yield Case(["-E", "1 - -2"])
    for group, previous, kind in [
        ("0.5", b"a\n", "domain"),
        ("1.7", b"b\n", "domain"),
        ("2.9", b"null\n", "domain"),
        ("-0.5", b"ab\n", "domain"),
        ("-1", b"null\n", "bounds"),
        ("-1.0", b"ab\n", "bounds"),
        ("1e30", b"null\n", "overflow"),
    ]:
        yield Case(
            ["-E", f'regex_extract("ab","(a)(b)",{group})'],
            hxe_args=["-E", f'str:regex_extract("ab","(a)(b)",group={group})'],
            expected=((0, previous, None, b""), (1, b"", None, kind)),
        )
    for group in ("0", "1.0"):
        yield Case(
            ["-E", f'regex_extract("ab","(a)(b)",{group})'],
            hxe_args=["-E", f'str:regex_extract("ab","(a)(b)",group={group})'],
        )
    for expr in ('fmt("%(",1)', 'fmt("a%z",1)'):
        yield Case(
            ["-E", expr],
            expected=((1, b"", None, "type"), (1, b"", None, "syntax")),
        )
    yield Case(["-E", "int(@1)", "stdin"], b"1\na\n2\n")
    early = 'strptime("2000-01-01 00:00:00","%F %T")'
    late = 'strptime("2025-01-01 00:00:00","%F %T")'
    early_hxe = 'date:parse("2000-01-01 00:00:00","%F %T")'
    late_hxe = 'date:parse("2025-01-01 00:00:00","%F %T")'
    rejected_extremum = (1, b"", None, "type")
    # The old numeric result requires an explicit conversion. Text extrema
    # instead follow the same order as the two word comparisons.
    for expr, result in [
        ('min("10","2")', b"2\n"), ('max("10","2")', b"10\n"),
        ("min(true,false)", b"0\n"), ("max(true,false)", b"1\n"),
    ]:
        yield Case(["-E", expr], expected=((0, result, None, b""), rejected_extremum))
    yield Case(
        ["-E", '[min("10","2"),max("10","2"),min(true,false),max(true,false)]'],
        hxe_args=["-E", '[min(int("10"),int("2")),max(int("10"),int("2")),'
                        'min(int(true),int(false)),max(int(true),int(false))]'],
    )
    yield Case(
        ["-E", '[if("10" lt "2","10","2"),if("10" gt "2","10","2")]'],
        hxe_args=["-E", '[str:min("10","2"),str:max("10","2")]'],
    )
    # Check the old syntax separately from each migrated call.
    for op, expected in [
        ("eq", b"false\n"), ("ne", b"true\n"), ("lt", b"true\n"),
        ("le", b"true\n"), ("gt", b"false\n"), ("ge", b"false\n"),
    ]:
        original = ["-E", f'"10" {op} "2"']
        yield Case(original, expected=((0, expected, None, b""), (1, b"", None, "syntax")))
        yield Case(original, hxe_args=["-E", f'str:{op}("10","2")'])
    for value, spelling in [("10", "10"), ("true", "true")]:
        original = ["-E", f'{value} eq "{spelling}"']
        yield Case(
            original, hxe_args=["-E", f'str:eq({value},"{spelling}")'],
            expected=((0, b"true\n", None, b""), (1, b"", None, "type")),
        )
        yield Case(original, hxe_args=["-E", f'str:eq(str({value}),"{spelling}")'])
    # Filtering keeps the input header. A computed result uses the new spelling.
    data = b"cut\nPremium\nIdeal\n"
    old, new = "@cut eq q(Premium)", "str:eq(@cut,q(Premium))"
    yield Case(
        ["-H", "-m", "filter", "-E", old, "stdin"], data,
        hxe_args=["-H", "-m", "filter", "-E", new, "stdin"],
    )
    yield Case(
        ["-H", "-m", "skip-null", "-E", f"if({old},@0,null)", "stdin"], data,
        hxe_args=["-H", "-m", "skip-null", "-E", f"if({new},@0,null)", "stdin"],
        expected=label_difference(
            b'if(@cut eq "Premium", @0, null)', b'if(str:eq(@cut, "Premium"), @0, null)', b"Premium\n",
        ),
    )
    for name, result in [("min", b"2000-01-01T00:00:00+00:00\n"),
                         ("max", b"2025-01-01T00:00:00+00:00\n")]:
        winner = (0, result, None, b"")
        for args, old, new in [
            ("x=>1,2", b"2\n", rejected_extremum),
            ("[x=>1,2]", b"null\n", rejected_extremum),
            (f"{early},5", b"5\n", rejected_extremum),
            (f"{late},{early}", b"null\n", winner),
            (f"[{late},null,{early}]", b"null\n", winner),
        ]:
            hxe = f"{name}({args.replace(early, early_hxe).replace(late, late_hxe)})"
            yield Case(["-E", f"{name}({args})"], hxe_args=["-E", hxe], expected=((0, old, None, b""), new))
    # Keep identical sources for the list/text split, including the
    # cases where evaluation still succeeds with a different result.
    for expr, old in [
        ('take("abc",1)', b"a\n"),
        ('drop("abc",1)', b"bc\n"),
        ('contains("abc","b")', b"true\n"),
        ('concat("a","b")', b"ab\n"),
    ]:
        yield Case(["-E", expr], expected=((0, old, None, b""), (1, b"", None, "type")))
    yield Case(["-E", 'reverse("abc")'])
    for expr, old, new in [
        ('is_empty("")', b"true\n", b"false\n"),
        ("concat(null,[1])", b"null[Int(1)]\n", b"1\n"),
        ("concat(null,null)", b"nullnull\n", b"[]\n"),
    ]:
        yield Case(["-E", expr], expected=((0, old, None, b""), (0, new, None, b"")))
    yield Case(["-E", "take(null,-1)"])
    for expr, old, new in [
        ("take(null,2)", b"nu\n", b"\n"),
        ("type(take(null,-1))", b"string\n", b"null\n"),
        ("drop(null,2)", b"ll\n", b"\n"),
        ("type(drop(null,-1))", b"string\n", b"null\n"),
    ]:
        yield Case(["-E", expr], expected=((0, old, None, b""), (0, new, None, b"")))
    for expr, old in [
        ('contains(null,"ul")', b"true\n"),
        ('contains("null",null)', b"true\n"),
        ('contains(null,"")', b"true\n"),
        ("contains(null,null)", b"true\n"),
        ("contains(null,1)", b"false\n"),
    ]:
        yield Case(
            ["-E", expr], hxe_args=["-E", "str:" + expr],
            expected=((0, old, None, b""), (1, b"", None, "type")),
        )
    header = b"id\tname\tpattern\n"
    matches = b"B\tnull\tul\n"
    misses = b"C\tabc\tul\n"
    for missing in (b"A\t\tul\n", b"A\tnull\t\n"):
        data = header + matches + misses + missing
        for prefix, old, new in [("", matches + missing, matches), ("not ", misses, misses)]:
            search = prefix + "contains(@name,@pattern)"
            text_search = prefix + "str:contains(@name,@pattern)"
            yield Case(
                ["-H", "-m", "f", "-E", search, "stdin"],
                data, hxe_args=["-H", "-m", "f", "-E", text_search, "stdin"],
                expected=((0, header + old, None, b""), (1, header + new, None, "type")),
            )
            guard = "not is_null(@name) and not is_null(@pattern) and "
            yield Case(
                ["-H", "-m", "f", "-E", guard + search, "stdin"],
                data, hxe_args=["-H", "-m", "f", "-E", guard + text_search, "stdin"],
            )
    for expr, kind in [
        ("nth(null,null)", "type"),
        ('nth(null,"2")', "type"),
        ('nth(null,float("NaN"))', "domain"),
        ('replace_nth(null,"2",42)', "type"),
        ("grouped(null,0)", "domain"),
        ("join(null,1)", "type"),
    ]:
        yield Case(["-E", expr], expected=((0, b"null\n", None, b""), (1, b"", None, kind)))
    yield Case(
        ["-E", "join(null,print(1))"],
        expected=((0, b"1\nnull\n", None, b""), (1, b"1\n", None, "type")),
    )
    yield Case(
        ["-E", "slice(null,0,1e30)"], hxe_args=["-E", "slice(null,0,end=1e30)"],
        expected=((0, b"null\n", None, b""), (1, b"", None, "overflow")),
    )
    yield Case(["-E", "type(slice(null,0,2))"], hxe_args=["-E", "type(slice(null,0,end=2))"])
    for expr in ["nth(null,2)", "replace_nth(null,999,42)",
                 "grouped(null,2)", 'join(null,",")']:
        yield Case(["-E", f"type({expr})"])
    yield Case(["-E", 'nth(null,int("bad"))'])
    data = b"A\tok,good\t1\nB\t\t\nC\tlast\t0\n"
    for body, expected in [
        ("[@1,type(nth(@xs,@3))]", ((0, b"A\tstring\nB\tnull\nC\tstring\n", None, b""),
                                    (1, b"A\tstring\n", None, "type"))),
        ("[@1,type(if(is_null(@xs),null,nth(@xs,@3)))]", None),
    ]:
        yield Case(
            ["-E", 'if(is_null(@2),null,split(@2,",")) as @xs; ' + body, "stdin"], data,
            hxe_args=["-E", 'if(is_null(@2),null,str:split(@2,",")) as @xs; ' + body, "stdin"],
            expected=expected,
        )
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
            (0, b"1152921504606846976\t1e20\t-0.0\n", None, b""),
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
            for args, data, dest, expected, hxe_args in group:
                old = run([opts.tva, "expr", *args], data, dest)
                new = run([opts.hxe, *(hxe_args or args)], data, dest)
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

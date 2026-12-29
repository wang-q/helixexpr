"""Extract the MIT-licensed epistat-stats reference grids for offline Rust tests.

Run with the root of the pinned epistat checkout. See docs/maintenance/test-sources.md.
"""

import json
from pathlib import Path
import sys

if len(sys.argv) != 2:
    sys.exit("Usage: python3 tools/probes/epistat.py path/to/epistat")

SOURCE = Path(sys.argv[1]) / "crates/epistat-stats/tests/data"
TARGET = Path(__file__).resolve().parents[2] / "tests/functions/probability/upstream"


def write(name, fields, rows):
    with (TARGET / name).open("w", encoding="ascii", newline="\n") as output:
        print(*fields.split(), sep="\t", file=output)
        for row in rows:
            print(*row, sep="\t", file=output)


def beta_grid(cases):
    # epistat accepts x and its complement y separately. The smaller is
    # exact, while the larger may have rounded to one. Fold symmetric rows
    # onto the smaller argument, including both independent tail values.
    seen = {}
    for case in cases:
        a, b, x, y, p, q = (case[k] for k in ("a", "b", "x", "y", "value", "complement"))
        if y < x:
            a, b, x, p, q = b, a, y, q, p
        key = a, b, x
        if key in seen:
            if seen[key] != (p, q):
                raise ValueError(f"Conflicting beta references for {key}")
        else:
            seen[key] = p, q
            yield a, b, x, p, q


beta = json.loads((SOURCE / "beta_mpmath.json").read_text())
gamma = json.loads((SOURCE / "gamma_mpmath.json").read_text())
write("beta.tsv", "a b x lower upper", beta_grid(beta["cases"]))
write("gamma.tsv", "a x lower upper",
      ((c["a"], c["x"], c["lower"], c["upper"]) for c in gamma["cases"] + gamma["closed"]))
write("recurrence.tsv", "a x prefactor",
      ((c["a"], c["x"], c["prefactor"]) for c in gamma["recurrence"]))

"""Check discrete jumps and the next binary64 input against decimal sums."""

import math
import subprocess
import sys
from bisect import bisect_left
from decimal import Decimal, getcontext
from functools import lru_cache

# Enough precision to subtract a binary64 subnormal from one on this grid.
getcontext().prec = 450
TINY = Decimal(math.ulp(0.0))
RELATIVE = Decimal("1e-10")


@lru_cache(maxsize=None)
def cumulative(n, param):
    """Sum the masses independently, starting at zero. n=None denotes Poisson."""
    p = Decimal(param)
    mass = (-p).exp() if n is None else (1 - p) ** n
    values = [mass]
    for k in range(1, (500 if n is None else n) + 1):
        mass *= p / k if n is None else p * (n + 1 - k) / ((1 - p) * k)
        values.append(values[-1] + mass)
    return values


def run(hxe, expr, rows):
    data = "".join("\t".join(map(str, row)) + "\n" for row in rows)
    result = subprocess.run([hxe, "-E", expr, "stdin"], input=data, text=True,
                            stdout=subprocess.PIPE, check=True)
    lines = result.stdout.splitlines()
    if len(lines) != len(rows):
        raise ValueError(f"{expr}: got {len(lines)} rows for {len(rows)} inputs")
    return [line.split("\t") for line in lines]


def check(hxe, law, upper, parameters):
    args = "int(@2),float(@3)" if law == "binomial" else "float(@3)"
    args += ",upper_tail=" + str(upper).lower()
    grid = [(k, n, p) for n, p in parameters
            for k in range(n if n is not None else int(p + 9 * math.sqrt(p) + 5))]
    cdf = ",".join(f"dist:{law}_cdf(int(@1){offset},{args})" for offset in ("-1", "", "+1"))
    probes = []
    for row, tails in zip(grid, run(hxe, f"[{cdf}]", grid)):
        before, p, after = map(float, tails)
        if 0 < p < 1 and before != p and p != after:
            probes.append((*row, p, math.nextafter(p, 0. if upper else 1.)))

    expr = f"[dist:{law}_quantile(float(@4),{args}),dist:{law}_quantile(float(@5),{args})]"
    changes = 0
    for row, results in zip(probes, run(hxe, expr, probes)):
        k, n, param, at, beyond = row
        values = cumulative(n, param)
        first, second = map(int, results)
        for p, q in [(at, first), (beyond, second)]:
            if p == 1.0:
                if q != n:
                    raise AssertionError((law, upper, row, q))
                continue
            target = 1 - Decimal(p) if upper else Decimal(p)
            expected = bisect_left(values, target)
            if p == at and q != k:
                # A rounded near-one CDF can be above the true step. Any
                # departure from the original k must be justified by the sum.
                changes += 1
                if q != expected:
                    raise AssertionError((law, upper, row, q, expected))
            if q != expected:
                # At a machine-precision tie the decimal and binary searches
                # can choose opposite sides. Check both bounding inequalities.
                limit = max(TINY, RELATIVE * min(target, 1 - target))
                if not 0 <= q < len(values) or values[q] < target - limit or (
                        q and values[q - 1] > target + limit):
                    raise AssertionError((law, upper, row, p, q, expected))
        if first > second:
            raise AssertionError((law, upper, row, first, second))
    if not probes:
        raise AssertionError(f"no interior steps for {law}")
    print(law, "upper" if upper else "lower", len(probes), "steps,", changes,
          "round trips changed, all verified against decimal sums")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit("Usage: python3 tools/probes/probability_jumps.py path/to/hxe")
    trials = [1, 2, 3, 5, 6, 7, 8, 10, 16, 20, 25, 64, 75, 100, 313]
    probs = [0.01, 0.1, 0.2, 0.3, 0.375, 0.5, 0.65, 0.75, 0.95]
    rates = [0.001, 0.2, 0.5, 1., 2.5, 3., 4., 7., 15., 42., 100.]
    for up in [False, True]:
        check(sys.argv[1], "binomial", up, [(n, p) for n in trials for p in probs])
        check(sys.argv[1], "poisson", up, [(None, rate) for rate in rates])

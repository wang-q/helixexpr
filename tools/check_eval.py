"""Run the extended parser, date, or work-budget checks in Git snapshots."""

import argparse
import hashlib
from itertools import zip_longest
import linecache
import os
from pathlib import Path
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory
from zipfile import ZipFile


ROOT = Path(__file__).resolve().parents[1]
PROBES = ROOT / "tools" / "probes"


def snapshot(revision, dest):
    commit = subprocess.check_output(
        ["git", "rev-parse", "--verify", "--end-of-options", f"{revision}^{{commit}}"],
        cwd=ROOT, text=True,
    ).strip()
    bundle = dest.with_suffix(".zip")
    subprocess.run(["git", "archive", "--format=zip", f"--output={bundle}", commit],
                   cwd=ROOT, check=True)
    dest.mkdir()
    with ZipFile(bundle) as contents:
        contents.extractall(dest)
    bundle.unlink()
    print(f"{revision} ({commit})", file=sys.stderr, flush=True)


def probe(name, dest):
    transcript = dest / "transcript.txt"
    inputs = dest / "inputs.txt"
    env = {
        **os.environ,
        "CARGO_TARGET_DIR": str(dest / "target"),
        "HELIXEXPR_PROBE_TRANSCRIPT": str(transcript),
        "HELIXEXPR_PROBE_INPUTS": str(inputs),
    }
    module = f"maintenance_{name}"
    if name == "work":
        shutil.copyfile(PROBES / "work.rs", dest / "src" / f"{module}.rs")
        with (dest / "src/lib.rs").open("ab") as file:
            file.write(f"\n#[cfg(test)]\nmod {module};\n".encode("ascii"))
        subprocess.run([
            "cargo", "test", "--locked", "-p", "helixexpr", "--no-default-features", "--lib",
            f"{module}::compare_work_and_host_events", "--", "--exact", "--nocapture",
        ], cwd=dest, env=env, check=True)
    else:
        shutil.copyfile(PROBES / f"{name}.rs", dest / "examples" / f"{module}.rs")
        command = ["cargo", "run", "--locked", "--release", "-p", "helixexpr",
                   "--no-default-features", "--example", module]
        if name == "dates":
            with transcript.open("wb") as file:
                subprocess.run(command, cwd=dest, env=env, stdout=file, check=True)
        else:
            subprocess.run(command, cwd=dest, env=env, check=True)
    return transcript, inputs


def compare(suite, baseline, candidate):
    digest = hashlib.sha256()
    count = 0
    with baseline[0].open("rb") as left, candidate[0].open("rb") as right:
        for count, (a, b) in enumerate(zip_longest(left, right), 1):
            if a != b:
                if suite == "dates":
                    key = (count + 1) // 2
                else:
                    key = int((b or a).split(maxsplit=1)[0]) + 1
                source = linecache.getline(str(candidate[1]), key)
                if not source:
                    source = linecache.getline(str(baseline[1]), key)
                raise SystemExit(
                    f"{suite}: first difference at transcript line {count} for {source.rstrip()}\n"
                    f"baseline: {a[:500] if a is not None else '<end>'!r}\n"
                    f"current: {b[:500] if b is not None else '<end>'!r}"
                )
            digest.update(a)
    if not count:
        raise RuntimeError(f"{suite}: empty transcript")
    print(f"{suite}: {count} matching lines, SHA-256 {digest.hexdigest()}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("suite", choices=("syntax", "dates", "work"))
    parser.add_argument("--baseline", help="baseline Git revision required for dates and work")
    parser.add_argument("--candidate", default="HEAD", help="Git revision to check (default HEAD)")
    opts = parser.parse_args()
    if opts.suite != "syntax" and not opts.baseline:
        parser.error(f"{opts.suite} requires --baseline")
    if opts.suite == "syntax" and opts.baseline:
        parser.error("Run syntax separately for each Git revision to check independent expectations.")
    try:
        with TemporaryDirectory(prefix="helixexpr-eval-") as folder:
            root = Path(folder).resolve()
            candidate = root / "candidate"
            if opts.baseline:
                baseline = root / "baseline"
                snapshot(opts.baseline, baseline)
                snapshot(opts.candidate, candidate)
                a = probe(opts.suite, baseline)
                b = probe(opts.suite, candidate)
                compare(opts.suite, a, b)
            else:
                snapshot(opts.candidate, candidate)
                for source in ("precedence", "syntax"):
                    probe(source, candidate)
    except (OSError, subprocess.CalledProcessError, RuntimeError) as error:
        raise SystemExit(f"{opts.suite}: {error}") from error


if __name__ == "__main__":
    main()

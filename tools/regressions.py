"""Run core tests on WASI and compare native and WASI regression transcripts."""
import os
from pathlib import Path
import subprocess

root = Path(__file__).resolve().parents[1]
runner = ["node", "tools/wasi.mjs"]


def transcript(target):
    command = ["cargo", "build", "--locked", "--no-default-features", "--release",
               "--example", "regressions", "--target-dir", "target"]
    if target:
        command.extend(["--target", target])
    subprocess.run(command, cwd=root, check=True)
    path = root / "target" / target / "release/examples/regressions"
    if target:
        run = [*runner, path.with_suffix(".wasm")]
    else:
        run = [path]
    return subprocess.check_output(run, cwd=root).decode().splitlines()


# WASI aborts on panic. Show the failing assertion before the runtime exits.
subprocess.run(
    ["cargo", "test", "--locked", "--no-default-features", "--release",
     "--target", "wasm32-wasip1", "--tests", "--no-fail-fast",
     "--", "--test-threads=1", "--no-capture", "--quiet"],
    cwd=root, check=True,
    env={**os.environ, "CARGO_TARGET_WASM32_WASIP1_RUNNER": " ".join(runner)},
)
# Exercise the optional numerical kernels, dispatch, limits and host APIs.
subprocess.run(
    ["cargo", "test", "--locked", "--no-default-features", "--features", "probability",
     "--release", "--target", "wasm32-wasip1", "--lib", "--test", "functions",
     "--test", "hosts", "--no-fail-fast", "--", "probability",
     "--test-threads=1", "--no-capture", "--quiet"],
    cwd=root, check=True,
    env={**os.environ, "CARGO_TARGET_WASM32_WASIP1_RUNNER": " ".join(runner)},
)
native = transcript("")
wasm = transcript("wasm32-wasip1")
for suite, count in [("pure",896),("row",505)]:
    keys = [line.rsplit("\t",1)[0] for line in native if line.startswith(suite+"\t")]
    print(suite, len(keys), "cases,",len(set(keys)), "distinct inputs")
    if len(keys) != count:
        raise SystemExit("Unexpected fixture count")
for i,(a,b) in enumerate(zip(native,wasm,strict=True),1):
    if a!=b:
        raise SystemExit(f"Case {i}: native {a}, WASI {b}")

"""Run the immutable array probes through the handbook evaluators."""

import json
import os
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parents[3]
PAGES = ROOT / "target/pages"


def playgrounds(parser, extra):
    native = ROOT / "target/debug/examples" / ("playground.exe" if os.name == "nt" else "playground")
    binaries = [native, PAGES / "playground.wasm", *extra]
    if not all(binary.is_file() for binary in binaries):
        parser.error("run python3 tools/pages.py first to build both playgrounds")
    return binaries


def evaluate(binary, source):
    command = [binary] if binary.suffix != ".wasm" else [
        "node", "--no-warnings", ROOT / "tools/wasi.mjs", binary,
    ]
    result = subprocess.run(command, input=source, encoding="utf-8", capture_output=True, check=True)
    if result.stderr:
        raise RuntimeError(f"{binary}: {result.stderr}")
    return result.stdout.strip()


def expect(binary, source, values):
    kind, _, result = evaluate(binary, source).partition("\n")
    if kind != "List" or json.dumps(json.loads(result)) != json.dumps(values):
        raise ValueError(f"{binary}\n{source}\nexpected {values!r}\ngot {kind} {result}")

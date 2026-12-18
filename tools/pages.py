"""Build and test the static playground with the locked Rust dependencies."""
from pathlib import Path
import shutil
import subprocess

root = Path(__file__).resolve().parents[1]
target = root / "target"
pages = target / "pages"
wasm = target / "wasm32-wasip1/release/examples/playground.wasm"
subprocess.run(["cargo", "build", "--locked", "--release", "--target", "wasm32-wasip1",
                "--example", "playground", "--target-dir", target], cwd=root, check=True)
subprocess.run(["node", "site/test.mjs", wasm], cwd=root, check=True)
pages.mkdir(exist_ok=True)
for name in ("index.html", "mark.svg", "style.css", "app.mjs", "engine.mjs",
             "worker.mjs", "examples.mjs"):
    shutil.copyfile(root / "site" / name, pages / name)
shutil.copyfile(wasm, pages / wasm.name)

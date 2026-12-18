"""Build and test the static playground with the locked Rust dependencies."""
from pathlib import Path
import hashlib
import json
import os
import re
import shutil
import subprocess

root = Path(__file__).resolve().parents[1]
target = root / "target"
pages = target / "pages"
wasm = target / "wasm32-wasip1/release/examples/playground.wasm"
subprocess.run(["cargo", "build", "--locked", "--release", "--target", "wasm32-wasip1",
                "--example", "playground", "--target-dir", target], cwd=root, check=True)
pages.mkdir(exist_ok=True)
topics = {
    "Overview": "expr.md", "Literals": "expr/literals.md", "Variables": "expr/variables.md",
    "Operators": "expr/operators.md", "Functions": "expr/functions.md",
    "Formatting": "expr/fmt.md", "Syntax": "expr/syntax.md",
    "Rosetta Code": "expr/rosetta.md", "CLI": "help/expr.md",
}
book = (root / "docs/EXAMPLES.md").read_text(encoding="utf-8")
examples = []
for section in re.split(r"^## ", book, flags=re.M)[1:]:
    topic, body = section.split("\n", 1)
    for name, slug, source in re.findall(
            r"^### \[(.+?)\]\(https://wang-q.github.io/helixexpr/#([a-z-]+)\)\n\n[^\n]+\n\n```helixexpr\n(.*?)\n```",
            body, re.M | re.S):
        examples.append(dict(topic=topic, name=name, id=slug, source=source))
if len(examples) != book.count("```helixexpr") or {e["topic"] for e in examples} != topics.keys():
    raise ValueError("Missing or invalid handbook examples")
quick = (root / "docs/QUICK.md").read_text(encoding="utf-8")
for section in re.split(r"^## ", quick, flags=re.M)[1:]:
    topic, body = section.split("\n", 1)
    for line in body.splitlines():
        if not line.startswith("| `"):
            continue
        source, result = line[3:-3].split("` | ")
        kind, value = result.split(" | `")
        source = source.replace(r"\|", "|")
        examples.append(dict(topic=topic, id="quick-" + hashlib.sha256(source.encode()).hexdigest()[:10],
                             name=kind, source=source, expected=value))
catalog = pages / "catalog.json"
catalog.write_text(json.dumps(examples, ensure_ascii=False), encoding="utf-8")
subprocess.run(["cargo", "build", "--locked", "--example", "playground", "--target-dir", target],
               cwd=root, check=True)
native = target / "debug/examples" / ("playground.exe" if os.name == "nt" else "playground")
subprocess.run(["node", "site/test.mjs", wasm, catalog, native], cwd=root, check=True)
reference = {topic: dict(path=path, text=(root / "reference/tva" / path).read_text(encoding="utf-8"))
             for topic, path in topics.items()}
for appendix in ("help/quick.md", "benchmarks.md"):
    reference["CLI"]["text"] += "\n" + (root / "reference/tva" / appendix).read_text(encoding="utf-8")
(pages / "reference.json").write_text(json.dumps(reference, ensure_ascii=False), encoding="utf-8")
for name in ("index.html", "mark.svg", "style.css", "app.mjs", "engine.mjs",
             "worker.mjs", "examples.mjs", "library.html", "library.mjs"):
    shutil.copyfile(root / "site" / name, pages / name)
shutil.copyfile(wasm, pages / wasm.name)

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
    "Overview": ["LANGUAGE.md"],
    "Literals": ["expr/literals.md"],
    "Variables": ["expr/variables.md"],
    "Operators": ["expr/operators.md"],
    "Functions": ["expr/functions.md", "expr/text.md", "expr/collections.md"],
    "Formatting": ["expr/fmt.md"],
    "Syntax": ["expr/syntax.md"],
    "Comparison": ["COMPARISON.md"],
    "Rosetta Code": ["expr/rosetta.md"],
    "CLI": ["CLI.md", "cli/input.md", "cli/output.md"],
}
reference = {
    path: dict(topic=topic, text=(root / "docs" / path).read_text(encoding="utf-8"))
    for topic, paths in topics.items() for path in paths
}
book = (root / "docs/EXAMPLES.md").read_text(encoding="utf-8")
examples = []
for section in re.split(r"^## ", book, flags=re.M)[1:]:
    topic, body = section.split("\n", 1)
    # The Rosetta programs live alongside their explanations. The examples
    # page lists the same links in reading order without duplicating code.
    source_text = reference["expr/rosetta.md"]["text"] if topic == "Rosetta Code" else body
    blocks = re.findall(
        r"^### \[([^\]\n]+)\]\(https://wang-q.github.io/helixexpr/#([a-z-]+)\)\n\n[^\n]+\n\n```helixexpr\n(.*?)\n```",
        source_text, re.M | re.S)
    if len(blocks) != source_text.count("```helixexpr"):
        raise ValueError(f"Missing or invalid examples in {topic}")
    if topic == "Rosetta Code":
        links = re.findall(r"\[([^\]\n]+)\]\(https://wang-q.github.io/helixexpr/#([a-z-]+)\)", body)
        if "```helixexpr" in body or links != [(name, slug) for name, slug, _ in blocks]:
            raise ValueError("Rosetta Code index differs from the chapter")
    for name, slug, source in blocks:
        examples.append(dict(topic=topic, name=name, id=slug, source=source))
if {e["topic"] for e in examples} != topics.keys():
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
ids = {example["id"] for example in examples}
for path, chapter in reference.items():
    for slug in re.findall(r"\]\(https://wang-q.github.io/helixexpr/#([^)]+)\)", chapter["text"]):
        if slug not in ids:
            raise ValueError(f"Unknown example #{slug} in {path}")
catalog = pages / "catalog.json"
catalog.write_text(json.dumps(examples, ensure_ascii=False), encoding="utf-8")
subprocess.run(["cargo", "build", "--locked", "--example", "playground", "--target-dir", target],
               cwd=root, check=True)
native = target / "debug/examples" / ("playground.exe" if os.name == "nt" else "playground")
subprocess.run(["node", "site/test.mjs", wasm, catalog, native], cwd=root, check=True)
(pages / "reference.json").write_text(json.dumps(reference, ensure_ascii=False), encoding="utf-8")
for name in ("index.html", "mark.svg", "style.css", "app.mjs", "highlight.mjs", "engine.mjs",
             "worker.mjs", "examples.mjs", "library.html", "library.mjs"):
    shutil.copyfile(root / "site" / name, pages / name)
shutil.copyfile(wasm, pages / wasm.name)

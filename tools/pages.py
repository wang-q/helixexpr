"""Build and test the static playground with the locked Rust dependencies."""
from pathlib import Path
from urllib.parse import unquote, urljoin, urlsplit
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
docs = root / "docs"
# Reading order is independent of the runnable catalog. In particular, host
# guides and specification chapters do not have to supply playground examples.
topics = {
    "Start here": ["README.md", "LANGUAGE.md", "TROUBLESHOOTING.md"],
    "Language": ["expr/literals.md", "expr/variables.md", "expr/operators.md",
                 "expr/syntax.md", "expr/lambda.md"],
    "Functions": ["expr/functions.md", "expr/numbers.md", "expr/text.md",
                  "expr/datetime.md", "expr/collections.md", "expr/higher-order.md", "expr/fmt.md"],
    "Examples": ["EXAMPLES.md", "QUICK.md", "expr/rosetta.md"],
    "CLI": ["CLI.md", "cli/recipes.md", "cli/input.md", "cli/output.md"],
    "Rust": ["HOST.md", "host/rows.md", "host/functions.md"],
    "Specification": ["SPEC.md", *sorted(p.relative_to(docs).as_posix()
                                         for p in (docs / "spec").glob("*.md"))],
    "Background": ["DESIGN.md", "COMPARISON.md", "MIGRATION.md"],
}


def heading_text(title):
    return re.sub(r"\[([^]]+)\]\([^)]+\)", r"\1", title)


def anchor(title):
    return re.sub(r"[^\w -]", "", heading_text(title).lower()).replace(" ", "-")


# Check the entire repository guide, including unpublished maintenance notes.
files = [*docs.rglob("*.md"), root / "README.md", root / "AGENTS.md"]
sources = {file: file.read_text(encoding="utf-8") for file in files}
headings = {}
for file, body in sources.items():
    titles = re.findall(r"^#{1,3} (.+)$", body, re.M)
    headings[file] = {anchor(title) for title in titles}
    if len(headings[file]) != len(titles) or not body.startswith("# "):
        raise ValueError(f"Missing title or duplicate heading in {file}")

for file, body in sources.items():
    for href in re.findall(r"\]\(([^)\n]+)\)", body):
        url = urlsplit(href)
        if url.scheme:
            continue
        dest = (file.parent / unquote(url.path)).resolve() if url.path else file
        if not dest.exists() or (url.fragment and unquote(url.fragment) not in headings.get(dest, set())):
            raise ValueError(f"Broken link in {file}: {href}")

reference = {}
for topic, paths in topics.items():
    for path in paths:
        if path in reference:
            raise ValueError(f"Duplicate manual chapter: {path}")
        reference[path] = dict(topic=topic, text=sources[docs / path])
for file in docs.rglob("*.md"):
    path = file.relative_to(docs).as_posix()
    if not path.startswith("maintenance/") and path not in reference:
        raise ValueError(f"Missing manual chapter: {path}")
labels = {
    "入门练习": "Tutorial", "值和类型": "Values", "名字和函数": "Variables and functions",
    "运算符和条件": "Operators", "调用和管道": "Pipelines", "数值与统计": "Numbers",
    "文本与时间": "Text and dates", "格式化": "Formatting", "数组和排序": "Arrays",
    "表格与环境": "Rows and environment", "Rosetta Code": "Rosetta Code",
}


def sections(path, level):
    for section in re.split("^" + "#" * level + " ", reference[path]["text"], flags=re.M)[1:]:
        title, body = section.split("\n", 1)
        yield labels[title], body


# Each named example has a single source next to its explanation. The two
# links in the catalog must point to the same section and the same program.
programs = {}
rosetta = []
for path, chapter in reference.items():
    if not (path.startswith(("expr/", "cli/")) or path in ("LANGUAGE.md", "CLI.md", "EXAMPLES.md")):
        continue
    for section in re.split(r"^#{2,3} ", chapter["text"], flags=re.M)[1:]:
        title = section.split("\n", 1)[0]
        dest = path + "#" + anchor(title)
        blocks = re.findall(
            r"https://wang-q\.github\.io/helixexpr/#([a-z-]+)\)\n\n(?:[^\n]+\n\n)?"
            r"```helixexpr\n(.*?)\n```", section, re.S)
        if len(blocks) != section.count("```helixexpr"):
            raise ValueError(f"Missing example link in {dest}")
        for slug, source in blocks:
            if slug in programs:
                raise ValueError(f"Duplicate example #{slug} in {path}")
            programs[slug] = (dest, source)
            if path == "expr/rosetta.md":
                rosetta.append((heading_text(title), slug))

examples = []
for topic, body in sections("EXAMPLES.md", 3):
    rows = re.findall(
        r"^\| \[[^]]+\]\(([^)]+)\) \| \[([^]]+)\]\(https://wang-q\.github\.io/helixexpr/#([a-z-]+)\) \|$",
        body, re.M)
    if not rows or "```helixexpr" in body:
        raise ValueError(f"Invalid example index in {topic}")
    if topic == "Rosetta Code" and rosetta != [(name, slug) for _, name, slug in rows]:
        raise ValueError("Rosetta Code index differs from the chapter")
    for section, name, slug in rows:
        if section.startswith("#"):
            section = "EXAMPLES.md" + section
        if slug not in programs:
            raise ValueError(f"Missing or already listed program #{slug} in {topic}")
        chapter, source = programs.pop(slug)
        if section != chapter:
            raise ValueError(f"Example #{slug} in {section} should link to {chapter}")
        examples.append(dict(topic=topic, name=name, id=slug, source=source, section=section))
if programs:
    raise ValueError(f"Unlisted examples: {list(programs)}")

# A single function call can point straight to its entry. Pipelines and
# formatting examples are better explained by their specific topic headings.
index = "expr/functions.md"
functions = {
    name: urljoin(index, href)
    for name, href in re.findall(r"^\| \[`(\w+)\([^`]+`\]\(([^)]+)\)", reference[index]["text"], re.M)
}
for topic, body in sections("QUICK.md", 2):
    section = None
    for line in body.splitlines():
        if line.startswith("### "):
            match = re.fullmatch(r"### \[[^]]+\]\((expr/[^)]+\.md#[^)]+)\)", line)
            if not match:
                raise ValueError(f"Expected a handbook link in QUICK.md: {line}")
            section = match[1]
        if not line.startswith("| `"):
            continue
        if not section:
            raise ValueError(f"Missing section in QUICK.md before {line}")
        source, result = line[3:-3].split("` | ")
        kind, value = result.split(" | `")
        source = source.replace(r"\|", "|")
        name = source.partition("(")[0]
        explanation = section if "|" in source or name == "fmt" else functions.get(name, section)
        examples.append(dict(topic=topic, id="quick-" + hashlib.sha256(source.encode()).hexdigest()[:10],
                             name=kind, source=source, expected=value, section=explanation))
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
manual = pages / "reference.json"
manual.write_text(json.dumps(reference, ensure_ascii=False), encoding="utf-8")
subprocess.run(["node", "site/test.mjs", wasm, catalog, native, manual], cwd=root, check=True)
for name in ("index.html", "mark.svg", "style.css", "app.mjs", "highlight.mjs", "engine.mjs",
             "worker.mjs", "examples.mjs", "library.html", "library.mjs", "manual.mjs"):
    shutil.copyfile(root / "site" / name, pages / name)
shutil.copyfile(wasm, pages / wasm.name)

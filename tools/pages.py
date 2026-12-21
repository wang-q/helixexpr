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
# Each handbook starts at its README. Read siblings in the order they
# first appear there, independently of the runnable example catalog.
topics = {
    ".": "Tutorial and examples", "examples": "Tutorial and examples",
    "spec": "Language", "functions": "Functions", "cli": "CLI",
    "host": "Rust", "design": "Background",
}
example_index = "examples/README.md"
quick_index = "examples/quick.md"
function_index = "functions/README.md"


def heading_text(title):
    return re.sub(r"\[([^]]+)\]\([^)]+\)", r"\1", title)


def anchor(title):
    return re.sub(r"[^\w -]", "", heading_text(title).lower()).replace(" ", "-")


# Check the entire repository guide, including unpublished maintenance notes.
documents = sorted(docs.rglob("*.md"))
files = [*documents, root / "README.md", root / "AGENTS.md"]
sources = {file: file.read_text(encoding="utf-8") for file in files}
headings = {}
for file, body in sources.items():
    titles = re.findall(r"^#{1,3} (.+)$", body, re.M)
    headings[file] = {anchor(title) for title in titles}
    if len(headings[file]) != len(titles) or not body.startswith("# "):
        raise ValueError(f"Missing title or duplicate heading in {file}")

links = {file: [] for file in sources}
for file, body in sources.items():
    # A call such as [1,2](0) in a fenced example or code span is not a link.
    prose = re.sub(r"^```[^\n]*\n.*?^```[ \t]*$|`[^`\n]+`", " ", body, flags=re.M | re.S)
    for href in re.findall(r"\]\(([^)\n]+)\)", prose):
        url = urlsplit(href)
        if url.scheme:
            continue
        dest = (file.parent / unquote(url.path)).resolve() if url.path else file
        if not dest.exists() or (url.fragment and unquote(url.fragment) not in headings.get(dest, set())):
            raise ValueError(f"Broken link in {file}: {href}")
        if dest in sources and dest != file and dest not in links[file]:
            links[file].append(dest)

# The same two-way chapter links work on GitHub and in the manual.
for file in documents:
    if file == docs / "README.md":
        continue
    parent = file.parent.parent if file.name == "README.md" else file.parent
    home = parent / "README.md"
    if file not in links.get(home, ()):
        raise ValueError(f"{home} should link to {file}")
    if home not in links[file]:
        raise ValueError(f"{file} should link to {home}")

reference = {}
for directory, topic in topics.items():
    home = docs / directory / "README.md"
    for file in [home, *links[home]]:
        if file.parent != home.parent:
            continue
        path = file.relative_to(docs).as_posix()
        if path in reference:
            raise ValueError(f"Duplicate manual chapter: {path}")
        reference[path] = dict(topic=topic, text=sources[file])

# The script upgrade guide is the only maintenance note for manual readers.
upgrade = "maintenance/migration.md"
reference[upgrade] = dict(topic=topics["design"], text=sources[docs / upgrade])
for file in documents:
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
    # Design notes also quote programs that intentionally fail.
    if path.startswith("design/"):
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
            if path == "examples/rosetta.md":
                rosetta.append((heading_text(title), slug))

examples = []
for topic, body in sections(example_index, 3):
    rows = re.findall(
        r"^\| \[[^]]+\]\(([^)]+)\) \| \[([^]]+)\]\(https://wang-q\.github\.io/helixexpr/#([a-z-]+)\) \|$",
        body, re.M)
    if not rows or "```helixexpr" in body:
        raise ValueError(f"Invalid example index in {topic}")
    if topic == "Rosetta Code" and rosetta != [(name, slug) for _, name, slug in rows]:
        raise ValueError("Rosetta Code index differs from the chapter")
    for section, name, slug in rows:
        section = urljoin(example_index, section)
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
functions = {
    name: urljoin(function_index, href)
    for name, href in re.findall(r"^\| \[`(\w+)\([^`]+`\]\(([^)]+)\)", reference[function_index]["text"], re.M)
}
# Preserve published links when replacing dot calls in the quick reference.
published_ids = {
    "quick-0b5ef53dee": "quick-9c365b414e",  # upper on a pipe placeholder
    "quick-2f498b18e9": "quick-9682d813e3",  # sort_by with the first field
}
for topic, body in sections(quick_index, 2):
    section = None
    for line in body.splitlines():
        if line.startswith("### "):
            match = re.fullmatch(r"### \[[^]]+\]\(([^)]+\.md#[^)]+)\)", line)
            if not match:
                raise ValueError(f"Expected a handbook link in {quick_index}: {line}")
            section = urljoin(quick_index, match[1])
        if not line.startswith("| `"):
            continue
        if not section:
            raise ValueError(f"Missing section in {quick_index} before {line}")
        source, result = line[3:-3].split("` | ")
        kind, value = result.split(" | `")
        source = source.replace(r"\|", "|")
        name = source.partition("(")[0]
        explanation = section if "|" in source or name == "fmt" else functions.get(name, section)
        slug = "quick-" + hashlib.sha256(source.encode()).hexdigest()[:10]
        examples.append(dict(topic=topic, id=published_ids.get(slug, slug),
                             name=kind, source=source, expected=value, section=explanation))
by_id = {example["id"]: example for example in examples}
for path, body in sources.items():
    for slug in re.findall(r"\]\(https://wang-q\.github\.io/helixexpr/#([^)]+)\)", body):
        if slug not in by_id:
            raise ValueError(f"Unknown example #{slug} in {path}")

# Keep the six editor buttons available without fetching the full catalog.
# The programs and their explanation links come from the handbook.
featured = {
    "Offsets": "map-positions", "Sort rows": "sort-rows", "Reduce": "sum-of-squares",
    "Precision": "integer-mean", "Format text": "format-id", "Output": "trace-values",
}
buttons = [dict(name=name, source=by_id[slug]["source"], section=by_id[slug]["section"])
           for name, slug in featured.items()]
(pages / "examples.mjs").write_text(
    "export const examples = " + json.dumps(buttons, ensure_ascii=False) + ";\n", encoding="utf-8")

catalog = pages / "catalog.json"
catalog.write_text(json.dumps(examples, ensure_ascii=False), encoding="utf-8")
subprocess.run(["cargo", "build", "--locked", "--example", "playground", "--target-dir", target],
               cwd=root, check=True)
native = target / "debug/examples" / ("playground.exe" if os.name == "nt" else "playground")
manual = pages / "reference.json"
manual.write_text(json.dumps(reference, ensure_ascii=False), encoding="utf-8")
subprocess.run(["node", "site/test.mjs", wasm, catalog, native, manual], cwd=root, check=True)
for name in ("index.html", "mark.svg", "style.css", "app.mjs", "highlight.mjs", "engine.mjs",
             "worker.mjs", "library.html", "library.mjs", "manual.mjs"):
    shutil.copyfile(root / "site" / name, pages / name)
shutil.copyfile(wasm, pages / wasm.name)

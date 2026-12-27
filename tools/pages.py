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
subprocess.run(["cargo", "build", "--locked", "--no-default-features", "--release",
                "--target", "wasm32-wasip1", "--example", "playground", "--target-dir", target],
               cwd=root, check=True)
pages.mkdir(exist_ok=True)
docs = root / "docs"
# Each handbook starts at its README. Read siblings in the order they
# first appear there, independently of the runnable example catalog.
topics = {
    ".": "Examples", "examples": "Examples",
    "spec": "Language", "functions": "Functions", "cli": "CLI",
    "host": "Rust", "design": "Background",
}
rosetta_topics = {
    "examples/text-and-groups.md": "Text and groups",
    "examples/records-and-statistics.md": "Records and statistics",
    "examples/sequences-and-matrices.md": "Pairs, matrices and ranges",
    "examples/stepwise-algorithms.md": "Stepwise algorithms",
    "examples/combinatorics-and-functions.md": "Combinatorics, functions and number theory",
    "examples/conditionals-and-output.md": "Conditionals and output",
}
example_index = "examples/README.md"
quick_index = "spec/quick.md"
function_index = "functions/README.md"


def heading_text(title):
    return re.sub(r"\[((?:`[^`]+`|[^]`])+)\]\([^)]+\)", r"\1", title)


def anchor(title):
    return re.sub(r"[^\w -]", "", heading_text(title).lower()).replace(" ", "-")


# Check the entire repository guide, including unpublished maintenance notes.
documents = sorted(docs.rglob("*.md"))
files = [*documents, root / "README.md", root / "AGENTS.md"]
sources = {file: file.read_text(encoding="utf-8") for file in files}
headings = {}
for file, body in sources.items():
    titles = re.findall(r"^#{1,4} (.+)$", body, re.M)
    headings[file] = {anchor(title) for title in titles}
    if len(headings[file]) != len(titles) or not body.startswith("# "):
        raise ValueError(f"Missing title or duplicate heading in {file}")
    # Rustdoc can supply main, but readers copy each example into src/main.rs.
    if file == root / "README.md" or docs / "host" in file.parents:
        for block in re.finditer(r"^```rust[ \t]*\n(.*?)^```[ \t]*$", body, re.M | re.S):
            if not re.search(r"^(?:pub\s+)?fn\s+main\s*\(", block[1], re.M):
                line = body.count("\n", 0, block.start()) + 1
                raise ValueError(f"Rust example missing fn main() in {file}:{line}")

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

for file in documents:
    path = file.relative_to(docs).as_posix()
    if not path.startswith("maintenance/") and path not in reference:
        raise ValueError(f"Missing manual chapter: {path}")

# Read each program and its explanation from the same handbook section.
# Rosetta Code uses each task title as the English label in the library.
programs = {}
rosetta = []
for path, chapter in reference.items():
    # Design notes also quote programs that intentionally fail.
    if path.startswith("design/"):
        continue
    for section in re.split(r"^#{2,4} ", chapter["text"], flags=re.M)[1:]:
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
            if path in rosetta_topics:
                rosetta.append((heading_text(title), slug))

# Check both links and the order of the task index against the chapter.
rows = re.findall(
    r"^\| \[[^]]+\]\(([^)]+)\) \| \[([^]]+)\]\(https://wang-q\.github\.io/helixexpr/#([a-z-]+)\) \|$",
    reference[example_index]["text"], re.M)
if not rows or rosetta != [(name, slug) for _, name, slug in rows]:
    raise ValueError("Rosetta Code index differs from the chapter")
for section, _, slug in rows:
    if urljoin(example_index, section) != programs[slug][0]:
        raise ValueError(f"Example #{slug} in {section} should link to {programs[slug][0]}")

# Other programs need only a library label, not another table of links.
labels = json.loads((root / "site/labels.json").read_text(encoding="utf-8"))
examples = []
for topic, names in {"Rosetta Code": {slug: name for name, slug in rosetta}, **labels}.items():
    for slug, name in names.items():
        if slug not in programs:
            raise ValueError(f"Missing or already listed program #{slug} in {topic}")
        section, source = programs.pop(slug)
        examples.append(dict(topic=rosetta_topics.get(section.split("#")[0], topic),
                             name=name, id=slug, source=source, section=section))
if programs:
    raise ValueError(f"Unlisted examples: {list(programs)}")

# A single function call can point straight to its entry. Pipelines and
# formatting examples are better explained by their specific topic headings.
functions = {
    name: urljoin(function_index, href)
    for name, href in re.findall(r"^\| \[`(\w+(?::\w+)?)\([^`]+`\]\(([^)]+)\)", reference[function_index]["text"], re.M)
}
# Keep existing quick-reference links when updating example syntax.
published_ids = {
    "quick-c6ba5ed418": "quick-b5c6f15ea4",  # str:lt("apple","banana")
    "quick-969bd4d572": "quick-05304b3b14",  # str:eq("hello","hello")
    "quick-be8b66572e": "quick-61b321a5d9",  # str:lt("10","2")
    "quick-538a3f1039": "quick-beb8266bac",  # str:split("上海","")
    "quick-43a2641474": "quick-e09f3881cf",  # "hello" | str:upper()
    "quick-aafae83328": "quick-492f103ad1",  # "  hello  " | str:trim() | str:upper()
    "quick-488cf1fad1": "quick-9c365b414e",  # "abc" | first([str:upper(_)])
    "quick-45e3df666a": "quick-d9babc1b02",  # str:trim("  hello  ")
    "quick-cbb609d972": "quick-bec68d17ef",  # str:upper("hello")
    "quick-d067bf97bf": "quick-e177306f0e",  # str:lower("WORLD")
    "quick-6e2c8f7f47": "quick-7121aa3747",  # str:starts_with("sample.tsv","sample")
    "quick-c2377856b1": "quick-c8d7075c6a",  # str:ends_with("sample.tsv",".tsv")
    "quick-34de3c945d": "quick-1f8214f587",  # str:replace("a,b,c",",","/")
    "quick-32845b056f": "quick-219083cf95",  # str:wordcount("中文　English")
    "quick-365f439be1": "quick-0875419b34",  # str:len("中😀")
    "quick-1e5cec5fa8": "quick-a0dfd8fd91",  # str:substr("a中😀b",1,length=2)
    "quick-63ba092639": "quick-cfa286e2d6",  # str:substr("abcdef",-3)
    "quick-b847b03696": "quick-269076223d",  # str:substr("a中😀b",-3.0,length=-1.0)
    "quick-69fb453ce1": "quick-4b6c643b50",  # str:truncate("中文示例",3,suffix="…")
    "quick-0f15a2b10f": "quick-f8b5da892e",  # str:split("1,2,3", ",")
    "quick-9e9493af04": "quick-76f3382386",  # str:split("1,2,3", ",") | join("-")
    "quick-987ea8231e": "quick-b131e85185",  # len(str:split("a,b,c", ","))
    "quick-c7d275e468": "quick-df9e7d2795",  # str:regex_match("id42","^id[0-9]+$")
    "quick-b24c61f4f9": "quick-e66ab45566",  # str:regex_extract("id42","id([0-9]+)",group=1)
    "quick-ee1ee7e881": "quick-9c165aaeef",  # str:regex_extract("id","[0-9]+")
    "quick-2fd73403d4": "quick-90f82af6de",  # str:regex_replace("r12","([0-9]+)","<$1>")
    "quick-5cd1ed5bb7": "quick-8ec6ec0965",  # str:base64("中文")
    "quick-7db0ac6276": "quick-5bda59d05e",  # str:unbase64("5Lit5paH")
    "quick-cab91d1ff3": "quick-df48a8c9c8",  # str:md5("abc")
    "quick-bdce2026d2": "quick-3d6e108ab7",  # str:sha256("abc")
    "quick-fa1a9e40ee": "quick-5e07d7bd8a",  # lookup([["x",2]],str:lower("X"))
    "quick-60c886384b": "quick-5bae7a8bea",  # sort_by(["Banana", "apple", "Cherry"], s => str:lower(@s))
    "quick-e0de681659": "quick-d58ed4aacd",  # "中😀" | str:reverse()
    "quick-df37840513": "quick-7cc96e3f99",  # str:contains("中文","文")
    "quick-45a7151f68": "quick-d030f3ec44",  # str:drop("中😀文",-2)
    "quick-aa183da317": "quick-43237ba72b",  # str:concat("count: ",str(42))
    "quick-75031eadf5": "quick-a3023ed996",  # join([1,2,3],"")
    "quick-e2c6a298c9": "quick-c275a0c79c",  # str:concat("hello"," ","world")
    "quick-f3b4e9d053": "quick-b959da43c6",  # str:concat("a",str(null))
    "quick-111b095217": "quick-f53a2a2b2c",  # join(["a",null,"b"],"")
    "quick-927b2621f8": "quick-8d5b9deee2",  # str:len("hello")
    "quick-ee41a1b661": "quick-79278845ce",  # str:len("中文")
    "quick-90a89f0219": "quick-f3c58ce806",  # range
    "quick-8e273b0b9b": "quick-963347f7d6",  # range
    "quick-1758600af4": "quick-8e11c2455f",  # range
    "quick-1179aa44d9": "quick-1b531d31e1",  # range
    "quick-1f67040bbb": "quick-62bc7a03d7",  # slice
    "quick-3e23c13abb": "quick-d957fac6ec",  # window
    "quick-2f498b18e9": "quick-9682d813e3",  # sort_by with the first field
    "quick-39c437ff68": "quick-a39ca6d875",  # date:parse("2024-02-29T01:02:03","%FT%T")
    "quick-6cbbd8c918": "quick-00742b1915",  # date:format(date:parse(...))
    "quick-196fb17678": "quick-840e5f2e96",  # date:format(date:from_rfc3339(...))
}
quick_topics = {
    "值和类型": "Values", "名字和函数": "Variables and functions", "运算符和条件": "Operators",
    "调用和管道": "Pipelines", "数值与统计": "Numbers", "文本与时间": "Text and dates",
    "格式化": "Formatting", "数组和排序": "Arrays",
}
for group in re.split(r"^## ", reference[quick_index]["text"], flags=re.M)[1:]:
    title, body = group.split("\n", 1)
    topic = quick_topics[title]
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
        name = source.partition("(")[0].removeprefix("std:")
        explanation = section if "|" in source or name == "fmt" else functions.get(name, section)
        slug = "quick-" + hashlib.sha256(source.encode()).hexdigest()[:10]
        examples.append(dict(topic=topic, id=published_ids.get(slug, slug),
                             name=kind, source=source, expected=value, section=explanation))
by_id = {example["id"]: example for example in examples}
missing = set(published_ids.values()) - by_id.keys()
if missing:
    raise ValueError(f"Missing published quick-reference links: {sorted(missing)}")
for path, body in sources.items():
    for slug in re.findall(r"\]\(https://wang-q\.github\.io/helixexpr/#([^)]+)\)", body):
        if slug not in by_id:
            raise ValueError(f"Unknown example #{slug} in {path}")

# Keep the six editor buttons available without fetching the full catalog.
# The programs and their explanation links come from the handbook.
featured = {
    "Word counts": "words", "Sort rows": "sort-rows", "Dot product": "dot-product",
    "Run lengths": "run-length", "Pascal's triangle": "pascal", "Output": "trace-values",
}
buttons = [dict(id=slug, name=name, source=by_id[slug]["source"], section=by_id[slug]["section"])
           for name, slug in featured.items()]
(pages / "examples.mjs").write_text(
    "export const examples = " + json.dumps(buttons, ensure_ascii=False) + ";\n", encoding="utf-8")

catalog = pages / "catalog.json"
catalog.write_text(json.dumps(examples, ensure_ascii=False), encoding="utf-8")
subprocess.run(["cargo", "build", "--locked", "--no-default-features",
                "--example", "playground", "--target-dir", target], cwd=root, check=True)
native = target / "debug/examples" / ("playground.exe" if os.name == "nt" else "playground")
manual = pages / "reference.json"
manual.write_text(json.dumps(reference, ensure_ascii=False), encoding="utf-8")
subprocess.run(["node", "site/test.mjs", wasm, catalog, native, manual], cwd=root, check=True)
for name in ("index.html", "mark.svg", "style.css", "app.mjs", "highlight.mjs", "engine.mjs",
             "worker.mjs", "library.html", "library.mjs", "manual.mjs"):
    shutil.copyfile(root / "site" / name, pages / name)
shutil.copyfile(wasm, pages / wasm.name)

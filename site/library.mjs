const get = id => document.getElementById(id);
const query = get("query"), topic = get("topic"), entries = get("entries");
const docs = "https://github.com/wang-q/helixexpr/blob/main/docs/";
const slug = text => text.toLowerCase().replace(/[^\p{L}\p{N}_ -]/gu, "").replaceAll(" ", "-");
let manual = false;
const element = (tag, text) => {
  const node = document.createElement(tag);
  node.textContent = text;
  return node;
};

async function load() {
  const [catalog, reference] = await Promise.all(["catalog", "reference"].map(async name =>
    (await fetch("./" + name + ".json")).json()));
  const chapters = new Map(Object.entries(reference));
  const topics = new Set(Array.from(chapters.values(), chapter => chapter.topic));
  for (const name of topics) topic.add(new Option(name, name));

  // Render the handbook's code, links and tables as text nodes. Resolve
  // chapter links locally and keep the source path for supporting files.
  function inline(node, text, path) {
    let start = 0;
    for (const match of text.matchAll(/`([^`]+)`|\[([^\]]+)\]\(([^)]+)\)/g)) {
      node.append(text.slice(start, match.index));
      if (match[1]) node.append(element("code", match[1]));
      else {
        const link = element("a", match[2]);
        const dest = new URL(match[3], docs + path);
        const file = dest.href.split("#")[0].slice(docs.length);
        if (dest.href.startsWith(docs) && chapters.has(file)) {
          link.href = "#manual/" + file + dest.hash;
        } else if (dest.href.startsWith("https://wang-q.github.io/helixexpr/")) {
          link.href = "./" + dest.hash;
        } else if (dest.protocol === "https:") link.href = dest.href;
        node.append(link);
      }
      start = match.index + match[0].length;
    }
    node.append(text.slice(start));
    return node;
  }

  function table(block, path) {
    const wrapper = document.createElement("div");
    wrapper.className = "table";
    const grid = document.createElement("table");
    for (const [i, line] of block.split("\n").entries()) {
      if (i === 1) continue;
      const row = grid.insertRow();
      for (const cell of line.slice(1, -1).split(/(?<!\\)\|/)) {
        row.append(inline(document.createElement(i ? "td" : "th"),
          cell.trim().replaceAll("\\|", "|"), path));
      }
    }
    wrapper.append(grid);
    return wrapper;
  }

  function render() {
    get("native").setAttribute("aria-pressed", !manual);
    get("manual").setAttribute("aria-pressed", manual);
    get("notice").hidden = !manual;
    const term = query.value.trim().toLowerCase();
    const matches = (name, text) => (!topic.value || topic.value === name)
      && (name + " " + text).toLowerCase().includes(term);
    entries.replaceChildren();
    entries.className = manual ? "chapters" : "cards";
    if (manual) {
      for (const [path, {topic: name, text}] of chapters) {
        if (!matches(name, text)) continue;
        const chapter = document.createElement("details");
        chapter.id = path;
        chapter.open = Boolean(topic.value || term);
        const link = element("a", "Read on GitHub ↗");
        link.href = docs + path;
        const title = text.split("\n", 1)[0].slice(2);
        const whole = matches(name, title);
        chapter.lang = "zh";
        chapter.append(element("summary", name === title ? name : name + " · " + title), link);
        let sectionMatches = whole, heading;
        for (const [i, part] of text.split(/^```\w*[ \t]*$/m).entries()) {
          if (i % 2) {
            if (sectionMatches || matches(name, part)) {
              if (heading) heading.hidden = false;
              chapter.append(element("pre", part.slice(1, -1)));
            }
            continue;
          }
          for (const block of part.trim().split(/\n\n+/)) {
            if (!block || block.startsWith("# ")) continue;
            if (block.startsWith("##")) {
              heading = inline(document.createElement("h3"), block.replace(/^#+ /, ""), path);
              heading.id = path + "#" + slug(heading.textContent);
              sectionMatches = whole || matches(name, block);
              heading.hidden = !sectionMatches;
              chapter.append(heading);
            } else if (sectionMatches || matches(name, block)) {
              if (heading) heading.hidden = false;
              if (block.startsWith("|")) chapter.append(table(block, path));
              else if (block.startsWith("- ")) {
                const list = document.createElement("ul");
                for (const item of block.slice(2).split("\n- ")) {
                  list.append(inline(document.createElement("li"), item, path));
                }
                chapter.append(list);
              } else chapter.append(inline(document.createElement("p"), block, path));
            }
          }
        }
        entries.append(chapter);
      }
    } else {
      for (const example of catalog) {
        if (!matches(example.topic, example.name + " " + example.source)) continue;
        const card = document.createElement("a");
        card.href = "./#" + example.id;
        if (example.expected !== undefined) {
          card.append(element("small", example.topic + " · " + example.name + " ↗"),
            element("pre", example.source), element("code", "→ " + example.expected));
        } else {
          card.append(element("small", example.topic), element("h3", example.name + " ↗"),
            element("pre", example.source));
        }
        entries.append(card);
      }
    }
    const count = entries.childElementCount;
    const unit = manual ? "chapter" : "example";
    get("matches").textContent = count ? count + " " + unit + (count === 1 ? "" : "s") : "No matches";
  }
  function navigate() {
    manual = location.hash === "#tva" || location.hash === "#manual" || location.hash.startsWith("#manual/");
    const [file, section] = location.hash.slice("#manual/".length).split("#");
    topic.value = chapters.get(file)?.topic ?? "";
    query.value = "";
    render();
    if (manual && chapters.has(file)) {
      const page = get(file);
      // Old bookmarks may name a section now in a sibling chapter or
      // replaced by a link to another guide.
      const findSection = (root, selector) => Array.from(root.querySelectorAll(selector))
        .find(node => encodeURIComponent(slug(node.textContent)) === section);
      const target = section && (findSection(page, "h3") || findSection(entries, "h3")
        || findSection(page, "a"));
      const chapter = target ? target.closest("details") : page;
      for (const entry of entries.children) entry.open = entry === chapter;
      if (target && target.matches("a")) target.focus();
      (target || page).scrollIntoView();
    }
  }
  query.oninput = topic.onchange = () => {
    history.replaceState(null, "", manual ? "#manual" : "#examples");
    render();
  };
  for (const id of ["native", "manual"]) get(id).onclick = () => {
    manual = id === "manual";
    history.replaceState(null, "", manual ? "#manual" : "#examples");
    render();
  };
  window.addEventListener("hashchange", navigate);
  navigate();
}
load().catch(() => get("matches").textContent = "Could not load the library. Reload to retry.");

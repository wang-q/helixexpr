const get = id => document.getElementById(id);
const query = get("query"), topic = get("topic"), entries = get("entries");
const url = new URL(location.href);
let originals = url.hash === "#tva";
const element = (tag, text) => {
  const node = document.createElement(tag);
  node.textContent = text;
  return node;
};

async function load() {
  const [catalog, reference] = await Promise.all(["catalog", "reference"].map(async name =>
    (await fetch("./" + name + ".json")).json()));
  for (const name of Object.keys(reference)) topic.add(new Option(name, name));

  function render() {
    get("native").setAttribute("aria-pressed", !originals);
    get("original").setAttribute("aria-pressed", originals);
    get("notice").hidden = !originals;
    const term = query.value.trim().toLowerCase();
    const matches = (name, text) => (!topic.value || topic.value === name)
      && (name + " " + text).toLowerCase().includes(term);
    entries.replaceChildren();
    entries.className = originals ? "chapters" : "cards";
    if (originals) {
      for (const [name,{path,text}] of Object.entries(reference)) {
        if (!matches(name, text)) continue;
        const chapter = document.createElement("details");
        chapter.open = Boolean(topic.value || term);
        const link = element("a", "Read on GitHub ↗");
        link.href = "https://github.com/wang-q/helixexpr/blob/main/reference/tva/" + path;
        chapter.append(element("summary", name), link);
        // Keep multiline shell commands intact, including their comments.
        for (const [i,part] of text.split(/^```\w*[ \t]*$/m).entries()) {
          if (i % 2) {
            chapter.append(element("pre", part.trim()));
          } else {
            for (const line of part.trim().split(/\n\n+/)) {
              if (!line) continue;
              if (line.startsWith("|")) chapter.append(element("pre", line));
              else if (line.startsWith("#")) chapter.append(element("h3", line.replace(/^#+ /, "")));
              else chapter.append(element("p", line));
            }
          }
        }
        if (term) {
          for (const node of [...chapter.children].slice(2)) {
            if (!node.matches("h3") && !matches(name, node.textContent)) node.hidden = true;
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
    get("matches").textContent = count ? count + (originals ? " chapters" : " examples") : "No matches";
  }
  query.oninput = topic.onchange = render;
  for (const id of ["native","original"]) get(id).onclick = () => {
    originals = id === "original";
    history.replaceState(null, "", originals ? "#tva" : "#examples");
    render();
  };
  render();
}
load().catch(() => get("matches").textContent = "Could not load the library. Reload to retry.");

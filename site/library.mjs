import {docs, indexFunctions, indexManual, inlineMarkup, manualLink, resolveChapter, topicsFor} from "./manual.mjs";

const get = id => document.getElementById(id);
const query = get("query"), topic = get("topic"), entries = get("entries");
const previousTopics = new Map([
  ["Specification", "Language"],
  ["Start here", "Examples"],
  ["Tutorial and examples", "Examples"],
  ["Migration", "Background"],
]);

function element(tag, text = "") {
  const node = document.createElement(tag);
  node.textContent = text;
  return node;
}

function link(text, href) {
  const node = element("a", text);
  node.href = href;
  return node;
}

async function load() {
  const [catalog, reference] = await Promise.all(["catalog", "reference"].map(async name =>
    (await fetch("./" + name + ".json")).json()));
  const chapters = indexManual(reference);
  const functions = indexFunctions(chapters);
  const quick = new Map(catalog.filter(x => x.expected !== undefined).map(x => [x.source, x.id]));
  const groups = {
    examples: catalog.filter(e => e.section.startsWith("examples/")),
    reference: catalog.filter(e => !e.section.startsWith("examples/")),
    manual: [...chapters.values()],
  };
  let mode;

  // Render only the Markdown used in the handbooks, always as text nodes.
  function inline(node, text, file) {
    let start = 0;
    for (const match of text.matchAll(inlineMarkup)) {
      node.append(text.slice(start, match.index));
      if (match[1]) node.append(element("code", match[1]));
      else if (match[2]) node.append(inline(link("", manualLink(chapters, file, match[3])), match[2], file));
      else node.append(inline(element("strong"), match[4], file));
      start = match.index + match[0].length;
    }
    node.append(text.slice(start));
    return node;
  }

  function table(block, file) {
    const wrapper = element("div");
    wrapper.className = "table";
    const grid = element("table");
    for (const [i, line] of block.split("\n").entries()) {
      if (i === 1) continue;
      const row = grid.insertRow();
      for (const cell of line.slice(1, -1).split(/(?<!\\)\|/)) {
        const node = inline(element(i ? "td" : "th"), cell.trim().replaceAll("\\|", "|"), file);
        if (file === "spec/quick.md" && i && !row.cells.length) {
          const run = link("", "./#" + quick.get(node.textContent));
          run.append(...node.childNodes);
          node.append(run);
        }
        row.append(node);
      }
    }
    wrapper.append(grid);
    return wrapper;
  }

  function appendBody(page, body, file) {
    for (const [i, part] of body.split(/^```\w*[ \t]*$/m).entries()) {
      if (i % 2) {
        page.append(element("pre", part.slice(1, -1)));
        continue;
      }
      for (const block of part.trim().split(/\n\n+/)) {
        if (!block) continue;
        if (block.startsWith("|")) page.append(table(block, file));
        else if (/^(-|1\.) /.test(block)) {
          const list = element(block.startsWith("-") ? "ul" : "ol");
          for (const item of block.split(/^(?:-|\d+\.) /m).slice(1)) {
            list.append(inline(element("li"), item, file));
          }
          page.append(list);
        } else page.append(inline(element("p"), block, file));
      }
    }
  }

  function read(bookmark) {
    const id = resolveChapter(chapters, bookmark);
    const file = id.split("#")[0];
    const {topic, title, sections} = chapters.get(file);
    document.title = title + " · helixexpr";
    const page = element("article");
    page.lang = "zh";
    const bar = element("div");
    bar.className = "chapter-tools";
    bar.lang = "en";
    const jump = element("select");
    jump.setAttribute("aria-label", "On this page");
    jump.add(new Option("On this page", ""));
    jump.onchange = () => {
      if (jump.value) location.assign("#manual/" + jump.value);
      jump.value = "";
    };
    bar.append(link("← All chapters", "#manual"), jump, link("GitHub ↗", docs + file));
    for (const section of sections) {
      const heading = inline(element("h" + (section.level + 1)), section.heading, file);
      // Repeating the current link scrolls natively without a hashchange.
      heading.id = "manual/" + section.id;
      heading.tabIndex = -1;
      if (section.level > 1) {
        jump.add(new Option("　".repeat(section.level - 2) + section.title, section.id));
        const anchor = link("#", "#" + heading.id);
        anchor.className = "permalink";
        anchor.setAttribute("aria-label", section.title);
        heading.append(anchor);
      }
      page.append(heading);
      if (section.level === 1) page.append(bar);
      const calls = functions.filter(f => f.section === section.id);
      if (calls.length) {
        const list = element("div");
        list.className = "calls";
        for (const {signature, result} of calls) {
          const item = element("span");
          item.append(element("code", signature), " → " + result);
          list.append(item);
        }
        page.append(list);
      }
      appendBody(page, section.body, file);
    }
    page.append(link("↑ " + title, "#manual/" + file));
    entries.className = "reader";
    entries.replaceChildren(page);
    get("matches").textContent = topic + " · " + title;
    const target = get("manual/" + id);
    target.focus({preventScroll:true});
    target.scrollIntoView();
  }

  function contents(term) {
    entries.className = "chapters";
    const full = term.startsWith("std:");
    const calls = term && (!topic.value || topic.value === "Functions")
      ? functions.filter(f => (full ? f.qualified : f.signature)?.startsWith(term)) : [];
    const destinations = new Set(calls.map(f => f.section));
    let count = 0;
    for (const name of topicsFor(chapters.values())) {
      if (topic.value && topic.value !== name) continue;
      const group = element("article");
      group.append(element("h2", name));
      for (const [file, chapter] of chapters) {
        if (chapter.topic !== name) continue;
        const whole = (name + " " + chapter.title).toLowerCase().includes(term);
        const matches = whole ? [] : chapter.sections.filter(s =>
          destinations.has(s.id) || (s.title + " " + s.body).toLowerCase().includes(term));
        if (!whole && !matches.length) continue;
        const item = element("div");
        item.lang = "zh";
        item.append(link(chapter.title, "#manual/" + file));
        for (const section of matches) {
          if (section.level > 1) item.append(link(section.title, "#manual/" + section.id));
        }
        group.append(item);
        count++;
      }
      if (group.childElementCount > 1) entries.append(group);
    }
    if (calls.length) {
      const file = "functions/README.md";
      const signatures = calls.map(f => full ? f.row.replace(f.signature, f.qualified) : f.row);
      const result = element("article");
      result.className = "signatures";
      result.lang = "zh";
      result.append(table(["| 调用 | 返回 | 说明 |", "", ...signatures].join("\n"), file));
      entries.prepend(result);
    }
    return count;
  }

  function examples(term) {
    entries.className = "example-groups";
    let count = 0;
    for (const name of topicsFor(groups[mode])) {
      if (topic.value && topic.value !== name) continue;
      const items = groups[mode].filter(example => example.topic === name &&
        [example.topic, example.name, example.source].some(t => t.toLowerCase().includes(term)));
      if (!items.length) continue;
      const group = element("section");
      group.className = "example-group";
      group.append(element("h2", name));
      const cards = element("div");
      cards.className = "cards";
      for (const example of items) {
        const card = link("", "./#" + example.id);
        if (example.expected !== undefined) {
          card.append(element("small", example.topic + " · " + example.name + " ↗"),
            element("pre", example.source), element("code", "→ " + example.expected));
        } else {
          const preview = element("pre");
          preview.append(element("span", example.source));
          card.append(element("h3", example.name + " ↗"), preview);
        }
        cards.append(card);
      }
      group.append(cards);
      entries.append(group);
      count += items.length;
    }
    return count;
  }

  function render() {
    entries.replaceChildren();
    const term = query.value.trim().toLowerCase();
    const manual = mode === "manual";
    const count = manual ? contents(term) : examples(term);
    const unit = manual ? "chapter" : "example";
    get("matches").textContent = count ? count + " " + unit + (count === 1 ? "" : "s") : "No matches";
    document.title = "helixexpr · " + (manual ? "Manual" : "Example library");
  }

  function navigate() {
    const [path, args] = location.hash.split("?");
    const filters = new URLSearchParams(args);
    const selected = filters.get("topic") || "";
    const tutorial = path === "#examples" && selected === "Tutorial";
    const manual = tutorial || path === "#tva" || path === "#manual" || path.startsWith("#manual/");
    // Older links used #examples for quick reference topics as well.
    const lookup = path === "#reference" || groups.reference.some(e => e.topic === selected);
    mode = manual ? "manual" : lookup ? "reference" : "examples";
    for (const id of Object.keys(groups)) get(id).setAttribute("aria-pressed", id === mode);
    get("notice").hidden = !manual;
    topic.replaceChildren(new Option("All topics", ""));
    for (const name of topicsFor(groups[mode])) topic.add(new Option(name, name));
    topic.value = manual ? previousTopics.get(selected) ?? selected : selected;
    if (topic.selectedIndex < 0) topic.value = "";
    query.value = filters.get("q") || "";
    if (tutorial) return read("examples/tutorial.md");
    if (path.startsWith("#manual/")) return read(path.slice(8));
    render();
    window.scrollTo(0, 0);
  }

  function route(view, name) {
    const filters = new URLSearchParams();
    if (name) filters.set("topic", name);
    if (query.value) filters.set("q", query.value);
    return "#" + view + (filters.size ? "?" + filters : "");
  }
  query.oninput = topic.onchange = () => {
    history.replaceState(null, "", route(mode, topic.value));
    render();
  };
  for (const id of Object.keys(groups)) get(id).onclick = () => {
    location.hash = route(id, "");
  };
  window.addEventListener("hashchange", navigate);
  navigate();
}
load().catch(() => get("matches").textContent = "Could not load the library. Reload to retry.");

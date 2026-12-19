export const docs = "https://github.com/wang-q/helixexpr/blob/main/docs/";
export const topicsFor = items => [...new Set(Array.from(items, item => item.topic))];

// Use the same headings for the reader, search results and fragment links.
// Some headings are themselves links, e.g. the Rosetta Code tasks.
export function indexManual(reference) {
  const chapters = new Map();
  for (const [file, {topic, text}] of Object.entries(reference)) {
    const sections = text.split(/^(?=#{1,3} )/m).map(part => {
      const first = part.indexOf("\n");
      const level = part.indexOf(" ");
      const heading = part.slice(level + 1, first);
      const title = heading.replace(/\[([^\]]+)\]\([^)]+\)/g, "$1");
      const slug = title.toLowerCase().replace(/[^\p{L}\p{N}_ -]/gu, "").replaceAll(" ", "-");
      const id = level === 1 ? file : file + "#" + slug;
      return {id, level, title, heading, body:part.slice(first + 1).trim()};
    });
    chapters.set(file, {topic, title:sections[0].title, sections});
  }
  return chapters;
}

export function manualLink(chapters, file, href) {
  const dest = new URL(href, docs + file);
  const path = dest.href.split("#")[0].slice(docs.length);
  if (dest.href.startsWith(docs) && chapters.has(path)) {
    return "#manual/" + path + decodeURIComponent(dest.hash);
  }
  if (dest.href.startsWith("https://wang-q.github.io/helixexpr/")) return "./" + dest.hash;
  return dest.protocol === "https:" ? dest.href : "";
}

// Resolve old handbook bookmarks within the chapters they were split into.
// The specification and migration notes can have identically named sections.
export function resolveChapter(chapters, bookmark) {
  try {
    bookmark = decodeURIComponent(bookmark);
  } catch {
    // Keep the chapter readable even if a copied fragment ends mid-character.
    bookmark = bookmark.split("#")[0];
  }
  const [file, anchor] = bookmark.split("#");
  if (!chapters.has(file)) return "README.md";
  if (!anchor) return file;
  if (bookmark === "LANGUAGE.md#从-tva-迁移") return "MIGRATION.md#改写表达式";
  const moved = {
    "LANGUAGE.md":["CLI.md", "EXAMPLES.md"],
    "CLI.md":["cli/input.md", "cli/output.md"],
    "HOST.md":["host/rows.md", "host/functions.md"],
    "expr/functions.md":["expr/literals.md", "expr/operators.md", "expr/numbers.md",
      "expr/text.md", "expr/datetime.md", "expr/collections.md", "expr/higher-order.md"],
    "expr/text.md":["expr/datetime.md"],
    "expr/collections.md":["expr/higher-order.md"],
    "expr/syntax.md":["expr/lambda.md", "TROUBLESHOOTING.md"],
    "expr/fmt.md":["cli/recipes.md"],
  };
  for (const path of [file, ...(moved[file] ?? [])]) {
    const dest = path + "#" + anchor;
    if (chapters.get(path).sections.some(section => section.id === dest)) return dest;
  }
  return file;
}

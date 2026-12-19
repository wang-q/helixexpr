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
  const playground = "https://wang-q.github.io/helixexpr/";
  if (dest.href.startsWith(playground)) return "./" + dest.href.slice(playground.length);
  return dest.protocol === "https:" ? dest.href : "";
}

// A chapter may have split more than once. Keep the primary destination
// first, and only search its successors for a matching section. Otherwise
// names such as 关联列表 could lead to the specification or the quick table.
const previous = new Map([
  ["LANGUAGE.md", ["language/README.md", "cli/README.md", "cli/options.md", "examples/playground.md"]],
  ["CLI.md", ["cli/README.md", "cli/options.md", "cli/input.md", "cli/output.md", "design/cli.md"]],
  ["HOST.md", ["host/README.md", "host/rows.md", "host/functions.md", "host/programs.md"]],
  ["SPEC.md", ["spec/README.md"]],
  ["DESIGN.md", ["design/README.md", "design/hosts.md", "design/cli.md"]],
  ["COMPARISON.md", ["design/comparison.md"]],
  ["EXAMPLES.md", ["examples/README.md", "examples/playground.md"]],
  ["QUICK.md", ["examples/quick.md"]],
  ["expr/rosetta.md", ["examples/rosetta.md"]],
  ["expr/literals.md", ["language/values.md"]],
  ["expr/variables.md", ["language/variables.md"]],
  ["expr/operators.md", ["language/operators.md"]],
  ["expr/syntax.md", ["language/calls.md", "language/lambda.md", "TROUBLESHOOTING.md"]],
  ["expr/lambda.md", ["language/lambda.md"]],
  ["expr/functions.md", ["functions/README.md", "language/values.md", "language/operators.md",
    "functions/numbers.md", "functions/text.md", "functions/regex.md", "functions/datetime.md",
    "functions/collections.md", "functions/higher-order.md", "language/associations.md", "functions/environment.md"]],
  ["expr/numbers.md", ["functions/numbers.md"]],
  ["expr/text.md", ["functions/text.md", "functions/regex.md", "functions/datetime.md"]],
  ["expr/datetime.md", ["functions/datetime.md"]],
  ["expr/collections.md", ["functions/collections.md", "functions/higher-order.md", "language/associations.md"]],
  ["expr/higher-order.md", ["functions/higher-order.md", "language/associations.md"]],
  ["expr/fmt.md", ["functions/fmt.md", "cli/recipes.md"]],
]);

export function resolveChapter(chapters, bookmark) {
  try {
    bookmark = decodeURIComponent(bookmark);
  } catch {
    // Keep the chapter readable even if a copied fragment ends mid-character.
    bookmark = bookmark.split("#")[0];
  }
  const [file, anchor] = bookmark.split("#");
  if (bookmark === "LANGUAGE.md#从-tva-迁移") return "MIGRATION.md#改写表达式";
  const paths = previous.get(file) ?? [file];
  if (!chapters.has(paths[0])) return "README.md";
  if (anchor) {
    for (const path of paths) {
      const dest = path + "#" + anchor;
      if (chapters.get(path).sections.some(section => section.id === dest)) return dest;
    }
  }
  return paths[0];
}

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

// Former specification chapters now start at a section. Their identically
// named case tables have separate destinations in the conformance appendix.
const oldSpec = new Map([
  ["spec/01-lexical.md", ["spec/syntax.md#源码与分词", "01-词法"]],
  ["spec/02-grammar.md", ["spec/syntax.md#程序", "02-文法"]],
  ["spec/03-values.md", ["spec/values.md#值的集合", "03-值与类型"]],
  ["spec/04-bindings.md", ["spec/evaluation.md#名字空间", "04-名称与绑定"]],
  ["spec/05-evaluation.md", ["spec/evaluation.md#一次求值", "05-求值"]],
  ["spec/06-operators.md", ["spec/values.md#算术", "06-运算符"]],
  ["spec/07-functions.md", ["spec/functions.md#调用约定", "07-函数"]],
  ["spec/08-errors.md", ["spec/diagnostics.md#失败阶段", "08-错误"]],
  ["spec/09-limits.md", ["spec/diagnostics.md#资源限制", "09-资源限制"]],
  ["spec/10-extensions.md", ["spec/evaluation.md#核心和注册表", "10-宿主与扩展"]],
]);

const movedSections = new Map([
  ["LANGUAGE.md#从-tva-迁移", "MIGRATION.md#改写表达式"],
  ["language/values.md#布尔值与匿名函数", "spec/values.md#真假"],
  ["language/operators.md#乘方与负号", "spec/syntax.md#乘方和前缀"],
  ["language/operators.md#取余", "spec/values.md#算术"],
  ["language/operators.md#管道和分组", "language/calls.md#管道和分组"],
  ["language/calls.md#表达式元素与求值", "language/evaluation.md"],
  ["spec/04-bindings.md#模板与跨次求值", "spec/evaluation.md#模板引用"],
  ["spec/07-functions.md#关联列表", "spec/values.md#关联列表"],
  ["spec/07-functions.md#集合比较", "spec/values.md#集合比较"],
  ["spec/09-limits.md#可观察行为", "spec/diagnostics.md#资源限制"],
  ["spec/10-extensions.md#嵌入-hxs", "design/hosts.md#嵌入-hxs"],
]);

export function resolveChapter(chapters, bookmark) {
  try {
    bookmark = decodeURIComponent(bookmark);
  } catch {
    // Keep the chapter readable even if a copied fragment ends mid-character.
    bookmark = bookmark.split("#")[0];
  }
  if (movedSections.has(bookmark)) return movedSections.get(bookmark);
  const [file, anchor] = bookmark.split("#");
  const [entry, group] = oldSpec.get(file) ?? [];
  if (group && anchor === "核验用例") return "spec/cases.md#" + group;
  const paths = previous.get(file) ?? [entry?.split("#")[0] ?? file];
  if (!chapters.has(paths[0])) return "README.md";
  if (anchor) {
    for (const path of paths) {
      const dest = path + "#" + anchor;
      // Some sections moved again after expr/ was split into handbooks.
      if (movedSections.has(dest)) return movedSections.get(dest);
      if (chapters.get(path).sections.some(section => section.id === dest)) return dest;
    }
  }
  return entry ?? paths[0];
}

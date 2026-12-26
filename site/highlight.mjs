// Consume whole names and references before looking for a new q( token.
// Allow unfinished text while editing. The Rust lexer reports syntax errors.
const identifier = /[_\p{Alphabetic}][_\p{Alphabetic}\p{N}]*/u;
const tokens = new RegExp([
  /(?<comment>\/\/[^\n]*)/,
  /(?<text>q\((?:\\[\s\S]|[^()\\])*\)?|"[^"]*"?|'[^']*'?)/,
  /(?<var>@(?:"[^"]*"?|'[^']*'?|\d+|[_\p{Alphabetic}][_\p{Alphabetic}\p{N}]*))/u,
  /(?<num>\d+(?:\.\d+)?(?:[eE][+-]?\d+)?)/,
  /(?<colon>:)/,
  new RegExp("(?<word>" + identifier.source + ")", "u")
].map(re => re.source).join("|"), "gu");

const keywords = new Set(["as", "true", "false", "null", "NaN", "Inf", "not", "and", "or",
  "eq", "ne", "lt", "le", "gt", "ge"]);

// Match the lexer's whitespace and line comments between name parts.
const gap = /(?:\p{White_Space}|\/\/[^\n]*\n)*/u.source;
const argumentsFollow = new RegExp("^" + gap + "\\(", "u");
const memberFollows = new RegExp("^" + gap + ":" + gap + "(?!q\\()(" + identifier.source + ")", "u");

export function* highlights(source) {
  let field = false, member = -1, end = 0;
  for (const match of source.matchAll(tokens)) {
    const start = match.index;
    if (start < end) continue;
    let text = match[0];
    const kind = Object.keys(match.groups).find(key => match.groups[key]);
    // A field in @r:ops:len is never the start of a qualified name.
    const isField = field;
    if (kind !== "comment") field = kind === "colon";
    if (kind === "colon") continue;
    if (kind === "word" && start !== member && !keywords.has(text)) {
      const rest = source.slice(start + text.length);
      const suffix = !isField && text !== "_" && memberFollows.exec(rest);
      if (suffix) {
        const last = start + text.length + suffix[0].length;
        if (suffix[0].includes("//")) {
          member = last - suffix[1].length; // Leave intervening comments visible.
        } else {
          text += suffix[0];
          end = last;
        }
      } else if (!argumentsFollow.test(rest)) continue;
    }
    yield {start, kind, text};
  }
}

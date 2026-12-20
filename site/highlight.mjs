// Consume whole names and references before looking for a new q( token.
// Allow unfinished text while editing. The Rust lexer reports syntax errors.
const tokens = new RegExp([
  /(?<comment>\/\/[^\n]*)/,
  /(?<text>q\((?:\\[\s\S]|[^()\\])*\)?|"[^"]*"?|'[^']*'?)/,
  /(?<var>@(?:"[^"]*"?|'[^']*'?|\d+|[_\p{Alphabetic}][_\p{Alphabetic}\p{N}]*))/u,
  /(?<num>\d+(?:\.\d+)?(?:[eE][+-]?\d+)?)/,
  /(?<word>[_\p{Alphabetic}][_\p{Alphabetic}\p{N}]*)/u
].map(re => re.source).join("|"), "gu");

const keywords = new Set(["as", "true", "false", "null", "NaN", "Inf", "not", "and", "or",
  "eq", "ne", "lt", "le", "gt", "ge"]);

// Match the lexer's whitespace and line comments between a name and its arguments.
const argumentsFollow = /^(?:\p{White_Space}|\/\/[^\n]*\n)*\(/u;

export function* highlights(source) {
  for (const match of source.matchAll(tokens)) {
    const text = match[0], start = match.index;
    const kind = Object.keys(match.groups).find(key => match.groups[key]);
    if (kind === "word" && !keywords.has(text) && !argumentsFollow.test(source.slice(start + text.length))) continue;
    yield {start, kind, text};
  }
}

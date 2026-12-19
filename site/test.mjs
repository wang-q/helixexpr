import assert from "node:assert/strict";
import {execFileSync} from "node:child_process";
import {readFile} from "node:fs/promises";
import {evaluate} from "./engine.mjs";
import {examples} from "./examples.mjs";
import {highlights} from "./highlight.mjs";
import {indexManual, manualLink, resolveChapter, topicsFor} from "./manual.mjs";

const wasm = await WebAssembly.compile(await readFile(process.argv[2]));
const colors = source => Array.from(highlights(source), token => [token.kind, token.text]);
const raw = "q(a//b\\(c\\))";
assert.deepEqual(colors(raw + " | len() // end"),
  [["text", raw], ["word", "len"], ["comment", "// end"]]);
assert.deepEqual(colors("seq(3) @q(2) q (1) q(4)"),
  [["word", "seq"], ["num", "3"], ["var", "@q"], ["num", "2"],
    ["word", "q"], ["num", "1"], ["text", "q(4)"]]);
assert.deepEqual(colors('@"x//y" + 1.2e-3 + @价格2'),
  [["var", '@"x//y"'], ["num", "1.2e-3"], ["var", "@价格2"]]);
assert.deepEqual(colors("q(中\\\\) // end"), [["text", "q(中\\\\)"], ["comment", "// end"]]);
assert.deepEqual(evaluate(wasm, raw + " | len()"), {type:"Int", value:"7"});
assert.deepEqual(evaluate(wasm, "q(😀(文))"), {error:"Syntax", start:4, end:5});
assert.deepEqual(evaluate(wasm, "-9223372036854775808**0"), {error:"Overflow", start:1, end:20});
assert.deepEqual(evaluate(wasm, "(-9223372036854775808)**0"), {type:"Int", value:"1"});
assert.deepEqual(evaluate(wasm, "1 as @f; print(1) | @f()"), {
  error:"Type", start:20, end:22, events:[["stdout","1\n"]]
});
assert.equal(examples.length, 6);
for (const [i, value] of ["[0, 3, 10]", '["002", "001", "003"]', "14", "0.5", '"中文 001 001"'].entries()) {
  assert.equal(evaluate(wasm, examples[i].source).value, value);
}
assert.deepEqual(evaluate(wasm, examples[5].source), {
  type:"Int", value:"12", events:[["stderr","Doubling each value\n"],["stdout","2\n"],["stdout","4\n"],["stdout","6\n"]]
});
assert.equal(evaluate(wasm, "[platform(),env('HOME'),cwd(),type(now())]").value, '["wasm", null, null, "datetime"]');
assert.equal(evaluate(wasm, "version()").type, "Text");
assert.deepEqual(evaluate(wasm, "if(false,print(0),1)"), {type:"Int", value:"1"});
assert.deepEqual(evaluate(wasm, "map(null,print(8) as @x); @x"), {
  type:"Int", value:"8", events:[["stdout","8\n"]]
});
assert.deepEqual(evaluate(wasm, 'reduce(null,print("中😀"),int("bad"))'), {
  error:"Type", start:25, end:28, events:[["stdout","中😀\n"]]
});
assert.deepEqual(evaluate(wasm, 'reduce(1,print("中😀"),int("bad"))'), {
  error:"Type", start:22, end:25, events:[["stdout","中😀\n"]]
});
assert.deepEqual(evaluate(wasm, "reduce(1,print(2),eprint(3))"), {
  error:"Type", start:0, end:6, events:[["stdout","2\n"],["stderr","3\n"]]
});
assert.deepEqual(evaluate(wasm, 'print("😀\\nError 0"); int(NaN)').events, [["stdout","😀\nError 0\n"]]);
assert.equal(evaluate(wasm, "print()").error, "Arity");
assert.deepEqual(evaluate(wasm, 'print(eprint(x=>int("bad")))'), {
  type:"Lambda", value:"<lambda>", events:[["stderr","<lambda>\n"],["stdout","<lambda>\n"]]
});
assert.equal(evaluate(wasm, 'str([[["f",x=>1]]])').value, JSON.stringify('[[["f",<lambda>]]]'));
assert.equal(evaluate(wasm, 'fmt("%()",x=>1)').error, "Type");
assert.equal(evaluate(wasm, 'min([x=>1,2])').value, "2");
assert.equal(evaluate(wasm, "env(1)").error, "Type");
assert.deepEqual(evaluate(wasm, "9007199254740993"), {type:"Int", value:"9007199254740993"});
assert.deepEqual(evaluate(wasm, "3 as @半径;\n@半径 % false"), {error:"Type", start:14, end:15});
assert.equal(evaluate(wasm, "[1%0, 1.0%0, 0%0, 5%2, 5.0%2]").value, "[NaN, NaN, NaN, 1, 1.0]");
assert.equal(evaluate(wasm, "[1/0,-1/0,sqrt(-1)]").value,"[Inf, -Inf, NaN]");
assert.equal(evaluate(wasm, "[item([1,2],-1),nth([1,2],0.9),slice([1,2],-2,-1),replace_nth([1,2],-1,3)]").value, "[2, 1, [1], [1, 3]]");
assert.equal(evaluate(wasm, "substr('a中😀b',-3.9,-1.9)").value, '"中😀"');
assert.equal(evaluate(wasm, "substr('abc',-1)").value, '"c"');
assert.equal(evaluate(wasm, "[is_finite(0),is_inf(-Inf),is_nan(0/0)]").value, "[true, true, true]");
assert.deepEqual(evaluate(wasm, '"中文" + 1'), {error:"Type", start:5, end:6});
assert.deepEqual(evaluate(wasm, "is_empty(x=>@x)"), {error:"Type", start:0, end:8});
assert.deepEqual(evaluate(wasm, "😀"), {error:"Syntax", start:0, end:2});
assert.equal(evaluate(wasm, "@missing").error, "UnknownName");
assert.equal(evaluate(wasm, "null").type, "Null");
assert.equal(evaluate(wasm, "1+2").value, "3");
assert.deepEqual(evaluate(wasm, "{x:2} as @r; @r:x"), {error:"Syntax", start:0, end:1});
assert.deepEqual(evaluate(wasm, "q(😀); {}"), {error:"Syntax", start:7, end:8});
assert.deepEqual(evaluate(wasm, "[['x',2],['x',3]] as @r; @r:x"), {type:"Int", value:"2"});
assert.deepEqual(evaluate(wasm, "[['x',2],[]]:价格"), {error:"Type", start:13, end:15});
assert.deepEqual(evaluate(wasm, "lookup([['x',1]],'y')"), {type:"Null", value:"null"});
assert.deepEqual(evaluate(wasm, "assoc([['x',null]],'x')"), {type:"List", value:'["x", null]'});
const home = await readFile(new URL("./index.html", import.meta.url), "utf8");
const cards = Array.from(home.matchAll(/<code>([^<]+)<\/code>/g), match => match[1]);
assert.equal(cards.length, 3);
for (const [i, value] of ["9", "6", "2"].entries()) {
  assert.deepEqual(evaluate(wasm, cards[i]), {type:"Int", value}, cards[i]);
}
assert.deepEqual(evaluate(wasm, "[['x',1.0],['y',[null,true]]]"), {type:"List", value:'[["x", 1.0], ["y", [null, true]]]'});

assert.equal(evaluate(wasm, "(f=>@f(@f)) as @loop; @loop(@loop)").error, "Limit");
assert.equal(evaluate(wasm, "map([1,2], first([x=>@x*2]))").value, "[2, 4]");
assert.equal(evaluate(wasm, "(a=>(x=>@a+@x)) as @make; @make(10)(5)").value, "15");
assert.equal(evaluate(wasm, "[['f',x=>@x*2]] as @r; @r:f(3)").value, "6");
const catalog = JSON.parse(await readFile(process.argv[3], "utf8"));
const chapters = indexManual(JSON.parse(await readFile(process.argv[5], "utf8")));
const destinations = new Set();
for (const {sections} of chapters.values()) {
  for (const {id} of sections) {
    assert.ok(!destinations.has(id), "Duplicate section: " + id);
    destinations.add(id);
  }
}
for (const [file, {sections}] of chapters) {
  for (const {heading, body} of sections) {
    for (const [, href] of (heading + "\n" + body).matchAll(/\]\(([^)\n]+)\)/g)) {
      const link = manualLink(chapters, file, href);
      if (link.startsWith("#manual/")) {
        assert.ok(destinations.has(link.slice(8)), file + " links to " + link);
      }
    }
  }
}
for (const {name, section} of [...catalog, ...examples]) {
  assert.ok(destinations.has(section), name + " links to " + section);
}
for (const [source, section] of [
  ['concat(1,2,3)', "expr/collections.md#concat"],
  ['split("1,2,3", ",")', "expr/text.md#split"],
  ['sin(0)', "expr/numbers.md#三角函数"],
  ['2 | pow(3,_)', "expr/syntax.md#管道调用"],
  ['fmt("%(:.2)",3.14159)', "expr/fmt.md#格式说明符"],
]) {
  assert.equal(catalog.find(e => e.source === source).section, section, source);
}
assert.ok(topicsFor(catalog).includes("Tutorial"));
assert.ok(!topicsFor(catalog).includes("Rust"));
assert.ok(topicsFor(chapters.values()).includes("Rust"));
assert.equal(manualLink(chapters, "expr/functions.md", "higher-order.md#map"), "#manual/expr/higher-order.md#map");
assert.equal(manualLink(chapters, "LANGUAGE.md", "https://wang-q.github.io/helixexpr/#offset"), "./#offset");
assert.match(manualLink(chapters, "README.md", "maintenance/README.md"), /^https:\/\/github\.com\//);
for (const [bookmark, target] of [
  ["expr/functions.md#类型判断", "expr/literals.md#类型判断"],
  ["expr/functions.md#高阶函数", "expr/higher-order.md#高阶函数"],
  ["expr/syntax.md#用匿名函数递归", "expr/lambda.md#用匿名函数递归"],
  ["expr/fmt.md#与-gnu-parallel-一起使用", "cli/recipes.md#与-gnu-parallel-一起使用"],
  ["expr/text.md#日期时间", "expr/datetime.md#日期时间"],
  ["expr/functions.md#日期时间", "expr/datetime.md#日期时间"],
  ["expr/syntax.md#输出与错误", "TROUBLESHOOTING.md#输出与错误"],
  ["CLI.md#表头和分隔符", "cli/input.md#表头和分隔符"],
  ["LANGUAGE.md#从-tva-迁移", "MIGRATION.md#改写表达式"],
  ["LANGUAGE.md#快速示例", "EXAMPLES.md#快速示例"],
  ["HOST.md#连续求值环境", "host/rows.md#连续求值环境"],
  ["HOST.md#调用函数值", "host/functions.md#调用函数值"],
  ["spec/07-functions.md#高阶函数", "spec/07-functions.md#高阶函数"],
  ["expr/functions.md#" + encodeURIComponent("标准环境"), "expr/functions.md#标准环境"],
  ["expr/functions.md#%", "expr/functions.md"],
  ["expr/functions.md#%E4%B8", "expr/functions.md"],
  ["%zz", "README.md"],
]) {
  assert.equal(resolveChapter(chapters, bookmark), target);
  assert.ok(destinations.has(target));
}
console.log("Verified " + chapters.size + " manual chapters and their section links");
const expected = JSON.parse(await readFile(new URL("./expected.json", import.meta.url), "utf8"));
expected.bottles = Array.from({length:99}, (_, i) =>
  `${99-i} bottles of beer on the wall,\n${99-i} bottles of beer!\nTake one down, pass it around,\n${98-i} bottles of beer on the wall!`).join("\n\n");
assert.equal(new Set(catalog.map(x => x.id)).size, catalog.length);
assert.equal(catalog.filter(x => x.expected !== undefined).length, 195);
assert.deepEqual(catalog.filter(x => x.expected === undefined).map(x => x.id).sort(), Object.keys(expected).sort());
for (const example of catalog) {
  const result = evaluate(wasm, example.source);
  assert.ok(!result.error, example.id + ": " + JSON.stringify(result));
  if (example.id === "output-channels") assert.deepEqual(result.events,[["stdout","out\n"],["stderr","err\n"]]);
  const native = execFileSync(process.argv[4], [], {input:example.source, encoding:"utf8",stdio:["pipe","pipe","pipe"]});
  assert.equal(native.trimEnd().replace(example.id === "output-channels" ? "out\n" : "", ""), result.type + "\n" + result.value, example.id);
  if (example.expected !== undefined) {
    assert.deepEqual(result, {type:example.name, value:example.expected}, example.source);
  } else assert.deepEqual(JSON.parse(result.value), expected[example.id], example.name);
}
console.log("Verified " + catalog.length + " handbook examples");

const rows = "// rows: 100 120 85\n";
assert.deepEqual(evaluate(wasm, "// rows: 001  10\n@value"), {type:"List", value:"[1, 10]"});
assert.deepEqual(evaluate(wasm, "// rows:\n@value"), {type:"List", value:"[]"});
assert.equal(evaluate(wasm, " // rows: 1 4\n@value").error, "UnknownName");
assert.equal(evaluate(wasm, "// rows: " + "1 ".repeat(1001) + "\n@1").error, "Limit");
const delta = "if(@__index==1,x=>@x-@1,@__f) as @__f; @__f(@1)";
assert.equal(evaluate(wasm, rows + delta).value, "[0, 20, -15]");
assert.equal(evaluate(wasm, "// rows: 1 4\n" + delta).value, "[0, 3]");
assert.equal(evaluate(wasm, rows + "if(@__index==1,[[['f',x=>@x+@1]]],@__fs) as @__fs; first(@__fs):f(@1)").value, "[200, 220, 185]");
assert.equal(evaluate(wasm, "// rows: " + "1 ".repeat(97) + "\n(x=>@__f) as @__f; 0").error, "Limit");
assert.equal(evaluate(wasm, rows + "@missing").start, rows.length);

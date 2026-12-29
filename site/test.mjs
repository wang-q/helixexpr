import assert from "node:assert/strict";
import {spawnSync} from "node:child_process";
import {pathToFileURL} from "node:url";
import {readFile} from "node:fs/promises";
import {evaluate} from "./engine.mjs";
import {highlights} from "./highlight.mjs";
import {indexFunctions, indexManual, inlineMarkup, manualLink, resolveChapter, topicsFor} from "./manual.mjs";

const wasm = await WebAssembly.compile(await readFile(process.argv[2]));
const colors = source => Array.from(highlights(source), token => [token.kind, token.text]);
const commentedCall = '" a " | str:trim // ignore (\n // next\n()';
assert.deepEqual(colors(commentedCall), [
  ["text", '" a "'], ["word", "str:trim"], ["comment", "// ignore ("], ["comment", "// next"]
]);
assert.deepEqual(evaluate(wasm, commentedCall), {type:"Text", value:'"a"'});
assert.deepEqual(colors("trim // ("), [["comment", "// ("]]);
for (const op of ["eq", "ne", "lt", "le", "gt", "ge"]) {
  const name = "str:" + op;
  assert.deepEqual(colors(name + "(@a,@b)"), [["word", name], ["var", "@a"], ["var", "@b"]]);
  assert.deepEqual(colors("'中😀' " + op + " ''"), [["text", "'中😀'"], ["text", "''"]]);
  assert.deepEqual(evaluate(wasm, "'中😀' " + op + " ''"), {error:"Syntax", start:6, end:8});
  assert.deepEqual(evaluate(wasm, "'中😀'; " + name + "('a',null)"), {error:"Type", start:7, end:13});
}
assert.deepEqual(colors("abs\u0085(-1)"), [["word", "abs"], ["num", "1"]]);
assert.deepEqual(evaluate(wasm, "abs\u0085(-1)"), {type:"Int", value:"1"});
assert.deepEqual(colors("abs\uFEFF(-1)"), [["num", "1"]]);
assert.deepEqual(evaluate(wasm, "abs\uFEFF(-1)"), {error:"Syntax", start:3, end:4});
const raw = "q(a//b\\(c\\))";
assert.deepEqual(colors(raw + " | len() // end"),
  [["text", raw], ["word", "len"], ["comment", "// end"]]);
assert.deepEqual(colors("seq(3) @q(2) q (1) q(4)"),
  [["word", "seq"], ["num", "3"], ["var", "@q"], ["num", "2"],
    ["word", "q"], ["num", "1"], ["text", "q(4)"]]);
assert.deepEqual(colors('@"x//y" + 1.2e-3 + @价格2'),
  [["var", '@"x//y"'], ["num", "1.2e-3"], ["var", "@价格2"]]);
assert.deepEqual(colors("q(中\\\\) // end"), [["text", "q(中\\\\)"], ["comment", "// end"]]);
assert.deepEqual(evaluate(wasm, raw + " | len()"), {type:"Int", value:"1"});
assert.deepEqual(evaluate(wasm, raw + " | str:len()"), {type:"Int", value:"7"});
assert.deepEqual(colors("map([-2],std:abs) | std:len()"), [
  ["word", "map"], ["num", "2"], ["word", "std:abs"], ["word", "std:len"]
]);
assert.deepEqual(colors("@str:len('上海')"), [
  ["var", "@str"], ["word", "len"], ["text", "'上海'"]
]);
assert.deepEqual(colors("@r:ops:len() @r : ops : len"), [
  ["var", "@r"], ["word", "len"], ["var", "@r"]
]);
assert.deepEqual(colors("str : len, std // note\n : abs, lib:q(a)"), [
  ["word", "str : len"], ["word", "std"], ["comment", "// note"],
  ["word", "abs"], ["text", "q(a)"]
]);
assert.deepEqual(evaluate(wasm, "map(['上海',2],str:len)"), {error:"Type", start:13, end:20});
assert.deepEqual(evaluate(wasm, '"😀"; std:map as @筛; @筛(print([1]),std:pow)'), {
  error:"Arity", start:21, end:23
});
assert.deepEqual(evaluate(wasm, "(std:map)(print([1]),std:pow)"), {error:"Arity", start:9, end:10});
assert.deepEqual(evaluate(wasm, "std:pow | map(print([1]),_)"), {error:"Arity", start:10, end:13});
assert.deepEqual(evaluate(wasm, "first([std:map])(print([1]),std:pow)"), {
  error:"Arity", start:7, end:14, events:[["stdout","[1]\n"]]
});
assert.deepEqual(evaluate(wasm, "q(😀(文))"), {error:"Syntax", start:4, end:5});
assert.deepEqual(evaluate(wasm, "1++2"), {error:"Syntax", start:1, end:3});
assert.deepEqual(evaluate(wasm, "'😀'--2"), {error:"Syntax", start:4, end:6});
assert.deepEqual(evaluate(wasm, "-pow(9223372036854775808,0)"), {error:"Overflow", start:5, end:24});
assert.deepEqual(evaluate(wasm, "pow(-9223372036854775808,0)"), {type:"Int", value:"1"});
assert.deepEqual(evaluate(wasm, "1 as @f; print(1) | @f()"), {
  error:"Type", start:20, end:22, events:[["stdout","1\n"]]
});
assert.deepEqual(evaluate(wasm, 'print("中😀")\n(print(2))'), {
  error:"Type", start:13, end:14, events:[["stdout","中😀\n"]]
});
const {examples} = await import(new URL("./examples.mjs", pathToFileURL(process.argv[3])));
assert.deepEqual(examples.map(e => e.name),
  ["Word counts", "Sort rows", "Dot product", "Run lengths", "Pascal's triangle", "Output"]);
const readme = await readFile(new URL("../README.md", import.meta.url), "utf8");
const trace = readme.match(/```helixexpr\n([\s\S]*?)\n```/)[1];
assert.equal(trace, examples[5].source);
assert.deepEqual(evaluate(wasm, trace.replace("print(@x * 2)", "@x * 2")), {
  type:"Int", value:"12", events:[["stderr","Doubling each value\n"]]
});
assert.equal(examples[0].section, "examples/text-and-groups.md#word-frequency");
assert.deepEqual(JSON.parse(evaluate(wasm, examples[0].source).value).slice(0, 3),
  [["the", 3], ["brown", 2], ["fox", 2]]);
for (const [i, value] of [
  [1, '["002", "001", "003"]'], [2, "3"], [3, '[[["A", 3], ["B", 2], ["A", 1]], "AAABBA"]'],
  [4, "[[1], [1, 1], [1, 2, 1], [1, 3, 3, 1], [1, 4, 6, 4, 1], [1, 5, 10, 10, 5, 1]]"],
]) assert.equal(evaluate(wasm, examples[i].source).value, value);
assert.deepEqual(evaluate(wasm, examples[5].source), {
  type:"Int", value:"12", events:[["stderr","Doubling each value\n"],["stdout","2\n"],["stdout","4\n"],["stdout","6\n"]]
});
assert.equal(evaluate(wasm, "[platform(),env('HOME'),cwd(),type(date:now())]").value, '["wasm", null, null, "datetime"]');
assert.equal(evaluate(wasm, "version()").type, "Text");
assert.deepEqual(evaluate(wasm, "if(false,print(0),1)"), {type:"Int", value:"1"});
assert.deepEqual(evaluate(wasm, "any([0,1,2],x=>print(@x))"), {
  type:"Bool", value:"true", events:[["stdout","0\n"],["stdout","1\n"]]
});
assert.deepEqual(evaluate(wasm, "all([1,0,2],x=>eprint(@x))"), {
  type:"Bool", value:"false", events:[["stderr","1\n"],["stderr","0\n"]]
});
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
// A single message may cross several WASI writes and contain protocol-looking
// text. Framing counts UTF-16 units, while native diagnostics count UTF-8 bytes.
{
  const prefix = 'print(fmt("%(:😀>32768)","x")); eprint("stderr 2\\n中\\nNoResult");\r\n';
  const code = prefix + "int('坏')";
  const printed = "😀".repeat(32767) + "x\n";
  const warning = "stderr 2\n中\nNoResult\n";
  assert.deepEqual(evaluate(wasm, code), {
    error:"Type", start:prefix.length, end:prefix.length + 3,
    events:[["stdout",printed],["stderr",warning]]
  });
  const run = spawnSync(process.argv[4], [], {input:code, encoding:"utf8"});
  const start = Buffer.byteLength(prefix);
  assert.equal(run.status, 0);
  assert.equal(run.stdout, printed + "Error Type " + start + " " + (start + 3) + "\n");
  assert.equal(run.stderr, warning);
}
assert.equal(evaluate(wasm, "print()").error, "Arity");
assert.deepEqual(evaluate(wasm, 'print(eprint(x=>int("bad")))'), {
  type:"Lambda", value:"<lambda>", events:[["stderr","<lambda>\n"],["stdout","<lambda>\n"]]
});
assert.equal(evaluate(wasm, 'str([[["f",x=>1]]])').value, JSON.stringify('[[["f",<lambda>]]]'));
assert.equal(evaluate(wasm, 'fmt("%()",x=>1)').error, "Type");
assert.deepEqual(evaluate(wasm, 'min([x=>1,2])'), {error:"Type", start:0, end:3});
assert.deepEqual(evaluate(wasm, 'min("10","2")'), {error:"Type", start:0, end:3});
assert.deepEqual(evaluate(wasm, 'std:max(true,false)'), {error:"Type", start:0, end:7});
assert.deepEqual(evaluate(wasm, 'scan(["10","2","12"],"",str:max)'), {
  type:"List", value:'["10", "2", "2"]'
});
assert.deepEqual(evaluate(wasm, 'reduce(["中",null],"😀",str:min)'), {error:"Type", start:23, end:30});
assert.deepEqual(evaluate(wasm, `[str:eq("",""),str:ne("A","a"),"10" | str:lt("2"),str:le("a","a"),
  "中" | str:gt("中文",_),str:ge("A","a"),10 == "10",str:eq(str(10),"10")]`), {
  type:"List", value:"[true, true, true, true, true, false, false, true]"
});
assert.deepEqual(evaluate(wasm, 'str:lt as @f; @f("10","2")'), {type:"Bool", value:"true"});
assert.deepEqual(evaluate(wasm, "map([0.5,-1,0.9],dist:normal_quantile)"),
  {error:"Domain", start:17, end:37});
assert.deepEqual(evaluate(wasm, "'图'; dist:normal_sample(1000000,42)"),
  {error:"Limit", start:5, end:23});
assert.equal(evaluate(wasm, "count(dist:normal_sample(10000,42))").value, "10000");
assert.equal(evaluate(wasm, "stat:median([1,null,3])").type, "Float");
const earlyDate = 'date:parse("2024-03-01 01:00 +0800","%F %R %z")';
const lateDate = 'date:parse("2024-02-29 18:00 +0000","%F %R %z")';
assert.deepEqual(evaluate(wasm, `min([${lateDate},null,${earlyDate}])`), {
  type:"DateTime", value:JSON.stringify("2024-02-29T17:00:00+00:00")
});
assert.deepEqual(evaluate(wasm, `max(${lateDate},NaN)`), {error:"Type", start:0, end:3});
assert.deepEqual(evaluate(wasm, '"中"; date:day_of_year(null)'), {error:"Type", start:5, end:21});
assert.equal(evaluate(wasm, "env(1)").error, "Type");
assert.deepEqual(evaluate(wasm, "9007199254740993"), {type:"Int", value:"9007199254740993"});
assert.deepEqual(evaluate(wasm, "3 as @半径;\n@半径 % false"), {error:"Type", start:14, end:15});
assert.equal(evaluate(wasm, "[1%0, 1.0%0, 0%0, 5%2, 5.0%2]").value, "[NaN, NaN, NaN, 1, 1.0]");
assert.equal(evaluate(wasm, "[1/0,-1/0,sqrt(-1)]").value,"[Inf, -Inf, NaN]");
assert.equal(evaluate(wasm, "[item([1,2],-1.0),nth([1,2],2/2),slice([1,2],-2,end=-1),replace_nth([1,2],-1,3)]").value, "[2, 2, [1], [1, 3]]");
assert.deepEqual(evaluate(wasm, "'中'; nth([1,2],0.9)"), {error:"Domain", start:5, end:8});
assert.deepEqual(evaluate(wasm, "str:substr('a中😀b',-3,length=-1.9)"), {error:"Domain", start:0, end:10});
assert.equal(evaluate(wasm, "str:substr('a中😀b',-3.0,length=-1.0)").value, '"中😀"');
assert.equal(evaluate(wasm, "str:substr('abc',-1)").value, '"c"');
assert.deepEqual(evaluate(wasm, "[take(null,2),take(null,-1),drop(null,2),contains([null],null),str:contains('null','ul')]"), {
  type:"List", value:"[null, null, null, true, true]"
});
assert.deepEqual(evaluate(wasm, "contains(null,'ul')"), {error:"Type", start:0, end:8});
assert.deepEqual(evaluate(wasm, "'中'; str:contains('null',null)"), {error:"Type", start:5, end:17});
assert.equal(evaluate(wasm, "[is_finite(0),is_inf(-Inf),is_nan(0/0)]").value, "[true, true, true]");
assert.deepEqual(evaluate(wasm, '"中文" + 1'), {error:"Type", start:5, end:6});
assert.deepEqual(evaluate(wasm, "[is_empty(x=>@x),is_empty(''),str:is_empty('')]"), {
  type:"List", value:"[false, false, true]"
});
assert.deepEqual(evaluate(wasm, "['中😀文' | str:take(2),str:drop('中😀文',-2),map(['上海'],str:reverse)]"), {
  type:"List", value:'["中😀", "😀文", ["海上"]]'
});
assert.deepEqual(evaluate(wasm, "[concat(null,[1]),concat(null,null),str:concat('a',str(2))]"), {
  type:"List", value:'[[1], [], "a2"]'
});
assert.deepEqual(evaluate(wasm, "reverse('上海')"), {error:"Type", start:0, end:7});
assert.deepEqual(evaluate(wasm, "upper(true)"), {error:"UnknownName", start:0, end:5});
assert.deepEqual(evaluate(wasm, "map([],std:upper)"), {error:"UnknownName", start:7, end:16});
assert.deepEqual(evaluate(wasm, "'中😀'; str:upper(true)"), {error:"Type", start:7, end:16});
assert.deepEqual(evaluate(wasm, "map([null],str:lower)"), {error:"Type", start:11, end:20});
assert.deepEqual(evaluate(wasm, "str:trim(123)"), {error:"Type", start:0, end:8});
assert.deepEqual(evaluate(wasm, "map(['ß',str(true)],str:upper) | std:join(',')"),
  {type:"Text", value:'"SS,TRUE"'});
assert.deepEqual(evaluate(wasm, "str:concat('a',null)"), {error:"Type", start:0, end:10});
assert.deepEqual(evaluate(wasm, "😀"), {error:"Syntax", start:0, end:2});
assert.deepEqual(evaluate(wasm, "\uFEFF1"), {error:"Syntax", start:0, end:1});
assert.equal(evaluate(wasm, "@missing").error, "UnknownName");
assert.equal(evaluate(wasm, "null").type, "Null");
assert.deepEqual(evaluate(wasm, "-1.abs()"), {error:"Syntax", start:2, end:3});
assert.deepEqual(evaluate(wasm, "'🧭'.len()"), {error:"Syntax", start:4, end:5});
assert.deepEqual(evaluate(wasm, "[abs(-1), -1 | abs()]"), {type:"List", value:"[1, 1]"});
assert.deepEqual(evaluate(wasm, "{ print(42); }"), {
  type:"Null", value:"null", events:[["stdout","42\n"]]
});
assert.deepEqual(evaluate(wasm, "{ print(42); };"), {
  noResult:true, events:[["stdout","42\n"]]
});
assert.deepEqual(evaluate(wasm, "1 as @x; [{ 2 as @x; @x }, @x]"), {type:"List", value:"[2, 1]"});
assert.deepEqual(evaluate(wasm, "map([1], 值 => {print(@值); @值 + '坏'; 7})"), {
  error:"Type", start:29, end:30, events:[["stdout","1\n"]]
});
assert.deepEqual(evaluate(wasm, "null;"), {noResult:true});
assert.deepEqual(evaluate(wasm, "print(42); // 🧭"), {
  noResult:true, events:[["stdout","42\n"]]
});
assert.deepEqual(evaluate(wasm, "print(42); null // ;"), {
  type:"Null", value:"null", events:[["stdout","42\n"]]
});
assert.deepEqual(evaluate(wasm, "print('🧭'); int('bad');"), {
  error:"Type", start:13, end:16, events:[["stdout","🧭\n"]]
});
assert.deepEqual(evaluate(wasm, "'🧭';;"), {error:"Syntax", start:5, end:6});
assert.deepEqual(evaluate(wasm, "// rows:\n@value;"), {noResult:true});
assert.deepEqual(evaluate(wasm, "// rows: 1 2\ndefault(@__s,0)+@value as @__s; print(@__s);"), {
  noResult:true, events:[["stdout","1\n"],["stdout","3\n"]]
});
for (const source of ["print(42);", "// rows: 42\nprint(@value);"]) {
  const run = spawnSync(process.argv[4], [], {input:source, encoding:"utf8"});
  assert.equal(run.status, 0, run.stderr);
  assert.equal(run.stdout, "42\nNoResult\n");
  assert.equal(run.stderr, "");
}
assert.equal(evaluate(wasm, "1+2").value, "3");
assert.deepEqual(evaluate(wasm, "{x:2} as @r; @r:x"), {error:"Syntax", start:1, end:2});
assert.deepEqual(evaluate(wasm, "q(😀); {}"), {error:"Syntax", start:8, end:9});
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
// Reading an immutable value and measuring its length do not scan it again.
const text = "a".repeat(1000);
for (const body of ['"' + text + '"', "@s", "str:len(@s)", "str:byte_len(@s)", "len(@s)"]) {
  const code = '"' + text + '" as @s; len(map(range(0,1001),i=>' + body + '))';
  assert.deepEqual(evaluate(wasm, code), {type:"Int", value:"1001"});
}
for (const body of ['"' + text + '"', "@s"]) {
  const prefix = '"' + text + '" as @s; len(map(range(0,1001),i=>';
  assert.deepEqual(evaluate(wasm, prefix + "str:wordcount(" + body + ")))"),
    {error:"Limit", start:prefix.length, end:prefix.length + 13});
}

// Count UTF-8 bytes of the displayed value, including escapes and list punctuation.
for (const code of [String.raw`fmt("%(:\n>499999)","")`, '// rows: 1 2\nfmt("%(:中>166665)x","")']) {
  const result = evaluate(wasm, code);
  assert.equal(Buffer.byteLength(result.value), 1_000_000);
  const run = spawnSync(process.argv[4], [], {input:code, encoding:"utf8"});
  assert.equal(run.status, 0, run.stderr);
  assert.equal(run.stdout, result.type + "\n" + result.value + "\n");
}
for (const code of [
  'map(range(0,1001),i=>"' + text + '")',
  String.raw`fmt("%(:\n>499999)x","")`,
  '// rows: 1 2\nfmt("%(:中>166665)xx","")',
  "reduce(range(0,80),1,(a,x)=>[@a,@a])"
]) {
  const result = evaluate(wasm, code);
  assert.deepEqual([result.error, result.start, result.end, result.value?.length],
    ["Limit", 0, code.length, undefined]);
  const run = spawnSync(process.argv[4], [], {input:code, encoding:"utf8"});
  assert.equal(run.status, 0, run.stderr);
  assert.equal(run.stdout, "Error Limit 0 " + Buffer.byteLength(code) + "\n");
}
const longRow = '// rows: 1 2 3\nprint(@1); fmt("%(:500000)",@1)';
assert.deepEqual(evaluate(wasm, longRow), {error:"Limit", start:0, end:longRow.length,
  events:[["stdout","1\n"],["stdout","2\n"],["stdout","3\n"]]});
const badRow = '// rows: 1 2 3\nif(@1 == 3,int("bad"),fmt("%(:500000)",@1))';
assert.deepEqual(evaluate(wasm, badRow), {error:"Type", start:badRow.indexOf("int"), end:badRow.indexOf("int")+3});

const catalog = JSON.parse(await readFile(process.argv[3], "utf8"));
const offsets = catalog.find(e => e.id === "map-positions").source;
assert.equal(evaluate(wasm, offsets.replace("180000000", "179999999")).value, "[1, 4, 11]");
assert.equal(catalog.find(e => e.id === "quick-9c365b414e").expected, '"ABC"');
assert.equal(catalog.find(e => e.id === "quick-9682d813e3").expected, '[[1, "a"], [2, "b"], [3, "c"]]');
assert.equal(catalog.find(e => e.id === "quick-d957fac6ec").section, "functions/collections.md#window");
assert.equal(catalog.find(e => e.id === "quick-61b321a5d9").source, 'str:lt("10","2")');
assert.equal(catalog.find(e => e.id === "quick-a39ca6d875").section, "functions/datetime.md#从文本读出时刻");
assert.equal(catalog.find(e => e.id === "quick-00742b1915").expected, '"2023-12-31 16:30:00 +0000"');
assert.equal(catalog.find(e => e.id === "quick-840e5f2e96").expected, '"2019-12-31"');
for (const {id, name, source, section} of examples) {
  assert.ok(catalog.some(e => e.id === id && e.source === source && e.section === section),
    name + " should use the program from its handbook section");
}
const chapters = indexManual(JSON.parse(await readFile(process.argv[5], "utf8")));
const signatureLink = "[`list(A)[int] -> A`](#list-operators)";
assert.deepEqual(Array.from(signatureLink.matchAll(inlineMarkup), m => [m[2], m[3]]),
  [["`list(A)[int] -> A`", "#list-operators"]]);
for (const slug of ["读取值和处理内容", "宿主输入会话和输出"]) {
  const id = "spec/diagnostics.md#" + slug;
  assert.ok(chapters.get("spec/diagnostics.md").sections.some(s => s.level === 4 && s.id === id), id);
}

// Check the larger sieve against trial division, independently of the example.
const primes = [];
for (let n = 2; n <= 10000; n++) {
  let d = 2;
  while (d * d <= n && n % d !== 0) d++;
  if (d * d > n) primes.push(n);
}
const hailstone = start => {
  const values = [start];
  for (let n = start; n !== 1n;) {
    n = n % 2n === 0n ? n / 2n : 3n * n + 1n;
    values.push(n);
  }
  return "[" + values.join(", ") + "]";
};

// Exercise the published programs with other inputs. Keep the rendered values
// as strings so that JSON parsing cannot round a large integer or hide a Float.
for (const [id, pattern, input, expected] of [
  ["lambda-options", /factor=2, offset=0/, "factor=3, offset=1", "[10, 13, 10, [4, 7]]"],
  ["lambda-options", /factor=4/, "offset=2, factor=4", "[6, 14, 7, [2, 4]]"],
  ["fizzbuzz", /\s+\| join\("\\n"\)$/, " | slice(12, end=16)", '[13, 14, "FizzBuzz", 16]'],
  ["unpack-orders", /^\[.*\]/, "[]", "[0, 0]"],
  ["unpack-orders", /^\[.*\]/, "[[30,-1],[4,3],[5,0]]", "[12, 2]"],
  ["factorial", /concat\(\[1\], _\)/, "concat([1])", "[1, 2, 6, 24, 120, 720, 5040, 40320, 362880, 3628800, 1]"],
  ["fib", /range\(0,20\)/, "range(0,0)", "[]"],
  ["fib", /range\(0,20\)/, "range(0,1)", "[0]"],
  ["collatz", /range\(0,256\)/, "range(0,2)", "[27, 82, 41]"],
  ["collatz", /range\(0,256\)/, "range(0,0)", "[27]"],
  ["collatz", /^27 as @start;/, "1 as @start;", "[1]"],
  ["collatz", /^27 as @start;([\s\S]*?)range\(0,256\)/, "2 as @start;$1range(0,1)", "[2, 1]"],
  ["collatz", /^27 as @start;/, "13 as @start;", hailstone(13n)],
  ["collatz", /^27 as @start;/, "129 as @start;", hailstone(129n)],
  ["palindrome", /^"[^"]*"/, '"A1, a!"', "true"],
  ["palindrome", /^"[^"]*"/, '"A1, a2"', "false"],
  ["palindrome", /^"[^"]*"/, '"!?"', "true"],
  ["words", /^"[^"]*"/, '"  Fox  brown FOX brown   0  "', '[["brown", 2], ["fox", 2], ["0", 1]]'],
  ["words", /^"[^"]*"/, '"   "', "[]"],
  ["words", /^"[^"]*"/, '"Red blue red BLUE"', '[["blue", 2], ["red", 2]]'],
  ["total", /\[10,20,30\]/, "[2880,2000,3600]", "[2880, 4880, 8480]"],
  ["anagrams", /"bat"\]/, '"bat", "tops"]', '[["stop", "pots", "post", "tops"]]'],
  ["anagrams", /^\[.*\]/, '["eat","teat","tea","ate","tate"]', '[["eat", "tea", "ate"]]'],
  ["route-miles", /^\[.*\]/, '[[1,"X",3],["1","X",5],[1.0,"X",7]]',
    '[[[1, "X"], 10], [["1", "X"], 5]]'],
  ["route-miles", /^\[.*\]/, "[]", "[]"],
  ["sieve", /^100\b/, "1", "[]"],
  ["sieve", /^100\b/, "2", "[2]"],
  ["sieve", /^100\b/, "49", "[2, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37, 41, 43, 47]"],
  ["sieve", /^100\b/, "10000", "[" + primes.join(", ") + "]"],
  ["gcd", /48, 18/, "0, 18", "18"],
  ["gcd", /48, 18/, "18, 0", "18"],
  ["gcd", /48, 18/, "1000000, 750000", "250000"],
  ["median", /^\[.*\]/, "[[1,null,3],[null],[0,null,0],[9007199254740993]]",
    "[2.0, null, 0.0, 9007199254740993]"],
  ["transpose", /\[\[1, 2\], \[3, 4\], \[5, 6\]\]/, "[]", "[[], [], [], null, null, null]"],
  ["transpose", /\[\[1, 2\], \[3, 4\], \[5, 6\]\]/, "[[],[]]", "[[], [], [], null, null, null]"],
  ["transpose", /\[\[1, 2\], \[3, 4\], \[5, 6\]\]/, "[[1,2],[3]]", "[null, [], [], null, null, null]"],
  ["transpose", /\[\[1, 2\], \[3, 4\], \[5, 6\]\]/, "[[1],[2,3]]", "[null, [], [], null, null, null]"],
  ["transpose", /\[\[1, 2\], \[3, 4\], \[5, 6\]\]/, "[1,2]", "[null, [], [], null, null, null]"],
  ["transpose", /\[\[1, 2\], \[3, 4\], \[5, 6\]\]/, '"rows"', "[null, [], [], null, null, null]"],
  ["run-length", /"AAABBA"/, '""', '[[], ""]'],
  ["run-length", /"AAABBA"/, '"AAAABB"', '[[["A", 4], ["B", 2]], "AAAABB"]'],
  ["run-length", /"AAABBA"/, '"中中😀中"', '[[["中", 2], ["😀", 1], ["中", 1]], "中中😀中"]'],
  ["roman-decode", /^\["IV".*\]/m, '["I", "V", "VI", "IX"]', "[1, 5, 6, 9]"],
  ["pascal", /range\(0,5\)/, "range(0,0)", "[[1]]"],
  ["utc-fields", /2024-03-01T01:04:05\.250\+08:00/,
    "2017-01-01T07:59:60.999999999+08:00", "[2016, 12, 31, 366, 23, 59, 60]"],
  ["last-fridays", /^2024 as @year;/,
    '2023 as @year;',
    '["2023-01-27", "2023-02-24", "2023-03-31", "2023-04-28", "2023-05-26", "2023-06-30", "2023-07-28", "2023-08-25", "2023-09-29", "2023-10-27", "2023-11-24", "2023-12-29"]'],
  ["compose", /\[1, 2, 3\]/, "[-1, 0]", "[[0, 2], [-1, 1]]"],
  ["greatest-subsequence", /^\[-2,[^\]]+\]/, "[-8,-3,-6]", "[0, []]"],
  ["greatest-subsequence", /^\[-2,[^\]]+\]/, "[]", "[0, []]"],
  ["greatest-subsequence", /^\[-2,[^\]]+\]/, "[5]", "[5, [5]]"],
  ["greatest-subsequence", /^\[-2,[^\]]+\]/, "[0,1]", "[1, [0, 1]]"],
  ["greatest-subsequence", /^\[-2,[^\]]+\]/, "[-9223372036854775808]", "[0, []]"],
  ["greatest-subsequence-linear", /\[-2, 11, -4, 13, -5, 2\]/, "[-8,-3,-6]", "[0, []]"],
  ["greatest-subsequence-linear", /\[-2, 11, -4, 13, -5, 2\]/, "[-9223372036854775808]", "[0, []]"],
  ["greatest-subsequence-linear", /\[-2, 11, -4, 13, -5, 2\]/, "[]", "[0, []]"],
  ["greatest-subsequence-linear", /\[-2, 11, -4, 13, -5, 2\]/, "[0,1]", "[1, [0, 1]]"],
  ["spiral-matrix", /^5/, "1", "[[0]]"],
  ["spiral-matrix", /^5/, "2", "[[0, 1], [3, 2]]"],
  ["roman-encode", /^3999/, "4", '"IV"'],
  ["roman-encode", /^3999/, "1", '"I"'],
  ["elementary-cellular", /range\(0,12\)/, "range(0,3)",
    '"          #          \\n         ###         \\n        ##  #        \\n       ## ####       "'],
  ["rpn-calculator", /^"[^"]*"/, '"10 2 3 * -"',
    '[["10", [10]], ["2", [10, 2]], ["3", [10, 2, 3]], ["*", [10, 6]], ["-", [4]]]'],
  ["rpn-calculator", /^"[^"]*"/, '"12 3 / 2 +"',
    '[["12", [12]], ["3", [12, 3]], ["/", [4.0]], ["2", [4.0, 2]], ["+", [6.0]]]'],
  ["longest-common-substring", /"thisisatest" as @a;\n"testing123testing" as @b;/,
    '"abc" as @a;\n"xyz" as @b;', "null"],
  ["longest-common-substring", /"thisisatest" as @a;\n"testing123testing" as @b;/,
    '"abxxcd" as @a;\n"abyycd" as @b;', '"ab"'],
  ["longest-common-substring", /"thisisatest" as @a;\n"testing123testing" as @b;/,
    '"" as @a;\n"中😀" as @b;', "null"],
  ["longest-common-substring", /"thisisatest" as @a;\n"testing123testing" as @b;/,
    '"中😀a中" as @a;\n"😀a中" as @b;', '"😀a中"'],
  ["longest-common-substring", /"thisisatest" as @a;\n"testing123testing" as @b;/,
    `"${"ab".repeat(400)}" as @a;\n@a as @b;`, JSON.stringify("ab".repeat(400))],
  ["lis", /^\[0,[^\]]+\]/, "[]", "null"],
  ["lis", /^\[0,[^\]]+\]/, "[2,2,1,1,3]", "[2, 3]"],
  ["lis", /^\[0,[^\]]+\]/, "[3,2,1]", "[3]"],
  ["dijkstra", /^[\s\S]+?(?= as @graph;)/, "[]", "[]"],
  ["dijkstra", /^[\s\S]+?(?= as @graph;)/, "[[0]]", "[0]"],
  ["dijkstra", /^[\s\S]+?(?= as @graph;)/, "[[0,0,null],[0,0,null],[null,null,0]]", "[0, 0, null]"],
  ["luhn-test", /\[49927398716, 49927398717, 1234567812345678, 1234567812345670\]/,
    "[0, 1]", "[true, false]"],
  ["one-hundred-doors", /^range\(1, 101\)/, "range(1, 10)", "[1, 4, 9]"],
  ["pythagorean-triples", /^100 as @limit/, "12 as @limit", "[1, 1]"],
  ["n-queens", /^8/, "4", "2"],
  ["n-queens", /^8/, "2", "0"],
  ["power-set", /\[1, 2, 3, 4\]/, "[]", "[[]]"],
  ["power-set", /\[1, 2, 3, 4\]/, "[[]]", "[[], [[]]]"],
  ["power-set", /\[1, 2, 3, 4\]/, "[2,1,2]", "[[], [2], [1], [2, 1]]"],
  ["equilibrium", /\[-7,.*\]/, "[]", "[]"],
  ["equilibrium", /\[-7,.*\]/, "[8]", "[0]"],
  ["equilibrium", /\[-7,.*\]/, "[1,2]", "[]"],
  ["equilibrium", /\[-7,.*\]/, "[0,0,0]", "[0, 1, 2]"],
  ["equilibrium", /$/, ";\n@equilibrium(concat(range(1,5001), [0], reverse(range(1,5001))))", "[5000]"],
  ["shoelace", /\[\[3, 4\].*\]/, "reverse($&)", "30.0"],
  ["shoelace", /\[\[3, 4\].*\]/, "[[2,2],[3,2],[2,3]]", "0.5"],
  ["top-per-group", /^3\b/, "0", "[]"],
  ["top-per-group", /^3[\s\S]+?(?=\| group_by\()/,
    '1 as @n;\n[["B","z",7],["A","a",5],["B","b",7]]\n  ',
    '[["A", "a", 5], ["B", "z", 7]]'],
  ["inverted-index", /^\[.*\]/, '"RED"', '["a.txt", "c.txt"]'],
  ["inverted-index", /^\[.*\]/, '""', "[]"],
  ["inverted-index", /^\[.*\]/, "null", '["a.txt", "b.txt", "c.txt"]'],
  ["inverted-index", /^\[.*\]/, '["RED"]', '["a.txt", "c.txt"]'],
  ["inverted-index", /^\[.*\]/, '["fox","missing"]', "[]"],
  ["inverted-index", /^\[.*\]/, "[]", '["a.txt", "b.txt", "c.txt"]'],
  ["inverted-index", /$/, "; @index:red", '["a.txt", "c.txt"]'],
  ["cumulative-sd", /^\[2, 4, .*\]/m, "[]", "[]"],
  ["cumulative-sd", /^\[2, 4, .*\]/m, "[1000000001,1000000003]", '["0.0000", "1.0000"]'],
  ["cumulative-sd", /\s+\| map\(sd => .+$/, " | last()", "2.0"],
  ["levenshtein", /\["kitten", "sitting"\]/, '["",""]', "0"],
  ["levenshtein", /\["kitten", "sitting"\]/, '["","中😀"]', "2"],
  ["levenshtein", /\["kitten", "sitting"\]/, '["中😀",""]', "2"],
  ["levenshtein", /\["kitten", "sitting"\]/, '["中😀","中😄"]', "1"],
  ["levenshtein", /\["kitten", "sitting"\]/, '["ab","ba"]', "2"],
  ["levenshtein", /\["kitten", "sitting"\]/, '["rosettacode","raisethysword"]', "8"],
]) {
  const {source} = catalog.find(e => e.id === id);
  assert.match(source, pattern, id);
  const code = source.replace(pattern, input);
  assert.equal(evaluateExample(id, code).value, expected, code);
}

// Check both published functions against the same pairs of inputs.
// Keep the numbers as source text to preserve both i64 endpoints.
const ranges = ["range-extraction", "range-expansion"]
  .map(id => catalog.find(e => e.id === id).source).join(";\n");
for (const [numbers, text] of [
  ["[]", ""],
  ["[-3, -2, -1, 2, 3, 8]", "-3--1,2,3,8"],
  ["[-2, -1, 0, 1, 2]", "-2-2"],
  ["[-9223372036854775808, -9223372036854775807, -9223372036854775806]",
    "-9223372036854775808--9223372036854775806"],
  ["[9223372036854775805, 9223372036854775806, 9223372036854775807]",
    "9223372036854775805-9223372036854775807"],
]) {
  const literal = JSON.stringify(text);
  const code = `${ranges};\n[@pack(${numbers}), @expand(${literal})]`;
  assert.equal(evaluateExample("ranges", code).value, `[${literal}, ${numbers}]`);
}

{
  // The program result keeps exact integers even at the two i64 boundaries.
  const {source} = catalog.find(e => e.id === "check-amounts");
  const definition = " as @cents;\n";
  assert.ok(source.includes(definition));
  const inputs = [
    "9223372036854775807", "+09223372036854775808",
    "-09223372036854775808", "-9223372036854775809",
    "-000", "1e2", " 2", "2\n", "１", "NA", "", null,
  ];
  const code = source.split(definition)[0] + definition + `map(${JSON.stringify(inputs)}, @cents)`;
  assert.equal(evaluateExample("check-amounts", code).value,
    '[["ok", 9223372036854775807], ["range", null], ["ok", -9223372036854775808], ["range", null], '
    + '["ok", 0], ["format", null], ["format", null], ["format", null], ["format", null], '
    + '["missing", null], ["missing", null], ["missing", null]]');
}

const orders = catalog.find(e => e.id === "unpack-orders");
assert.equal(orders.section, "spec/evaluation.md#定长数组解构");
for (const [code, target] of [
  [orders.source.replace(/^\[.*\]/, "null"), "[@orders,@skipped]"],
  [orders.source.replace(/^\[.*\]/, "[[100]]"), "[price,qty]"],
  [orders.source.replace(/^\[.*\]/, "[[100,2,3]]"), "[price,qty]"],
  [orders.source.replace(/^\[.*\]/, "[[null,2]]"), "*"],
  ['"😀"; map([[2]], [价,量]=>0)', "[价,量]"],
]) {
  const start = code.indexOf(target);
  assert.ok(start >= 0, code);
  assert.deepEqual(evaluate(wasm, code), {error:"Type", start, end:start + target.length}, code);
  const native = spawnSync(process.argv[4], [], {input:code, encoding:"utf8"});
  const byte = Buffer.byteLength(code.slice(0, start));
  assert.equal(native.status, 0, native.stderr);
  assert.equal(native.stdout, "Error Type " + byte + " " + (byte + Buffer.byteLength(target)) + "\n");
  assert.equal(native.stderr, "");
}

// Compare all tutorial inputs, including rows that do not affect the result.
const positions = await readFile(new URL("../docs/data/positions.tsv", import.meta.url), "utf8");
const values = positions.trimEnd().split("\n").slice(1).map(line => line.split("\t")[1]);
assert.equal(catalog.find(e => e.id === "distance-script").source.split("\n")[0],
  "// rows: " + values.join(" "));

const diamonds = await readFile(new URL("../docs/data/diamonds-example.tsv", import.meta.url), "utf8");
assert.ok(chapters.get("cli/README.md").sections.some(s => s.body.includes("```tsv\n" + diamonds + "```")));
const demo = catalog.find(e => e.id === "diamonds");
const demoRows = JSON.parse(evaluate(wasm, demo.source + "; @rows").value);
const [headers, ...fields] = diamonds.trimEnd().split("\n").map(line => line.split("\t"));
assert.deepEqual(demoRows.map(row => row.map(([key]) => key)), fields.map(() => headers));
assert.deepEqual(demoRows.map(row => row.map(([, value]) => String(value))), fields);

const destinations = new Set();
for (const {sections} of chapters.values()) {
  for (const {id} of sections) {
    assert.ok(!destinations.has(id), "Duplicate section: " + id);
    assert.equal(resolveChapter(chapters, id), id, "Redirect shadows a current section: " + id);
    destinations.add(id);
  }
}
for (const [file, {sections}] of chapters) {
  for (const {heading, body} of sections) {
    // Match the guide check in tools/pages.py. A list followed by a call
    // in a code sample also contains the Markdown link delimiter.
    const prose = (heading + "\n" + body).replace(/^```[^\n]*\n.*?^```[ \t]*$|`[^`\n]+`/gms, " ");
    for (const [, href] of prose.matchAll(/\]\(([^)\n]+)\)/g)) {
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
  ['2 + 3 * 4', "spec/operators.md#分组规则"],
  ['str:lt("10","2")', "functions/text.md#文本比较"],
  ['str:eq("hello","hello")', "functions/text.md#文本比较"],
  ['false or false', "spec/operators.md#条件选择与短路"],
  ['str:concat("count: ",str(42))', "functions/sequences.md#concat"],
  ['join([1,2,3],"")', "functions/sequences.md#join"],
  ['str:split("1,2,3", ",")', "functions/sequences.md#strsplit"],
  ['item([1, 2, 3], 1)', "functions/collections.md#itemnth-和-replace_nth"],
  ['slice([10,20,30],-3,end=-1)', "functions/sequences.md#slice"],
  ['str:substr("abcdef",-3)', "functions/sequences.md#strsubstr"],
  ['str:is_empty("")', "functions/sequences.md#is_empty"],
  ['str:take("中😀文",-2)', "functions/sequences.md#take-和-drop"],
  ['str:len("中文")', "functions/sequences.md#lencount-和-strlen"],
  ['str:byte_len("中文")', "functions/text.md#strbyte_len"],
  ['str:min("10","2")', "functions/text.md#strmin-和-strmax"],
  ['str:max("10","2")', "functions/text.md#strmin-和-strmax"],
  ['std:abs(-2)', "functions/numbers.md#absceilfloorround-和-sqrt"],
  ['zip([1,2],[3])', "functions/collections.md#zip"],
  ['collect_by([1,"1",1],x=>@x)', "functions/higher-order.md#collect_by"],
  ['sin(0)', "functions/numbers.md#三角函数"],
  ['3 as @x; @x * 2', "spec/evaluation.md#引入绑定"],
  ['[[2,5],[3,7]] | map([x,y] => @x * @y)', "spec/evaluation.md#定长数组解构"],
  ['(x => @x * 2) as @f; 3 | @f()', "spec/functions.md#lambda-参数"],
  ['(a => (b => @a + @b)) as @add; @add(2)(3)', "spec/functions.md#闭包"],
  ['2 | pow(3,_)', "spec/functions.md#管道"],
  ['fmt("%(:.2)",3.14159)', "functions/fmt.md#格式说明符"],
]) {
  assert.equal(catalog.find(e => e.source === source).section, section, source);
}
assert.equal(catalog.find(e => e.id === "power").section, "spec/operators.md#乘方和前缀");
assert.equal(catalog.find(e => e.id === "short").section, "spec/operators.md#条件选择与短路");
assert.equal(catalog.find(e => e.id === "order").section, "spec/values.md#固定键和动态键");
assert.equal(catalog.find(e => e.id === "distance-script").section, "examples/positions.md#给缺失的位置留空");
assert.equal(catalog.find(e => e.id === "distance-script").topic, "Pairs, matrices and ranges");
assert.equal(catalog.find(e => e.id === "clean-fields").topic, "Text and groups");
assert.equal(catalog.find(e => e.id === "price-stages").topic, "Records and statistics");
assert.equal(catalog.find(e => e.id === "demo-rows").section, "spec/troubleshooting.md#模拟逐行输入");
assert.equal(catalog.find(e => e.id === "clean-fields").section, "examples/fields.md#区分缺列空字段和缺失标记");
assert.equal(catalog.find(e => e.id === "slice-or-length").section, "functions/sequences.md#位置与数量");
assert.equal(catalog.find(e => e.id === "total").section, "examples/totals.md#查看每一步的结果");
assert.equal(catalog.find(e => e.id === "price-filter").section, "examples/totals.md#按记录的字段筛选");
assert.equal(catalog.find(e => e.id === "order-quantity").section, "examples/grouping.md#只给缺少数量的订单补一件");
assert.equal(catalog.find(e => e.id === "route-miles").section, "functions/higher-order.md#collect_by");
assert.equal(catalog.find(e => e.id === "order-summary").section, "examples/grouping.md#一次汇总数量和金额");
assert.equal(catalog.find(e => e.id === "price-stages").section, "examples/totals.md#一次处理一个数组");
assert.equal(catalog.find(e => e.id === "countdown").section, "spec/diagnostics.md#深度");
// The topic index and example catalog should list the tasks in the same order.
const tasks = [...chapters]
  .filter(([file]) => ["examples/text-and-groups.md", "examples/records-and-statistics.md",
    "examples/sequences-and-matrices.md", "examples/stepwise-algorithms.md",
    "examples/combinatorics-and-functions.md", "examples/conditionals-and-output.md"].includes(file))
  .flatMap(([, chapter]) => chapter.sections.filter(s => s.body.includes("```helixexpr")));
assert.deepEqual(catalog.slice(0, tasks.length).map(e => e.section), tasks.map(s => s.id));
const taskIndex = chapters.get("examples/README.md").sections.flatMap(({body}) =>
  Array.from(body.matchAll(/^\| \[[^\]]+\]\(([^)]+)\) \| \[[^\]]+\]\(https:\/\/wang-q\.github\.io\/helixexpr\/#([^)]*)\) \|$/gm),
    ([, href, id]) => ["examples/" + href, id]));
assert.deepEqual(taskIndex, catalog.slice(0, tasks.length).map(e => [e.section, e.id]));
assert.deepEqual(topicsFor(catalog.filter(e => e.section.startsWith("examples/"))),
  ["Text and groups", "Records and statistics",
   "Pairs, matrices and ranges", "Stepwise algorithms",
   "Combinatorics, functions and number theory",
   "Conditionals and output"]);
for (const e of catalog) {
  assert.equal(e.section.startsWith("examples/"),
    ["Text and groups", "Records and statistics",
     "Pairs, matrices and ranges", "Stepwise algorithms",
     "Combinatorics, functions and number theory",
     "Conditionals and output"].includes(e.topic), e.id);
}
assert.deepEqual([...chapters.keys()].slice(0, 2), ["README.md", "examples/README.md"]);
assert.ok(chapters.has("examples/README.md"));
for (const file of ["examples/text-and-groups.md", "examples/records-and-statistics.md",
  "examples/sequences-and-matrices.md", "examples/stepwise-algorithms.md",
  "examples/combinatorics-and-functions.md", "examples/conditionals-and-output.md"]) assert.ok(chapters.has(file));
for (const [file, chapter] of chapters) {
  if (file.startsWith("examples/")) assert.equal(chapter.topic, "Examples", file);
  if (file.startsWith("spec/")) assert.equal(chapter.topic, "Language", file);
}
for (const [id, section] of [
  ["offset", "spec/syntax.md#多步计算和注释"],
  ["named-start", "spec/evaluation.md#绑定与分号"],
  ["map-positions", "spec/functions.md#lambda-参数"],
  ["lambda-options", "spec/functions.md#声明命名选项"],
  ["keep-distances", "spec/functions.md#管道"],
  ["field-pipe", "spec/functions.md#调用字段中的函数"],
  ["label-distances", "spec/README.md#读懂一条管道"],
  ["distance-rows", "spec/rows.md#表格输入"],
]) assert.equal(catalog.find(e => e.id === id).section, section, id);
assert.ok(!topicsFor(chapters.values()).includes("Migration"));
assert.ok(![...chapters.keys()].some(file => file.startsWith("maintenance/")));
for (const chapter of chapters.values()) {
  assert.ok(chapter.sections.every(s => !s.body.includes("maintenance/migration.md")), chapter.title);
}
assert.equal(chapters.get("spec/README.md").topic, "Language");
assert.ok(!topicsFor(catalog).includes("Rust"));
assert.ok(!topicsFor(catalog).includes("Tutorial"));
assert.ok(topicsFor(chapters.values()).includes("Rust"));
for (const name of topicsFor(chapters.values())) {
  const files = [...chapters].filter(([, chapter]) => chapter.topic === name).map(([file]) => file);
  const home = files[0];
  assert.ok(home === "README.md" || home.endsWith("/README.md"), home);
}
assert.equal(manualLink(chapters, "functions/README.md", "higher-order.md#map"), "#manual/functions/higher-order.md#map");
assert.equal(manualLink(chapters, "spec/syntax.md", "https://wang-q.github.io/helixexpr/#offset"), "./#offset");
assert.equal(manualLink(chapters, "examples/README.md", "https://wang-q.github.io/helixexpr/library.html"), "./library.html");
assert.equal(manualLink(chapters, "examples/README.md", "text-and-groups.md#word-frequency"),
  "#manual/examples/text-and-groups.md#word-frequency");
assert.match(manualLink(chapters, "README.md", "maintenance/README.md"), /^https:\/\/github\.com\//);
for (const [bookmark, target] of [
  ["examples/tutorial.md", "spec/README.md#读懂一条管道"],
  ["examples/tutorial.md#第一条表达式", "spec/syntax.md#多步计算和注释"],
  ["examples/tutorial.md#给起点取名", "spec/evaluation.md#绑定与分号"],
  ["examples/tutorial.md#对每个位置做同一件事", "spec/functions.md#lambda-参数"],
  ["examples/tutorial.md#只留下达标的距离", "spec/functions.md#管道"],
  ["examples/tutorial.md#组合成一段文本", "spec/README.md#读懂一条管道"],
  ["examples/tutorial.md#每次只读一个位置", "spec/rows.md#表格输入"],
  ["examples/tutorial.md#保存脚本并处理-tsv", "examples/positions.md#保存脚本并处理-tsv"],
  ["examples/tutorial.md#交换两列再试", "examples/positions.md#交换两列再试"],
  ["examples/README.md#值和类型", "spec/quick.md#值和类型"],
  ["examples/README.md#入门练习", "spec/README.md#读懂一条管道"],
  ["examples/README.md#表格与环境", "spec/rows.md#表格输入"],
  ["examples/quick.md#定长数组解构", "spec/quick.md#定长数组解构"],
  ["examples/troubleshooting.md#按错误名查找", "spec/troubleshooting.md#按错误名查找"],
  ["spec/syntax.md#分组规则", "spec/operators.md#分组规则"],
  ["language/operators.md#非有限浮点数", "spec/values.md#非有限浮点数"],
  ["expr/operators.md#非有限浮点数", "spec/values.md#非有限浮点数"],
  ["spec/06-operators.md#逻辑和组合", "spec/operators.md#条件选择与短路"],
  ["spec/syntax.md#乘方和前缀", "spec/operators.md#乘方和前缀"],
  ["spec/values.md#算术", "spec/operators.md#算术"],
  ["spec/values.md#比较", "spec/operators.md#比较"],
  ["spec/values.md#集合比较", "spec/operators.md#集合比较"],
  ["spec/values.md#真假", "spec/operators.md#真假"],
  ["spec/evaluation.md#条件选择与短路", "spec/operators.md#条件选择与短路"],
  ["spec/evaluation.md#选择备用值", "spec/operators.md#选择备用值"],
  ["guide/README.md", "spec/README.md#读懂一条管道"],
  ["guide/README.md#每次只读一个位置", "spec/rows.md#表格输入"],
  ["guide/scripts.md", "examples/positions.md#从网页试算到处理文件"],
  ["guide/scripts.md#给缺失的位置留空", "examples/positions.md#给缺失的位置留空"],
  ["guide/scripts.md#保存脚本并处理-tsv", "examples/positions.md#保存脚本并处理-tsv"],
  ["guide/scripts.md#在网页上重现终端命令", "spec/troubleshooting.md#在网页上重现终端命令"],
  ["guide/scripts.md#" + encodeURIComponent("模拟逐行输入"), "spec/troubleshooting.md#模拟逐行输入"],
  ["guide/scripts.md#网页的运行限制", "spec/troubleshooting.md#网页的运行限制"],
  ["guide/troubleshooting.md", "spec/troubleshooting.md"],
  ["guide/troubleshooting.md#按错误名查找", "spec/troubleshooting.md#按错误名查找"],
  ["TUTORIAL.md#每次只读一个位置", "spec/rows.md#表格输入"],
  ["examples/playground.md", "spec/troubleshooting.md#在网页上重现终端命令"],
  ["examples/playground.md#快速示例", "spec/troubleshooting.md#在网页上重现终端命令"],
  ["examples/playground.md#模拟逐行输入", "spec/troubleshooting.md#模拟逐行输入"],
  ["TROUBLESHOOTING.md#检查通过后仍然报错", "spec/troubleshooting.md#检查通过后仍然报错"],
  ["maintenance/migration.md", "cli/README.md"],
  ["maintenance/migration.md#改写表达式", "spec/functions.md#调用约定"],
  ["maintenance/migration.md#核对计算结果", "spec/operators.md#分组规则"],
  ["maintenance/migration.md#条件和跨行累计", "examples/totals.md"],
  ["maintenance/migration.md#核对输出和错误", "spec/troubleshooting.md"],
  ["maintenance/migration.md#高阶函数的回调实参", "functions/higher-order.md#实参和回调何时执行"],
  ["migration/expressions.md#高阶函数的回调实参", "functions/higher-order.md#实参和回调何时执行"],
  ["migration/README.md", "cli/README.md"],
  ["migration/README.md#tva-的迁移范围", "cli/README.md"],
  ["migration/README.md#先迁移一条命令", "spec/functions.md#调用约定"],
  ["migration/README.md#核对错误类别和位置", "spec/diagnostics.md#位置"],
  ["migration/expressions.md", "spec/functions.md#调用约定"],
  ["migration/expressions.md#文本连接与连续加号", "spec/operators.md#分组规则"],
  ["migration/expressions.md#类型判断", "spec/values.md#类型判断"],
  ["migration/expressions.md#连续求值", "examples/totals.md"],
  ["migration/helixexpr.md", "spec/README.md"],
  ["migration/helixexpr.md#从早期记录改用关联列表", "spec/values.md#关联列表"],
  ["migration/helixexpr.md#" + encodeURIComponent("q-文本和同名函数"), "spec/syntax.md#文本"],
  ["MIGRATION.md", "cli/README.md"],
  ["MIGRATION.md#兼容性审核清单", "spec/troubleshooting.md#能运行但结果不对"],
  ["MIGRATION.md#第-32-项的诊断对照", "spec/diagnostics.md"],
  ["MIGRATION.md#跨行变量的初值", "examples/totals.md"],
  ["MIGRATION.md#早期版本的语法和求值变化", "spec/README.md"],
  ["MIGRATION.md#高阶函数的回调实参", "functions/higher-order.md#实参和回调何时执行"],
  ["README.md#查写法", "README.md#查写法和规则"],
  ["cli/recipes.md", "examples/README.md#按主题选示例"],
  ["cli/recipes.md#保留编号开头的零", "examples/fields.md#保留编号开头的零"],
  ["cli/recipes.md#返回值和下一行的初值", "examples/totals.md#返回值和下一行的初值"],
  ["cli/input.md#与-gnu-parallel-一起使用", "examples/files.md#与-gnu-parallel-一起使用"],
  ["CLI.md#与-gnu-parallel-一起使用", "examples/files.md#与-gnu-parallel-一起使用"],
  ["cli/recipes.md#与-gnu-parallel-一起使用", "examples/files.md#与-gnu-parallel-一起使用"],
  ["spec/evaluation.md#表格输入", "spec/rows.md#表格输入"],
  ["spec/evaluation.md#会话", "spec/rows.md#会话"],
  ["spec/04-bindings.md#表格输入", "spec/rows.md#表格输入"],
  ["expr/variables.md#表格输入", "spec/rows.md#表格输入"],
  ["language/variables.md#跨行变量", "spec/rows.md#跨行变量"],
  ["functions/collections.md#取值和组合", "functions/collections.md#数组操作"],
  ["functions/collections.md#用分隔符拼接", "functions/sequences.md#join"],
  ["functions/sequences.md#lencount-和-char_len", "functions/sequences.md#lencount-和-strlen"],
  ["functions/text.md#trimupper-和-lower", "functions/text.md#strtrimstrupper-和-strlower"],
  ["functions/text.md#wordcount", "functions/text.md#strwordcount"],
  ["functions/text.md#starts_withends_with-和-replace", "functions/text.md#strstarts_withstrends_with-和-strreplace"],
  ["functions/sequences.md#substr", "functions/sequences.md#strsubstr"],
  ["functions/sequences.md#split", "functions/sequences.md#strsplit"],
  ["functions/sequences.md#truncate", "functions/sequences.md#strtruncate"],
  ["functions/text.md#substr", "functions/sequences.md#strsubstr"],
  ["expr/text.md#split", "functions/sequences.md#strsplit"],
  ["expr/collections.md#位置与数量", "functions/sequences.md#位置与数量"],
  ["spec/functions.md#位置与数量", "functions/sequences.md#位置与数量"],
  ["LANGUAGE.md", "spec/README.md#读懂一条管道"],
  ["language/README.md#第一条表达式", "spec/syntax.md#多步计算和注释"],
  ["language/evaluation.md", "examples/totals.md#一次处理一个数组"],
  ["language/evaluation.md#字段什么时候变成值", "spec/rows.md#字段什么时候变成值"],
  ["language/values.md#文本和转义", "spec/syntax.md#文本"],
  ["language/values.md#值和字段", "cli/output.md#数组和输出字段"],
  ["functions/text.md#把值转成文本", "spec/values.md#文本表示"],
  ["expr/text.md#把值转成文本", "spec/values.md#文本表示"],
  ["language/variables.md#两个分支共用一个结果", "spec/evaluation.md#两个分支共用一个结果"],
  ["language/operators.md#比较运算", "spec/operators.md#比较"],
  ["language/calls.md#管道调用", "spec/functions.md#管道"],
  ["language/lambda.md#跨行保存闭包", "spec/rows.md#跨行保存闭包"],
  ["language/associations.md#按固定键读取字段", "spec/values.md#固定键和动态键"],
  ["spec/evaluation.md#闭包", "spec/functions.md#闭包"],
  ["spec/functions.md#格式模板", "functions/fmt.md#格式模板"],
  ["spec/10-extensions.md", "spec/functions.md#核心和注册表"],
  ["cli/input.md#位置脚本与静态检查", "cli/options.md#位置脚本与静态检查"],
  ["CLI.md#源码和路径", "cli/options.md#源码和路径"],
  ["CLI.md#输出模式", "cli/options.md#输出模式"],
  ["CLI.md#从-perl-单行命令出发", "cli/README.md#从-perl-单行命令出发"],
  ["DESIGN.md#项目分工", "host/README.md#核心与宿主的职责"],
  ["design/cli.md", "cli/README.md#从-perl-单行命令出发"],
  ["design/cli.md#为什么显式指定-stdin", "cli/input.md#为什么显式指定-stdin"],
  ["design/hosts.md", "host/README.md#核心与宿主的职责"],
  ["design/hosts.md#符号设计与宿主语言兼容性", "host/README.md#嵌入-hxs"],
  ["design/README.md#时间值表示一个确定的时刻", "spec/values.md#时间值与-utc"],
  ["design/probability-plan.md", "functions/probability.md"],
  ["design/probability-plan.md#假设检验", "functions/statistics.md#假设检验"],
  ["design/probability-plan.md#独立验收", "host/README.md#选择概率和统计函数"],
  ["design/probability-plan.md#十种分布的全名", "functions/README.md#内置函数"],
  ["design/probability-plan.md#与-r-和-helixlang-的对照", "design/README.md#分布和统计的名字"],
  ["design/probability-plan.md#需求和分工", "host/README.md#选择概率和统计函数"],
  ["design/probability-plan.md#算法和依赖选型", "design/README.md#分布和统计的名字"],
  ["design/probability-plan.md#第一步让内置函数接收多个命名选项", "spec/functions.md#声明命名选项"],
  ["design/probability-plan.md#两尾和求逆", "functions/probability.md#上尾和下尾"],
  ["design/probability-plan.md#第三步注册-dist-函数并实现均匀分布", "functions/probability.md#均匀分布"],
  ["design/probability-plan.md#第四步实现正态和中心-t-分布", "functions/probability.md#正态分布"],
  ["design/probability-plan.md#第六步更新发行配置和手册", "host/README.md#选择概率和统计函数"],
  ["design/probability-plan.md#数值对照", "functions/probability.md#从概率求分位数"],
  ["design/probability-plan.md#诊断用例", "spec/diagnostics.md#分布与统计的工作量"],
  ["design/probability-plan.md#后续七种分布", "functions/probability.md#离散观测和分位数"],
  ["design/probability-plan.md#复算统计示例", "functions/statistics.md#假设检验"],
  ["design/date-namespace-plan.md", "functions/datetime.md"],
  ["design/date-namespace-plan.md#四宿主和名字解析", "host/functions.md#注册可传递的函数"],
  ["design/date-namespace-plan.md#七第二轮的日历函数", "functions/datetime.md#构造时刻"],
  ["design/date-namespace-plan.md#九第三轮提取-utc-字段", "functions/datetime.md#提取-utc-字段"],
  ["design/date-namespace-plan.md#其余日历字段怎样排期", "functions/datetime.md#常用日历计算"],
  ["design/date-namespace-plan.md#怎样复跑日期对照", "functions/datetime.md#常用日历计算"],
  ["design/date-namespace.md", "functions/datetime.md"],
  ["design/date-namespace.md#为什么保留两个读取入口", "functions/datetime.md#读取-rfc-3339-文本"],
  ["design/date-namespace.md#时钟怎样启用", "host/functions.md#只启用时钟"],
  ["design/date-namespace.md#从-lubridate-借鉴了哪些函数", "functions/datetime.md#常用日历计算"],
  ["design/date-namespace.md#从月末倒推最后一个星期五", "examples/records-and-statistics.md#last-friday-of-each-month"],
  ["design/date-namespace.md#取字段时怎样保持签名一致", "functions/datetime.md#提取-utc-字段"],
  ["design/date-namespace.md#从计划整点还原出发时刻", "examples/flights.md#航班跨日和跨周"],
  ["design/date-namespace.md#同一班飞机落在哪一周", "examples/flights.md#航班跨日和跨周"],
  ["design/date-namespace.md#为什么取整后仍返回时刻", "functions/datetime.md#按-utc-取整"],
  ["design/date-namespace.md#哪些需求用现有函数组合", "functions/datetime.md#常用日历计算"],
  ["design/language-review.md", "spec/functions.md#提取函数时哪些行为会变化"],
  ["design/language-review.md#调用模型的实测基线", "spec/functions.md#调用约定"],
  ["design/language-review.md#传递函数和转发调用有何差别", "spec/functions.md#提取函数时哪些行为会变化"],
  ["design/language-review.md#闭包跨宿主时保留什么", "host/functions.md#把函数传给另一段程序"],
  ["design/language-review.md#从一个库看调用模型", "spec/functions.md#调用字段中的函数"],
  ["design/language-review.md#注册函数能否直接作为值传递", "spec/functions.md#注册函数的全名"],
  ["design/language-review.md#列表与字符串的名字空间", "spec/functions.md#注册函数的全名"],
  ["design/language-review.md#由函数名选择列表或文本操作", "functions/sequences.md"],
  ["design/language-review.md#字符串库的边界", "functions/text.md#文本参数的类型"],
  ["design/language-review.md#按哪种顺序取极值", "functions/text.md#strmin-和-strmax"],
  ["design/language-review.md#文本比较放在字符串库", "functions/text.md#文本比较"],
  ["design/language-review.md#下游何时能停止上游", "spec/functions.md#逐项处理与截取"],
  ["design/language-review.md#" + encodeURIComponent("截取放在库内还是调用处"), "examples/grouping.md#把历史查询放进一个库"],
  ["design/language-review.md#统一位置参数和命名选项", "spec/functions.md#声明命名选项"],
  ["design/language-review.md#同一签名能否换一种实现", "spec/functions.md#调用约定"],
  ["design/language-review.md#六个内置函数的迁移", "spec/functions.md#调用约定"],
  ["design/language-review.md#命名参数放在哪一层", "examples/flights.md#每个窗口有几条观测"],
  ["design/language-review.md#解构与多函数库", "examples/grouping.md#把历史查询放进一个库"],
  ["design/language-review.md#窗口应该由谁生成", "functions/collections.md#window"],
  ["design/language-review.md#评审结论", "spec/functions.md#提取函数时哪些行为会变化"],
  ["design/blocks.md", "spec/evaluation.md#复合语句"],
  ["design/blocks.md#条件和分支怎样共用名字", "spec/evaluation.md#两个分支共用一个结果"],
  ["design/collections.md", "spec/values.md#值的集合"],
  ["design/collections.md#按键操作和施瓦茨转换", "functions/higher-order.md#复用已经计算的键"],
  ["design/lisp.md", "design/README.md#用数组表示关联列表"],
  ["design/rosetta.md#逐题速查", "examples/README.md#按主题选示例"],
  ["design/rosetta.md#二十道题分别说明了什么", "examples/README.md#按主题选示例"],
  ["design/collections.md#一个值可以绑定几个名字", "spec/functions.md#数组形参"],
  ["design/collections.md#什么时候检查什么时候能读到新名字", "spec/evaluation.md#定长数组解构"],
  ["design/collections.md#会话与输出", "spec/rows.md#会话"],
  ["design/collections.md#原型验证", "spec/cases.md#11-定长数组解构"],
  ["DESIGN.md#为什么显式指定-stdin", "cli/input.md#为什么显式指定-stdin"],
  ["EXAMPLES.md#模拟逐行输入", "spec/troubleshooting.md#模拟逐行输入"],
  ["HOST.md#语法树和解析缓存", "host/README.md#语法树和解析缓存"],
  ["host/programs.md", "host/README.md#语法树和解析缓存"],
  ["host/programs.md#预先计算常量", "host/README.md#预先计算常量"],
  ["host/README.md#传入关联列表", "host/rows.md#传入关联列表"],
  ["HOST.md#选择输入方式", "host/rows.md#选择输入方式"],
  ["expr/collections.md#关联列表", "spec/values.md#关联列表"],
  ["expr/higher-order.md#关联列表的映射与归约", "examples/grouping.md#关联列表的映射与归约"],
  ["expr/functions.md#时钟版本和进程信息", "functions/environment.md#时钟版本和进程信息"],
  ["expr/text.md#替换模板", "functions/regex.md#替换模板"],
  ["expr/functions.md#正则表达式", "functions/regex.md#正则表达式"],
  ["expr/functions.md#关联列表", "spec/values.md#关联列表"],
  ["language/values.md#布尔值与匿名函数", "spec/operators.md#真假"],
  ["expr/literals.md#布尔值与匿名函数", "spec/operators.md#真假"],
  ["language/operators.md#乘方与负号", "spec/operators.md#乘方和前缀"],
  ["expr/operators.md#乘方与负号", "spec/operators.md#乘方和前缀"],
  ["language/operators.md#取余", "spec/operators.md#算术"],
  ["expr/operators.md#取余", "spec/operators.md#算术"],
  ["language/operators.md#管道和分组", "spec/syntax.md#管道和绑定"],
  ["expr/operators.md#" + encodeURIComponent("管道和分组"), "spec/syntax.md#管道和绑定"],
  ["language/calls.md#表达式元素与求值", "examples/totals.md#一次处理一个数组"],
  ["expr/syntax.md#表达式元素与求值", "examples/totals.md#一次处理一个数组"],
  ["SPEC.md#如何判定一致", "spec/README.md#如何判定一致"],
  ["spec/01-lexical.md#文本", "spec/syntax.md#文本"],
  ["spec/02-grammar.md", "spec/syntax.md#程序"],
  ["spec/03-values.md#真假", "spec/operators.md#真假"],
  ["spec/04-bindings.md#模板与跨次求值", "functions/fmt.md#模板引用"],
  ["spec/05-evaluation.md#管道", "spec/functions.md#管道"],
  ["spec/06-operators.md", "spec/operators.md#算术"],
  ["spec/07-functions.md#关联列表", "spec/values.md#关联列表"],
  ["spec/07-functions.md#集合比较", "spec/operators.md#集合比较"],
  ["spec/08-errors.md#位置", "spec/diagnostics.md#位置"],
  ["spec/09-limits.md#可观察行为", "spec/diagnostics.md#资源限制"],
  ["spec/10-extensions.md#会话", "spec/rows.md#会话"],
  ["spec/10-extensions.md#嵌入-hxs", "host/README.md#嵌入-hxs"],
  ["spec/02-grammar.md#核验用例", "spec/cases.md#02-文法"],
  ["spec/10-extensions.md#" + encodeURIComponent("核验用例"), "spec/cases.md#10-宿主与扩展"],
  ["QUICK.md#类型判断", "spec/quick.md#类型判断"],
  ["expr/rosetta.md#fizzbuzz", "examples/conditionals-and-output.md#fizzbuzz"],
  ["examples/rosetta.md#word-frequency", "examples/text-and-groups.md#word-frequency"],
  ["examples/rosetta.md#roman-numeralsdecode", "examples/sequences-and-matrices.md#roman-numeralsdecode"],
  ["no-such-file.md#标准环境", "README.md"],
  ["expr/functions.md#类型判断", "spec/values.md#类型判断"],
  ["expr/functions.md#高阶函数", "functions/higher-order.md#高阶函数"],
  ["expr/syntax.md#用匿名函数递归", "spec/functions.md#用匿名函数递归"],
  ["expr/fmt.md#与-gnu-parallel-一起使用", "examples/files.md#与-gnu-parallel-一起使用"],
  ["expr/text.md#日期时间", "functions/datetime.md#日期时间"],
  ["expr/functions.md#日期时间", "functions/datetime.md#日期时间"],
  ["expr/syntax.md#输出与错误", "spec/troubleshooting.md#输出与错误"],
  ["CLI.md#表头和分隔符", "cli/input.md#表头和分隔符"],
  ["LANGUAGE.md#从-tva-迁移", "spec/functions.md#调用约定"],
  ["LANGUAGE.md#快速示例", "spec/troubleshooting.md#在网页上重现终端命令"],
  ["HOST.md#连续求值环境", "host/rows.md#连续求值环境"],
  ["HOST.md#调用函数值", "host/functions.md#调用函数值"],
  ["spec/07-functions.md#高阶函数", "functions/higher-order.md#实参和回调何时执行"],
  ["expr/functions.md#" + encodeURIComponent("标准环境"), "functions/README.md#标准环境"],
  ["expr/functions.md#%", "functions/README.md"],
  ["expr/functions.md#%E4%B8", "functions/README.md"],
  ["%zz", "README.md"],
]) {
  assert.equal(resolveChapter(chapters, bookmark), target);
  assert.ok(destinations.has(target));
}
console.log("Verified " + chapters.size + " manual chapters and their section links");
const functions = indexFunctions(chapters);
assert.equal(functions.length, 186);
assert.equal(functions.filter(f => f.signature.startsWith("dist:")).length, 40);
assert.equal(functions.filter(f => f.signature.startsWith("stat:")).length, 15);
assert.equal(new Set(functions.map(f => f.signature)).size, functions.length);
const qualified = functions.map(f => f.qualified).filter(Boolean);
assert.equal(qualified.length, 76);
assert.deepEqual(functions.filter(f => f.signature.startsWith("date:")).map(f => f.signature),
  ["date:add_seconds(t, n)", "date:day(t)", "date:day_of_year(t)",
    "date:days_in_month(year, month)", "date:floor(t, unit)", "date:format(t, format)",
    "date:from_rfc3339(s)", "date:hour(t)", "date:make(year, month, day)",
    "date:minute(t)", "date:month(t)", "date:parse(s, format)", "date:second(t)",
    "date:weekday(t)", "date:year(t)", "date:now()"]);
assert.deepEqual(functions.filter(f => f.signature.startsWith("str:")).map(f => f.signature.split("(")[0]),
  ["str:base64", "str:byte_len", "str:concat", "str:contains", "str:drop", "str:ends_with",
    "str:eq", "str:ge", "str:gt", "str:is_empty", "str:le", "str:len", "str:lower", "str:lt",
    "str:max", "str:md5", "str:min", "str:ne",
    "str:regex_extract", "str:regex_match", "str:regex_replace",
    "str:replace", "str:reverse", "str:sha256", "str:split", "str:starts_with", "str:substr",
    "str:take", "str:trim", "str:truncate", "str:unbase64", "str:upper", "str:wordcount"]);
assert.ok(qualified.includes("std:abs(x)"));
assert.ok(qualified.some(name => name.startsWith("std:join(")));
assert.ok(qualified.some(name => name.startsWith("std:fmt(")));
assert.ok(!qualified.some(name => name.startsWith("std:print(")));
assert.ok(qualified.every(name => /^std:\w+\(/.test(name)));
assert.deepEqual(functions.filter(f => f.section === "functions/sequences.md#strsubstr")
  .map(f => [f.signature, f.result]), [["str:substr(s, start, length=…)", "文本"]]);
for (const {signature, section} of functions) {
  assert.ok(destinations.has(section), signature + " → " + section);
  const {sections} = chapters.get(section.split("#")[0]);
  const rule = sections.find(s => s.id === section);
  const name = signature.split("(")[0];
  assert.match(rule.title + "\n" + rule.body, new RegExp("\\b" + name + "\\b"), signature + " → " + section);
}
const expected = JSON.parse(await readFile(new URL("./expected.json", import.meta.url), "utf8"));
expected.bottles = Array.from({length:99}, (_, i) =>
  `${99-i} bottles of beer on the wall,\n${99-i} bottles of beer!\nTake one down, pass it around,\n${98-i} bottles of beer on the wall!`).join("\n\n");
assert.equal(new Set(catalog.map(x => x.id)).size, catalog.length);
assert.equal(catalog.filter(x => x.expected !== undefined).length, 241);
assert.deepEqual(catalog.filter(x => x.expected === undefined).map(x => x.id).sort(), Object.keys(expected).sort());
function evaluateExample(id, source) {
  const result = evaluate(wasm, source);
  assert.ok(!result.error, id + ": " + JSON.stringify(result));
  const native = spawnSync(process.argv[4], [], {input:source, encoding:"utf8"});
  assert.equal(native.status, 0, id + ": " + (native.error ?? native.stderr));
  const output = channel => (result.events ?? []).filter(([name]) => name === channel)
    .map(([, text]) => text).join("");
  assert.equal(native.stdout, output("stdout") + result.type + "\n" + result.value + "\n", id);
  assert.equal(native.stderr, output("stderr"), id);
  return result;
}
for (const [call, value] of [
  ["take_while(_,s=>print(-@s)>-3)", "[1]"],
  ["take_until(_,s=>print(-@s)<=-3)", "[1, 3]"],
]) {
  assert.deepEqual(evaluateExample(call, `[1,2,"坏"] | scan(0,(s,x)=>print(@s+int(@x))) | ${call}`), {
    type:"List", value, events:[["stdout","1\n"],["stdout","-1\n"],["stdout","3\n"],["stdout","-3\n"]]
  });
}
{
  const source = `'😀'; [1,2,"坏"] | map(x=>print(int(@x))) | filter(_,x=>eprint(-@x)<0)
    | flat_map(x=>[@x,@x*10]) | scan(0,(s,x)=>@s+@x) | take_until(_,s=>print(@s)>=13)`;
  assert.deepEqual(evaluateExample("prefix-pipeline", source), {
    type:"List", value:"[1, 11, 13]", events:[
      ["stdout","1\n"],["stderr","-1\n"],["stdout","1\n"],["stdout","11\n"],
      ["stdout","2\n"],["stderr","-2\n"],["stdout","13\n"],
    ],
  });
}
for (const example of catalog) {
  const result = evaluateExample(example.id, example.source);
  if (example.id === "output-channels") assert.deepEqual(result.events,[["stdout","out\n"],["stderr","err\n"]]);
  if (example.id === "output-options") assert.deepEqual(result.events,[["stdout","a=42"],["stdout","b 7\n"]]);
  if (example.expected !== undefined) {
    assert.deepEqual(result, {type:example.name, value:example.expected}, example.source);
  } else assert.deepEqual(JSON.parse(result.value), expected[example.id], example.name);
}
console.log("Verified " + catalog.length + " handbook examples");

// Plain programs have no table or session. The rows directive enables both.
for (const [source, error] of [["@0","Bounds"], ["@__index","UnknownName"], ["@__file","UnknownName"]]) {
  assert.deepEqual(evaluate(wasm, source), {error, start:0, end:source.length});
}
const rows = "// rows: 100 120 85\n";
{
  const prefix = '// rows: 0 1 0\r\nprint(@__index); fmt("%(:500000)",0) as @文; ' +
    'if(@value,[@文,@文],[@文]) as @__data; ';
  const code = prefix + "len(@__data)";
  assert.deepEqual(evaluate(wasm, code), {
    error:"Limit", start:prefix.length, end:prefix.length + 3,
    events:[["stdout","1\n"],["stdout","2\n"]]
  });
  const run = spawnSync(process.argv[4], [], {input:code, encoding:"utf8"});
  const start = Buffer.byteLength(prefix);
  assert.equal(run.status, 0);
  assert.equal(run.stdout, "1\n2\nError Limit " + start + " " + (start + 3) + "\n");
  assert.equal(run.stderr, "");
}
const oversized = "// rows: 中😀 9223372036854775808\n";
assert.deepEqual(evaluate(wasm, oversized + "@0"), {type:"List", value:'["中😀", "9223372036854775808"]'});
assert.deepEqual(evaluate(wasm, oversized + "@__index"), {type:"List", value:"[1, 2]"});
for (const name of ["@1", "@value"]) {
  const prefix = oversized + "print(@0); false and ";
  const source = prefix + name;
  assert.deepEqual(evaluate(wasm, source), {
    error:"Overflow", start:prefix.length, end:source.length, events:[["stdout","中😀\n"]]
  });
  const native = spawnSync(process.argv[4], [], {input:source, encoding:"utf8"});
  assert.equal(native.status, 0);
  assert.equal(native.stderr, "");
  assert.equal(native.stdout, `中😀\nError Overflow ${Buffer.byteLength(prefix)} ${Buffer.byteLength(source)}\n`);
}
assert.deepEqual(evaluate(wasm, "// rows: 001  10\n@value"), {type:"List", value:"[1, 10]"});
assert.deepEqual(evaluate(wasm, "// rows:\n@value"), {type:"List", value:"[]"});
assert.deepEqual(evaluate(wasm, "// rows:\n@missing"), {error:"UnknownName", start:9, end:17});
assert.deepEqual(evaluate(wasm, "// rows:\n1 as @__index"), {error:"Duplicate", start:14, end:22});
assert.deepEqual(evaluate(wasm, "1 as @__index"), {type:"Int", value:"1"});
assert.equal(evaluate(wasm, " // rows: 1 4\n@value").error, "UnknownName");
const thousand = "// rows: " + "中 ".repeat(1000);
assert.deepEqual(evaluate(wasm, thousand + "\r\n@__index"), {
  type:"List", value:"[" + Array.from({length:1000}, (_, i) => i + 1).join(", ") + "]"
});
const tooMany = thousand + "中";
assert.deepEqual(evaluate(wasm, tooMany + "\r\n@1"), {error:"Limit", start:0, end:tooMany.length});
// Each line uses 500,000 bytes including the space, final zero and LF.
const threeRows = "// rows: 1 2 3\n";
const shared = evaluate(wasm, threeRows + 'print(fmt("%(:499997)",1),0)');
assert.deepEqual([shared.error, shared.start, shared.end], ["Limit", threeRows.length, threeRows.length + 5]);
assert.deepEqual(shared.events.map(([tag, line]) => [tag, line.length, line.slice(-4)]),
  [["stdout", 500000, "1 0\n"], ["stdout", 500000, "1 0\n"]]);
const delta = "if(@__index==1,x=>@x-@1,@__f) as @__f; @__f(@1)";
assert.equal(evaluate(wasm, rows + delta).value, "[0, 20, -15]");
assert.equal(evaluate(wasm, "// rows: 1 4\n" + delta).value, "[0, 3]");
assert.equal(evaluate(wasm, rows + "if(@__index==1,[[['f',x=>@x+@1]]],@__fs) as @__fs; first(@__fs):f(@1)").value, "[200, 220, 185]");
assert.equal(evaluate(wasm, "// rows: " + "1 ".repeat(97) + "\n(x=>@__f) as @__f; 0").error, "Limit");
assert.equal(evaluate(wasm, rows + "@missing").start, rows.length);

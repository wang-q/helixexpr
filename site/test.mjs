import assert from "node:assert/strict";
import {readFile} from "node:fs/promises";
import {evaluate} from "./engine.mjs";
import {examples} from "./examples.mjs";

const wasm = await WebAssembly.compile(await readFile(process.argv[2]));
assert.equal(examples.length, 5);
for (const [i, value] of ["[0, 3, 10]", '["002", "001", "003"]', "14", "0.5", '"中文 001 001"'].entries()) {
  assert.equal(evaluate(wasm, examples[i].source).value, value);
}
assert.deepEqual(evaluate(wasm, "9007199254740993"), {type:"Int", value:"9007199254740993"});
assert.deepEqual(evaluate(wasm, "let 半径=3;\n@半径 / 0"), {error:"DivisionByZero", start:14, end:15});
assert.deepEqual(evaluate(wasm, "😀"), {error:"Syntax", start:0, end:2});
assert.equal(evaluate(wasm, "@missing").error, "UnknownName");
assert.equal(evaluate(wasm, "null").type, "Null");
assert.equal(evaluate(wasm, "1+2").value, "3");
assert.equal(evaluate(wasm, "let r={x:2}; @r:x").value, "2");
assert.equal(evaluate(wasm, "[1, 2, 3] | sum()").value, "6");
assert.equal(evaluate(wasm, "let x = 3; @x ** 2").value, "9");
assert.equal(evaluate(wasm, "{x:1.0, y:[null,true]}").value, '{"x": 1.0, "y": [null, true]}');

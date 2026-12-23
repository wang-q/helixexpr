import assert from "node:assert/strict";

const input = [1, 2, 99];
const visited = [];
const capped = input.reduce((state, item) => {
  visited.push(item);
  return state < 3 ? state + item : state;
}, 0);
assert.deepEqual([capped, visited], [3, [1, 2, 99]]);

function* numbers(trace) {
  try {
    for (const item of input) {
      trace.push(item);
      yield item;
    }
  } finally {
    trace.push("closed");
  }
}

const reduceTrace = [];
const all = numbers(reduceTrace).reduce((state, item) => state + item, 0);
assert.deepEqual([all, reduceTrace], [102, [1, 2, 99, "closed"]]);

const someTrace = [];
const source = numbers(someTrace);
let state = 0;
const reached = source.some((item) => {
  state += item;
  return state >= 3;
});
assert.deepEqual([reached, state, someTrace], [true, 3, [1, 2, "closed"]]);
assert.equal(source.next().done, true);
console.log("reduce visits every item; iterator some closes the source on the first match");

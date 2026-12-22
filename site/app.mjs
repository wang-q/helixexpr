import {examples} from "./examples.mjs";
import {highlights} from "./highlight.mjs";

const get = id => document.getElementById(id);
const source = get("source"), run = get("run"), copy = get("copy");
const result = get("value"), type = get("type"), status = get("status");
const locationButton = get("location"), paint = get("paint");
let selected = 0, worker, timer, ready = false;

function highlight() {
  const text = source.value;
  get("numbers").textContent = text.split("\n").map((_,i) => i + 1).join("\n");
  paint.replaceChildren();
  let last = 0;
  for (const token of highlights(text)) {
    const span = document.createElement("span");
    span.className = token.kind;
    span.textContent = token.text;
    paint.append(text.slice(last, token.start), span);
    last = token.start + token.text.length;
  }
  paint.append(text.slice(last) + "\n");
  sync();
}

function sync() {
  paint.scrollTop = get("numbers").scrollTop = source.scrollTop;
  paint.scrollLeft = source.scrollLeft;
}

function show(label, value, message, error = false) {
  get("console").hidden = true;
  get("messages").textContent = "";
  type.textContent = label;
  result.textContent = value;
  status.textContent = message;
  document.querySelector(".output").classList.toggle("error", error);
  locationButton.hidden = true;
  copy.disabled = !value || error;
  copy.textContent = "Copy";
}

function execute() {
  if (!ready || run.disabled) return;
  const text = source.value;
  run.disabled = true;
  show("Running", "", "WebAssembly");
  worker.postMessage(text);
  timer = setTimeout(() => {
    worker.terminate();
    show("Limit", "Execution timed out.", "Try a smaller expression", true);
    start(false);
  }, 3000);
}

function start(autoRun) {
  ready = false;
  worker = new Worker("./worker.mjs", {type:"module"});
  worker.onerror = () => {
    clearTimeout(timer);
    ready = false;
    run.disabled = true;
    show("Unavailable", "Reload to retry.", "Engine failed to load", true);
  };
  worker.onmessage = ({data}) => {
    clearTimeout(timer);
    if (data.ready) {
      ready = true;
      run.disabled = false;
      if (autoRun) execute();
      return;
    }
    run.disabled = !ready;
    if (data.failure) return show("Error", data.failure, "Engine error", true);
    if (data.error) {
      const lines = source.value.slice(0, data.start).split("\n");
      show("Error", data.error, "Check the expression", true);
      locationButton.hidden = false;
      locationButton.textContent = "Line " + lines.length + ", column " + ([...lines.at(-1)].length + 1);
      locationButton.onclick = () => {
        source.focus();
        source.setSelectionRange(data.start, data.end);
        source.scrollTop = Math.max(0, lines.length - 3) * 26;
      };
    } else if (data.noResult) {
      show("No result", "", "Executed locally · WebAssembly");
    } else show(data.type, data.value, "Evaluated locally · WebAssembly");
    if (data.events?.length) {
      const messages = get("messages");
      messages.textContent = data.events.map(([channel, text]) =>
        channel + "  " + text.slice(0, -1).replaceAll("\n", "\n        ") + "\n"
      ).join("");
      get("console").hidden = false;
      messages.scrollTop = 0;
    }
  };
}

function changed(autoRun = false) {
  if (ready && run.disabled) {
    clearTimeout(timer);
    worker.terminate();
    start(autoRun);
  }
  highlight();
  show("Edited", "", "Run to update the result");
}
function choose(index) {
  selected = index;
  const example = examples[index];
  get("title").textContent = example.topic || "Expression";
  if (example.id && example.expected === undefined) get("title").textContent = example.name;
  get("explanation").href = "./library.html#manual/" + example.section;
  source.value = example.source;
  source.scrollTop = source.scrollLeft = 0;
  document.querySelectorAll(".choices button").forEach((b,i) =>
    b.setAttribute("aria-pressed", i === index));
  changed(true);
  execute();
}
examples.forEach(({name}, index) => {
  const button = document.createElement("button");
  button.textContent = name;
  button.onclick = () => {
    history.replaceState(null, "", location.pathname);
    choose(index);
  };
  get("examples").append(button);
});
source.oninput = () => changed();
source.onscroll = sync;
source.onkeydown = e => {
  if (e.key === "Enter" && (e.ctrlKey || e.metaKey)) {
    e.preventDefault();
    execute();
  }
};
run.onclick = execute;
get("reset").onclick = () => choose(selected);
copy.onclick = async () => {
  try { await navigator.clipboard.writeText(result.textContent); copy.textContent = "Copied"; }
  catch { copy.textContent = "Select manually"; }
};
const library = document.createElement("a");
library.href = "./library.html";
library.textContent = "Example library →";
get("examples").append(library);
choose(0);
async function openExample() {
  const slug = location.hash.slice(1);
  if (!slug || slug === "guide") return;
  try {
    const catalog = await (await fetch("./catalog.json")).json();
    if (slug !== location.hash.slice(1)) return;
    const example = catalog.find(item => item.id === slug);
    if (!example) throw new Error("Missing example");
    const index = examples.findIndex(item => item.id === slug);
    choose(index < 0 ? examples.push(example) - 1 : index);
  } catch {
    show("Unavailable", "Example not found. Open the library to choose another.", "Library error", true);
    return false;
  }
}
window.addEventListener("hashchange", openExample);
const loaded = await openExample() !== false;
if (loaded) show("Loading", "", "Starting WebAssembly…");
start(loaded);

for (let i = 0; i < 41; i++) {
  const x = 10 + i * 8.2, y = Math.sin(i * Math.PI / 16) * 36;
  const draw = (tag, attrs) => {
    const node = document.createElementNS("http://www.w3.org/2000/svg", tag);
    for (const [k,v] of Object.entries(attrs)) node.setAttribute(k, v);
    get("wave").append(node);
  };
  draw("line", {x1:x, x2:x, y1:50-y, y2:50+y, stroke:"#d7d3fa", "stroke-width":2});
  draw("circle", {cx:x, cy:50+y, r:3, fill:"#6553df"});
  draw("circle", {cx:x, cy:50-y, r:3, fill:"#35acaa"});
}

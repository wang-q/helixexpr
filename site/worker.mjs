import {evaluate} from "./engine.mjs";

try {
  const response = await fetch("./playground.wasm");
  if (!response.ok) throw new Error("Failed to load evaluator");
  const module = await WebAssembly.compile(await response.arrayBuffer());
  self.onmessage = ({data}) => {
    try { postMessage(evaluate(module, data)); }
    catch { postMessage({failure: "Evaluation stopped. Try a smaller expression."}); }
  };
  postMessage({ready: true});
} catch {
  postMessage({failure: "Cannot load WebAssembly. Reload this page to retry."});
}

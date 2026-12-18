"""Compare the two target builds and count repeated fixture inputs."""
from pathlib import Path
import subprocess

root = Path(__file__).resolve().parents[1]
def transcript(target):
    command = ["cargo", "build", "--locked", "--release", "--example", "regressions",
               "--target-dir", "target"]
    if target:
        command.extend(["--target", target])
    subprocess.run(command, cwd=root, check=True)
    path = root / "target" / target / "release/examples/regressions"
    if target:
        run = ["node", "--input-type=module", "-e", """
import {WASI} from "node:wasi";
import {readFileSync} from "node:fs";
const wasi = new WASI({version:"preview1"});
const {instance} = await WebAssembly.instantiate(readFileSync(process.argv[1]), wasi.getImportObject());
wasi.start(instance);
""", path.with_suffix(".wasm")]
    else:
        run = [path]
    return subprocess.check_output(run, cwd=root).decode().splitlines()

native = transcript("")
wasm = transcript("wasm32-wasip1")
for suite, count in [("pure",896),("row",487)]:
    keys = [line.rsplit("\t",1)[0] for line in native if line.startswith(suite+"\t")]
    print(suite, len(keys), "cases,",len(set(keys)), "distinct inputs")
    if len(keys) != count:
        raise SystemExit("Unexpected fixture count")
for i,(a,b) in enumerate(zip(native,wasm,strict=True),1):
    if a!=b:
        raise SystemExit(f"Case {i}: native {a}, WASI {b}")

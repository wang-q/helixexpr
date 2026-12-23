"""Check the generated playground in headless Firefox through geckodriver."""

import argparse
from contextlib import suppress
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
import json
from pathlib import Path
import re
import shutil
import subprocess
from tempfile import TemporaryDirectory
from threading import Thread
import time
from urllib.error import HTTPError, URLError
from urllib.request import ProxyHandler, Request, build_opener


class QuietFiles(SimpleHTTPRequestHandler):
    def log_message(self, *_args):
        pass


def wait_for(label, check, timeout=20):
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        result = check()
        if result:
            return result
        time.sleep(0.1)
    raise RuntimeError(f"Timed out waiting for {label}")


class Browser:
    def __init__(self, port):
        self.server = f"http://127.0.0.1:{port}"
        self.client = build_opener(ProxyHandler({}))
        response = self.request("/session", {
            "capabilities": {"alwaysMatch": {
                "browserName": "firefox", "moz:firefoxOptions": {"args": ["-headless"]},
            }},
        })
        self.session = "/session/" + response["sessionId"]
        print(f"Firefox {response['capabilities']['browserVersion']}", flush=True)

    def request(self, path, data=None, method=None):
        req = Request(self.server + path, data=None if data is None else json.dumps(data).encode(),
                      headers={"Content-Type": "application/json"}, method=method)
        try:
            with self.client.open(req, timeout=25) as response:
                return json.load(response)["value"]
        except HTTPError as error:
            raise RuntimeError(error.read().decode("utf-8", errors="replace")) from error

    def visit(self, url):
        self.request(self.session + "/url", {"url": url})

    def js(self, code, *args):
        return self.request(self.session + "/execute/sync", {"script": code, "args": args})

    def close(self):
        self.request(self.session, method="DELETE")


def check_featured(browser, base):
    def selection():
        return browser.js("""
            const value = document.querySelector("#value")?.textContent;
            if (!value || document.querySelector("#run").disabled) return null;
            const pressed = document.querySelectorAll('.choices button[aria-pressed="true"]');
            return [[...pressed].map(b => b.textContent), document.querySelector("#title").textContent,
                document.querySelector("#source").value, document.querySelector("#explanation").hash, value];
        """)

    clicked = {}
    for i, slug in enumerate(["words", "sort-rows", "dot-product", "run-length", "pascal", "trace-values"]):
        name = browser.js("""
            const button = document.querySelectorAll(".choices button")[arguments[0]];
            button.click();
            return button.textContent;
        """, i)
        state = wait_for(f"button {name}", selection)
        if state[:2] != [[name], name]:
            raise RuntimeError(f"Unexpected selection for {name}: {state[:2]!r}")
        clicked[slug] = state
    for slug, state in clicked.items():
        browser.visit(base + "#" + slug)
        wait_for(f"#{slug} to match its button", lambda: selection() == state)
    if browser.js('return performance.getEntriesByType("resource").some(e => e.name.endsWith("/catalog.json"))'):
        raise RuntimeError("Bundled examples should be available without loading the catalog")

    browser.visit(base + "#quick-9c365b414e")
    wait_for("a quick reference example", lambda: browser.js("""
        return document.querySelector("#value").textContent === '"ABC"' &&
            document.querySelector("#title").textContent === "Pipelines" &&
            !document.querySelector('.choices button[aria-pressed="true"]');
    """))


def check(browser, base):
    js = browser.js

    def result(want):
        wait_for(f"result {want!r}", lambda: js("""
            return !document.querySelector("#run")?.disabled &&
                document.querySelector("#value")?.textContent === arguments[0];
        """, want))

    browser.visit(base)
    result('[["the", 3], ["brown", 2], ["fox", 2], ["quick", 2], ["dog", 1], ["jumps", 1], ["lazy", 1], ["over", 1]]')
    if js('return document.querySelector("#explanation").hash') != "#manual/examples/text-and-groups.md#word-frequency":
        raise RuntimeError("The initial example should open the word frequency explanation")
    js("""
        [...document.querySelectorAll(".choices button")]
            .find(b => b.textContent === "Sort rows").click();
    """)
    wanted = '["002", "001", "003"]'
    result(wanted)
    original = js('return document.querySelector("#source").value')
    js("""
        const source = document.querySelector("#source");
        source.value = arguments[0];
        source.dispatchEvent(new Event("input"));
        document.querySelector("#run").click();
    """, "'😀'; int('坏')")
    result("Type")
    diagnostic = js("""
        const button = document.querySelector("#location"), source = document.querySelector("#source");
        if (button.hidden) return [];
        button.click();
        return [button.textContent, [source.selectionStart, source.selectionEnd]];
    """)
    if diagnostic != ["Line 1, column 6", [6, 9]]:
        raise RuntimeError(f"Unexpected Unicode diagnostic selection {diagnostic!r}")
    js('document.querySelector("#reset").click()')
    result(wanted)
    if js('return document.querySelector("#source").value') != original:
        raise RuntimeError("Reset did not restore the selected example")

    section = js('return decodeURIComponent(document.querySelector("#explanation").hash).slice(1)')
    js('document.querySelector("#explanation").click()')
    wait_for("the example's handbook section", lambda: js("""
        return !!document.querySelector(".reader article") &&
            !!document.getElementById(arguments[0]) &&
            decodeURIComponent(location.hash).slice(1) === arguments[0];
    """, section))
    if not js("""
        const link = [...document.querySelectorAll(".reader a")].find(a => a.hash === "#sort-rows");
        link?.click();
        return !!link;
    """):
        raise RuntimeError("The handbook section has no link back to the same example")
    result(wanted)
    if js('return document.querySelector("#source").value') != original:
        raise RuntimeError("The handbook reopened a different script")
    check_featured(browser, base)

    browser.visit(base + "library.html")
    wait_for("the task library", lambda: js("""
        return document.querySelector("#entries a")?.hash === "#words" &&
            !!document.querySelector('#entries a[href="./#distance-script"]');
    """))
    headings = js('return [...document.querySelectorAll("#entries h2")].map(h => h.textContent)')
    if headings != [
        "Text and groups", "Records and statistics",
        "Pairs, matrices and ranges", "Stepwise algorithms",
        "Combinatorics, functions and number theory",
        "Conditionals and output",
    ]:
        raise RuntimeError(f"Examples should be grouped by handbook topic, got {headings!r}")
    js("""
        const topic = document.querySelector("#topic");
        topic.value = "Text and groups";
        topic.dispatchEvent(new Event("change"));
    """)
    wait_for("the selected example topic", lambda: js("""
        return document.querySelector("#matches").textContent === "10 examples" &&
            document.querySelectorAll("#entries h2").length === 1 &&
            !!document.querySelector('#entries a[href="./#luhn-test"]') &&
            !!document.querySelector('#entries a[href="./#clean-fields"]');
    """))
    if js('return !!document.querySelector(\'#entries a[href="./#offset"]\')'):
        raise RuntimeError("Basic expressions leaked into the task library")
    js('document.querySelector("#reference").click()')
    wait_for("the quick reference", lambda: js("""
        return !!document.querySelector('#entries a[href="./#offset"]') &&
            !!document.querySelector('#entries a[href="./#quick-9c365b414e"]') &&
            !document.querySelector('#entries a[href="./#words"]');
    """))
    browser.visit(base + "library.html#examples?topic=Tutorial")
    wait_for("the previous tutorial topic", lambda: js("""
        return document.activeElement.id === "manual/spec/README.md#读懂一条管道";
    """))
    browser.visit(base + "library.html#manual/examples/quick.md#类型判断")
    wait_for("the previous quick reference bookmark", lambda: js("""
        return document.activeElement.id === "manual/spec/quick.md#类型判断" &&
            !!document.querySelector('.reader td a[href^="./#quick-"]');
    """))
    browser.visit(base + "library.html#manual/spec/diagnostics.md")
    wait_for("diagnostic headings", lambda: js("""
        return document.activeElement.id === "manual/spec/diagnostics.md";
    """))
    for title in ["读取值和处理内容", "宿主输入、会话和输出"]:
        target = "spec/diagnostics.md#" + title.replace("、", "")
        if not js("""
            const [title, target] = arguments;
            const heading = document.getElementById("manual/" + target);
            const jump = document.querySelector(".chapter-tools select");
            if (heading?.tagName !== "H5" || heading.querySelector(".permalink")?.ariaLabel !== title ||
                ![...jump.options].some(o => o.value === target && o.text.trim() === title)) return false;
            jump.value = target;
            jump.dispatchEvent(new Event("change"));
            return true;
        """, title, target):
            raise RuntimeError(f"Missing heading or jump entry for {title}")
        wait_for(title, lambda: js('return document.activeElement.id === "manual/" + arguments[0]', target))
    browser.visit(base + "library.html#manual/design/comparison.md")
    wait_for("a linked code span with brackets", lambda: js("""
        return document.querySelector('.reader a[href$="#list-operators"] code')?.textContent === "list(A)[int] -> A";
    """))

    # Firefox imposes a minimum window width. Use the page's real layout in a narrow frame.
    for page, marker in [("", "#source"), ("library.html", "#entries .cards a"),
                         ("library.html#reference", "#entries .cards a"),
                         ("library.html#" + section, ".reader article")]:
        js("""
            document.getElementById("narrow-check")?.remove();
            const frame = document.createElement("iframe");
            frame.id = "narrow-check";
            frame.width = 375;
            frame.height = 680;
            frame.style.border = "0";
            frame.src = arguments[0];
            document.body.append(frame);
        """, base + page)
        metrics = wait_for(f"narrow viewport for {page or 'playground'}", lambda: js("""
            const frame = document.getElementById("narrow-check"), doc = frame.contentDocument;
            if (!doc?.querySelector(arguments[0])) return null;
            return [frame.contentWindow.innerWidth, doc.documentElement.scrollWidth];
        """, marker))
        if metrics[0] != 375 or metrics[1] > metrics[0]:
            raise RuntimeError(f"Unexpected narrow viewport for {page or 'playground'}: {metrics}")
    print("Example selection, deep links, edit, reset, Unicode highlight, handbook headings and links, library, "
          "and narrow layouts passed.")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--pages", type=Path,
                        default=Path(__file__).resolve().parents[1] / "target/pages")
    opts = parser.parse_args()
    if not all((opts.pages / name).is_file() for name in ("index.html", "library.html", "playground.wasm")):
        parser.error("Build the site with tools/pages.py or supply its path with --pages.")
    if shutil.which("geckodriver") is None or shutil.which("firefox") is None:
        parser.error("Firefox and geckodriver must be available on PATH")

    handler = partial(QuietFiles, directory=str(opts.pages.resolve()))
    with TemporaryDirectory(prefix="helixexpr-browser-") as folder, \
         ThreadingHTTPServer(("127.0.0.1", 0), handler) as server:
        base = f"http://127.0.0.1:{server.server_port}/"
        thread = Thread(target=server.serve_forever, daemon=True)
        thread.start()
        log = Path(folder) / "driver.log"
        try:
            with log.open("wb") as file, subprocess.Popen(
                ["geckodriver", "--host", "127.0.0.1", "--port", "0"],
                stdout=file, stderr=subprocess.STDOUT,
            ) as driver:
                def listening():
                    body = log.read_text(encoding="utf-8", errors="replace")
                    if driver.poll() is not None:
                        raise RuntimeError(f"geckodriver exited: {body.strip()}")
                    match = re.search(r"Listening on 127\.0\.0\.1:(\d+)", body)
                    return match[1] if match else None

                browser = None
                try:
                    browser = Browser(wait_for("geckodriver", listening))
                    check(browser, base)
                finally:
                    if browser is not None:
                        with suppress(RuntimeError, URLError, OSError):
                            browser.close()
                    driver.terminate()
                    try:
                        driver.wait(timeout=5)
                    except subprocess.TimeoutExpired:
                        driver.kill()
                        driver.wait()
        except (RuntimeError, URLError, OSError) as error:
            raise SystemExit(str(error)) from error
        finally:
            server.shutdown()
            thread.join()


if __name__ == "__main__":
    main()

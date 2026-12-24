//! Inspect this test binary without rebuilding it or invoking Cargo recursively.
#![cfg(not(target_family = "wasm"))]

use std::collections::BTreeSet;
use std::path::Path;
use std::process::Command;
use std::sync::LazyLock;

pub static TESTS: LazyLock<BTreeSet<String>> = LazyLock::new(|| {
    let output = Command::new(std::env::current_exe().unwrap())
        .args(["--list", "--format", "terse"])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    String::from_utf8(output.stdout)
        .unwrap()
        .lines()
        .filter_map(|line| line.strip_suffix(": test").map(str::to_owned))
        .collect()
});

#[test]
fn every_module_has_tests() {
    let name = env!("CARGO_CRATE_NAME");
    let tests = match name {
        "command" | "tva_cli" => "cli/tests",
        _ => "tests",
    };
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join(tests).join(name);
    let modules: BTreeSet<_> = TESTS
        .iter()
        .filter_map(|name| name.split_once("::").map(|(module, _)| module))
        .collect();
    for entry in std::fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|ext| ext == "rs")
            && path.file_name().unwrap() != "main.rs"
        {
            let module = path.file_stem().unwrap().to_str().unwrap();
            assert!(
                modules.contains(module),
                "No tests registered for {}. Check `mod {module};` in the test entry point.",
                path.display()
            );
        }
    }
}

use std::process::Command;

// The ported TVA commands address their fixtures relative to cli/.
const CLI: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/cli");

pub fn run(args: &[&str]) -> (String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_hxe"))
        .current_dir(CLI)
        .args(args)
        .output()
        .unwrap();
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert!(out.status.success(), "{args:?}: {stderr}");
    (String::from_utf8(out.stdout).unwrap(), stderr)
}
#[allow(dead_code)]
pub fn fail(args: &[&str]) -> (String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_hxe"))
        .current_dir(CLI)
        .args(args)
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    (
        String::from_utf8(out.stdout).unwrap(),
        String::from_utf8(out.stderr).unwrap(),
    )
}

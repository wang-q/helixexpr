use std::process::{Command, Output};

#[path = "../../../tests/support/discovery.rs"]
mod discovery;

mod diagnostics;
mod files;
mod flights;
mod headers;
mod imports;
mod input;
mod inspect;
mod mutate;
mod options;
mod output;
mod session;
mod statements;
mod text_columns;

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_hxe"))
        .args(args)
        .output()
        .unwrap()
}

fn piped(args: &[&str], data: &[u8]) -> Output {
    use std::io::Write;
    use std::process::Stdio;
    let mut child = Command::new(env!("CARGO_BIN_EXE_hxe"))
        .args(args)
        .arg("stdin")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut writer = child.stdin.take().unwrap();
    let bytes = data.to_vec();
    let sender = std::thread::spawn(move || writer.write_all(&bytes));
    let result = child.wait_with_output().unwrap();
    // A rejected command can close stdin before the first write. Preserve the
    // diagnostic for the caller's assertions, but never hide a writer panic.
    if let Err(error) = sender.join().unwrap() {
        assert!(
            error.kind() == std::io::ErrorKind::BrokenPipe
                && matches!(result.status.code(), Some(1 | 2))
                && !result.stderr.is_empty(),
            "unexpected stdin write error: {error}, child: {result:?}"
        );
    }
    result
}

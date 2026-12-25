//! File policy for the explicit --imports directory.
use crate::args::Source;
use helixexpr::imports::{Graph, Limits};
use std::{fs, io::Read, path::Path};

const INLINE: &str = "<expression>";

fn identity(path: &Path, root: &Path) -> Result<String, String> {
    let canonical = path
        .canonicalize()
        .map_err(|e| format!("{}: {e}", path.display()))?;
    if !canonical.starts_with(root) || !canonical.is_file() {
        return Err(format!(
            "Expected a file under {}: {}",
            root.display(),
            path.display()
        ));
    }
    canonical
        .into_os_string()
        .into_string()
        .map_err(|_| "Expected a UTF-8 path".into())
}
fn read(path: &str, remaining: usize) -> Result<String, String> {
    let mut source = String::new();
    fs::File::open(path)
        .and_then(|file| file.take(remaining as u64 + 1).read_to_string(&mut source))
        .map_err(|e| format!("{path}: {e}"))?;
    Ok(source)
}

pub fn load(root: &Path, source: &Source) -> Result<Graph, String> {
    let root = root
        .canonicalize()
        .map_err(|e| format!("{}: {e}", root.display()))?;
    if !root.is_dir() {
        return Err(format!("Expected an import directory: {}", root.display()));
    }
    let id = match source {
        Source::Expression(_) => INLINE.to_owned(),
        Source::File(path) => identity(path, &root)?,
    };
    let limits = Limits::default();
    let entry;
    let text = match source {
        Source::Expression(text) => text,
        Source::File(_) => {
            entry = read(&id, limits.bytes)?;
            &entry
        }
    };
    let mut remaining = limits.bytes.saturating_sub(text.len());
    Graph::load(
        &id,
        text,
        limits,
        |from, name| {
            if name.is_empty()
                || name.contains(['\\', ':'])
                || Path::new(name).is_absolute()
            {
                return Err(format!("Expected a relative import path: {name}"));
            }
            let base = if from == INLINE {
                root.as_path()
            } else {
                Path::new(from).parent().ok_or("Missing import directory")?
            };
            identity(&base.join(name), &root)
        },
        |path| {
            let source = read(path, remaining)?;
            remaining = remaining.saturating_sub(source.len());
            Ok(source)
        },
    )
    .map_err(|e| e.to_string())
}

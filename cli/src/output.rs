use std::{
    fs::File,
    io::{self, Write},
    path::Path,
};

pub struct Output<'a> {
    path: Option<&'a Path>,
    sources: Vec<&'a Path>,
    pub conflict: bool,
    writer: Option<Box<dyn Write>>,
}

impl<'a> Output<'a> {
    pub fn new(path: Option<&'a Path>, sources: Vec<&'a Path>) -> Self {
        Self {
            path,
            sources,
            conflict: false,
            writer: None,
        }
    }
    pub fn open(&mut self) -> Result<&mut Box<dyn Write>, String> {
        if self.writer.is_none() {
            let writer: Box<dyn Write> = if let Some(path) = self.path {
                let file = self
                    .file(path)
                    .map_err(|e| format!("{}: {e}", path.display()))?;
                Box::new(file)
            } else {
                Box::new(io::stdout().lock())
            };
            self.writer = Some(writer);
        }
        Ok(self.writer.as_mut().unwrap())
    }

    fn file(&mut self, path: &Path) -> io::Result<File> {
        for src in &self.sources {
            if path == *src {
                self.conflict = true;
                return Err(io::Error::other("Output conflicts with input"));
            }
        }
        let file = match File::options().write(true).open(path) {
            Ok(f) => f,
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                return File::create_new(path);
            }
            Err(e) => return Err(e),
        };
        let target = file.metadata()?;
        for src in &self.sources {
            #[cfg(unix)]
            let same = {
                use std::os::unix::fs::MetadataExt;
                let input = src.metadata()?;
                (target.dev(), target.ino()) == (input.dev(), input.ino())
            };
            #[cfg(windows)]
            let same = {
                use std::os::windows::fs::OpenOptionsExt;
                // Denying write sharing detects the already open destination, including hard links.
                match File::options().read(true).share_mode(1).open(src) {
                    Ok(_) => false,
                    Err(e) if e.raw_os_error() == Some(32) => true,
                    Err(e) => return Err(e),
                }
            };
            #[cfg(not(any(unix, windows)))]
            let same = src.canonicalize()? == path.canonicalize()?;
            if same {
                self.conflict = true;
                return Err(io::Error::other("Output conflicts with input"));
            }
        }
        if target.is_file() {
            file.set_len(0)?;
        }
        Ok(file)
    }
}

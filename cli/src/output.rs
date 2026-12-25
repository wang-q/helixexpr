use std::{
    fs::File,
    io::{self, Write},
    path::Path,
};

pub struct Output<'a> {
    path: Option<&'a Path>,
    sources: Vec<&'a Path>,
    reads_stdin: bool,
    pub conflict: bool,
    line_buffered: bool,
    writer: Option<Box<dyn Write>>,
}

impl<'a> Output<'a> {
    pub fn new(
        path: Option<&'a Path>,
        sources: Vec<&'a Path>,
        reads_stdin: bool,
        line_buffered: bool,
    ) -> Self {
        Self {
            path,
            sources,
            reads_stdin,
            conflict: false,
            line_buffered,
            writer: None,
        }
    }

    // A wide record may arrive in chunks. Only its final chunk ends a line.
    pub fn part(&mut self, bytes: &[u8]) -> Result<(), String> {
        self.open()?.write_all(bytes).map_err(|e| e.to_string())
    }

    pub fn line(&mut self, bytes: &[u8]) -> Result<(), String> {
        self.part(bytes)?;
        if self.line_buffered {
            self.open()?.flush().map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    // A successful command with no rows still creates or clears its output.
    pub fn finish(&mut self) -> Result<(), String> {
        self.open()?.flush().map_err(|e| e.to_string())
    }

    fn open(&mut self) -> Result<&mut Box<dyn Write>, String> {
        if self.writer.is_none() {
            let writer: Box<dyn Write> = if let Some(path) = self.path {
                let file = self
                    .file(path)
                    .map_err(|e| format!("{}: {e}", path.display()))?;
                Box::new(file)
            } else {
                Box::new(io::stdout().lock())
            };
            self.writer = Some(Box::new(io::BufWriter::new(writer)));
        }
        Ok(self.writer.as_mut().unwrap())
    }

    pub fn protect(&mut self, path: &'a Path) {
        self.sources.push(path);
    }

    pub fn check_sources(&mut self) -> io::Result<()> {
        let Some(path) = self.path else { return Ok(()) };
        if self.sources.contains(&path) {
            return self.reject();
        }
        let target = match path.metadata() {
            Ok(meta) => meta,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(e) => return Err(e),
        };
        #[cfg(unix)]
        self.check_identity(&target)?;
        #[cfg(not(unix))]
        if target.is_file() {
            #[cfg(windows)]
            self.check_stdin(path)?;
            let canonical = path.canonicalize()?;
            for src in &self.sources {
                if src.canonicalize()? == canonical {
                    return self.reject();
                }
                #[cfg(windows)]
                {
                    use std::os::windows::fs::OpenOptionsExt;
                    // A read handle also detects aliases of read-only files.
                    let _read = File::open(path)?;
                    if let Err(e) = File::options().read(true).share_mode(6).open(src) {
                        if e.raw_os_error() == Some(32) {
                            return self.reject();
                        }
                        return Err(e);
                    }
                }
            }
        }
        Ok(())
    }

    fn reject(&mut self) -> io::Result<()> {
        self.conflict = true;
        Err(io::Error::other("Output conflicts with input"))
    }

    #[cfg(unix)]
    fn check_identity(&mut self, target: &std::fs::Metadata) -> io::Result<()> {
        use std::os::unix::fs::MetadataExt;
        if self.reads_stdin && target.is_file() {
            use std::os::fd::AsFd;
            let file = File::from(io::stdin().as_fd().try_clone_to_owned()?);
            let input = file.metadata()?;
            if (target.dev(), target.ino()) == (input.dev(), input.ino()) {
                return self.reject();
            }
        }
        for src in &self.sources {
            let input = src.metadata()?;
            if (target.dev(), target.ino()) == (input.dev(), input.ino()) {
                return self.reject();
            }
        }
        Ok(())
    }

    #[cfg(windows)]
    fn check_stdin(&mut self, path: &Path) -> io::Result<()> {
        use std::os::windows::{fs::OpenOptionsExt, io::AsHandle};
        if self.reads_stdin {
            let file = File::from(io::stdin().as_handle().try_clone_to_owned()?);
            // Pipes and consoles have no regular file metadata. An existing
            // read handle prevents opening the same file without read sharing.
            if file.metadata().is_ok_and(|m| m.is_file())
                && let Err(e) = File::options().read(true).share_mode(6).open(path)
            {
                if e.raw_os_error() == Some(32) {
                    return self.reject();
                }
                return Err(e);
            }
        }
        Ok(())
    }

    fn file(&mut self, path: &Path) -> io::Result<File> {
        // Follow dangling links, but check the opened file before truncating it.
        let file = File::options()
            .write(true)
            .create(true)
            .truncate(false)
            .open(path)?;
        let target = file.metadata()?;
        #[cfg(unix)]
        self.check_identity(&target)?;
        #[cfg(windows)]
        if target.is_file() {
            self.check_stdin(path)?;
        }
        #[cfg(not(unix))]
        for src in &self.sources {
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

#[cfg(all(test, any(unix, windows)))]
mod tests {
    use super::Output;
    use std::fs;

    #[test]
    fn destination_becoming_an_input_alias_after_precheck_is_not_truncated() {
        let dir =
            std::env::temp_dir().join(format!("hxe-recheck-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let source = dir.join("source");
        let dest = dir.join("dest");
        fs::write(&source, b"original\n").unwrap();
        let mut out = Output::new(Some(&dest), vec![&source], false, false);
        out.check_sources().unwrap();

        // Change the destination between the two checks without racing a writer.
        fs::hard_link(&source, &dest).unwrap();
        let err = out.line(b"replacement\n").unwrap_err();
        assert!(out.conflict && err.contains("Output conflicts with input"));
        assert_eq!(fs::read(&source).unwrap(), b"original\n");
        fs::remove_file(dest).unwrap();
        fs::remove_file(source).unwrap();
        fs::remove_dir(dir).unwrap();
    }
}

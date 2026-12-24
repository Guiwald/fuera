//! The progress file (computers and Android): never replaced by a worse one, and never lost silently.
//!
//! `progress.bak` is the save before the last one. If the file cannot be read or is damaged, the copy is used; if
//! neither is whole, what can be read of the file is kept, and the file itself is set aside as `progress.damaged`.

use std::io::Write;
use std::path::{Path, PathBuf};

pub struct SaveFile {
    path: PathBuf,
}

/// A whole save: UTF-8, with at least one `key=value` (a power cut can leave an empty or zero-filled file).
fn whole(bytes: Vec<u8>) -> Result<String, Vec<u8>> {
    match String::from_utf8(bytes) {
        Ok(t) if t.contains('=') => Ok(t),
        Ok(t) => Err(t.into_bytes()),
        Err(e) => Err(e.into_bytes()),
    }
}

impl SaveFile {
    pub fn new(dir: &Path) -> SaveFile {
        let _ = std::fs::create_dir_all(dir);
        SaveFile { path: dir.join("progress.txt") }
    }

    pub fn load(&self) -> Option<String> {
        let mut damaged = Vec::new();
        match std::fs::read(&self.path).map(whole) {
            Ok(Ok(t)) => return Some(t),
            Ok(Err(b)) => {
                log::warn!("damaged save ({} bytes)", b.len());
                damaged = b;
            }
            // First start, or stopped between the two renames of `store`: then the copy is the latest save.
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => log::warn!("unreadable save: {e}"),
        }
        if let Ok(Ok(t)) = std::fs::read(self.path.with_extension("bak")).map(whole) {
            log::warn!("progress read from the copy");
            return Some(t);
        }
        // Moved, not copied: works even when the file cannot be read. Nothing to move on a first start.
        let _ = std::fs::rename(&self.path, self.path.with_extension("damaged"));
        // One entry a line: a damaged line is skipped, the others still count.
        let t = String::from_utf8_lossy(&damaged).into_owned();
        t.contains('=').then_some(t)
    }

    /// Returns false if the save could not be written (storage full…): the previous one is still there.
    pub fn store(&self, text: &str) -> bool {
        let tmp = self.path.with_extension("tmp");
        let written = std::fs::File::create(&tmp).and_then(|mut f| {
            f.write_all(text.as_bytes())?;
            // On the disk before the rename: a power cut must not leave an empty file under the right name.
            f.sync_all()
        });
        let done = written.and_then(|()| {
            let _ = std::fs::rename(&self.path, self.path.with_extension("bak"));
            std::fs::rename(&tmp, &self.path)
        });
        if let Err(e) = &done {
            log::warn!("progress not saved: {e}");
            let _ = std::fs::remove_file(&tmp);
        }
        done.is_ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(name: &str) -> (PathBuf, SaveFile) {
        let dir = std::env::temp_dir().join(format!("fuera-save-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        (dir.clone(), SaveFile::new(&dir))
    }

    #[test]
    fn first_start_then_round_trip() {
        let (dir, f) = file("trip");
        assert_eq!(f.load(), None);
        assert!(f.store("c0=3\n") && f.store("c0=3\nc1=2\n"));
        assert_eq!(f.load().as_deref(), Some("c0=3\nc1=2\n"));
        let mut names: Vec<String> = std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
        names.sort();
        assert_eq!(names, ["progress.bak", "progress.txt"]);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_damaged_save_falls_back_to_the_copy() {
        let (dir, f) = file("copy");
        assert!(f.store("c0=3\n") && f.store("c0=3\nc1=2\n"));
        for bad in [&b""[..], &[0; 40], b"c0=3\nc1=\xff\xfe"] {
            std::fs::write(dir.join("progress.txt"), bad).unwrap();
            assert_eq!(f.load().as_deref(), Some("c0=3\n"), "{bad:?}");
        }
        // Stopped between the two renames.
        std::fs::remove_file(dir.join("progress.txt")).unwrap();
        assert_eq!(f.load().as_deref(), Some("c0=3\n"));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_damaged_save_without_a_copy_keeps_its_good_lines() {
        let (dir, f) = file("lines");
        let bad = b"c0=3\nm.w:\xff\xfe\nc1=2\n";
        std::fs::write(dir.join("progress.txt"), bad).unwrap();
        let t = f.load().unwrap();
        assert!(t.contains("c0=3\n") && t.contains("c1=2\n"), "{t}");
        assert!(f.store(&t));
        assert_eq!(std::fs::read(dir.join("progress.damaged")).unwrap(), bad);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_failed_save_says_so_and_keeps_the_previous_one() {
        let (dir, f) = file("full");
        assert!(f.store("c0=3\n"));
        // A folder in the way of the temporary file: it cannot be written.
        std::fs::create_dir_all(dir.join("progress.tmp/x")).unwrap();
        assert!(!f.store("c0=3\nc1=2\n"));
        assert_eq!(f.load().as_deref(), Some("c0=3\n"));
        std::fs::remove_dir_all(dir.join("progress.tmp")).unwrap();
        assert!(f.store("c0=3\nc1=2\n"));
        assert_eq!(f.load().as_deref(), Some("c0=3\nc1=2\n"));
        std::fs::remove_dir_all(dir).unwrap();
    }
}

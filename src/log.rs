//! The app's own log: what went wrong while no window could show it.

use std::{fs, io::Write as _, path::Path};

use crate::{
    history,
    launcher::xdg,
    proton::Result,
};

/// A full log becomes the old one, and the old one before it goes.
const LIMIT: u64 = 1 << 20;

/// Writes a problem to the terminal and to the log.
pub fn note(text: impl std::fmt::Display) {
    eprintln!("proton-manager: {text}");
    if cfg!(test) {
        return;
    }
    let line = format!("{} {text}", history::now());
    let written = file().ok_or_else(|| "no home folder".into()).and_then(|path| append(&path, &line));
    if let Err(e) = written {
        eprintln!("proton-manager: the log could not be written: {e}");
    }
}

fn file() -> Option<std::path::PathBuf> {
    Some(xdg("XDG_STATE_HOME", ".local/state")?.join("proton-manager/log.txt"))
}

fn append(path: &Path, line: &str) -> Result<()> {
    fs::create_dir_all(path.parent().ok_or("no folder")?)?;
    if path.metadata().is_ok_and(|meta| meta.len() > LIMIT) {
        fs::rename(path, path.with_extension("old.txt"))?;
    }
    let mut file = fs::OpenOptions::new().create(true).append(true).open(path)?;
    // One write, so that lines of two threads do not mix.
    Ok(file.write_all(format!("{}\n", line.replace('\n', " ")).as_bytes())?)
}

/// The last lines of the log; one line with the reason when it cannot be read.
pub fn recent(count: usize) -> Vec<String> {
    file().map(|path| last(&path, count)).unwrap_or_default()
}

fn last(path: &Path, count: usize) -> Vec<String> {
    match fs::read(path) {
        Ok(bytes) => {
            let text = String::from_utf8_lossy(&bytes);
            let lines: Vec<&str> = text.lines().collect();
            lines[lines.len().saturating_sub(count)..].iter().map(|line| line.to_string()).collect()
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
        Err(e) => vec![format!("{}: {e}", path.display())],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_full_log_starts_again_and_the_last_lines_are_read() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("new/log.txt");
        assert!(last(&path, 5).is_empty());
        for line in ["one", "two\nhalves", "three"] {
            append(&path, line).unwrap();
        }
        assert_eq!(last(&path, 2), ["two halves", "three"]);
        fs::write(&path, vec![b'x'; LIMIT as usize + 1]).unwrap();
        append(&path, "four").unwrap();
        assert_eq!(last(&path, 9), ["four"]);
        assert!(dir.path().join("new/log.old.txt").is_file());
    }
}

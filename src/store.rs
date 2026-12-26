//! The small JSON files the app keeps for itself.

use std::{fs, io, path::Path, process::Command};

use serde::{Serialize, de::DeserializeOwned};

use crate::proton::Result;

/// The content, and what went wrong with a file that is there but cannot be used.
/// A copy of such a file stays, because the next save replaces it.
pub fn load<T: DeserializeOwned + Default>(path: &Path) -> (T, Option<String>) {
    let problem = match fs::read(path).map(|bytes| serde_json::from_slice(&bytes)) {
        Ok(Ok(content)) => return (content, None),
        Err(e) if e.kind() == io::ErrorKind::NotFound => return (T::default(), None),
        Ok(Err(e)) => e.to_string(),
        Err(e) => e.to_string(),
    };
    let mut copy = path.as_os_str().to_owned();
    copy.push(".damaged");
    let kept = match fs::copy(path, &copy) {
        Ok(_) => format!("a copy is in {}", Path::new(&copy).display()),
        Err(e) => format!("no copy could be made: {e}"),
    };
    (T::default(), Some(format!("{}: {problem}; {kept}", path.display())))
}

/// Writes in one step, so a crash cannot leave half a file.
pub fn save(path: &Path, content: &impl Serialize) -> Result<()> {
    let path = match fs::canonicalize(path) {
        Ok(path) => {
            writable(&path)?;
            path
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => path.to_owned(),
        Err(e) => return Err(format!("{}: {e}", path.display()).into()),
    };
    let dir = path.parent().ok_or("no folder")?;
    fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let mut file = tempfile::NamedTempFile::new_in(dir)?;
    serde_json::to_writer_pretty(&mut file, content)?;
    file.as_file().sync_all()?;
    file.persist(&path)?;
    Ok(())
}

/// Replacing a file works even when it is read-only, which its owner may have done on purpose.
pub fn writable(path: &Path) -> Result<()> {
    match fs::OpenOptions::new().write(true).open(path) {
        Ok(_) => Ok(()),
        Err(e) => Err(format!("{} cannot be written: {e}", path.display()).into()),
    }
}

/// A file is replaced by a new one beside it, so its folder must take files too.
pub fn replaceable(path: &Path) -> Result<()> {
    let path = fs::canonicalize(path).map_err(|e| format!("{}: {e}", path.display()))?;
    writable(&path)?;
    takes_files(path.parent().ok_or("no folder")?)
}

/// Makes and drops a file without a name in a folder, or in the nearest one above that exists.
pub fn takes_files(dir: &Path) -> Result<()> {
    let near = dir.ancestors().find(|dir| dir.exists()).ok_or("no folder")?;
    match tempfile::tempfile_in(near) {
        Ok(_) => Ok(()),
        Err(e) => Err(format!("{} cannot be written: {e}", near.display()).into()),
    }
}

/// Stops early when a folder, or the nearest one above that exists, has less room than this.
pub fn has_space(dir: &Path, needed: u64) -> Result<()> {
    let near = dir.ancestors().find(|dir| dir.exists()).ok_or("no folder")?;
    let answer = Command::new("df").args(["--output=avail", "-B1", "--"]).arg(near).output();
    // Some file systems do not tell; writing then shows whether there is room.
    let free = answer.ok().and_then(|answer| String::from_utf8_lossy(&answer.stdout).lines().last()?.trim().parse::<u64>().ok());
    match free {
        Some(free) if free < needed => {
            let mb = |bytes: u64| bytes.div_ceil(1_000_000);
            Err(format!("not enough space in {}: {} MB free, about {} MB needed", near.display(), mb(free), mb(needed)).into())
        }
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::PermissionsExt;

    use super::*;

    #[test]
    fn a_damaged_file_is_reported_and_kept() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("new/list.json");
        assert_eq!(load::<Vec<u32>>(&path), (vec![], None));
        save(&path, &vec![1_u32]).unwrap();
        assert_eq!(load::<Vec<u32>>(&path), (vec![1], None));
        fs::write(&path, "[1,").unwrap();
        let (content, problem) = load::<Vec<u32>>(&path);
        assert!(content.is_empty() && problem.unwrap().contains("list.json.damaged"));
        save(&path, &content).unwrap();
        assert_eq!(fs::read_to_string(dir.path().join("new/list.json.damaged")).unwrap(), "[1,");
    }

    #[test]
    fn a_folder_that_takes_no_files_is_named() {
        let dir = tempfile::tempdir().unwrap();
        let (locked, file) = (dir.path().join("locked"), dir.path().join("locked/a.vdf"));
        fs::create_dir(&locked).unwrap();
        fs::write(&file, "").unwrap();
        replaceable(&file).unwrap();
        takes_files(&locked.join("not/there/yet")).unwrap();
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o555)).unwrap();
        // The permission does not stop root.
        if fs::File::create(locked.join("b")).is_err() {
            assert!(replaceable(&file).unwrap_err().to_string().contains("locked"));
            assert!(takes_files(&locked.join("not/there/yet")).is_err());
        }
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();
    }

    #[test]
    fn a_full_disk_is_noticed_early() {
        let dir = tempfile::tempdir().unwrap();
        has_space(&dir.path().join("not/there/yet"), 0).unwrap();
        assert!(has_space(dir.path(), u64::MAX).unwrap_err().to_string().contains("not enough space"));
    }

    #[test]
    fn a_read_only_file_stays() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("list.json");
        fs::write(&path, "[1]").unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o444)).unwrap();
        // The administrator can write everything.
        if writable(&path).is_err() {
            assert!(save(&path, &vec![2]).unwrap_err().to_string().contains("cannot be written"));
        }
        assert!(fs::read_to_string(&path).unwrap() == "[1]" || writable(&path).is_ok());
    }
}

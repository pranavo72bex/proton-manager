//! The small JSON files the app keeps for itself.

use std::{fs, io, path::Path};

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

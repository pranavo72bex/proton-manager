//! Backs up and resets the Windows folder ("prefix") of a game, and finds prefixes without a game.

use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use crate::{
    launcher::xdg,
    proton::{self, Game, Result},
    shortcuts,
};

/// A Wine prefix, as Wine or as Proton lays it out.
fn is_prefix(dir: &Path) -> bool {
    dir.join("drive_c").is_dir() || dir.join("pfx/drive_c").is_dir()
}

fn real(path: &Path) -> PathBuf {
    path.canonicalize().unwrap_or_else(|_| path.to_owned())
}

pub fn can_back_up(game: &Game) -> bool {
    is_prefix(&game.prefix)
}

/// False when more than this game would be lost: its own files, another game, or the shared prefix of Wine.
pub fn can_reset(game: &Game, games: &[Game]) -> bool {
    let prefix = real(&game.prefix);
    let inside = |path: &Path| real(path).starts_with(&prefix);
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    is_prefix(&game.prefix)
        && !inside(&home)
        && prefix != real(&home.join(".wine"))
        && !inside(&game.folder)
        && !game.program.as_deref().is_some_and(inside)
        && !games.iter().any(|other| other.app_id != game.app_id && (inside(&other.prefix) || inside(&other.folder) || other.program.as_deref().is_some_and(inside)))
}

/// Packs a prefix and gives the path of the new file.
pub fn back_up(name: &str, prefix: &Path) -> Result<PathBuf> {
    let dir = xdg("XDG_DATA_HOME", ".local/share").ok_or("no home folder")?.join("proton-manager/backups");
    let time = Command::new("date").arg("+%Y-%m-%d-%H%M%S").output()?;
    let name: String = name.chars().map(|c| if c.is_alphanumeric() || " .-_".contains(c) { c } else { '_' }).collect();
    let name = format!("{}-{}.tar.gz", name.trim_start_matches('.'), String::from_utf8_lossy(&time.stdout).trim());
    pack(prefix, &dir, &name)
}

fn pack(prefix: &Path, dir: &Path, name: &str) -> Result<PathBuf> {
    if in_use(prefix) {
        return Err("the game is running".into());
    }
    fs::create_dir_all(dir)?;
    let mut file = tempfile::NamedTempFile::new_in(dir)?;
    let mut archive = tar::Builder::new(flate2::write::GzEncoder::new(&mut file, flate2::Compression::fast()));
    // The drive z: of a prefix is a link to the whole computer.
    archive.follow_symlinks(false);
    archive.append_dir_all(prefix.file_name().ok_or("no folder")?, prefix)?;
    archive.into_inner()?.finish()?;
    file.as_file().sync_all()?;
    let path = dir.join(name);
    file.persist_noclobber(&path)?;
    Ok(path)
}

/// True when a program of the user runs in this prefix.
fn in_use(prefix: &Path) -> bool {
    let path = prefix.as_os_str().as_encoded_bytes();
    let matches = |value: &[u8]| value.strip_prefix(path).is_some_and(|rest| matches!(rest, [] | [b'/', ..]));
    fs::read_dir("/proc").into_iter().flatten().flatten().any(|entry| {
        fs::read(entry.path().join("environ")).is_ok_and(|text| {
            text.split(|byte| *byte == 0).any(|word| {
                [b"WINEPREFIX=".as_slice(), b"STEAM_COMPAT_DATA_PATH="].iter().any(|key| word.strip_prefix(*key).is_some_and(matches))
            })
        })
    })
}

/// Deletes the prefix; the launcher makes a new one when the game starts.
pub fn reset(prefix: &Path) -> Result<()> {
    if !is_prefix(prefix) {
        return Err("not a prefix".into());
    }
    if in_use(prefix) {
        return Err("the game is running".into());
    }
    Ok(fs::remove_dir_all(prefix)?)
}

/// The prefixes of Steam games that are not installed any more.
pub fn leftovers(root: &Path) -> Result<Vec<PathBuf>> {
    let libraries: HashSet<PathBuf> = proton::libraries(root).iter().map(|library| real(library)).collect();
    let mut known = HashSet::new();
    for library in &libraries {
        // A drive that is not connected can hold the game of a prefix.
        let entries = fs::read_dir(library.join("steamapps")).map_err(|e| format!("{}: {e}", library.display()))?;
        for entry in entries {
            let name = entry?.file_name();
            let id = name.to_str().and_then(|name| name.strip_prefix("appmanifest_")?.strip_suffix(".acf")?.parse::<u32>().ok());
            known.extend(id);
        }
    }
    // Every account of this computer has its own list of non-Steam games.
    for user in fs::read_dir(root.join("userdata")).into_iter().flatten() {
        let path = user?.path().join("config/shortcuts.vdf");
        match fs::read(&path) {
            Ok(bytes) => known.extend(shortcuts::games(&bytes, root)?.iter().map(|game| game.app_id)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(e.into()),
        }
    }
    let mut found = Vec::new();
    for library in &libraries {
        for entry in fs::read_dir(library.join("steamapps/compatdata")).into_iter().flatten() {
            let entry = entry?;
            let id = entry.file_name().to_str().and_then(|name| name.parse::<u32>().ok());
            if id.is_some_and(|id| id != 0 && !known.contains(&id)) && entry.file_type()?.is_dir() && is_prefix(&entry.path()) {
                found.push(entry.path());
            }
        }
    }
    found.sort();
    Ok(found)
}

/// Removes a prefix that still has no game.
pub fn remove_leftover(root: &Path, prefix: &Path) -> Result<()> {
    if !leftovers(root)?.iter().any(|path| path == prefix) {
        return Err("a game uses this prefix again".into());
    }
    reset(prefix)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game(app_id: u32, folder: &Path, prefix: &Path) -> Game {
        Game {
            app_id,
            name: String::new(),
            tool: None,
            launch_options: None,
            folder: folder.into(),
            prefix: prefix.into(),
            program: None,
            settings: serde_json::Value::Null,
            start: Vec::new(),
            fixed_tool: false,
        }
    }

    #[test]
    fn resets_only_a_prefix_that_holds_nothing_else() {
        let dir = tempfile::tempdir().unwrap();
        let (prefix, folder) = (dir.path().join("compatdata/1"), dir.path().join("common/One"));
        fs::create_dir_all(prefix.join("pfx/drive_c/Game")).unwrap();
        fs::create_dir_all(&folder).unwrap();
        let own = game(1, &folder, &prefix);
        assert!(can_reset(&own, std::slice::from_ref(&own)));
        // The game is installed in its prefix.
        assert!(!can_reset(&game(1, &prefix.join("pfx/drive_c/Game"), &prefix), &[]));
        // Two games share it.
        assert!(!can_reset(&own, &[own.clone(), game(2, &folder, &prefix)]));
        assert!(!can_reset(&game(1, &folder, &folder), &[]));
        assert!(reset(&folder).is_err() && folder.is_dir());
        reset(&prefix).unwrap();
        assert!(!prefix.exists());
    }

    #[test]
    fn a_backup_keeps_links_as_links() {
        let dir = tempfile::tempdir().unwrap();
        let prefix = dir.path().join("7");
        fs::create_dir_all(prefix.join("pfx/drive_c")).unwrap();
        fs::write(prefix.join("pfx/drive_c/save"), "level 3").unwrap();
        std::os::unix::fs::symlink("/", prefix.join("pfx/z:")).unwrap();
        let path = pack(&prefix, &dir.path().join("backups"), "a.tar.gz").unwrap();
        assert!(pack(&prefix, &dir.path().join("backups"), "a.tar.gz").is_err(), "replaced a backup");
        let out = dir.path().join("out");
        tar::Archive::new(flate2::read::GzDecoder::new(fs::File::open(path).unwrap())).unpack(&out).unwrap();
        assert_eq!(fs::read_to_string(out.join("7/pfx/drive_c/save")).unwrap(), "level 3");
        assert_eq!(fs::read_link(out.join("7/pfx/z:")).unwrap(), Path::new("/"));
    }

    #[test]
    fn finds_prefixes_without_a_game() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        for id in ["0", "10", "20"] {
            fs::create_dir_all(root.join("steamapps/compatdata").join(id).join("pfx/drive_c")).unwrap();
        }
        fs::write(root.join("steamapps/appmanifest_10.acf"), "").unwrap();
        let left = root.join("steamapps/compatdata/20");
        assert_eq!(leftovers(&root).unwrap(), std::slice::from_ref(&left));
        assert!(remove_leftover(&root, &root.join("steamapps/compatdata/10")).is_err());
        // The game came back after the list was made.
        fs::write(root.join("steamapps/appmanifest_20.acf"), "").unwrap();
        assert!(remove_leftover(&root, &left).is_err() && left.is_dir());
        // A library on a drive that is not connected.
        fs::write(root.join("steamapps/libraryfolders.vdf"), "\"libraryfolders\"\n{\n\t\"1\"\n\t{\n\t\t\"path\"\t\t\"/not/there\"\n\t}\n}\n").unwrap();
        assert!(leftovers(&root).is_err());
    }
}

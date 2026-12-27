//! Backs up and resets the Windows folder ("prefix") of a game, and finds prefixes without a game.

use std::{
    collections::HashSet,
    ffi::OsStr,
    fs,
    os::unix::ffi::OsStrExt as _,
    path::{Path, PathBuf},
    process::Command,
};

use crate::{
    launcher::xdg,
    proton::{self, Game, Result},
    shortcuts, store,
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
pub fn can_replace(game: &Game, games: &[Game]) -> bool {
    let prefix = real(&game.prefix);
    let inside = |path: &Path| real(path).starts_with(&prefix);
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    !inside(&home)
        && prefix != real(&home.join(".wine"))
        && !inside(&game.folder)
        && !game.program.as_deref().is_some_and(inside)
        && !games.iter().any(|other| other.app_id != game.app_id && (inside(&other.prefix) || inside(&other.folder) || other.program.as_deref().is_some_and(inside)))
}

#[derive(Clone, Debug, PartialEq)]
pub struct Backup {
    pub path: PathBuf,
    /// The game, as far as a file name can hold it.
    pub name: String,
    pub time: String,
    pub size: u64,
}

impl Backup {
    fn read(path: PathBuf) -> Option<Self> {
        let file = proton::folder_name(&path);
        let mut parts = file.strip_suffix(".tar.gz")?.rsplitn(5, '-');
        let (clock, day, month, year, name) = (parts.next()?, parts.next()?, parts.next()?, parts.next()?, parts.next()?);
        if clock.len() != 6 || ![clock, day, month, year].iter().all(|part| part.bytes().all(|byte| byte.is_ascii_digit())) {
            return None;
        }
        let time = format!("{year}-{month}-{day} {}:{}", &clock[..2], &clock[2..4]);
        let size = path.metadata().ok()?.len();
        Some(Self { name: name.to_owned(), time, size, path })
    }

    /// A prefix without a game is saved under its app ID.
    pub fn is_of(&self, game: &Game) -> bool {
        self.name == file_name(&game.name) || self.name == game.app_id.to_string()
    }
}

fn backup_dir() -> Option<PathBuf> {
    Some(xdg("XDG_DATA_HOME", ".local/share")?.join("proton-manager/backups"))
}

/// The backups this app made, the newest first.
pub fn backups() -> Vec<Backup> {
    backup_dir().map(|dir| backups_in(&dir)).unwrap_or_default()
}

fn backups_in(dir: &Path) -> Vec<Backup> {
    let entries = fs::read_dir(dir).into_iter().flatten().flatten();
    let mut found: Vec<_> = entries.filter_map(|entry| Backup::read(entry.path())).collect();
    found.sort_by(|a, b| b.time.cmp(&a.time).then_with(|| b.path.cmp(&a.path)));
    found
}

fn file_name(name: &str) -> String {
    let name: String = name.chars().map(|c| if c.is_alphanumeric() || " .-_".contains(c) { c } else { '_' }).collect();
    name.trim_start_matches('.').to_owned()
}

/// Puts a backup in the place of a prefix; the prefix stays as it is when that fails.
pub fn restore(backup: &Path, prefix: &Path) -> Result<()> {
    if in_use(prefix) {
        return Err("the game is running".into());
    }
    let name = prefix.file_name().ok_or("no folder")?;
    // The prefix can be a link to another drive.
    let target = real(prefix);
    let parent = target.parent().ok_or("no folder")?;
    fs::create_dir_all(parent)?;
    store::has_space(parent, backup.metadata()?.len())?;
    let staging = tempfile::Builder::new().prefix(".proton-manager-").tempdir_in(parent)?;
    let new = staging.path().join("new");
    let mut archive = flate2::read::GzDecoder::new(fs::File::open(backup)?);
    proton::untar(&mut archive, &new)?;
    let new = new.join(name);
    if !is_prefix(&new) {
        return Err(format!("this backup does not hold the folder {}", name.display()).into());
    }
    // The game can have started while the backup was unpacked.
    if in_use(prefix) {
        return Err("the game is running".into());
    }
    let old = staging.path().join("old");
    let replaces = target.symlink_metadata().is_ok();
    if replaces {
        if !is_prefix(&target) && fs::read_dir(&target)?.next().is_some() {
            return Err("not a prefix".into());
        }
        fs::rename(&target, &old)?;
    }
    if let Err(e) = fs::rename(&new, &target) {
        if replaces && fs::rename(&old, &target).is_err() {
            return Err(format!("{e}; the earlier folder is in {}", staging.keep().join("old").display()).into());
        }
        return Err(e.into());
    }
    Ok(())
}

/// Packs a prefix and gives the path of the new file.
pub fn back_up(name: &str, prefix: &Path) -> Result<PathBuf> {
    let dir = backup_dir().ok_or("no home folder")?;
    let time = Command::new("date").arg("+%Y-%m-%d-%H%M%S").output()?;
    let name = format!("{}-{}.tar.gz", file_name(name), String::from_utf8_lossy(&time.stdout).trim());
    pack(prefix, &dir, &name)
}

fn pack(prefix: &Path, dir: &Path, name: &str) -> Result<PathBuf> {
    if in_use(prefix) {
        return Err("the game is running".into());
    }
    fs::create_dir_all(dir)?;
    // Half is a guess: Windows libraries shrink well, but the files of a game may not.
    store::has_space(dir, proton::size_of(prefix) / 2)?;
    let mut file = tempfile::NamedTempFile::new_in(dir)?;
    let mut archive = tar::Builder::new(flate2::write::GzEncoder::new(&mut file, flate2::Compression::fast()));
    // The drive z: of a prefix is a link to the whole computer.
    archive.follow_symlinks(false);
    archive.append_dir_all(prefix.file_name().ok_or("no folder")?, prefix)?;
    archive.into_inner()?.finish()?;
    file.as_file().sync_all()?;
    // The game can have started and changed files while they were packed.
    if in_use(prefix) {
        return Err("the game is running".into());
    }
    let path = dir.join(name);
    file.persist_noclobber(&path)?;
    Ok(path)
}

/// True when a program of the user runs in this prefix.
pub fn in_use(prefix: &Path) -> bool {
    // The launcher can name the prefix by a link that leads to it.
    let prefix = real(prefix);
    let matches = |value: &[u8]| real(Path::new(OsStr::from_bytes(value))).starts_with(&prefix);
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
    let target = real(prefix);
    fs::remove_dir_all(&target)?;
    // A link to another drive needs a folder to lead to, or the launcher cannot make the new prefix.
    if prefix.is_symlink() {
        fs::create_dir(&target)?;
    }
    Ok(())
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
        assert!(can_replace(&own, std::slice::from_ref(&own)));
        // The game is installed in its prefix.
        assert!(!can_replace(&game(1, &prefix.join("pfx/drive_c/Game"), &prefix), &[]));
        // Two games share it.
        assert!(!can_replace(&own, &[own.clone(), game(2, &folder, &prefix)]));
        assert!(!can_replace(&game(1, &folder, &folder), &[]));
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
    fn restores_a_backup_and_keeps_the_prefix_when_it_cannot() {
        let dir = tempfile::tempdir().unwrap();
        let (prefix, saved) = (dir.path().join("7"), dir.path().join("backups"));
        let save = prefix.join("pfx/drive_c/save");
        fs::create_dir_all(prefix.join("pfx/drive_c")).unwrap();
        fs::write(&save, "level 3").unwrap();
        std::os::unix::fs::symlink("/", prefix.join("pfx/z:")).unwrap();
        pack(&prefix, &saved, "A-B-2026-12-26-101112.tar.gz").unwrap();
        fs::write(saved.join("notes.tar.gz"), "").unwrap();
        let backups = backups_in(&saved);
        let [backup] = backups.as_slice() else { panic!("{backups:?}") };
        assert_eq!((backup.name.as_str(), backup.time.as_str()), ("A-B", "2026-12-26 10:11"));
        let mut own = game(7, dir.path(), &prefix);
        assert!(!backup.is_of(&own));
        own.name = "A-B".into();
        assert!(backup.is_of(&own));

        fs::write(&save, "level 1").unwrap();
        fs::write(prefix.join("new"), "").unwrap();
        restore(&backup.path, &prefix).unwrap();
        assert_eq!(fs::read_to_string(&save).unwrap(), "level 3");
        assert_eq!(fs::read_link(prefix.join("pfx/z:")).unwrap(), Path::new("/"));
        assert!(!prefix.join("new").exists());
        // Also after a reset.
        reset(&prefix).unwrap();
        restore(&backup.path, &prefix).unwrap();
        assert!(save.is_file());

        fs::write(&save, "level 4").unwrap();
        assert!(restore(&saved.join("notes.tar.gz"), &prefix).is_err());
        assert_eq!(fs::read_to_string(&save).unwrap(), "level 4");
        assert!(restore(&backup.path, &dir.path().join("8")).is_err(), "the prefix of another game");
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 2, "left files behind");
    }

    #[test]
    fn a_linked_prefix_is_the_folder_it_leads_to() {
        let dir = tempfile::tempdir().unwrap();
        let (drive, link) = (dir.path().join("drive/7"), dir.path().join("7"));
        fs::create_dir_all(drive.join("pfx/drive_c")).unwrap();
        fs::write(drive.join("pfx/drive_c/save"), "level 3").unwrap();
        std::os::unix::fs::symlink(&drive, &link).unwrap();
        let backup = pack(&link, &dir.path().join("backups"), "a.tar.gz").unwrap();

        // The game can name either path.
        for (named, asked) in [(&link, &drive), (&drive, &link)] {
            let mut game = Command::new("sleep").arg("60").env("WINEPREFIX", named.join("pfx/")).spawn().unwrap();
            // Linux fills in the environment a moment after the program starts.
            let environ = format!("/proc/{}/environ", game.id());
            for _ in 0..500 {
                if fs::read(&environ).is_ok_and(|text| !text.is_empty()) {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            let refused = (in_use(asked), reset(asked).is_err());
            game.kill().unwrap();
            game.wait().unwrap();
            assert_eq!(refused, (true, true));
        }

        reset(&link).unwrap();
        assert_eq!(fs::read_dir(&link).unwrap().count(), 0, "the link must stay usable, and the files must go");
        restore(&backup, &link).unwrap();
        assert_eq!(fs::read_to_string(drive.join("pfx/drive_c/save")).unwrap(), "level 3");
        assert!(link.is_symlink());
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

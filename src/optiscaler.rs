//! OptiScaler beside one game's program: install, update and remove.
//!
//! A folder next to the program holds the receipt and the game's own files that were
//! moved out of the way, so removing it puts the game back as it was.

use std::{
    collections::BTreeMap,
    fs,
    io::{self, Read, Seek, Write},
    path::{Component, Path, PathBuf},
    sync::Arc,
};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{
    download,
    proton::{Net, Progress, Result, agent, cache_dir, save},
};

const RELEASE: &str = "https://api.github.com/repos/optiscaler/OptiScaler/releases/latest";
const STATE: &str = ".proton-manager-optiscaler";
const MAIN: &str = "OptiScaler.dll";
/// Holds the user's own settings, so an update keeps it.
const SETTINGS: &str = "OptiScaler.ini";
/// The Windows libraries it can stand in for, most fitting first.
pub const PROXIES: [&str; 7] = ["dxgi", "winmm", "version", "dbghelp", "d3d12", "wininet", "winhttp"];

#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    pub version: String,
    url: String,
    sha256: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Receipt {
    pub version: String,
    /// The library it stands in for, without `.dll`.
    pub dll: String,
    /// Every file it added, with the checksums that prove a file is still ours.
    files: BTreeMap<String, Vec<String>>,
}

pub fn latest(net: &Net) -> Result<Release> {
    let release: serde_json::Value = agent(net).get(RELEASE).call()?.into_body().read_json()?;
    find_release(&release).ok_or_else(|| "the newest OptiScaler release has no archive with a checksum".into())
}

fn find_release(release: &serde_json::Value) -> Option<Release> {
    let asset = release["assets"].as_array()?.iter().find(|asset| {
        let name = asset["name"].as_str().unwrap_or_default().to_lowercase();
        name.starts_with("optiscaler_") && name.ends_with(".7z")
    })?;
    let sha256 = asset["digest"].as_str()?.strip_prefix("sha256:")?;
    Some(Release {
        version: release["tag_name"].as_str()?.trim_start_matches('v').to_owned(),
        url: asset["browser_download_url"].as_str().filter(|url| url.starts_with("https://github.com/"))?.to_owned(),
        sha256: sha256.to_lowercase(),
    })
}

/// The release's archive, checked. The newest one stays in the cache folder for the next game.
pub fn download(release: &Release, net: &Net, progress: &Arc<Progress>) -> Result<fs::File> {
    let kept = cache_dir().ok_or("no home folder")?.join("optiscaler.7z");
    keep(&kept, &release.sha256, || download::fetch(&release.url, Some(&release.sha256), net, progress))
}

fn keep(kept: &Path, sha256: &str, fetch: impl FnOnce() -> Result<fs::File>) -> Result<fs::File> {
    if let Ok(mut file) = fs::File::open(kept)
        && copy(&mut file, &mut io::sink()).is_ok_and(|sum| sum == sha256)
    {
        file.rewind()?;
        return Ok(file);
    }
    let mut file = fetch()?;
    let save = |file: &mut fs::File| -> Result<()> {
        let mut new = tempfile::NamedTempFile::new_in(kept.parent().ok_or("no folder")?)?;
        io::copy(file, &mut new)?;
        new.persist(kept)?;
        Ok(())
    };
    // Without the copy, the next game only downloads it again.
    if let Err(e) = save(&mut file) {
        crate::log::note(e);
    }
    file.rewind()?;
    Ok(file)
}

/// Copies everything; returns its SHA-256.
pub fn copy(from: &mut (impl Read + ?Sized), to: &mut impl Write) -> io::Result<String> {
    let mut sum = Sha256::new();
    let mut buffer = vec![0; 1 << 16];
    loop {
        let count = match from.read(&mut buffer) {
            Ok(0) => return Ok(sum.finalize().iter().map(|byte| format!("{byte:02x}")).collect()),
            Ok(count) => count,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        };
        sum.update(&buffer[..count]);
        to.write_all(&buffer[..count])?;
    }
}

/// True for a path that stays inside the folder it is put in.
fn is_inside(name: &str) -> bool {
    !name.is_empty() && !name.contains('\\') && Path::new(name).components().all(|part| matches!(part, Component::Normal(_)))
}

pub fn receipt(folder: &Path) -> Option<Receipt> {
    let receipt: Receipt = serde_json::from_slice(&fs::read(folder.join(STATE).join("receipt.json")).ok()?).ok()?;
    // The file lies in the game's folder, where anything can change it.
    (receipt.files.keys().all(|name| is_inside(name)) && PROXIES.contains(&receipt.dll.as_str())).then_some(receipt)
}

fn write_receipt(folder: &Path, receipt: &Receipt) -> Result<()> {
    let path = folder.join(STATE).join("receipt.json");
    if !path.exists() {
        fs::write(&path, "")?;
    }
    save(&path, &serde_json::to_vec_pretty(receipt)?)
}

/// Windows ignores the case of a name; this computer does not.
fn find(folder: &Path, name: &str) -> Option<PathBuf> {
    let mut entries = fs::read_dir(folder).ok()?.flatten();
    entries.find(|entry| entry.file_name().to_string_lossy().eq_ignore_ascii_case(name)).map(|entry| entry.path())
}

/// The first library it can stand in for without replacing a file.
pub fn free_proxy(folder: &Path) -> Option<&'static str> {
    PROXIES.into_iter().find(|dll| find(folder, &format!("{dll}.dll")).is_none())
}

/// Unpacks what a game needs, and gives the checksum of each file.
fn unpack(archive: impl Read + Seek, folder: &Path, dll: &str) -> Result<BTreeMap<String, String>> {
    let mut files = BTreeMap::new();
    let mut reader = sevenz_rust2::ArchiveReader::new(archive, sevenz_rust2::Password::empty())?;
    reader.for_each_entries(|entry, data| {
        let name = entry.name.replace('\\', "/");
        let wanted = (name.ends_with(".dll") || name.ends_with(".ini")) && !name.starts_with("Licenses/");
        if entry.is_directory || !wanted {
            io::copy(data, &mut io::sink())?;
            return Ok(true);
        }
        if !is_inside(&name) {
            return Err(io::Error::other(format!("unsafe name in the archive: {name}")).into());
        }
        let name = if name == MAIN { format!("{dll}.dll") } else { name };
        let path = folder.join(&name);
        fs::create_dir_all(path.parent().unwrap_or(folder))?;
        let sum = copy(data, &mut fs::File::create_new(&path)?)?;
        files.insert(name, sum);
        Ok(true)
    })?;
    if !files.contains_key(&format!("{dll}.dll")) || !files.contains_key(SETTINGS) {
        return Err("the OptiScaler archive has an unknown layout".into());
    }
    Ok(files)
}

/// Installs it beside a program, or updates the copy that is there; an update keeps its library.
pub fn install(folder: &Path, dll: &str, version: &str, archive: impl Read + Seek) -> Result<Receipt> {
    if is_running(folder) {
        return Err("close the game first".into());
    }
    let old = receipt(folder);
    let state = folder.join(STATE);
    if old.is_none() && state.symlink_metadata().is_ok() {
        return Err(format!("{} holds an unreadable record; look at it and remove it by hand", state.display()).into());
    }
    let dll = old.as_ref().map_or(dll, |old| old.dll.as_str());
    let proxy = format!("{dll}.dll");
    if !PROXIES.contains(&dll) {
        return Err(format!("{dll} is not a library it can replace").into());
    }
    if old.is_none() && find(folder, &proxy).is_some() {
        return Err(format!("the game already has {proxy}; choose another library").into());
    }
    fs::create_dir(&state).or_else(|e| if old.is_some() { Ok(()) } else { Err(e) })?;
    let result = put_files(folder, dll, version, archive, old.clone().unwrap_or_default());
    if result.is_err() && old.is_none() {
        // The first error says more than a failed clean-up.
        let _ = remove(folder);
        let _ = fs::remove_dir_all(&state);
    }
    result
}

fn put_files(folder: &Path, dll: &str, version: &str, archive: impl Read + Seek, old: Receipt) -> Result<Receipt> {
    let state = folder.join(STATE);
    let staging = tempfile::Builder::new().prefix("new-").tempdir_in(&state)?;
    let new = unpack(archive, staging.path(), dll)?;

    // Names every file of both versions, so removing it also works after a failure half-way.
    let mut both = Receipt { version: old.version.clone(), dll: dll.into(), files: old.files.clone() };
    for (name, sum) in &new {
        both.files.entry(name.clone()).or_default().push(sum.clone());
    }
    write_receipt(folder, &both)?;

    for name in new.keys() {
        let target = folder.join(name);
        let parent = target.parent().unwrap_or(folder);
        let existing = find(parent, &folder_name(&target));
        let ours = old.files.contains_key(name);
        if ours && name == SETTINGS && existing.is_some() {
            continue;
        }
        fs::create_dir_all(parent)?;
        if parent.symlink_metadata()?.is_symlink() {
            return Err(format!("{} is a link", parent.display()).into());
        }
        if let Some(existing) = existing.filter(|_| !ours) {
            let backup = state.join("backup").join(existing.strip_prefix(folder)?);
            fs::create_dir_all(backup.parent().unwrap_or(&state))?;
            fs::rename(existing, backup)?;
        }
        fs::rename(staging.path().join(name), &target)?;
    }
    for (name, sums) in old.files.iter().filter(|(name, _)| !new.contains_key(*name)) {
        delete_ours(folder, name, sums)?;
    }
    let files = new.into_iter().map(|(name, sum)| (name, vec![sum])).collect();
    let receipt = Receipt { version: version.into(), dll: dll.into(), files };
    write_receipt(folder, &receipt)?;
    Ok(receipt)
}

fn folder_name(path: &Path) -> String {
    crate::proton::folder_name(path)
}

/// Deletes a file unless something else, such as an update of the game, wrote it.
fn delete_ours(folder: &Path, name: &str, sums: &[String]) -> Result<()> {
    let path = folder.join(name);
    if !path.symlink_metadata().is_ok_and(|meta| meta.is_file()) {
        return Ok(());
    }
    if name == SETTINGS || sums.contains(&copy(&mut fs::File::open(&path)?, &mut io::sink())?) {
        fs::remove_file(&path)?;
        if let Some(parent) = path.parent().filter(|parent| *parent != folder) {
            // Fails while it holds other files, which must stay.
            let _ = fs::remove_dir(parent);
        }
    }
    Ok(())
}

/// Removes its files, and puts back those of the game.
pub fn remove(folder: &Path) -> Result<Receipt> {
    if is_running(folder) {
        return Err("close the game first".into());
    }
    let receipt = receipt(folder).ok_or("OptiScaler was not installed here by this app")?;
    for (name, sums) in &receipt.files {
        delete_ours(folder, name, sums)?;
    }
    let state = folder.join(STATE);
    restore(&state.join("backup"), folder)?;
    fs::remove_dir_all(state)?;
    Ok(receipt)
}

fn restore(backup: &Path, folder: &Path) -> Result<()> {
    for entry in fs::read_dir(backup).into_iter().flatten() {
        let entry = entry?;
        let target = folder.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            fs::create_dir_all(&target)?;
            restore(&entry.path(), &target)?;
        } else if target.symlink_metadata().is_err() {
            fs::rename(entry.path(), target)?;
        }
    }
    Ok(())
}

/// True while a process uses a file of the folder.
fn is_running(folder: &Path) -> bool {
    let folder = fs::canonicalize(folder).unwrap_or_else(|_| folder.to_owned());
    let inside = format!("{}/", folder.display());
    fs::read_dir("/proc").into_iter().flatten().flatten().any(|entry| {
        entry.file_name().to_string_lossy().starts_with(|c: char| c.is_ascii_digit())
            && fs::read(entry.path().join("maps")).is_ok_and(|maps| String::from_utf8_lossy(&maps).contains(&inside))
    })
}

const HELPERS: [&str; 14] = [
    "crash", "unins", "setup", "install", "redist", "launcher", "dxwebsetup", "dotnet", "report", "helper", "cefprocess", "easyanticheat",
    "battleye", "update",
];

/// The 64-bit programs of a game, the most likely one first.
pub fn programs(folder: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    walk(folder, 0, &mut found);
    found.sort_by_cached_key(|path| {
        let name = folder_name(path).to_lowercase();
        let unity = path.parent().is_some_and(|dir| dir.join("UnityPlayer.dll").is_file());
        let size = path.metadata().map_or(0, |meta| meta.len());
        (!name.ends_with("-shipping.exe"), !unity, std::cmp::Reverse(size), path.clone())
    });
    found
}

// shortcut: looks eight folders deep, raise it if a game keeps its program lower.
fn walk(folder: &Path, depth: u32, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        // Does not follow links.
        let Ok(kind) = entry.file_type() else { continue };
        let name = entry.file_name().to_string_lossy().to_lowercase();
        if kind.is_dir() && depth < 8 && !name.starts_with('.') && !name.contains("redist") {
            walk(&entry.path(), depth + 1, found);
        } else if kind.is_file()
            && name.ends_with(".exe")
            && !HELPERS.iter().any(|helper| name.contains(helper))
            && is_program(&entry.path()).unwrap_or(false)
        {
            found.push(entry.path());
        }
    }
}

/// True for a 64-bit Windows program; OptiScaler has no other build.
pub fn is_program(path: &Path) -> io::Result<bool> {
    let mut head = Vec::new();
    fs::File::open(path)?.take(4096).read_to_end(&mut head)?;
    let at = head.get(0x3c..0x40).map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize);
    let Some(header) = head.get(at..at.saturating_add(24)) else { return Ok(false) };
    let is_library = u16::from_le_bytes([header[22], header[23]]) & 0x2000 != 0;
    Ok(head.starts_with(b"MZ") && header.starts_with(b"PE\0\0\x64\x86") && !is_library)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn archive(files: &[(&str, &str)]) -> io::Cursor<Vec<u8>> {
        let mut writer = sevenz_rust2::ArchiveWriter::new(io::Cursor::new(Vec::new())).unwrap();
        writer.set_content_methods(vec![sevenz_rust2::EncoderMethod::COPY.into()]);
        for (name, text) in files {
            writer.push_archive_entry(sevenz_rust2::ArchiveEntry::new_file(name), Some(text.as_bytes())).unwrap();
        }
        let mut out = writer.finish().unwrap();
        out.rewind().unwrap();
        out
    }

    fn names(folder: &Path) -> Vec<String> {
        let mut names: Vec<_> = fs::read_dir(folder).unwrap().flatten().map(|e| folder_name(&e.path())).collect();
        names.sort();
        names
    }

    const FIRST: [(&str, &str); 6] = [
        ("OptiScaler.dll", "main 1"),
        ("OptiScaler.ini", "default 1"),
        ("libxess.dll", "xess 1"),
        ("gone.dll", "only in 1"),
        ("D3D12_Optiscaler/D3D12Core.dll", "core"),
        ("Licenses/a.txt", "text"),
    ];

    #[test]
    fn installs_updates_and_puts_the_game_back() {
        let dir = tempfile::tempdir().unwrap();
        let game = dir.path();
        let read = |name: &str| fs::read_to_string(game.join(name)).unwrap();
        fs::write(game.join("LibXeSS.dll"), "the game's").unwrap();
        fs::write(game.join("winmm.dll"), "a mod").unwrap();

        assert!(install(game, "winmm", "1", archive(&FIRST)).is_err(), "never replaces a library in use");
        assert_eq!(names(game), ["LibXeSS.dll", "winmm.dll"]);

        install(game, "dxgi", "1", archive(&FIRST)).unwrap();
        assert_eq!((read("dxgi.dll"), read("libxess.dll")), ("main 1".into(), "xess 1".into()));
        assert!(!game.join("LibXeSS.dll").exists() && !game.join("Licenses").exists());

        fs::write(game.join("OptiScaler.ini"), "mine").unwrap();
        let second = [("OptiScaler.dll", "main 2"), ("OptiScaler.ini", "default 2"), ("libxess.dll", "xess 2")];
        assert_eq!(install(game, "version", "2", archive(&second)).unwrap().dll, "dxgi");
        assert_eq!((read("dxgi.dll"), read("OptiScaler.ini")), ("main 2".into(), "mine".into()));
        assert!(!game.join("gone.dll").exists());

        remove(game).unwrap();
        assert_eq!(names(game), ["LibXeSS.dll", "winmm.dll"]);
        assert_eq!(read("LibXeSS.dll"), "the game's");
    }

    #[test]
    fn a_failed_install_leaves_nothing_and_changed_files_stay() {
        let dir = tempfile::tempdir().unwrap();
        for bad in [vec![("OptiScaler.dll", "x")], vec![("OptiScaler.dll", "x"), ("OptiScaler.ini", ""), ("../evil.dll", "x")]] {
            assert!(install(dir.path(), "dxgi", "1", archive(&bad)).is_err());
            assert!(names(dir.path()).is_empty());
        }
        install(dir.path(), "dxgi", "1", archive(&FIRST)).unwrap();
        fs::write(dir.path().join("libxess.dll"), "a game update").unwrap();
        remove(dir.path()).unwrap();
        assert_eq!(names(dir.path()), ["libxess.dll"]);
    }

    #[test]
    fn finds_the_program() {
        let dir = tempfile::tempdir().unwrap();
        let program = |machine: [u8; 2], flags: u8, size: usize| {
            let mut bytes = vec![0; size.max(0x100)];
            bytes[..2].copy_from_slice(b"MZ");
            bytes[0x3c] = 0x80;
            bytes[0x80..0x84].copy_from_slice(b"PE\0\0");
            bytes[0x84..0x86].copy_from_slice(&machine);
            bytes[0x80 + 23] = flags;
            bytes
        };
        fs::create_dir(dir.path().join("bin")).unwrap();
        for (name, bytes) in [
            ("bin/G-Win64-Shipping.exe", program([0x64, 0x86], 0, 300)),
            ("big.exe", program([0x64, 0x86], 0, 9000)),
            ("old.exe", program([0x4c, 1], 0, 300)),
            ("library.exe", program([0x64, 0x86], 0x20, 300)),
            ("CrashReport.exe", program([0x64, 0x86], 0, 300)),
            ("text.exe", b"MZ".to_vec()),
        ] {
            fs::write(dir.path().join(name), bytes).unwrap();
        }
        let found: Vec<_> = programs(dir.path()).iter().map(|path| folder_name(path)).collect();
        assert_eq!(found, ["G-Win64-Shipping.exe", "big.exe"]);
    }

    #[test]
    #[ignore = "downloads 70 MB"]
    fn installs_the_newest_release() {
        let net = Net::default();
        let release = latest(&net).unwrap();
        let archive = download(&release, &net, &Arc::default()).unwrap();
        let dir = tempfile::tempdir().unwrap();
        install(dir.path(), "dxgi", &release.version, archive).unwrap();
        for name in ["dxgi.dll", "OptiScaler.ini", "libxess.dll"] {
            assert!(find(dir.path(), name).is_some_and(|path| path.metadata().unwrap().len() > 0), "{name}");
        }
        assert!(!dir.path().join("OptiScaler.dll").exists());
        remove(dir.path()).unwrap();
        assert!(names(dir.path()).is_empty());
    }

    #[test]
    fn a_second_game_uses_the_kept_archive() {
        let dir = tempfile::tempdir().unwrap();
        let kept = dir.path().join("optiscaler.7z");
        let sum = |text: &str| copy(&mut text.as_bytes(), &mut io::sink()).unwrap();
        let fetch = |text: &'static str| {
            move || {
                let mut file = tempfile::tempfile()?;
                file.write_all(text.as_bytes())?;
                file.rewind()?;
                Ok(file)
            }
        };
        let read = |file: Result<fs::File>| io::read_to_string(file.unwrap()).unwrap();
        assert_eq!(read(keep(&kept, &sum("one"), fetch("one"))), "one");
        assert_eq!(read(keep(&kept, &sum("one"), || Err("asked again".into()))), "one");
        // A newer release, or a damaged copy, takes its place.
        assert_eq!(read(keep(&kept, &sum("two"), fetch("two"))), "two");
        assert_eq!(fs::read_to_string(&kept).unwrap(), "two");
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
        // A folder that cannot be written does not stop the install.
        assert_eq!(read(keep(&dir.path().join("none/a.7z"), &sum("two"), fetch("two"))), "two");
    }

    #[test]
    fn a_release_needs_a_checksum() {
        let release = |digest: &str| {
            serde_json::json!({"tag_name": "v0.9.5", "assets": [
                {"name": "notes.txt"},
                {"name": "Optiscaler_0.9.5.7z", "digest": digest, "browser_download_url": "https://github.com/a/b.7z"},
            ]})
        };
        assert_eq!(find_release(&release("sha256:AB")).unwrap().sha256, "ab");
        assert_eq!(find_release(&release("")), None);
    }
}

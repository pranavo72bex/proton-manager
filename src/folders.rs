//! What the app can say about a tool folder: who put it there, and whether it is whole.

use std::{
    collections::BTreeSet,
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
};

use crate::{
    launcher::{Launcher, xdg},
    options,
    proton::Result,
    store,
};

fn file() -> Result<PathBuf> {
    Ok(xdg("XDG_CONFIG_HOME", ".config").ok_or("no home folder")?.join("proton-manager/installed.json"))
}

/// A launcher's folder can be reached through links; the tool itself may be one.
fn place(path: &Path) -> PathBuf {
    let dir = path.parent().and_then(|dir| fs::canonicalize(dir).ok());
    dir.zip(path.file_name()).map_or_else(|| path.to_owned(), |(dir, name)| dir.join(name))
}

/// The folders that this app installed. It kept no list at first, so what was there when the list began counts too.
pub fn own(launchers: &[Launcher]) -> Result<BTreeSet<PathBuf>> {
    own_in(&file()?, launchers)
}

fn own_in(file: &Path, launchers: &[Launcher]) -> Result<BTreeSet<PathBuf>> {
    let (known, problem) = store::load::<Option<BTreeSet<PathBuf>>>(file);
    if let Some(problem) = problem {
        crate::log::note(problem);
    }
    if let Some(known) = known {
        return Ok(known);
    }
    let dirs = launchers.iter().flat_map(Launcher::dirs).filter_map(|dir| fs::read_dir(dir).ok());
    let known = dirs.flatten().flatten().map(|entry| place(&entry.path())).collect();
    store::save(file, &known)?;
    Ok(known)
}

pub fn is_external(path: &Path, own: &BTreeSet<PathBuf>) -> bool {
    path.is_symlink() || !own.contains(&place(path))
}

/// Remembers that the app installed this folder.
pub fn add(path: &Path) -> Result<()> {
    let file = file()?;
    // Without a list there is nothing to add to: it begins with every folder that is there.
    let Some(mut known) = store::load::<Option<BTreeSet<PathBuf>>>(&file).0 else {
        return Ok(());
    };
    known.retain(|path| path.exists());
    known.insert(place(path));
    store::save(&file, &known)
}

/// The next folder of this name can come from elsewhere.
pub fn forget(path: &Path) -> Result<()> {
    let file = file()?;
    let mut known = store::load::<Option<BTreeSet<PathBuf>>>(&file).0.unwrap_or_default();
    if known.remove(&place(path)) { store::save(&file, &known) } else { Ok(()) }
}

/// Whether a tool has the files it needs to run; `None` when the folder does not look like a tool.
pub fn is_whole(path: &Path) -> Option<bool> {
    let has = |names: &[&str]| names.iter().any(|name| path.join(name).exists());
    if has(&["proton", "toolmanifest.vdf", "compatibilitytool.vdf"]) {
        let read = |name: &str| fs::read_to_string(path.join(name)).unwrap_or_default();
        // Such a file can point to a tool that lies elsewhere.
        if vdf_value(&read("compatibilitytool.vdf"), "install_path").is_some_and(|other| other.starts_with('/')) {
            return Some(true);
        }
        let manifest = read("toolmanifest.vdf");
        let program = vdf_value(&manifest, "commandline").and_then(|line| line.split_whitespace().next());
        let runs = program.is_some_and(|program| {
            fs::metadata(path.join(program.trim_start_matches(['.', '/'])))
                .is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
        });
        // Older versions unpack their Wine at the first start.
        return Some(runs && (!has(&["proton"]) || has(&["files", "dist", "proton_dist.tar"])));
    }
    if has(&["bin/wine", "bin/wine64", "files/bin/wine", "files/bin/wine64", "usr/bin/wine", "x64", "x32", "x86"]) {
        return Some(true);
    }
    has(&["lib/wine", "lib64/wine", "share/wine"]).then_some(false)
}

/// The options of the catalog that this Proton version never reads. A folder that cannot tell has none.
pub fn unknown_options(path: &Path) -> Vec<&'static str> {
    // GE-Proton and Proton-CachyOS read some variables in the scripts beside `proton`.
    let folders = [path.to_owned(), path.join("protonfixes")];
    let beside = folders.iter().filter_map(|dir| fs::read_dir(dir).ok()).flatten().flatten().map(|entry| entry.path());
    let beside = beside.filter(|path| path.extension().is_some_and(|end| end == "py"));
    let Ok(mut script) = fs::read_to_string(path.join("proton")) else { return Vec::new() };
    script.extend(beside.filter_map(|path| fs::read_to_string(path).ok()));
    // A script that hands over to another one, or that is packed, names no variable at all.
    if !script.contains("PROTON_") {
        return Vec::new();
    }
    let options = options::CATALOG.iter().flat_map(|(_, options)| *options).map(|(_, option)| *option);
    options.filter(|option| option.starts_with("PROTON_") && option.split('=').next().is_some_and(|name| !script.contains(name))).collect()
}

fn vdf_value<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    text.lines().find_map(|line| {
        let mut parts = line.split('"');
        (parts.nth(1)? == key).then(|| parts.nth(1))?
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::launcher::Kind;

    #[test]
    fn knows_which_folders_are_its_own() {
        let dir = tempfile::tempdir().unwrap();
        let steam = Launcher::new(Kind::Steam, "Steam", "steam", dir.path().join("steam"));
        let (file, tools) = (dir.path().join("installed.json"), dir.path().join("steam/compatibilitytools.d"));
        fs::create_dir_all(tools.join("Before")).unwrap();
        own_in(&file, std::slice::from_ref(&steam)).unwrap();
        fs::create_dir(tools.join("Later")).unwrap();
        std::os::unix::fs::symlink(tools.join("Before"), tools.join("Link")).unwrap();
        let own = own_in(&file, &[steam]).unwrap();
        let external = |name: &str| is_external(&tools.join(name), &own);
        assert_eq!((external("Before"), external("Later"), external("Link")), (false, true, true));
    }

    #[test]
    fn tells_a_broken_tool_from_a_whole_one() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path();
        assert_eq!(is_whole(path), None);
        fs::write(path.join("toolmanifest.vdf"), "\"manifest\"\n{\n  \"commandline\" \"/proton %verb%\"\n}\n").unwrap();
        assert_eq!(is_whole(path), Some(false));
        fs::write(path.join("proton"), "").unwrap();
        fs::create_dir(path.join("files")).unwrap();
        assert_eq!(is_whole(path), Some(false), "it cannot be started");
        fs::set_permissions(path.join("proton"), fs::Permissions::from_mode(0o755)).unwrap();
        assert_eq!(is_whole(path), Some(true));
        fs::remove_dir(path.join("files")).unwrap();
        assert_eq!(is_whole(path), Some(false));

        let wine = tempfile::tempdir().unwrap();
        fs::create_dir_all(wine.path().join("lib/wine")).unwrap();
        assert_eq!(is_whole(wine.path()), Some(false));
        fs::create_dir(wine.path().join("bin")).unwrap();
        fs::write(wine.path().join("bin/wine"), "").unwrap();
        assert_eq!(is_whole(wine.path()), Some(true));
    }
}

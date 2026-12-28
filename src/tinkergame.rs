//! TinkerGame and SteamTinkerLaunch, its older form, have no release archive, only their
//! source. This turns a source folder into a Steam compatibility tool, without running any
//! of its install scripts, and copies the old settings to TinkerGame.

use std::{
    fs, io,
    os::unix::fs::{PermissionsExt, symlink},
    path::{Path, PathBuf},
};

use proton_core::Provider;

use crate::{launcher, proton::Result};

struct Script {
    /// The provider, the program and the settings folder.
    id: &'static str,
    title: &'static str,
    repository: &'static str,
    /// Fixed: the script gives this name to the shortcuts it adds.
    internal: &'static str,
    /// The file that names the data folder.
    paths: &'static str,
    /// The data next to the script, instead of in the system folder.
    own_data: &'static str,
}

const SCRIPTS: [Script; 2] = [
    Script {
        id: "tinkergame",
        title: "TinkerGame",
        repository: "360900/tinkergame",
        internal: "Proton-tg",
        paths: "lib/core/paths.sh",
        own_data: r#"SYSTEMSTLCFGDIR="$TG_LIBDIR/..""#,
    },
    Script {
        id: "steamtinkerlaunch",
        title: "SteamTinkerLaunch",
        repository: "sonic2kk/steamtinkerlaunch",
        internal: "Proton-stl",
        paths: "steamtinkerlaunch",
        own_data: r#"SYSTEMSTLCFGDIR="$(dirname "$(realpath "$0")")""#,
    },
];
const FOLDERS: [&str; 5] = ["collections", "eval", "guicfgs", "lang", "misc"];

/// Both look for their data in the system folder unless this line names another.
const SYSTEM_DATA: &str = r#"SYSTEMSTLCFGDIR="$PREFIX/share/${PROGNAME,,}""#;

fn script(provider: &Provider) -> Option<&'static Script> {
    SCRIPTS.iter().find(|script| script.id == provider.id)
}

pub fn is_script(provider: &Provider) -> bool {
    script(provider).is_some()
}

pub fn source_url(provider: &Provider, tag: &str) -> Option<String> {
    script(provider).map(|script| format!("https://github.com/{}/archive/refs/tags/{tag}.zip", script.repository))
}

/// Does nothing for a tool that comes ready to use.
pub fn prepare(provider: &Provider, folder: &Path) -> Result<()> {
    let Some(Script { id, title, internal, paths, own_data, .. }) = script(provider) else {
        return Ok(());
    };
    let (program, paths) = (folder.join(id), folder.join(paths));
    let whole = program.is_file() && paths.is_file() && FOLDERS.iter().all(|dir| folder.join(dir).is_dir());
    let text = if whole { fs::read_to_string(&paths)? } else { String::new() };
    if text.matches(SYSTEM_DATA).count() != 1 {
        return Err(format!("this {title} release has an unknown layout").into());
    }
    fs::write(&paths, text.replace(SYSTEM_DATA, own_data))?;
    fs::write(
        folder.join("compatibilitytool.vdf"),
        format!(
            r#""compatibilitytools"
{{
  "compat_tools"
  {{
    "{internal}"
    {{
      "install_path" "."
      "display_name" "{title}"
      "from_oslist" "windows"
      "to_oslist" "linux"
    }}
  }}
}}
"#
        ),
    )?;
    fs::write(
        folder.join("toolmanifest.vdf"),
        format!(
            r#""manifest"
{{
  "commandline" "/{id} run"
  "commandline_waitforexitandrun" "/{id} waitforexitandrun"
}}
"#
        ),
    )?;
    fs::set_permissions(program, fs::Permissions::from_mode(0o755))?;
    Ok(())
}

/// The settings folders of SteamTinkerLaunch and TinkerGame, when there is something to copy.
pub fn old_settings() -> Option<(PathBuf, PathBuf)> {
    let config = launcher::xdg("XDG_CONFIG_HOME", ".config")?;
    let old = config.join("steamtinkerlaunch");
    old.join("global.conf").is_file().then(|| (old, config.join("tinkergame")))
}

/// Copies the settings of SteamTinkerLaunch over those of TinkerGame. The old folder stays as
/// it is, and TinkerGame's earlier settings are kept beside the new ones; returns that folder.
pub fn copy_settings(old: &Path, new: &Path) -> Result<Option<PathBuf>> {
    let parent = new.parent().ok_or("no settings folder")?;
    if new.is_symlink() || old.is_symlink() {
        return Err("a settings folder is a link".into());
    }
    let staging = tempfile::Builder::new().prefix(".tinkergame-").tempdir_in(parent)?;
    let made = staging.path().join("new");
    let had = new.is_dir();
    if had {
        copy(new, &made, None)?;
    }
    copy(old, &made, Some((old, new)))?;
    let backup = (1..).map(|n| parent.join(format!("tinkergame.backup-{n}"))).find(|path| !path.exists()).filter(|_| had);
    if let Some(backup) = &backup {
        fs::rename(new, backup)?;
    }
    if let Err(e) = fs::rename(&made, new) {
        if let Some(backup) = &backup {
            fs::rename(backup, new)?;
        }
        return Err(e.into());
    }
    Ok(backup)
}

/// `moved` holds the settings folder that is read and the one that takes its place.
fn copy(from: &Path, to: &Path, moved: Option<(&Path, &Path)>) -> Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let (path, kind, mut name) = (entry.path(), entry.file_type()?, entry.file_name());
        if moved.is_some_and(|(old, _)| from == old) && name == "logs" {
            continue;
        }
        if let Some(text) = name.to_str().filter(|_| moved.is_some()) {
            name = text.replace("SteamTinkerLaunch", "TinkerGame").into();
        }
        let target = to.join(&name);
        if kind.is_dir() {
            copy(&path, &target, moved)?;
            continue;
        }
        if !kind.is_file() && !kind.is_symlink() {
            continue;
        }
        match fs::remove_file(&target) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e.into()),
            _ => {}
        }
        if kind.is_symlink() {
            symlink(fs::read_link(&path)?, &target)?;
            continue;
        }
        fs::copy(&path, &target)?;
        let Some((old, new)) = moved.filter(|_| path.extension().is_some_and(|end| end == "conf")) else {
            continue;
        };
        let Ok(text) = fs::read_to_string(&path) else {
            continue;
        };
        let fixed: String = text
            .split_inclusive('\n')
            // These name the program folders of the old tool; TinkerGame fills in its own.
            .filter(|line| name != "global.conf" || !line.starts_with("GLOBAL"))
            .map(|line| line.replace(&*format!("{}/", old.display()), &format!("{}/", new.display())))
            .collect();
        if fixed != text {
            fs::write(&target, fixed)?;
        }
    }
    Ok(())
}

/// SteamOS replaces the system programs that TinkerGame needs with every update.
pub fn on_steamos() -> bool {
    fs::read_to_string("/etc/os-release").is_ok_and(|text| text.lines().any(|line| line.trim_matches('"') == "ID=steamos"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_source_folder_becomes_a_tool() {
        for script in &SCRIPTS {
            let provider = proton_core::PROVIDERS.iter().find(|provider| provider.id == script.id).unwrap();
            let dir = tempfile::tempdir().unwrap();
            assert!(prepare(provider, dir.path()).is_err());
            for folder in FOLDERS.iter().chain(&["lib/core"]) {
                fs::create_dir_all(dir.path().join(folder)).unwrap();
            }
            fs::write(dir.path().join(script.id), "").unwrap();
            let paths = dir.path().join(script.paths);
            fs::write(&paths, "").unwrap();
            assert!(prepare(provider, dir.path()).is_err(), "a changed script is not guessed at");
            fs::write(&paths, format!("a\n{SYSTEM_DATA}\t# note\nb\n")).unwrap();
            prepare(provider, dir.path()).unwrap();
            assert_eq!(fs::read_to_string(paths).unwrap(), format!("a\n{}\t# note\nb\n", script.own_data));
            assert_eq!(crate::proton::tool_name(dir.path()), script.internal);
        }
    }

    #[test]
    fn old_settings_are_copied_and_earlier_ones_kept() {
        let dir = tempfile::tempdir().unwrap();
        let (old, new) = (dir.path().join("steamtinkerlaunch"), dir.path().join("tinkergame"));
        for folder in [old.join("gamecfgs/id"), old.join("logs"), new.clone()] {
            fs::create_dir_all(folder).unwrap();
        }
        let conf = format!("GLOBALMISCDIR=\"/usr/share/x\"\nWINEEXTDIR=\"{}/wine\"\n", old.display());
        fs::write(old.join("global.conf"), &conf).unwrap();
        fs::write(old.join("gamecfgs/id/620.conf"), "USEGAMESCOPE=\"1\"\n").unwrap();
        fs::write(old.join("SteamTinkerLaunch.txt"), "a").unwrap();
        fs::write(new.join("global.conf"), "new").unwrap();
        fs::write(new.join("only-new.conf"), "kept").unwrap();

        let backup = copy_settings(&old, &new).unwrap().unwrap();
        let read = |path: PathBuf| fs::read_to_string(path).unwrap();
        assert_eq!(read(new.join("global.conf")), format!("WINEEXTDIR=\"{}/wine\"\n", new.display()));
        assert_eq!(read(new.join("gamecfgs/id/620.conf")), "USEGAMESCOPE=\"1\"\n");
        assert_eq!(read(new.join("only-new.conf")), "kept");
        assert!(new.join("TinkerGame.txt").is_file() && !new.join("logs").exists());
        assert_eq!(read(backup.join("global.conf")), "new");
        assert_eq!(read(old.join("global.conf")), conf);
    }
}

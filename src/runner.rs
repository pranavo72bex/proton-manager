//! Runs a Windows program in the prefix of a game.

use std::{
    ffi::OsString,
    fs,
    os::unix::process::CommandExt as _,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use crate::{
    launcher::Launcher,
    proton::{self, Game, Installed, Result},
};

/// The folder of drive C, as Proton or as Wine lays a prefix out.
pub fn drive(prefix: &Path) -> Option<PathBuf> {
    ["pfx/drive_c", "drive_c"].map(|name| prefix.join(name)).into_iter().find(|dir| dir.is_dir())
}

/// The command that runs `exe` with the Proton that made the prefix, as another one would convert it, or with the Wine of the game.
// shortcut: runs without Steam's runtime container, use it if programs fail for want of its libraries.
pub fn command(launcher: &Launcher, game: &Game, installed: &Installed, exe: &Path) -> Result<Command> {
    if !exe.extension().is_some_and(|kind| kind.eq_ignore_ascii_case("exe")) {
        return Err(format!("not a Windows program: {}", exe.display()).into());
    }
    let drive = drive(&game.prefix).ok_or("the game has no Windows folder yet; start it once")?;
    let folder = game.tool.as_ref().and_then(|tool| installed.folders.iter().find(|path| proton::folder_name(path) == *tool));
    let wine = folder.into_iter().flat_map(|dir| [dir.join("bin/wine"), dir.join("bin/wine64")]).find(|path| path.is_file());
    let (program, mut args, env): (PathBuf, Vec<OsString>, Vec<(&str, PathBuf)>) = match wine {
        Some(wine) => (wine, vec![], vec![("WINEPREFIX", drive.parent().unwrap_or(&game.prefix).to_owned())]),
        None => {
            // Proton writes the folder it runs from beside the prefix.
            let places = [Some(game.prefix.as_path()), game.prefix.parent().filter(|_| game.prefix.ends_with("pfx"))];
            let info = places.into_iter().flatten().find_map(|dir| Some((dir, fs::read_to_string(dir.join("config_info")).ok()?)));
            let (data, info) = info.ok_or("the version that this game uses is not known")?;
            let paths = info.lines().map(Path::new).filter(|path| path.is_absolute());
            let tool = paths.flat_map(Path::ancestors).find(|dir| dir.join("proton").is_file());
            let tool = tool.ok_or("the version that this game used last is not installed any more")?;
            let env = vec![("STEAM_COMPAT_DATA_PATH", data.to_owned()), ("STEAM_COMPAT_CLIENT_INSTALL_PATH", launcher.root.clone())];
            (tool.join("proton"), vec!["run".into()], env)
        }
    };
    args.push(exe.into());

    let mut command;
    if let Some(app) = flatpak(&launcher.root) {
        command = Command::new("flatpak");
        let with = |start: &str, value: &Path| {
            let mut word = OsString::from(start);
            word.push(value);
            word
        };
        command.arg("run").arg(with("--command=", &program));
        command.args(env.iter().map(|(key, value)| with(&format!("--env={key}="), value))).arg(app);
    } else {
        command = Command::new(program);
        command.envs(env);
    }
    command.args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    // Closing this app must not close the program.
    command.process_group(0);
    if let Some(dir) = exe.parent() {
        command.current_dir(dir);
    }
    Ok(command)
}

/// The app ID of a launcher whose files are in a Flatpak's folder.
fn flatpak(root: &Path) -> Option<&str> {
    let mut parts = root.iter().filter_map(|part| part.to_str()).skip_while(|part| *part != ".var").skip(1);
    (parts.next()? == "app").then(|| parts.next())?
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::launcher::Kind;

    fn words(command: &Command) -> Vec<String> {
        [command.get_program()].into_iter().chain(command.get_args()).map(|word| word.to_string_lossy().into_owned()).collect()
    }

    #[test]
    fn uses_the_version_that_made_the_prefix() {
        let dir = tempfile::tempdir().unwrap();
        let (tool, data) = (dir.path().join("common/Proton 9.0"), dir.path().join("compatdata/1"));
        fs::create_dir_all(&tool).unwrap();
        fs::create_dir_all(data.join("pfx/drive_c")).unwrap();
        let exe = data.join("pfx/drive_c/setup.EXE");
        let steam = Launcher::new(Kind::Steam, "Steam", "steam", dir.path().to_owned());
        let game = Game { prefix: data.clone(), tool: Some("other".into()), ..Game::default() };
        let run = |launcher: &Launcher, exe: &Path| command(launcher, &game, &Installed::default(), exe);
        assert!(run(&steam, &exe).is_err(), "no version is known");
        fs::write(data.join("config_info"), format!("9.0-200\n{}/files/share/fonts/\n\n", tool.display())).unwrap();
        assert!(run(&steam, &exe).is_err(), "the version is gone");
        fs::write(tool.join("proton"), "").unwrap();
        let native = run(&steam, &exe).unwrap();
        let proton = tool.join("proton").display().to_string();
        assert_eq!(words(&native), [&proton, "run", exe.to_str().unwrap()]);
        assert!(native.get_envs().any(|(key, value)| key == "STEAM_COMPAT_DATA_PATH" && value == Some(data.as_os_str())));
        assert!(run(&steam, &data.join("notes.txt")).is_err());

        let sandboxed = Launcher::new(Kind::Steam, "Steam (Flatpak)", "steam-flatpak", "/home/a/.var/app/com.valvesoftware.Steam/data/Steam".into());
        let words = words(&run(&sandboxed, &exe).unwrap());
        assert_eq!(words[..3], ["flatpak".to_owned(), "run".into(), format!("--command={proton}")]);
        assert_eq!(words[5..], ["com.valvesoftware.Steam", "run", exe.to_str().unwrap()]);
    }

    #[test]
    fn uses_wine_for_a_wine_game() {
        let dir = tempfile::tempdir().unwrap();
        let (runners, prefix) = (dir.path().join("Runners"), dir.path().join("prefix"));
        fs::create_dir_all(runners.join("wine-10/bin")).unwrap();
        fs::write(runners.join("wine-10/bin/wine"), "").unwrap();
        fs::create_dir_all(prefix.join("drive_c")).unwrap();
        let launcher = Launcher::new(Kind::WineZgui, "WineZGUI", "winezgui", dir.path().to_owned());
        let game = Game { prefix: prefix.clone(), tool: Some("wine-10".into()), ..Game::default() };
        let run = command(&launcher, &game, &Installed::read(&launcher).unwrap(), &prefix.join("drive_c/a.exe")).unwrap();
        assert_eq!(run.get_program(), runners.join("wine-10/bin/wine"));
        assert!(run.get_envs().any(|(key, value)| key == "WINEPREFIX" && value.is_some_and(|value| Path::new(value) == prefix)));
    }
}

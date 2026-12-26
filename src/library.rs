//! The games of Heroic, Bottles, Faugus and Proton-Autogen, which keep them in plain files.

use std::{
    fs, io,
    path::{Path, PathBuf},
};

use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::{
    launcher::{Kind, Launcher},
    proton::{Files, Game, Result, folder_name},
};

/// Larger files are not game settings.
const LIMIT: u64 = 16 << 20;

/// These launchers name games with text; the rest of the app uses numbers.
fn number(key: &str) -> u32 {
    let sum = Sha256::digest(key);
    // Zero is the default for every game, and the largest number stands for a selection.
    u32::from_le_bytes([sum[0], sum[1], sum[2], sum[3]]).clamp(1, u32::MAX - 1)
}

pub fn games(launcher: &Launcher) -> Result<Vec<Game>> {
    let mut games = match launcher.kind {
        Kind::Heroic => heroic(launcher),
        Kind::Bottles => bottles(launcher),
        Kind::Faugus => faugus(launcher)?,
        Kind::ProtonAutogen => autogen(launcher),
        _ => Vec::new(),
    };
    games.sort_by_key(|game| game.name.to_lowercase());
    Ok(games)
}

fn read(path: &Path) -> Result<String> {
    let meta = fs::metadata(path)?;
    if !meta.is_file() || meta.len() > LIMIT {
        return Err(format!("not a settings file: {}", path.display()).into());
    }
    Ok(fs::read_to_string(path)?)
}

fn read_json(path: &Path) -> Result<Value> {
    Ok(serde_json::from_str(&read(path)?)?)
}

fn text(value: &Value) -> Option<&str> {
    value.as_str().filter(|text| !text.is_empty())
}

/// A folder from a settings file; `~` is the home folder.
fn folder(value: &Value) -> PathBuf {
    let path = text(value).unwrap_or_default();
    match (path.strip_prefix("~/"), std::env::home_dir()) {
        (Some(rest), Some(home)) => home.join(rest),
        _ => path.into(),
    }
}

/// The folder of a program, or the folder itself.
fn folder_of(path: PathBuf) -> PathBuf {
    if path.is_dir() { path } else { path.parent().map(Path::to_owned).unwrap_or_default() }
}

fn game(key: &str, name: &str, tool: Option<&str>, folder: PathBuf, prefix: PathBuf, start: Vec<String>) -> Game {
    Game {
        app_id: number(key),
        name: name.into(),
        tool: tool.map(str::to_owned),
        launch_options: None,
        folder,
        prefix,
        program: None,
        settings: Value::Null,
        start,
        fixed_tool: false,
    }
}

fn command(parts: &[&str]) -> Vec<String> {
    parts.iter().map(|part| part.to_string()).collect()
}

fn heroic(launcher: &Launcher) -> Vec<Game> {
    let root = &launcher.root;
    let stores = [
        ("legendary", "legendaryConfig/legendary/installed.json", "app_name"),
        ("gog", "gog_store/installed.json", "appName"),
        ("nile", "nile_config/nile/installed.json", "id"),
        ("sideload", "sideload_apps/library.json", "app_name"),
    ];
    let defaults = read_json(&root.join("config.json")).unwrap_or_default()["defaultSettings"].take();
    let titles = |store: &str| read_json(&root.join(format!("store_cache/{store}_library.json"))).unwrap_or_default();
    let mut games = Vec::new();
    for (store, file, key) in stores {
        // A store that was never used has no file.
        let Ok(list) = read_json(&root.join(file)) else { continue };
        let entries: Vec<&Value> = match &list {
            Value::Array(entries) => entries.iter().collect(),
            Value::Object(map) => match list["installed"].as_array().or(list["games"].as_array()) {
                Some(entries) => entries.iter().collect(),
                None => map.values().collect(),
            },
            _ => continue,
        };
        // GOG and Amazon keep the names of their games in another file.
        let cache = titles(store);
        for entry in entries {
            let Some(id) = text(&entry[key]) else { continue };
            if entry["is_dlc"] == true || entry["is_installed"] == false || !plain(id) {
                continue;
            }
            let known = cache["games"].as_array().into_iter().flatten().find(|game| game["app_name"] == id);
            let place = [&entry["install_path"], &entry["path"]].into_iter().find(|path| text(path).is_some());
            let place = match place {
                Some(path) => folder(path),
                None => folder_of(folder(&entry["install"]["executable"])),
            };
            let name = text(&entry["title"])
                .or_else(|| text(&known?["title"]))
                .map_or_else(|| folder_name(&place), str::to_owned);
            let settings = read_json(&root.join(format!("GamesConfig/{id}.json"))).unwrap_or_default();
            let setting = |key: &str| [&settings[id][key], &defaults[key]].into_iter().find(|value| !value.is_null());
            let platform = [&entry["platform"], &entry["install"]["platform"]].into_iter().find_map(text).unwrap_or_default();
            let native = matches!(platform.to_lowercase().as_str(), "linux" | "browser");
            let wine = setting("wineVersion").filter(|_| !native);
            let mut prefix = setting("winePrefix").filter(|_| !native).map(folder).unwrap_or_default();
            if wine.is_some_and(|wine| wine["type"] == "proton") {
                prefix.push("pfx");
            }
            let url = format!("heroic://launch?appName={id}&runner={store}");
            let start = match launcher.id {
                "heroic-flatpak" => command(&["flatpak", "run", "com.heroicgameslauncher.hgl", &url]),
                _ => command(&["xdg-open", &url]),
            };
            let tool = match native {
                true => Some("Linux"),
                false => wine.and_then(|wine| text(&wine["name"])),
            };
            games.push(Game { fixed_tool: true, ..game(&format!("{store}/{id}"), &name, tool, place, prefix, start) });
        }
    }
    games
}

/// An ID that can stand in a file name and in an address.
fn plain(id: &str) -> bool {
    !id.starts_with('.') && id.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

fn bottles(launcher: &Launcher) -> Vec<Game> {
    let yaml = |path: &Path| -> Result<Value> { Ok(serde_norway::from_str(&read(path)?)?) };
    let data = yaml(&launcher.root.join("data.yml")).unwrap_or_default();
    let custom = Some(folder(&data["custom_bottles_path"])).filter(|path| path.is_dir());
    let dir = custom.unwrap_or_else(|| launcher.root.join("bottles"));
    let mut games = Vec::new();
    for bottle in fs::read_dir(dir).into_iter().flatten().flatten() {
        let prefix = bottle.path();
        let Ok(settings) = yaml(&prefix.join("bottle.yml")) else { continue };
        let name = text(&settings["Name"]).map_or_else(|| folder_name(&prefix), str::to_owned);
        let programs: Vec<&Value> = settings["External_Programs"].as_object().into_iter().flat_map(|map| map.values()).collect();
        for program in &programs {
            let Some(title) = text(&program["name"]).filter(|_| program["removed"] != true) else { continue };
            // Bottles starts a program by its name, so two with the same name cannot be told apart.
            let start = if programs.iter().filter(|other| other["name"] == title).count() == 1 {
                let program = [format!("--bottle={name}"), format!("--program={title}")];
                let cli = match launcher.id {
                    "bottles-flatpak" => command(&["flatpak", "run", "--command=bottles-cli", "com.usebottles.bottles", "run"]),
                    _ => command(&["bottles-cli", "run"]),
                };
                [cli, program.to_vec()].concat()
            } else {
                Vec::new()
            };
            let path = text(&program["path"]).unwrap_or_default();
            let path = match path.strip_prefix("C:\\") {
                Some(rest) => prefix.join("drive_c").join(rest.replace('\\', "/")),
                None => path.into(),
            };
            let key = format!("{}/{title}/{}", prefix.display(), path.display());
            let title = format!("{title} ({name})");
            let folder = path.parent().map(Path::to_owned).unwrap_or_default();
            let tool = text(&settings["Runner"]);
            games.push(Game { fixed_tool: true, ..game(&key, &title, tool, folder, prefix.clone(), start) });
        }
    }
    games
}

/// The runner that means "as set for every game" in Faugus.
const FAUGUS_DEFAULT: &str = "Default";

fn faugus(launcher: &Launcher) -> Result<Vec<Game>> {
    let list = match read_json(&launcher.root.join("games.json")) {
        Ok(list) => list,
        Err(e) if e.downcast_ref::<io::Error>().is_some_and(|e| e.kind() == io::ErrorKind::NotFound) => return Ok(Vec::new()),
        Err(e) => return Err(e),
    };
    let games = list.as_array().into_iter().flatten().filter_map(|entry| {
        let (id, name) = (text(&entry["gameid"])?, text(&entry["title"])?);
        let runner = text(&entry["runner"]).filter(|runner| *runner != FAUGUS_DEFAULT);
        let fixed_tool = matches!(runner, Some("Steam" | "Linux-Native"));
        let place = if runner == Some("Steam") { PathBuf::new() } else { folder_of(folder(&entry["path"])) };
        let prefix = if fixed_tool { PathBuf::new() } else { folder(&entry["prefix"]) };
        let start = match launcher.id {
            "faugus-flatpak" => {
                command(&["flatpak", "run", "--command=faugus-run", "io.github.Faugus.faugus-launcher", "--game", id])
            }
            _ => command(&["faugus-run", "--game", id]),
        };
        Some(Game { fixed_tool, ..game(id, name, runner, place, prefix, start) })
    });
    Ok(games.collect())
}

fn autogen(launcher: &Launcher) -> Vec<Game> {
    profiles(launcher)
        .into_iter()
        .filter_map(|(path, profile)| {
            let program = text(&profile["path"]).filter(|path| path.starts_with('/'))?;
            let name = text(&profile["name"]).map_or_else(|| folder_name(Path::new(program)), str::to_owned);
            let tool = text(&profile["proton"]).map(|tool| folder_name(Path::new(tool)));
            let place = folder_of(program.into());
            let start = command(&["proton-autogen", "run", program]);
            Some(game(&folder_name(&path), &name, tool.as_deref(), place, PathBuf::new(), start))
        })
        .collect()
}

fn profiles(launcher: &Launcher) -> Vec<(PathBuf, Value)> {
    fs::read_dir(launcher.root.join("games"))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()))
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "json"))
        .filter_map(|path| Some((read_json(&path).ok()?, path)))
        .map(|(profile, path)| (path, profile))
        .collect()
}

/// Writes the tool of one Faugus or Proton-Autogen game.
pub fn set_tool(files: &mut Files, launcher: &Launcher, app_id: u32, tool: Option<&str>) -> Result<()> {
    let gone = "the game is no longer in the launcher";
    let (path, key, value) = match launcher.kind {
        Kind::Faugus => {
            (launcher.root.join("games.json"), "runner", tool.unwrap_or(FAUGUS_DEFAULT).to_owned())
        }
        Kind::ProtonAutogen => {
            let wanted = |(path, _): &(PathBuf, Value)| number(&folder_name(path)) == app_id;
            let (path, _) = profiles(launcher).into_iter().find(wanted).ok_or(gone)?;
            let dir = launcher.dir(proton_core::Category::Proton).ok_or("this launcher cannot use this tool")?;
            (path, "proton", tool.map(|tool| dir.join(tool).to_string_lossy().into_owned()).unwrap_or_default())
        }
        _ => return Err("this launcher sets the tool itself".into()),
    };
    files.edit(&path, |bytes| {
        let mut content: Value = serde_json::from_slice(bytes)?;
        let entry = match &mut content {
            Value::Array(games) => {
                games.iter_mut().find(|game| text(&game["gameid"]).is_some_and(|id| number(id) == app_id)).ok_or(gone)?
            }
            profile => profile,
        };
        if matches!(text(&entry["runner"]), Some("Steam" | "Linux-Native")) {
            return Err("this game does not use Proton".into());
        }
        entry.as_object_mut().ok_or("not a settings file")?.insert(key.into(), value.into());
        // Both launchers write their files with four spaces.
        let mut bytes = Vec::new();
        let style = serde_json::ser::PrettyFormatter::with_indent(b"    ");
        serde::Serialize::serialize(&content, &mut serde_json::Serializer::with_formatter(&mut bytes, style))?;
        Ok(bytes)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set_tool(launcher: &Launcher, app_id: u32, tool: Option<&str>) -> Result<()> {
        let mut files = Files::default();
        super::set_tool(&mut files, launcher, app_id, tool)?;
        files.save()
    }

    fn write(root: &Path, path: &str, text: &str) {
        let path = root.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    #[test]
    fn reads_every_heroic_store() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        write(root, "legendaryConfig/legendary/installed.json", r#"{
            "Fox": {"app_name": "Fox", "title": "Fox Game", "install_path": "/g/Fox", "platform": "Windows"},
            "Dlc": {"app_name": "Dlc", "title": "Extra", "install_path": "/g/Fox", "is_dlc": true},
            "Bad": {"app_name": "../x&y", "title": "Bad", "install_path": "/g/Bad"}}"#);
        write(root, "gog_store/installed.json", r#"{"installed": [{"appName": "12", "install_path": "/g/Owl", "platform": "linux"}]}"#);
        write(root, "store_cache/gog_library.json", r#"{"games": [{"app_name": "12", "title": "Night Owl"}]}"#);
        write(root, "nile_config/nile/installed.json", r#"[{"id": "am.1", "path": "/g/Bear"}]"#);
        write(root, "sideload_apps/library.json", r#"{"games": [
            {"app_name": "s1", "title": "Side", "is_installed": true, "install": {"executable": "/g/Side/a.exe", "platform": "Windows"}},
            {"app_name": "s2", "title": "Gone", "is_installed": false}]}"#);
        write(root, "config.json", r#"{"defaultSettings": {"winePrefix": "/p/all", "wineVersion": {"name": "Wine-1", "type": "wine"}}}"#);
        write(root, "GamesConfig/Fox.json", r#"{"Fox": {"winePrefix": "/p/fox", "wineVersion": {"name": "GE-1", "type": "proton"}}}"#);
        let heroic = Launcher::new(Kind::Heroic, "Heroic", "heroic", root.to_owned());
        let games = games(&heroic).unwrap();
        let seen: Vec<_> = games
            .iter()
            .map(|game| (game.name.as_str(), game.tool.as_deref(), game.folder.to_str().unwrap(), game.prefix.to_str().unwrap()))
            .collect();
        assert_eq!(seen, [
            ("Bear", Some("Wine-1"), "/g/Bear", "/p/all"),
            ("Fox Game", Some("GE-1"), "/g/Fox", "/p/fox/pfx"),
            ("Night Owl", Some("Linux"), "/g/Owl", ""),
            ("Side", Some("Wine-1"), "/g/Side", "/p/all"),
        ]);
        assert_eq!(games[1].start[1], "heroic://launch?appName=Fox&runner=legendary");
        assert!(set_tool(&heroic, games[1].app_id, None).is_err());
    }

    #[test]
    fn reads_bottles_programs() {
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), "bottles/my-games/bottle.yml", "Name: My Games\nRunner: soda-9\nExternal_Programs:\n  a:\n    name: Fox\n    path: C:\\Fox\\fox.exe\n  b:\n    name: Old\n    path: /x/old.exe\n    removed: true\n  c:\n    name: Two\n    path: /x/1.exe\n  d:\n    name: Two\n    path: /x/2.exe\n");
        let bottles = Launcher::new(Kind::Bottles, "Bottles", "bottles", dir.path().to_owned());
        let games = games(&bottles).unwrap();
        let names: Vec<_> = games.iter().map(|game| game.name.as_str()).collect();
        assert_eq!(names, ["Fox (My Games)", "Two (My Games)", "Two (My Games)"]);
        assert_eq!(games[0].start, ["bottles-cli", "run", "--bottle=My Games", "--program=Fox"]);
        assert!(games[0].folder.ends_with("my-games/drive_c/Fox"));
        assert!(games[1].start.is_empty() && games[1].app_id != games[2].app_id);
    }

    #[test]
    fn changes_only_the_runner_of_one_faugus_game() {
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), "games.json", r#"[{"title": "Fox", "gameid": "fox", "runner": "GE-Proton9-1", "zeta": 1, "alpha": "é"},
            {"gameid": "owl", "title": "Owl", "runner": "Default"}, {"gameid": "nat", "title": "Pine", "runner": "Linux-Native"}]"#);
        let faugus = Launcher::new(Kind::Faugus, "Faugus", "faugus", dir.path().to_owned());
        let list = games(&faugus).unwrap();
        assert_eq!(list.iter().map(|game| game.tool.as_deref()).collect::<Vec<_>>(), [Some("GE-Proton9-1"), None, Some("Linux-Native")]);
        set_tool(&faugus, list[1].app_id, Some("GE-Proton9-2")).unwrap();
        set_tool(&faugus, list[0].app_id, None).unwrap();
        assert!(set_tool(&faugus, list[2].app_id, None).is_err());
        let saved = fs::read_to_string(dir.path().join("games.json")).unwrap();
        let order: Vec<_> = ["title", "gameid", "runner", "zeta", "alpha"].iter().map(|key| saved.find(key).unwrap()).collect();
        assert!(order.is_sorted() && saved.contains("\"é\""), "{saved}");
        let tools: Vec<_> = games(&faugus).unwrap().into_iter().map(|game| game.tool).collect();
        assert_eq!(tools, [None, Some("GE-Proton9-2".into()), Some("Linux-Native".into())]);
    }

    #[test]
    fn changes_only_the_proton_of_an_autogen_profile() {
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), "games/fox.json", r#"{"path": "/g/fox.exe", "name": "Fox", "proton": "/old/GE-Proton9-1", "env": {"A": "1"}}"#);
        write(dir.path(), "games/broken.json", "{");
        let autogen = Launcher::new(Kind::ProtonAutogen, "Proton-Autogen", "proton-autogen", dir.path().to_owned());
        let game = games(&autogen).unwrap().remove(0);
        assert_eq!((game.tool.as_deref(), &game.start[..]), (Some("GE-Proton9-1"), &command(&["proton-autogen", "run", "/g/fox.exe"])[..]));
        set_tool(&autogen, game.app_id, Some("GE-Proton9-2")).unwrap();
        let saved = read_json(&dir.path().join("games/fox.json")).unwrap();
        assert!(saved["proton"].as_str().unwrap().ends_with("/compatibilitytools.d/GE-Proton9-2"));
        assert_eq!(saved["env"]["A"], "1");
    }
}

//! The games of Heroic, Bottles, Faugus, Proton-Autogen and Epic Games, which keep them in plain files.

use std::{
    collections::BTreeMap,
    fs, io,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use proton_core::{Category, is_component};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::{
    cleanup,
    launcher::{EPIC, EPIC_GAMES, Kind, Launcher, steam_tools},
    proton::{Files, Game, Result, folder_name, read_or_note},
    store,
};

/// Larger files are not game settings.
const LIMIT: u64 = 16 << 20;

/// These launchers name games with text; the rest of the app uses numbers.
pub fn number(key: &str) -> u32 {
    let sum = Sha256::digest(key);
    // Zero is the default for every game, and the largest number stands for a selection.
    u32::from_le_bytes([sum[0], sum[1], sum[2], sum[3]]).clamp(1, u32::MAX - 1)
}

pub fn games(launcher: &Launcher, problems: &mut Vec<String>) -> Result<Vec<Game>> {
    let mut games = match launcher.kind {
        Kind::Heroic => heroic(launcher, problems).into_iter().map(|(_, game)| game).collect(),
        Kind::Bottles => bottles(launcher, problems),
        Kind::Faugus => faugus(launcher)?,
        Kind::ProtonAutogen => autogen(launcher, problems),
        Kind::Epic => epic(launcher, problems),
        Kind::EpicLinux => epic_linux(launcher, problems),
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

/// The games with the ID that Heroic gives each.
fn heroic(launcher: &Launcher, problems: &mut Vec<String>) -> Vec<(String, Game)> {
    let root = &launcher.root;
    let stores = [
        ("legendary", "legendaryConfig/legendary/installed.json", "app_name"),
        ("gog", "gog_store/installed.json", "appName"),
        ("nile", "nile_config/nile/installed.json", "id"),
        ("sideload", "sideload_apps/library.json", "app_name"),
    ];
    let defaults = read_or_note(&root.join("config.json"), problems, read_json).unwrap_or_default()["defaultSettings"].take();
    let mut games = Vec::new();
    for (store, file, key) in stores {
        // A store that was never used has no file.
        let Some(list) = read_or_note(&root.join(file), problems, read_json) else { continue };
        let entries: Vec<&Value> = match &list {
            Value::Array(entries) => entries.iter().collect(),
            Value::Object(map) => match list["installed"].as_array().or(list["games"].as_array()) {
                Some(entries) => entries.iter().collect(),
                None => map.values().collect(),
            },
            _ => continue,
        };
        // GOG and Amazon keep the names of their games in another file.
        let cache = read_or_note(&root.join(format!("store_cache/{store}_library.json")), problems, read_json).unwrap_or_default();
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
            let settings = read_or_note(&root.join(format!("GamesConfig/{id}.json")), problems, read_json).unwrap_or_default();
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
            let game = Game { fixed_tool: native, ..game(&format!("{store}/{id}"), &name, tool, place, prefix, start) };
            games.push((id.to_owned(), game));
        }
    }
    games
}

/// An ID that can stand in a file name and in an address.
fn plain(id: &str) -> bool {
    !id.starts_with('.') && id.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

/// What Heroic stores about a version; the default one can also be outside its folders.
fn heroic_wine(launcher: &Launcher, name: &str) -> Result<Value> {
    let default = read_json(&launcher.root.join("config.json")).unwrap_or_default()["defaultSettings"]["wineVersion"].take();
    if default["name"] == name {
        return Ok(default);
    }
    let steam = steam_tools();
    let protons = [launcher.dir(Category::Proton), Some(&steam)].into_iter().flatten().map(|dir| dir.join(name).join("proton"));
    if let Some(bin) = protons.filter(|_| is_component(name)).find(|bin| bin.is_file()) {
        return Ok(json!({"bin": bin, "name": name, "type": "proton"}));
    }
    let wine = launcher.dir(Category::Wine).filter(|_| is_component(name)).map(|dir| dir.join(name));
    let wine = wine.filter(|wine| wine.join("bin/wine").is_file()).ok_or_else(|| format!("{name} is not installed in Heroic"))?;
    // Heroic leaves a path empty when it does not exist.
    let part = |path: &str| Some(wine.join(path)).filter(|path| path.exists()).unwrap_or_default();
    Ok(json!({
        "bin": wine.join("bin/wine"),
        "name": name,
        "type": "wine",
        "lib": part("lib64"),
        "lib32": part("lib"),
        "wineserver": part("bin/wineserver"),
    }))
}

fn set_heroic_tool(files: &mut Files, launcher: &Launcher, app_id: u32, tool: Option<&str>) -> Result<()> {
    let (id, game) = heroic(launcher, &mut Vec::new()).into_iter().find(|(_, game)| game.app_id == app_id).ok_or(GONE)?;
    if game.fixed_tool {
        return Err("this game does not use Proton".into());
    }
    let wine = tool.map(|tool| heroic_wine(launcher, tool)).transpose()?;
    let path = launcher.root.join(format!("GamesConfig/{id}.json"));
    if !path.exists() {
        if wine.is_none() {
            return Ok(());
        }
        // Heroic treats a game without a file as if it had these settings.
        store::save(&path, &json!({&id: {"disableUMU": false}, "version": "v0", "explicit": false}))?;
    }
    files.edit(&path, |bytes| {
        let mut content: Value = serde_json::from_slice(bytes)?;
        let settings = content.as_object_mut().ok_or("not a settings file")?.entry(id).or_insert_with(|| json!({}));
        let settings = settings.as_object_mut().ok_or("not a settings file")?;
        match wine {
            Some(wine) => settings.insert("wineVersion".into(), wine),
            None => settings.shift_remove("wineVersion"),
        };
        Ok(serde_json::to_vec_pretty(&content)?)
    })
}

fn read_yaml(path: &Path) -> Result<Value> {
    Ok(serde_norway::from_str(&read(path)?)?)
}

fn bottles_cli(launcher: &Launcher) -> Vec<String> {
    match launcher.id {
        "bottles-flatpak" => command(&["flatpak", "run", "--command=bottles-cli", "com.usebottles.bottles"]),
        _ => command(&["bottles-cli"]),
    }
}

/// Changes the runner of the whole bottle. Bottles does it, since it also has to update the prefix and its DLLs.
fn set_runner(launcher: &Launcher, cli: &[String], app_id: u32, tool: Option<&str>) -> Result<()> {
    let tool = tool.ok_or("Bottles has no default runner, choose a version")?;
    let game = bottles(launcher, &mut Vec::new()).into_iter().find(|game| game.app_id == app_id).ok_or(GONE)?;
    if game.tool.as_deref() == Some(tool) {
        return Ok(());
    }
    // Bottles would stop them without asking.
    if cleanup::in_use(&game.prefix) {
        return Err("a program of this bottle is running".into());
    }
    let file = game.prefix.join("bottle.yml");
    let name = text(&read_yaml(&file)?["Name"]).ok_or("the bottle has no name")?.to_owned();
    let mut edit = Command::new(&cli[0]);
    edit.args(&cli[1..]).arg("edit").arg(format!("--bottle={name}")).arg(format!("--runner={tool}"));
    let out = edit.stdin(Stdio::null()).output().map_err(|e| format!("{}: {e}", cli[0]))?;
    // It can fail without an exit code.
    if read_yaml(&file)?["Runner"] != tool {
        let why = String::from_utf8_lossy(&out.stderr);
        return Err(format!("Bottles did not change the runner: {}", why.trim().lines().last().unwrap_or_default()).into());
    }
    Ok(())
}

fn bottles(launcher: &Launcher, problems: &mut Vec<String>) -> Vec<Game> {
    let data = read_or_note(&launcher.root.join("data.yml"), problems, read_yaml).unwrap_or_default();
    let custom = Some(folder(&data["custom_bottles_path"])).filter(|path| path.is_dir());
    let dir = custom.unwrap_or_else(|| launcher.root.join("bottles"));
    let mut games = Vec::new();
    for bottle in fs::read_dir(dir).into_iter().flatten().flatten() {
        let prefix = bottle.path();
        let Some(settings) = read_or_note(&prefix.join("bottle.yml"), problems, read_yaml) else { continue };
        let name = text(&settings["Name"]).map_or_else(|| folder_name(&prefix), str::to_owned);
        let programs: Vec<&Value> = settings["External_Programs"].as_object().into_iter().flat_map(|map| map.values()).collect();
        for program in &programs {
            let Some(title) = text(&program["name"]).filter(|_| program["removed"] != true) else { continue };
            // Bottles starts a program by its name, so two with the same name cannot be told apart.
            let start = if programs.iter().filter(|other| other["name"] == title).count() == 1 {
                let program = ["run".into(), format!("--bottle={name}"), format!("--program={title}")];
                [bottles_cli(launcher), program.to_vec()].concat()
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
            games.push(game(&key, &title, tool, folder, prefix.clone(), start));
        }
    }
    games
}

const GONE: &str = "the game is no longer in the launcher";

/// The runner that means "as set for every game" in Faugus.
const FAUGUS_DEFAULT: &str = "Default";

fn epic(launcher: &Launcher, problems: &mut Vec<String>) -> Vec<Game> {
    let prefix = &launcher.root;
    let files = fs::read_dir(prefix.join(EPIC).join("Data/Manifests")).into_iter().flatten().flatten().map(|entry| entry.path());
    let mut games = Vec::new();
    for file in files.filter(|file| file.extension().is_some_and(|kind| kind == "item")) {
        let Some(item) = read_or_note(&file, problems, read_json) else { continue };
        let (Some(id), Some(place)) = (text(&item["AppName"]), text(&item["InstallLocation"])) else { continue };
        // An add-on names the game it belongs to.
        if !plain(id) || text(&item["MainGameAppName"]).is_some_and(|main| main != id) {
            continue;
        }
        let folder = unix_path(prefix, place);
        let name = text(&item["DisplayName"]).map_or_else(|| folder_name(&folder), str::to_owned);
        // Proton and Bottles must start their own prefixes, or the system's Wine would convert them.
        let own_wine = prefix.ends_with("pfx") || prefix.join("bottle.yml").exists();
        let start = match own_wine {
            true => Vec::new(),
            false => command(&[
                "env",
                &format!("WINEPREFIX={}", prefix.display()),
                "wine",
                "start",
                &format!("com.epicgames.launcher://apps/{id}?action=launch&silent=true"),
            ]),
        };
        let key = format!("{}/{id}", launcher.id);
        games.push(Game { fixed_tool: true, ..game(&key, &name, None, folder, prefix.clone(), start) });
    }
    games
}

/// The games of Epic's Linux program. Epic does not document its files, so what is unknown is passed over.
fn epic_linux(launcher: &Launcher, problems: &mut Vec<String>) -> Vec<Game> {
    let root = &launcher.root;
    let list = root.join(EPIC_GAMES);
    let lines = read_or_note(&list, problems, read).unwrap_or_default();
    // It is a log: the last line about an installation is its state.
    let mut installs = BTreeMap::new();
    for (at, line) in lines.lines().enumerate().filter(|(_, line)| !line.trim().is_empty()) {
        match serde_json::from_str::<Value>(line) {
            Ok(install) => {
                if let Some(id) = text(&install["installationId"]) {
                    installs.insert(id.to_owned(), install);
                }
            }
            Err(e) => problems.push(format!("{} line {}: {e}", list.display(), at + 1)),
        }
    }
    // Only names come from this cache, so a game without one gets the name of its folder.
    let catalog = read_json(&root.join("cache/prod/catalog-cache.json")).unwrap_or_default();
    let mut games = Vec::new();
    for install in installs.values() {
        let [Some(space), Some(item), Some(id)] = ["namespace", "itemId", "artifactId"].map(|key| text(&install[key])) else { continue };
        let folder = folder(&install["dir"]);
        let addon = text(&install["parentInstallationId"]).is_some();
        if addon || install["complete"] != true || ![space, item, id].into_iter().all(plain) || !folder.is_dir() {
            continue;
        }
        let name = text(&catalog["items"][item]["item"]["title"]).map_or_else(|| folder_name(&folder), str::to_owned);
        let prefix = root.join("compat/compatdata").join(id);
        let start = command(&["xdg-open", &format!("com.epicgames.launcher://apps/{space}:{item}:{id}?action=launch")]);
        let key = format!("{}/{id}", launcher.id);
        games.push(Game { fixed_tool: true, ..game(&key, &name, None, folder, prefix, start) });
    }
    games
}

/// Where a Windows path of a prefix is on this computer.
fn unix_path(prefix: &Path, path: &str) -> PathBuf {
    let path = path.replace('\\', "/");
    let Some((letter, rest)) = path.split_once(':').filter(|(letter, _)| letter.len() == 1) else { return path.into() };
    let letter = letter.to_lowercase();
    let drive = prefix.join(format!("dosdevices/{letter}:"));
    let drive = if letter == "c" && !drive.exists() { prefix.join("drive_c") } else { drive };
    let place = drive.join(rest.trim_start_matches('/'));
    fs::canonicalize(&place).unwrap_or(place)
}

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

fn autogen(launcher: &Launcher, problems: &mut Vec<String>) -> Vec<Game> {
    profiles(launcher, problems)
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

fn profiles(launcher: &Launcher, problems: &mut Vec<String>) -> Vec<(PathBuf, Value)> {
    fs::read_dir(launcher.root.join("games"))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()))
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "json"))
        .filter_map(|path| Some((read_or_note(&path, problems, read_json)?, path)))
        .map(|(profile, path)| (path, profile))
        .collect()
}

/// Changes the tool of one game.
pub fn set_tool(files: &mut Files, launcher: &Launcher, app_id: u32, tool: Option<&str>) -> Result<()> {
    let (path, key, value) = match launcher.kind {
        Kind::Heroic => return set_heroic_tool(files, launcher, app_id, tool),
        Kind::Bottles => return set_runner(launcher, &bottles_cli(launcher), app_id, tool),
        Kind::Faugus => {
            (launcher.root.join("games.json"), "runner", tool.unwrap_or(FAUGUS_DEFAULT).to_owned())
        }
        Kind::ProtonAutogen => {
            let wanted = |(path, _): &(PathBuf, Value)| number(&folder_name(path)) == app_id;
            let (path, _) = profiles(launcher, &mut Vec::new()).into_iter().find(wanted).ok_or(GONE)?;
            let dir = launcher.dir(Category::Proton).ok_or("this launcher cannot use this tool")?;
            (path, "proton", tool.map(|tool| dir.join(tool).to_string_lossy().into_owned()).unwrap_or_default())
        }
        _ => return Err("this launcher sets the tool itself".into()),
    };
    files.edit(&path, |bytes| {
        let mut content: Value = serde_json::from_slice(bytes)?;
        let entry = match &mut content {
            Value::Array(games) => {
                games.iter_mut().find(|game| text(&game["gameid"]).is_some_and(|id| number(id) == app_id)).ok_or(GONE)?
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
    fn reads_the_games_of_the_epic_launcher() {
        let dir = tempfile::tempdir().unwrap();
        let item = |name: &str| format!("{EPIC}/Data/Manifests/{name}.item");
        write(dir.path(), &item("1"), r#"{"AppName": "Fox", "MainGameAppName": "Fox", "DisplayName": "Fox Game", "InstallLocation": "C:\\Games\\Fox"}"#);
        write(dir.path(), &item("2"), r#"{"AppName": "Hat", "MainGameAppName": "Fox", "DisplayName": "Hat", "InstallLocation": "C:\\Games\\Fox"}"#);
        write(dir.path(), &item("3"), r#"{"AppName": "Owl", "InstallLocation": "Z:/g/Owl"}"#);
        write(dir.path(), &item("4"), "{");
        let mut problems = Vec::new();
        let epic = |root: &Path| Launcher::new(Kind::Epic, "Epic Games (x)", "epic:x", root.to_owned());
        let games = games(&epic(dir.path()), &mut problems).unwrap();
        assert_eq!(problems.len(), 1, "the broken file is named");
        let seen: Vec<_> = games.iter().map(|game| (game.name.as_str(), game.folder.clone(), game.fixed_tool)).collect();
        let (fox, owl) = (dir.path().join("drive_c/Games/Fox"), dir.path().join("dosdevices/z:/g/Owl"));
        assert_eq!(seen, [("Fox Game", fox, true), ("Owl", owl, true)]);
        assert_eq!(games[0].start.last().unwrap(), "com.epicgames.launcher://apps/Fox?action=launch&silent=true");
        write(dir.path(), "bottle.yml", "");
        assert!(super::games(&epic(dir.path()), &mut Vec::new()).unwrap()[0].start.is_empty());
        assert!(set_tool(&epic(dir.path()), games[0].app_id, None).is_err());
    }

    #[test]
    fn reads_the_games_of_the_linux_epic_program() {
        let dir = tempfile::tempdir().unwrap();
        let line = |id: &str, folder: &str, more: Value| {
            let place = dir.path().join(folder);
            let mut line = serde_json::json!({"installationId": id, "complete": true, "dir": place, "namespace": "ns", "itemId": format!("i{id}"), "artifactId": format!("a{id}")});
            line.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
            line.to_string()
        };
        for folder in ["fox", "owl", "hat"] {
            fs::create_dir(dir.path().join(folder)).unwrap();
        }
        let none = serde_json::json!({});
        let lines = [
            r#"{"version": 1, "entries": 0}"#.to_owned(),
            line("1", "fox", serde_json::json!({"complete": false})),
            line("1", "fox", none.clone()),
            line("2", "owl", none.clone()),
            line("3", "hat", serde_json::json!({"parentInstallationId": "1"})),
            line("4", "hat", none.clone()),
            line("4", "hat", serde_json::json!({"complete": false})),
            line("5", "gone", none),
            line("6", "hat", serde_json::json!({"artifactId": "a?b"})),
            "{".to_owned(),
        ];
        write(dir.path(), EPIC_GAMES, &lines.join("\n"));
        write(dir.path(), "cache/prod/catalog-cache.json", r#"{"items": {"i1": {"item": {"title": "Fox Game"}}}}"#);
        let mut problems = Vec::new();
        let epic = Launcher::new(Kind::EpicLinux, "Epic Games", "epic", dir.path().to_owned());
        let games = games(&epic, &mut problems).unwrap();
        assert_eq!(problems.len(), 1, "the broken line is named");
        let seen: Vec<_> = games.iter().map(|game| (game.name.as_str(), game.folder.clone(), game.fixed_tool)).collect();
        assert_eq!(seen, [("Fox Game", dir.path().join("fox"), true), ("owl", dir.path().join("owl"), true)]);
        assert_eq!(games[0].start, ["xdg-open", "com.epicgames.launcher://apps/ns:i1:a1?action=launch"]);
        assert_eq!(games[0].prefix, dir.path().join("compat/compatdata/a1"));
        assert!(set_tool(&epic, games[0].app_id, None).is_err());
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
        let mut problems = Vec::new();
        let games = games(&heroic, &mut problems).unwrap();
        assert_eq!(problems, [""; 0]);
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

        write(root, "tools/proton/GE-2/proton", "");
        write(root, "tools/wine/Wine-2/bin/wine", "");
        fs::create_dir(root.join("tools/wine/Wine-2/lib")).unwrap();
        for (game, tool) in [(0, Some("GE-2")), (1, None), (3, Some("Wine-2"))] {
            set_tool(&heroic, games[game].app_id, tool).unwrap();
        }
        assert!(set_tool(&heroic, games[2].app_id, Some("GE-2")).is_err(), "it is made for Linux");
        for tool in ["gone", "../proton/GE-2"] {
            assert!(set_tool(&heroic, games[0].app_id, Some(tool)).is_err());
        }
        let tools: Vec<_> = super::games(&heroic, &mut Vec::new()).unwrap().into_iter().map(|game| game.tool.unwrap()).collect();
        assert_eq!(tools, ["GE-2", "Wine-1", "Linux", "Wine-2"]);
        let saved = |id: &str| read_json(&root.join(format!("GamesConfig/{id}.json"))).unwrap();
        assert_eq!(saved("Fox"), json!({"Fox": {"winePrefix": "/p/fox"}}));
        let bear = json!({"bin": root.join("tools/proton/GE-2/proton"), "name": "GE-2", "type": "proton"});
        assert_eq!(saved("am.1"), json!({"am.1": {"disableUMU": false, "wineVersion": bear}, "version": "v0", "explicit": false}));
        let side = &saved("s1")["s1"]["wineVersion"];
        assert_eq!((&side["lib"], &side["lib32"]), (&json!(""), &json!(root.join("tools/wine/Wine-2/lib"))));
        set_tool(&heroic, games[1].app_id, Some("Wine-1")).unwrap();
        assert_eq!(saved("Fox")["Fox"]["wineVersion"], json!({"name": "Wine-1", "type": "wine"}));
    }

    #[test]
    fn reads_bottles_programs() {
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), "bottles/my-games/bottle.yml", "Name: My Games\nRunner: soda-9\nExternal_Programs:\n  a:\n    name: Fox\n    path: C:\\Fox\\fox.exe\n  b:\n    name: Old\n    path: /x/old.exe\n    removed: true\n  c:\n    name: Two\n    path: /x/1.exe\n  d:\n    name: Two\n    path: /x/2.exe\n");
        let bottles = Launcher::new(Kind::Bottles, "Bottles", "bottles", dir.path().to_owned());
        let games = games(&bottles, &mut Vec::new()).unwrap();
        let names: Vec<_> = games.iter().map(|game| game.name.as_str()).collect();
        assert_eq!(names, ["Fox (My Games)", "Two (My Games)", "Two (My Games)"]);
        assert_eq!(games[0].start, ["bottles-cli", "run", "--bottle=My Games", "--program=Fox"]);
        assert!(games[0].folder.ends_with("my-games/drive_c/Fox"));
        assert!(games[1].start.is_empty() && games[1].app_id != games[2].app_id);
        set_tool(&bottles, games[0].app_id, Some("soda-9")).unwrap();
        assert!(set_tool(&bottles, games[0].app_id, None).is_err(), "there is no default");
        // Stands in for Bottles, which reports success for a runner that it does not have.
        let fake = r#"test "$1 $2" = "edit --bottle=My Games" && test "$3" != --runner=gone && sed -i "s/^Runner:.*/Runner: ${3#--runner=}/" "$0"; exit 0"#;
        let file = dir.path().join("bottles/my-games/bottle.yml");
        let cli = command(&["sh", "-c", fake, file.to_str().unwrap()]);
        set_runner(&bottles, &cli, games[0].app_id, Some("soda-10")).unwrap();
        assert!(set_runner(&bottles, &cli, games[0].app_id, Some("gone")).is_err());
        let games = super::games(&bottles, &mut Vec::new()).unwrap();
        assert!(games.iter().all(|game| game.tool.as_deref() == Some("soda-10")));
    }

    #[test]
    fn changes_only_the_runner_of_one_faugus_game() {
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), "games.json", r#"[{"title": "Fox", "gameid": "fox", "runner": "GE-Proton9-1", "zeta": 1, "alpha": "é"},
            {"gameid": "owl", "title": "Owl", "runner": "Default"}, {"gameid": "nat", "title": "Pine", "runner": "Linux-Native"}]"#);
        let faugus = Launcher::new(Kind::Faugus, "Faugus", "faugus", dir.path().to_owned());
        let list = games(&faugus, &mut Vec::new()).unwrap();
        assert_eq!(list.iter().map(|game| game.tool.as_deref()).collect::<Vec<_>>(), [Some("GE-Proton9-1"), None, Some("Linux-Native")]);
        set_tool(&faugus, list[1].app_id, Some("GE-Proton9-2")).unwrap();
        set_tool(&faugus, list[0].app_id, None).unwrap();
        assert!(set_tool(&faugus, list[2].app_id, None).is_err());
        let saved = fs::read_to_string(dir.path().join("games.json")).unwrap();
        let order: Vec<_> = ["title", "gameid", "runner", "zeta", "alpha"].iter().map(|key| saved.find(key).unwrap()).collect();
        assert!(order.is_sorted() && saved.contains("\"é\""), "{saved}");
        let tools: Vec<_> = games(&faugus, &mut Vec::new()).unwrap().into_iter().map(|game| game.tool).collect();
        assert_eq!(tools, [None, Some("GE-Proton9-2".into()), Some("Linux-Native".into())]);
    }

    #[test]
    fn changes_only_the_proton_of_an_autogen_profile() {
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), "games/fox.json", r#"{"path": "/g/fox.exe", "name": "Fox", "proton": "/old/GE-Proton9-1", "env": {"A": "1"}}"#);
        write(dir.path(), "games/broken.json", "{");
        let autogen = Launcher::new(Kind::ProtonAutogen, "Proton-Autogen", "proton-autogen", dir.path().to_owned());
        let mut problems = Vec::new();
        let game = games(&autogen, &mut problems).unwrap().remove(0);
        assert!(problems.len() == 1 && problems[0].contains("broken.json"), "{problems:?}");
        assert_eq!((game.tool.as_deref(), &game.start[..]), (Some("GE-Proton9-1"), &command(&["proton-autogen", "run", "/g/fox.exe"])[..]));
        set_tool(&autogen, game.app_id, Some("GE-Proton9-2")).unwrap();
        let saved = read_json(&dir.path().join("games/fox.json")).unwrap();
        assert!(saved["proton"].as_str().unwrap().ends_with("/compatibilitytools.d/GE-Proton9-2"));
        assert_eq!(saved["env"]["A"], "1");
    }
}

//! Lutris keeps its games in a database, and the settings of each game in a YAML file.

use std::{
    fs,
    path::{Path, PathBuf},
};

use rusqlite::{Connection, OpenFlags};
use serde_json::{Map, Value, json};

use crate::{
    launcher::{Launcher, lutris_config},
    options,
    proton::{Files, Game, Result, read_or_note},
};

fn database(root: &Path) -> Result<Connection> {
    Ok(Connection::open_with_flags(root.join("pga.db"), OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX)?)
}

fn config_file(root: &Path, name: &str) -> Result<PathBuf> {
    if !proton_core::is_component(name) {
        return Err(format!("not a settings file: {name}").into());
    }
    Ok(lutris_config(root).with_file_name("games").join(format!("{name}.yml")))
}

/// The installed Windows games.
pub fn games(root: &Path, problems: &mut Vec<String>) -> Result<Vec<Game>> {
    if !root.join("pga.db").is_file() {
        return Ok(Vec::new());
    }
    let database = database(root)?;
    let mut query = database.prepare(
        "SELECT id, name, directory, configpath FROM games WHERE installed = 1 AND runner = 'wine' AND configpath IS NOT NULL",
    )?;
    let rows = query.query_map([], |row| {
        Ok((row.get::<_, u32>(0)?, row.get::<_, String>(1)?, row.get::<_, Option<String>>(2)?, row.get::<_, String>(3)?))
    })?;
    let mut games = Vec::new();
    for row in rows {
        let (id, name, directory, config) = row?;
        // One broken settings file must not hide the other games.
        let read = |_: &Path| parse(&fs::read_to_string(config_file(root, &config)?)?);
        if let Some(settings) = read_or_note(Path::new(&config), problems, read) {
            games.push(game(id, name, directory.unwrap_or_default().into(), settings));
        }
    }
    games.sort_by_key(|game| game.name.to_lowercase());
    Ok(games)
}

fn game(app_id: u32, name: String, directory: PathBuf, settings: Value) -> Game {
    let path = |key: &str| settings["game"][key].as_str().filter(|text| !text.is_empty()).map(PathBuf::from);
    let prefix = path("prefix").unwrap_or_else(|| directory.clone());
    let program = path("exe").map(|exe| prefix.join(exe));
    let folder = match &program {
        _ if directory.is_absolute() => directory,
        Some(program) => program.parent().unwrap_or(program).to_owned(),
        None => prefix.clone(),
    };
    Game {
        app_id,
        name,
        tool: settings["wine"]["version"].as_str().map(str::to_owned),
        launch_options: launch_options(&settings),
        folder,
        prefix,
        program,
        settings,
        start: Vec::new(),
        fixed_tool: false,
    }
}

/// The text a setting shows as.
pub fn scalar(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

/// The environment, the command prefix and the arguments of a game, written as in Steam.
pub fn launch_options(settings: &Value) -> Option<String> {
    let env = settings["system"]["env"].as_object().into_iter().flatten();
    let text = options::compose(
        env.map(|(key, value)| (key.as_str(), scalar(value))),
        &scalar(&settings["system"]["prefix_command"]),
        &scalar(&settings["game"]["args"]),
    );
    Some(text).filter(|text| !text.is_empty())
}

/// Puts an edit in the settings that were read, as the file will hold it.
pub fn put(settings: &mut Value, section: &str, key: &str, value: &Value) {
    if !settings[section].is_object() {
        settings[section] = json!({});
    }
    if let Some(map) = settings[section].as_object_mut() {
        match value {
            Value::Null => map.remove(key),
            value => map.insert(key.into(), value.clone()),
        };
    }
}

/// Lutris settings that are on, off, or left to Lutris.
pub const SWITCHES: [(&str, &str, &str); 11] = [
    ("DXVK", "wine", "dxvk"),
    ("VKD3D", "wine", "vkd3d"),
    ("D3D Extras", "wine", "d3d_extras"),
    ("DXVK-NVAPI / DLSS", "wine", "dxvk_nvapi"),
    ("Esync", "wine", "esync"),
    ("Fsync", "wine", "fsync"),
    ("AMD FSR", "wine", "fsr"),
    ("MangoHud", "system", "mangohud"),
    ("GameMode", "system", "gamemode"),
    ("Gamescope", "system", "gamescope"),
    ("Gamescope HDR", "system", "gamescope_hdr"),
];
/// Lutris settings with a text, and an example of each.
pub const TEXTS: [(&str, &str, &str); 4] = [
    ("gamescope_output_resolution", "gamescope_output_res", "2560x1440"),
    ("gamescope_game_resolution", "gamescope_game_res", "1920x1080"),
    ("gamescope_fps_limit", "gamescope_fps_limiter", "60"),
    ("gamescope_flags", "gamescope_flags", "--adaptive-sync"),
];

/// The section and the key of every setting that the app can change.
pub fn setting_keys() -> impl Iterator<Item = (&'static str, &'static str)> {
    let switches = SWITCHES.iter().map(|(_, section, key)| (*section, *key));
    let texts = TEXTS.iter().map(|(_, key, _)| ("system", *key));
    switches.chain(texts).chain([("system", "gamescope_window_mode"), ("wine", "overrides")])
}

type Edit = (&'static str, &'static str, Value);

/// What launch options in Steam's form mean for Lutris.
pub fn launch_option_edits(value: Option<&str>) -> Vec<Edit> {
    let (env, prefix, args) = options::parts(value.unwrap_or_default());
    let env: Map<String, Value> = env.into_iter().map(|(key, value)| (key, value.into())).collect();
    let text = |text: String| if text.is_empty() { Value::Null } else { text.into() };
    vec![
        ("system", "env", if env.is_empty() { Value::Null } else { env.into() }),
        ("system", "prefix_command", text(prefix)),
        ("game", "args", text(args)),
    ]
}

/// Writes settings of one game.
pub fn set(files: &mut Files, launcher: &Launcher, app_id: u32, edits: &[Edit]) -> Result<()> {
    let config: String = database(&launcher.root)?
        .query_row("SELECT configpath FROM games WHERE id = ?1", [app_id], |row| row.get(0))?;
    let path = config_file(&launcher.root, &config)?;
    files.edit_text(&path, |text| {
        edits.iter().try_fold(text.to_owned(), |text, (section, key, value)| edit(&text, section, key, value))
    })
}

fn parse(text: &str) -> Result<Value> {
    Ok(serde_norway::from_str(text)?)
}

/// Changes one key and leaves the rest of the file as it is.
fn edit(text: &str, section: &str, key: &str, value: &Value) -> Result<String> {
    let mut wanted = parse(text)?;
    if wanted.is_null() {
        wanted = json!({});
    }
    if wanted[section][key] == *value {
        return Ok(text.to_owned());
    }
    put(&mut wanted, section, key, value);

    let indent = |line: &str| line.len() - line.trim_start().len();
    let blank = |line: &str| line.trim().is_empty() || line.trim_start().starts_with('#');
    let mut lines: Vec<String> = text.lines().map(str::to_owned).collect();
    let head = lines.iter().position(|line| line.strip_prefix(section).is_some_and(|rest| rest.starts_with(':')));
    let head = head.unwrap_or_else(|| {
        lines.push(format!("{section}:"));
        lines.len() - 1
    });
    let end = (head + 1..lines.len()).find(|&at| !blank(&lines[at]) && indent(&lines[at]) == 0).unwrap_or(lines.len());
    let first = (head + 1..end).find(|&at| !blank(&lines[at]));
    let depth = first.map_or(2, |at| indent(&lines[at]));
    let named = |line: &str| {
        let word = line.trim_start();
        indent(line) == depth
            && [key.to_owned(), format!("'{key}'"), format!("\"{key}\"")]
                .iter()
                .any(|name| word.strip_prefix(name.as_str()).is_some_and(|rest| rest.starts_with(':')))
    };
    // JSON is YAML, and fits on one line whatever the value holds.
    let new = (!value.is_null()).then(|| format!("{}{key}: {value}", " ".repeat(depth)));
    match (head + 1..end).find(|&at| named(&lines[at])) {
        Some(at) => {
            let after = (at + 1..end).find(|&next| {
                let line = &lines[next];
                !blank(line) && indent(line) <= depth && !line.trim_start().starts_with("- ")
            });
            lines.splice(at..after.unwrap_or(end), new);
        }
        None => {
            lines.splice(head + 1..head + 1, new);
        }
    }
    if wanted[section] == json!({}) {
        lines[head] = format!("{section}: {{}}");
    } else if first.is_none() {
        lines[head] = format!("{section}:");
    }
    let result = lines.join("\n") + "\n";
    // A layout this does not understand is refused, not damaged.
    if parse(&result).ok().as_ref() != Some(&wanted) {
        return Err("this game's Lutris settings have an unknown layout".into());
    }
    Ok(result)
}

#[cfg(test)]
pub mod tests {
    use super::*;

    fn set(launcher: &Launcher, app_id: u32, edits: &[Edit]) -> Result<()> {
        let mut files = Files::default();
        super::set(&mut files, launcher, app_id, edits)?;
        files.save()
    }
    use crate::launcher::Kind;

    const CONFIG: &str = "# mine\ngame:\n  exe: drive_c/Game/game.exe\n  prefix: /games/one\nsystem:\n  env:\n    MANGOHUD: '1'\n    NAME: a b\n  prefix_command: gamemoderun\nwine:\n  dxvk: false\n  overrides:\n    winhttp: n,b\n  version: GE-Proton9-5\nx: |\n  wine:\n    dxvk: true\n";

    #[test]
    fn reads_a_game() {
        let game = game(3, "One".into(), "/games/one".into(), parse(CONFIG).unwrap());
        assert_eq!(game.tool.as_deref(), Some("GE-Proton9-5"));
        assert_eq!(game.program.unwrap(), Path::new("/games/one/drive_c/Game/game.exe"));
        assert_eq!(game.launch_options.as_deref(), Some("MANGOHUD=1 NAME=\"a b\" gamemoderun %command%"));
    }

    #[test]
    fn edits_one_key_and_keeps_the_rest() {
        let text = edit(CONFIG, "wine", "version", &json!("GE-Proton10-1")).unwrap();
        assert_eq!(text, CONFIG.replace("GE-Proton9-5", "\"GE-Proton10-1\""));
        let text = edit(CONFIG, "system", "env", &json!({"A": "x: #y"})).unwrap();
        assert!(!text.contains("MANGOHUD") && text.contains("prefix_command: gamemoderun"));
        assert_eq!(parse(&text).unwrap()["system"]["env"]["A"], "x: #y");
        let text = edit(CONFIG, "wine", "dxvk", &Value::Null).unwrap();
        assert_eq!(text, CONFIG.replacen("  dxvk: false\n", "", 1));
        for start in ["", "wine: {}\n", "wine:\n", "game:\n  exe: a\n"] {
            let on = edit(start, "wine", "esync", &json!(true)).unwrap();
            assert_eq!(parse(&on).unwrap()["wine"]["esync"], true);
            assert_eq!(parse(&edit(&on, "wine", "esync", &Value::Null).unwrap()).unwrap()["wine"], json!({}));
        }
        assert!(edit("wine: {dxvk: true}\n", "wine", "esync", &json!(true)).is_err());
    }

    /// A Lutris folder with one game that names a version that is not installed.
    pub fn library(root: &Path) {
        fs::create_dir_all(root.join("games")).unwrap();
        fs::write(root.join("games/one-1.yml"), CONFIG).unwrap();
        let database = Connection::open(root.join("pga.db")).unwrap();
        database
            .execute_batch(
                "CREATE TABLE games (id INTEGER PRIMARY KEY, name TEXT, slug TEXT, runner TEXT, directory TEXT, installed INTEGER, configpath TEXT);
                 INSERT INTO games VALUES (1, 'One', 'one', 'wine', '/games/one', 1, 'one-1');
                 INSERT INTO games VALUES (2, 'Native', 'native', 'linux', '', 1, 'native-1');
                 INSERT INTO games VALUES (3, 'Gone', 'gone', 'wine', '', 0, 'gone-1');",
            )
            .unwrap();
    }

    #[test]
    fn reads_and_writes_a_library() {
        let home = tempfile::tempdir().unwrap();
        // The Flatpak layout does not depend on this computer's environment.
        let root = home.path().join(".var/app/net.lutris.Lutris/data/lutris");
        library(&root);
        let launcher = Launcher::new(Kind::Lutris, "Lutris", "lutris-flatpak", root.clone());
        assert_eq!(games(&root, &mut Vec::new()).unwrap().iter().map(|game| game.app_id).collect::<Vec<_>>(), [1]);
        set(&launcher, 1, &launch_option_edits(Some("A=1 B=\"x y\" gamescope -f -- %command% -novid"))).unwrap();
        let game = games(&root, &mut Vec::new()).unwrap().remove(0);
        assert_eq!(game.launch_options.as_deref(), Some("A=1 B=\"x y\" gamescope -f -- %command% -novid"));
        set(&launcher, 1, &launch_option_edits(None)).unwrap();
        assert_eq!(games(&root, &mut Vec::new()).unwrap()[0].launch_options, None);
        assert!(root.join("games/one-1.yml.proton-manager.bak").exists());
    }
}

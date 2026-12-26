//! The setups each game had before its last changes, so that the user can go back to one.

use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    process::Command,
};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{
    help::Setup,
    launcher::{Kind, Launcher, xdg},
    lutris,
    proton::{self, Change, Game, Result},
    store,
};

/// Older setups of a game are forgotten.
const KEEP: usize = 10;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Snapshot {
    /// Local time, as it is shown.
    #[serde(default)]
    pub time: String,
    #[serde(flatten)]
    pub setup: Setup,
    /// Section, key and value of the Lutris settings that the app can change.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub settings: Vec<(String, String, Value)>,
}

type History = BTreeMap<String, Vec<Snapshot>>;

impl Snapshot {
    pub fn of(launcher: &Launcher, game: &Game, time: &str) -> Self {
        let keys = lutris::setting_keys().filter(|_| launcher.kind == Kind::Lutris);
        let settings = keys.map(|(section, key)| (section.into(), key.into(), game.settings[section][key].clone()));
        Self {
            time: time.into(),
            setup: Setup { tool: game.tool.clone(), options: game.launch_options.clone() },
            settings: settings.filter(|(_, _, value): &(_, _, Value)| !value.is_null()).collect(),
        }
    }

    fn same_setup(&self, other: &Self) -> bool {
        (&self.setup, &self.settings) == (&other.setup, &other.settings)
    }

    /// The edits that bring this setup back; none when the game has it now.
    pub fn changes(&self, launcher: &Launcher, game: &Game) -> Vec<Change> {
        let mut changes = Vec::new();
        if !game.fixed_tool && game.tool != self.setup.tool {
            changes.push(Change::Tool(game.app_id, self.setup.tool.clone()));
        }
        if game.launch_options != self.setup.options {
            changes.push(Change::LaunchOptions(game.app_id, self.setup.options.clone()));
        }
        for (section, key) in lutris::setting_keys().filter(|_| launcher.kind == Kind::Lutris) {
            let old = self.settings.iter().find(|(s, k, _)| s == section && k == key);
            let old = old.map_or(Value::Null, |(_, _, value)| value.clone());
            if game.settings[section][key] != old {
                changes.push(Change::Setting(game.app_id, section, key, old));
            }
        }
        changes
    }
}

fn file() -> Result<PathBuf> {
    Ok(xdg("XDG_CONFIG_HOME", ".config").ok_or("no home folder")?.join("proton-manager/history.json"))
}

pub fn key(launcher: &Launcher, app_id: u32) -> String {
    format!("{}/{app_id}", launcher.id)
}

/// The earlier setups of a game, the newest first.
pub fn snapshots(launcher: &Launcher, app_id: u32) -> Result<Vec<Snapshot>> {
    let (mut history, problem) = store::load::<History>(&file()?);
    match problem {
        Some(problem) => Err(problem.into()),
        None => Ok(history.remove(&key(launcher, app_id)).into_iter().flatten().rev().collect()),
    }
}

/// Applies changes, and first remembers the setup of the games they touch. Nothing changes when that fails.
pub fn apply(changes: Vec<(Launcher, Change)>, launchers: &[Launcher]) -> Result<()> {
    apply_in(&file()?, changes, launchers)
}

fn apply_in(file: &Path, changes: Vec<(Launcher, Change)>, launchers: &[Launcher]) -> Result<()> {
    let problem = record(file, &changes, &now()).map_err(|e| format!("the setup before it could not be kept: {e}"))?;
    proton::apply(changes, launchers)?;
    match problem {
        Some(problem) => Err(format!("the change was saved, but the earlier setups are lost: {problem}").into()),
        None => Ok(()),
    }
}

pub fn now() -> String {
    let time = Command::new("date").arg("+%Y-%m-%d %H:%M").output();
    time.map(|time| String::from_utf8_lossy(&time.stdout).trim().to_owned()).unwrap_or_default()
}

/// Returns what was wrong with a damaged history, which a new one replaces.
fn record(path: &Path, changes: &[(Launcher, Change)], time: &str) -> Result<Option<String>> {
    let (mut history, problem) = store::load::<History>(path);
    let before = history.clone();
    let mut read: Vec<(&Launcher, Vec<Game>)> = Vec::new();
    for (launcher, change) in changes {
        let (Change::Tool(id, _) | Change::LaunchOptions(id, _) | Change::Setting(id, ..)) = change else {
            continue;
        };
        if !read.iter().any(|(known, _)| *known == launcher) {
            read.push((launcher, proton::library(launcher)?));
        }
        let games = read.iter().filter(|(known, _)| *known == launcher).flat_map(|(_, games)| games);
        for game in games.filter(|game| game.app_id == *id) {
            let list = history.entry(key(launcher, *id)).or_default();
            let snapshot = Snapshot::of(launcher, game, time);
            if !list.last().is_some_and(|last| last.same_setup(&snapshot)) {
                list.push(snapshot);
                list.drain(..list.len().saturating_sub(KEEP));
            }
        }
    }
    if history != before {
        store::save(path, &history)?;
    }
    Ok(problem)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    #[test]
    fn a_game_can_go_back_to_the_setup_before_a_change() {
        let dir = tempfile::tempdir().unwrap();
        let (root, path) = (dir.path().join("faugus"), dir.path().join("history.json"));
        fs::create_dir(&root).unwrap();
        fs::write(root.join("games.json"), r#"[{"title": "Fox", "gameid": "fox", "runner": "one"}]"#).unwrap();
        let faugus = Launcher::new(Kind::Faugus, "Faugus", "faugus", root);
        let game = || proton::library(&faugus).unwrap().remove(0);
        let id = game().app_id;
        let set = |tool: &str| {
            let changes = vec![(faugus.clone(), Change::Tool(id, Some(tool.into())))];
            record(&path, &changes, tool).unwrap();
            proton::apply(changes, &[]).unwrap();
        };
        set("two");
        set("two");
        let list = || store::load::<History>(&path).0.remove(&key(&faugus, id)).unwrap();
        assert_eq!(list().iter().map(|old| old.setup.tool.as_deref().unwrap()).collect::<Vec<_>>(), ["one", "two"]);
        assert_eq!(list()[0].changes(&faugus, &game()), [Change::Tool(id, Some("one".into()))]);
        assert!(list()[1].changes(&faugus, &game()).is_empty());
        (0..KEEP).for_each(|nth| set(&nth.to_string()));
        assert_eq!(list().len(), KEEP);
    }

    #[test]
    fn nothing_changes_while_the_old_setup_cannot_be_kept() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("games.json"), r#"[{"title": "Fox", "gameid": "fox", "runner": "one"}]"#).unwrap();
        let faugus = Launcher::new(Kind::Faugus, "Faugus", "faugus", dir.path().to_owned());
        let game = || proton::library(&faugus).unwrap().remove(0);
        let set = |history: &Path| {
            apply_in(history, vec![(faugus.clone(), Change::Tool(game().app_id, Some("two".into())))], &[]).map_err(|e| e.to_string())
        };
        fs::write(dir.path().join("file"), "").unwrap();
        assert!(set(&dir.path().join("file/history.json")).is_err());
        assert_eq!(game().tool.as_deref(), Some("one"));

        // A damaged history is reported, and does not stop edits for good.
        let history = dir.path().join("history.json");
        fs::write(&history, "{").unwrap();
        assert!(set(&history).unwrap_err().contains("history.json.damaged"));
        assert_eq!(game().tool.as_deref(), Some("two"));
        assert_eq!(set(&history), Ok(()));
    }

    #[test]
    fn lutris_settings_come_back_too() {
        let lutris = Launcher::new(Kind::Lutris, "Lutris", "lutris", "/none".into());
        let mut game = Game { settings: serde_json::json!({"wine": {"dxvk": false}}), ..Default::default() };
        let old = Snapshot::of(&lutris, &game, "");
        game.settings = serde_json::json!({"wine": {"dxvk": true, "esync": true}});
        let changes = old.changes(&lutris, &game);
        assert_eq!(changes, [Change::Setting(0, "wine", "dxvk", false.into()), Change::Setting(0, "wine", "esync", Value::Null)]);
    }
}

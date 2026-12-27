//! Setups of a game that the user gave a name, to switch between and to share as a JSON file.

use std::{
    collections::BTreeMap,
    fs,
    io::Read as _,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{
    history::{Snapshot, key},
    launcher::{Launcher, xdg},
    lutris,
    proton::Result,
    store,
};

/// No name is longer, and no shared file is larger.
const NAME: usize = 60;
const SIZE: u64 = 1 << 20;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Profile {
    pub name: String,
    #[serde(flatten)]
    pub snapshot: Snapshot,
}

impl Profile {
    /// Everything the profile sets, so that a shared one can be read before it is used.
    pub fn lines(&self) -> Vec<String> {
        let setup = &self.snapshot.setup;
        let own = [&setup.tool, &setup.options].into_iter().flatten().cloned();
        let settings = self.snapshot.settings.iter().map(|(_, key, value)| match value {
            Value::String(text) => format!("{key}: {text}"),
            value => format!("{key}: {value}"),
        });
        own.chain(settings).collect()
    }
}

type Profiles = BTreeMap<String, Vec<Profile>>;

fn file() -> Result<PathBuf> {
    Ok(xdg("XDG_CONFIG_HOME", ".config").ok_or("no home folder")?.join("proton-manager/profiles.json"))
}

fn load(path: &Path) -> Result<Profiles> {
    let (all, problem) = store::load(path);
    // The user made these by hand, so a file that cannot be read is never replaced.
    problem.map_or(Ok(all), |problem| Err(problem.into()))
}

pub fn list(launcher: &Launcher, app_id: u32) -> Result<Vec<Profile>> {
    Ok(load(&file()?)?.remove(&key(launcher, app_id)).unwrap_or_default())
}

pub enum Edit {
    /// Adds a profile, or replaces the one with its name.
    Save(Profile),
    Rename(String, String),
    Duplicate(String),
    Remove(String),
    /// Adds profiles, with new names for those that are taken.
    Import(Vec<Profile>),
}

/// Edits the profiles of a game and returns them.
pub fn edit(launcher: &Launcher, app_id: u32, edit: Edit) -> Result<Vec<Profile>> {
    edit_in(&file()?, key(launcher, app_id), edit)
}

fn edit_in(path: &Path, key: String, edit: Edit) -> Result<Vec<Profile>> {
    let mut all = load(path)?;
    let mut list = all.remove(&key).unwrap_or_default();
    change(&mut list, edit)?;
    if !list.is_empty() {
        all.insert(key, list.clone());
    }
    store::save(path, &all)?;
    Ok(list)
}

fn change(list: &mut Vec<Profile>, edit: Edit) -> Result<()> {
    let place = |list: &[Profile], name: &str| list.iter().position(|profile| profile.name == name).ok_or_else(|| format!("no profile {name}"));
    match edit {
        Edit::Save(mut profile) => {
            profile.name = valid_name(&profile.name)?;
            match place(list, &profile.name) {
                Ok(at) => list[at] = profile,
                Err(_) => list.push(profile),
            }
        }
        Edit::Rename(old, new) => {
            let (at, new) = (place(list, &old)?, valid_name(&new)?);
            if place(list, &new).is_ok_and(|other| other != at) {
                return Err(format!("there is already a profile {new}").into());
            }
            list[at].name = new;
        }
        Edit::Duplicate(name) => {
            let at = place(list, &name)?;
            let copy = Profile { name: free_name(list, &name), ..list[at].clone() };
            list.insert(at + 1, copy);
        }
        Edit::Remove(name) => drop(list.remove(place(list, &name)?)),
        Edit::Import(new) => {
            for mut profile in new {
                profile.name = valid_name(&profile.name)?;
                let name = free_name(list, &profile.name);
                list.push(Profile { name, ..profile });
            }
        }
    }
    Ok(())
}

fn valid_name(name: &str) -> Result<String> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > NAME || name.chars().any(char::is_control) {
        return Err(format!("a name needs 1 to {NAME} characters").into());
    }
    Ok(name.to_owned())
}

fn free_name(list: &[Profile], name: &str) -> String {
    let taken = |name: &str| list.iter().any(|profile| profile.name == name);
    if !taken(name) {
        return name.to_owned();
    }
    (2..)
        .find_map(|number| {
            let suffix = format!(" {number}");
            let room = NAME.saturating_sub(suffix.chars().count());
            let head: String = name.chars().take(room).collect();
            let candidate = format!("{}{suffix}", head.trim_end());
            (!taken(&candidate)).then_some(candidate)
        })
        .expect("numbers do not end")
}

pub fn export(path: &Path, profiles: &[Profile]) -> Result<()> {
    store::save(path, &profiles)
}

/// Reads a file that can come from anyone: its text ends in the files of a launcher and in a command.
pub fn import(path: &Path) -> Result<Vec<Profile>> {
    let mut text = String::new();
    fs::File::open(path)?.take(SIZE + 1).read_to_string(&mut text)?;
    if text.len() as u64 > SIZE {
        return Err("the file is too large".into());
    }
    let mut all: Vec<Profile> = serde_json::from_str(&text)?;
    for profile in &mut all {
        profile.name = valid_name(&profile.name)?;
        // Only what this app would write itself, so that `lines` tells all of it.
        profile.snapshot.settings.retain(|(section, key, value)| {
            let known = lutris::setting_keys().any(|known| known == (section, key));
            known && (key == "overrides" || !(value.is_array() || value.is_object()))
        });
        if profile.lines().iter().any(|line| line.chars().any(char::is_control)) {
            return Err(format!("{} has control characters", profile.name).into());
        }
    }
    Ok(all)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn profile(name: &str, options: &str) -> Profile {
        serde_json::from_value(serde_json::json!({"name": name, "time": "", "tool": "GE-Proton10-1", "options": options})).unwrap()
    }

    #[test]
    fn profiles_are_saved_renamed_copied_and_removed() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("profiles.json");
        let names = |edit| edit_in(&path, "steam/1".into(), edit).map(|list| list.into_iter().map(|p| p.name).collect::<Vec<_>>());
        assert_eq!(names(Edit::Save(profile(" HDR ", "a"))).unwrap(), ["HDR"]);
        assert_eq!(names(Edit::Save(profile("HDR", "b"))).unwrap(), ["HDR"]);
        assert_eq!(load(&path).unwrap()["steam/1"][0].snapshot.setup.options.as_deref(), Some("b"));
        assert_eq!(names(Edit::Duplicate("HDR".into())).unwrap(), ["HDR", "HDR 2"]);
        assert!(names(Edit::Rename("HDR 2".into(), "HDR".into())).unwrap_err().to_string().contains("already"));
        assert!(names(Edit::Rename("HDR 2".into(), "  ".into())).is_err());
        assert_eq!(names(Edit::Rename("HDR 2".into(), "Battery".into())).unwrap(), ["HDR", "Battery"]);
        assert_eq!(names(Edit::Remove("HDR".into())).unwrap(), ["Battery"]);
        assert_eq!(names(Edit::Import(vec![profile("Battery", "c"), profile("New", "")])).unwrap(), ["Battery", "Battery 2", "New"]);
        // A damaged file is not replaced.
        fs::write(&path, "{").unwrap();
        assert!(names(Edit::Save(profile("x", ""))).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), "{");
    }

    #[test]
    fn copied_names_stay_within_the_limit() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("profiles.json");
        let names = |edit| edit_in(&path, "steam/1".into(), edit).map(|list| list.into_iter().map(|p| p.name).collect::<Vec<_>>());
        let long = "a".repeat(NAME);
        assert_eq!(names(Edit::Save(profile(&long, ""))).unwrap(), [long.clone()]);
        let copied = names(Edit::Duplicate(long.clone())).unwrap();
        assert_eq!(copied, [long, format!("{} 2", "a".repeat(NAME - 2))]);
        assert!(copied.iter().all(|name| name.chars().count() <= NAME));
    }

    #[test]
    fn imported_names_are_checked() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("profiles.json");
        let names = |edit| edit_in(&path, "steam/1".into(), edit).map(|list| list.into_iter().map(|p| p.name).collect::<Vec<_>>());
        assert!(names(Edit::Import(vec![profile("", "x")])).is_err());
        assert!(names(Edit::Import(vec![profile(&"b".repeat(NAME + 1), "x")])).is_err());
    }

    #[test]
    fn a_shared_file_is_read_with_care() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("shared.json");
        let all = [profile("HDR", "PROTON_ENABLE_HDR=1 %command%")];
        export(&path, &all).unwrap();
        assert_eq!(import(&path).unwrap(), all);
        assert_eq!(all[0].lines(), ["GE-Proton10-1", "PROTON_ENABLE_HDR=1 %command%"]);

        let put = |text: &str| fs::write(&path, text).unwrap();
        put(r#"[{"name":"a","time":"","tool":null,"options":null,"settings":[["wine","dxvk",false],["system","prelaunch_command","rm -r x"],["wine","esync",["x"]]]}]"#);
        assert_eq!(import(&path).unwrap()[0].lines(), ["dxvk: false"]);
        for bad in [r#"[{"name":"","tool":null,"options":null}]"#, r#"[{"name":"a","time":"","tool":null,"options":"a\nb"}]"#, "{}", "x"] {
            put(bad);
            assert!(import(&path).is_err(), "{bad}");
        }
        put(&format!("[{}]", " ".repeat(SIZE as usize)));
        assert!(import(&path).unwrap_err().to_string().contains("large"));
    }
}

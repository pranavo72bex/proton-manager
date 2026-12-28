//! Profiles of lsfg-vk 2, the Vulkan layer for Lossless Scaling's frame generation.

use std::{
    fs,
    path::{Path, PathBuf},
};

use toml_edit::{ArrayOfTables, DocumentMut, Item, Table, value};

use crate::{launcher::Launcher, options, proton::{Result, save}};

const PROFILE: &str = "LSFGVK_PROFILE";
const DISABLE: &str = "DISABLE_LSFGVK";

#[derive(Clone, Debug, PartialEq)]
pub struct Profile {
    pub name: String,
    /// The programs that use it without being told.
    pub programs: Vec<String>,
    pub multiplier: i64,
    pub flow_scale: f64,
    pub performance: bool,
}

/// Which profile a game uses.
#[derive(Clone, Debug, PartialEq)]
pub enum Choice {
    /// The one that names the game's program.
    Automatic,
    Profile(String),
    Off,
}

pub fn choice(launch_options: &str) -> Choice {
    if options::variable(launch_options, DISABLE).is_some_and(|value| !value.is_empty() && value != "0") {
        return Choice::Off;
    }
    options::variable(launch_options, PROFILE).filter(|name| !name.is_empty()).map_or(Choice::Automatic, Choice::Profile)
}

pub fn choose(launch_options: &str, choice: &Choice) -> String {
    let profile = if let Choice::Profile(name) = choice { Some(name.as_str()) } else { None };
    let text = options::set_variable(launch_options, PROFILE, profile);
    options::set_variable(&text, DISABLE, (*choice == Choice::Off).then_some("1"))
}

/// The Flatpak app a launcher runs in, which has its own settings folder.
fn flatpak(launcher: &Launcher) -> Option<&'static str> {
    match launcher.id {
        "steam-flatpak" => Some("com.valvesoftware.Steam"),
        "lutris-flatpak" => Some("net.lutris.Lutris"),
        _ => None,
    }
}

pub fn config_path(launcher: &Launcher) -> Option<PathBuf> {
    let home = std::env::home_dir()?;
    let base = match flatpak(launcher) {
        Some(app) => home.join(".var/app").join(app).join("config"),
        None => crate::launcher::xdg("XDG_CONFIG_HOME", ".config")?,
    };
    Some(base.join("lsfg-vk/conf.toml"))
}

/// True when games of this launcher load the layer.
pub fn is_installed(launcher: &Launcher) -> bool {
    let data = std::env::home_dir().unwrap_or_default().join(".local/share");
    if flatpak(launcher).is_some() {
        let runtime = "flatpak/runtime/org.freedesktop.Platform.VulkanLayer.lsfgvk";
        return [Path::new("/var/lib"), &data].iter().any(|base| base.join(runtime).is_dir());
    }
    let layers = [Path::new("/usr/share"), Path::new("/usr/local/share"), Path::new("/etc"), &data];
    layers.iter().filter_map(|base| fs::read_dir(base.join("vulkan/implicit_layer.d")).ok()).flatten().flatten().any(|file| {
        let name = file.file_name().to_string_lossy().to_lowercase();
        name.starts_with("vklayer_lsfgvk") && name.ends_with(".json")
    })
}

fn document(text: &str) -> Result<DocumentMut> {
    let mut document: DocumentMut = text.parse()?;
    if document.is_empty() {
        document["version"] = value(2);
    }
    if document.get("version").and_then(Item::as_integer) != Some(2) {
        return Err("only the settings of lsfg-vk 2 can be changed".into());
    }
    if document.get("profile").is_some_and(|item| !item.is_array_of_tables()) {
        return Err("the lsfg-vk settings have an unknown layout".into());
    }
    Ok(document)
}

pub fn load(path: &Path) -> Result<Vec<Profile>> {
    match fs::read_to_string(path) {
        Ok(text) => profiles(&text),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(e.into()),
    }
}

fn profiles(text: &str) -> Result<Vec<Profile>> {
    let document = document(text)?;
    let tables = document.get("profile").and_then(Item::as_array_of_tables);
    let read = |table: &Table| {
        let programs = match table.get("active_in") {
            Some(item) if item.is_str() => item.as_str().map(str::to_owned).into_iter().collect(),
            Some(item) => item.as_array().into_iter().flatten().filter_map(|item| Some(item.as_str()?.to_owned())).collect(),
            None => Vec::new(),
        };
        let scale = table.get("flow_scale");
        Some(Profile {
            name: table.get("name")?.as_str()?.to_owned(),
            programs,
            multiplier: table.get("multiplier").and_then(Item::as_integer).unwrap_or(2),
            flow_scale: scale.and_then(|item| item.as_float().or(item.as_integer().map(|n| n as f64))).unwrap_or(1.0),
            performance: table.get("performance_mode").and_then(Item::as_bool).unwrap_or(false),
        })
    };
    Ok(tables.into_iter().flatten().filter_map(read).collect())
}

fn is_name(name: &str) -> bool {
    !name.trim().is_empty() && name.len() <= 160 && !name.chars().any(char::is_control)
}

/// A profile name for a game.
pub fn name_for(game: &str) -> String {
    let name: String = game.chars().filter(|c| !c.is_control()).collect();
    let name = name[..name.floor_char_boundary(160)].trim();
    if name.is_empty() { "Game".into() } else { name.into() }
}

/// Adds a profile, or changes the one with its name; other keys stay as they are.
fn with_profile(text: &str, profile: &Profile) -> Result<String> {
    if !is_name(&profile.name) || !(2..=4).contains(&profile.multiplier) || !(0.1..=1.0).contains(&profile.flow_scale) {
        return Err("these profile settings are not valid".into());
    }
    let mut document = document(text)?;
    let tables = document.entry("profile").or_insert(Item::ArrayOfTables(ArrayOfTables::new()));
    let tables = tables.as_array_of_tables_mut().ok_or("the lsfg-vk settings have an unknown layout")?;
    let named = |table: &Table| table.get("name").and_then(Item::as_str) == Some(&profile.name);
    if !tables.iter().any(named) {
        let mut table = Table::new();
        table["name"] = value(&profile.name);
        table["active_in"] = value(profile.programs.iter().collect::<toml_edit::Array>());
        tables.push(table);
    }
    for table in tables.iter_mut().filter(|table| named(table)) {
        table["multiplier"] = value(profile.multiplier);
        table["flow_scale"] = value((profile.flow_scale * 100.).round() / 100.);
        table["performance_mode"] = value(profile.performance);
    }
    Ok(document.to_string())
}

pub fn store(path: &Path, profile: &Profile) -> Result<()> {
    let text = match fs::read_to_string(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            fs::create_dir_all(path.parent().unwrap_or(path))?;
            fs::write(path, "")?;
            String::new()
        }
        text => text?,
    };
    save(path, with_profile(&text, profile)?.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    const CONFIG: &str = "version = 2\n\n[global]\nallow_fp16 = true # keep\n\n[[profile]]\nname = 'One'\nactive_in = 'one.exe'\ngpu = 'X'\nmultiplier = 3\nflow_scale = 1\npacing = 'none'\n";

    #[test]
    fn profiles_are_read_changed_and_added() {
        let mut one = profiles(CONFIG).unwrap().remove(0);
        assert_eq!((one.programs.as_slice(), one.multiplier, one.flow_scale), (&["one.exe".to_owned()][..], 3, 1.0));
        one.multiplier = 4;
        one.flow_scale = 0.75;
        let text = with_profile(CONFIG, &one).unwrap();
        assert!(text.contains("# keep") && text.contains("gpu = 'X'") && text.contains("flow_scale = 0.75"));
        let two = Profile { name: "Two \"2\"".into(), programs: vec!["two.exe".into()], ..one.clone() };
        assert_eq!(profiles(&with_profile(&text, &two).unwrap()).unwrap(), [one, two.clone()]);
        assert_eq!(profiles(&with_profile("", &two).unwrap()).unwrap(), std::slice::from_ref(&two));
        assert!(with_profile("version = 1\n", &two).is_err());
        assert!(with_profile("", &Profile { name: "a\nb".into(), ..two }).is_err());
    }

    #[test]
    fn a_game_has_one_choice() {
        let named = Choice::Profile("My game".into());
        let text = choose("mangohud %command%", &named);
        assert_eq!(choice(&text), named);
        let off = choose(&text, &Choice::Off);
        assert_eq!((choice(&off), off.contains(PROFILE)), (Choice::Off, false));
        assert_eq!(choose(&off, &Choice::Automatic), "mangohud %command%");
    }
}

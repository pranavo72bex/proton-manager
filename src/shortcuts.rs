//! Steam's shortcuts.vdf: the non-Steam games of a profile, in binary VDF.

use std::path::{Path, PathBuf};

use crate::proton::{Game, Result};

#[derive(Clone, Debug, PartialEq)]
enum Value {
    Map(Vec<(Vec<u8>, Value)>),
    Text(Vec<u8>),
    /// A type this app does not use, kept as it is.
    Other(u8, Vec<u8>),
}

const END: u8 = 8;
const BROKEN: &str = "Steam's shortcuts file is not readable";

fn take<'a>(bytes: &mut &'a [u8], count: usize) -> Result<&'a [u8]> {
    let (head, rest) = bytes.split_at_checked(count).ok_or(BROKEN)?;
    *bytes = rest;
    Ok(head)
}

fn text(bytes: &mut &[u8]) -> Result<Vec<u8>> {
    let end = bytes.iter().position(|b| *b == 0).ok_or(BROKEN)?;
    let text = take(bytes, end)?.to_vec();
    take(bytes, 1)?;
    Ok(text)
}

fn read_map(bytes: &mut &[u8], depth: u8) -> Result<Vec<(Vec<u8>, Value)>> {
    if depth > 16 {
        return Err(BROKEN.into());
    }
    let mut map = Vec::new();
    loop {
        let kind = take(bytes, 1)?[0];
        if kind == END {
            return Ok(map);
        }
        let key = text(bytes)?;
        let value = match kind {
            0 => Value::Map(read_map(bytes, depth + 1)?),
            1 => Value::Text(text(bytes)?),
            2..=4 | 6 => Value::Other(kind, take(bytes, 4)?.to_vec()),
            7 | 10 => Value::Other(kind, take(bytes, 8)?.to_vec()),
            _ => return Err(BROKEN.into()),
        };
        map.push((key, value));
    }
}

fn write_map(map: &[(Vec<u8>, Value)], out: &mut Vec<u8>) {
    for (key, value) in map {
        out.push(match value {
            Value::Map(_) => 0,
            Value::Text(_) => 1,
            Value::Other(kind, _) => *kind,
        });
        out.extend(key);
        out.push(0);
        match value {
            Value::Map(map) => write_map(map, out),
            Value::Text(text) => {
                out.extend(text);
                out.push(0);
            }
            Value::Other(_, bytes) => out.extend(bytes),
        }
    }
    out.push(END);
}

/// The fields of each shortcut.
fn shortcuts(file: &mut [(Vec<u8>, Value)]) -> impl Iterator<Item = &mut Vec<(Vec<u8>, Value)>> {
    file.iter_mut()
        .filter(|(key, _)| key.eq_ignore_ascii_case(b"shortcuts"))
        .filter_map(|(_, value)| if let Value::Map(map) = value { Some(map) } else { None })
        .flatten()
        .filter_map(|(_, value)| if let Value::Map(map) = value { Some(map) } else { None })
}

// The case of the keys differs between Steam versions.
fn field<'a>(map: &'a mut [(Vec<u8>, Value)], name: &str) -> Option<&'a mut Value> {
    map.iter_mut().find(|(key, _)| key.eq_ignore_ascii_case(name.as_bytes())).map(|(_, value)| value)
}

fn string(map: &mut [(Vec<u8>, Value)], name: &str) -> String {
    match field(map, name) {
        Some(Value::Text(text)) => String::from_utf8_lossy(text).into_owned(),
        _ => String::new(),
    }
}

fn app_id(map: &mut [(Vec<u8>, Value)]) -> Option<u32> {
    match field(map, "appid")? {
        Value::Other(2, bytes) => Some(u32::from_le_bytes(bytes.as_slice().try_into().ok()?)),
        _ => None,
    }
}

/// Steam gives shortcuts ids that no store game has.
pub fn is_shortcut(app_id: u32) -> bool {
    app_id & 0x8000_0000 != 0
}

/// The non-Steam games in a shortcuts file. The caller adds the tools.
pub fn games(mut bytes: &[u8], root: &Path) -> Result<Vec<Game>> {
    let mut file = read_map(&mut bytes, 0)?;
    let games = shortcuts(&mut file).filter_map(|map| {
        let app_id = app_id(map).filter(|id| is_shortcut(*id))?;
        let path = |text: String| PathBuf::from(text.trim().trim_matches('"'));
        let program = path(string(map, "Exe"));
        let start = path(string(map, "StartDir"));
        Some(Game {
            app_id,
            name: string(map, "AppName"),
            tool: None,
            launch_options: Some(string(map, "LaunchOptions")).filter(|text| !text.is_empty()),
            folder: if start.is_absolute() { start } else { program.parent()?.to_owned() },
            prefix: root.join(format!("steamapps/compatdata/{app_id}")),
            program: Some(program),
            settings: serde_json::Value::Null,
            start: Vec::new(),
            fixed_tool: false,
        })
    });
    Ok(games.collect())
}

/// The file with other launch options for one game.
pub fn set_launch_options(mut bytes: &[u8], id: u32, value: Option<&str>) -> Result<Vec<u8>> {
    let mut file = read_map(&mut bytes, 0)?;
    let value = value.unwrap_or_default().trim();
    if value.contains(['\0', '\n', '\r']) {
        return Err("launch options hold a line break".into());
    }
    let value = Value::Text(value.into());
    let game = shortcuts(&mut file).find_map(|map| (app_id(map) == Some(id)).then_some(map));
    let game = game.ok_or("the game is no longer in Steam's shortcuts")?;
    match field(game, "LaunchOptions") {
        Some(old) => *old = value,
        None => game.push((b"LaunchOptions".to_vec(), value)),
    }
    let mut out = Vec::new();
    write_map(&file, &mut out);
    out.extend(bytes);
    Ok(out)
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn sample(id: u32, program: &str) -> Vec<u8> {
        let text = |key: &str, value: &str| (key.into(), Value::Text(value.into()));
        let game = vec![
            ("appid".into(), Value::Other(2, id.to_le_bytes().to_vec())),
            text("AppName", "My Game"),
            text("Exe", &format!("\"{program}\"")),
            text("StartDir", ""),
            text("LaunchOptions", "mangohud %command%"),
            ("tags".into(), Value::Map(vec![text("0", "favorite")])),
        ];
        let games = Value::Map(vec![("0".into(), Value::Map(game))]);
        let mut out = Vec::new();
        write_map(&[("shortcuts".into(), games)], &mut out);
        out
    }

    #[test]
    fn reads_and_edits_shortcuts() {
        let id = 0x9000_0001;
        let bytes = sample(id, "/games/my game/a.exe");
        assert!(bytes.starts_with(b"\0shortcuts\0\x000\0\x02appid\0"));
        let games = super::games(&bytes, Path::new("/steam")).unwrap();
        assert_eq!(games[0].name, "My Game");
        assert_eq!(games[0].folder, Path::new("/games/my game"));
        let changed = set_launch_options(&bytes, id, Some("A=1 %command%")).unwrap();
        assert_eq!(super::games(&changed, Path::new("/")).unwrap()[0].launch_options.as_deref(), Some("A=1 %command%"));
        // Everything else stays byte for byte.
        assert_eq!(set_launch_options(&changed, id, Some("mangohud %command%")).unwrap(), bytes);
        assert!(set_launch_options(&bytes, 7, None).is_err());
        for cut in 0..bytes.len() {
            assert!(super::games(&bytes[..cut], Path::new("/")).is_err());
        }
    }
}

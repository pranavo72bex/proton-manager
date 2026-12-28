//! How well games run for other people: ratings of ProtonDB and the anti-cheat list
//! of Are We Anti-Cheat Yet. Only used when the user turns it on, because the ratings
//! are asked for one game at a time.

use std::{
    collections::HashMap,
    fs,
    path::Path,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use serde_json::Value;

use crate::proton::{self, Net, Result};

const ANTI_CHEAT: &str = "https://raw.githubusercontent.com/AreWeAntiCheatYet/AreWeAntiCheatYet/master/games.json";
const KEEP: Duration = Duration::from_secs(7 * 24 * 60 * 60);

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum AntiCheat {
    Works,
    Blocked,
    Planned,
}

/// The rating of a game and when it was asked for; nothing when it has no reports.
pub type Ratings = HashMap<u32, (Option<String>, u64)>;

fn anti_cheat(text: &str) -> Result<HashMap<u32, AntiCheat>> {
    let games: Vec<Value> = serde_json::from_str(text)?;
    let entry = |game: &Value| {
        let id = &game["storeIds"]["steam"];
        let id = id.as_str().and_then(|id| id.parse().ok()).or_else(|| id.as_u64()?.try_into().ok())?;
        let status = match game["status"].as_str()? {
            "Supported" | "Running" => AntiCheat::Works,
            "Broken" | "Denied" => AntiCheat::Blocked,
            "Planned" => AntiCheat::Planned,
            _ => return None,
        };
        Some((id, status))
    };
    Ok(games.iter().filter_map(entry).collect())
}

/// The whole list, so nobody learns which games are installed.
pub fn read_anti_cheat(net: &Net) -> Result<HashMap<u32, AntiCheat>> {
    let path = proton::cache_dir().ok_or("no home folder")?.join("anti-cheat.json");
    let fresh = fs::metadata(&path).and_then(|meta| meta.modified()).is_ok_and(|time| time.elapsed().is_ok_and(|age| age < KEEP));
    if fresh && let Ok(list) = anti_cheat(&fs::read_to_string(&path)?) {
        return Ok(list);
    }
    let text = proton::agent(net).get(ANTI_CHEAT).call()?.body_mut().read_to_string()?;
    let list = anti_cheat(&text)?;
    write(&path, text.as_bytes())?;
    Ok(list)
}

pub fn write(path: &Path, bytes: &[u8]) -> Result<()> {
    fs::create_dir_all(path.parent().ok_or("no folder")?)?;
    Ok(fs::write(path, bytes)?)
}

pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| time.as_secs())
}

pub fn saved_ratings() -> Ratings {
    let text = proton::cache_dir().and_then(|dir| fs::read_to_string(dir.join("protondb.json")).ok());
    text.and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default()
}

pub fn save_ratings(ratings: &Ratings) -> Result<()> {
    let path = proton::cache_dir().ok_or("no home folder")?.join("protondb.json");
    write(&path, &serde_json::to_vec(ratings)?)
}

/// The games whose rating is missing or old.
pub fn unrated(ratings: &Ratings, games: impl Iterator<Item = u32>) -> Vec<u32> {
    let now = now();
    games.filter(|id| ratings.get(id).is_none_or(|(_, time)| now.saturating_sub(*time) > KEEP.as_secs())).collect()
}

fn tier(text: &str) -> Result<Option<String>> {
    let summary: Value = serde_json::from_str(text)?;
    Ok(summary["tier"].as_str().filter(|tier| rating_name(tier).is_some()).map(str::to_owned))
}

pub fn rate(games: &[u32], net: &Net) -> Result<Ratings> {
    let agent = proton::agent(net);
    let mut ratings = Ratings::new();
    for id in games {
        let url = format!("https://www.protondb.com/api/v1/reports/summaries/{id}.json");
        let tier = match agent.get(&url).call() {
            Ok(mut answer) => tier(&answer.body_mut().read_to_string()?)?,
            Err(ureq::Error::StatusCode(404)) => None,
            Err(e) => return Err(e.into()),
        };
        ratings.insert(*id, (tier, now()));
    }
    Ok(ratings)
}

/// The name of a rating on ProtonDB; it is the same in every language.
pub fn rating_name(tier: &str) -> Option<&'static str> {
    Some(match tier {
        "native" => "Native",
        "platinum" => "Platinum",
        "gold" => "Gold",
        "silver" => "Silver",
        "bronze" => "Bronze",
        "borked" => "Borked",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_both_sources() {
        let list = r#"[{"name":"A","status":"Running","storeIds":{"steam":"10"}},{"name":"B","status":"Denied","storeIds":{"steam":"20"}},{"name":"C","status":"Broken","storeIds":{}},{"name":"D","status":"New word","storeIds":{"steam":"30"}}]"#;
        assert_eq!(anti_cheat(list).unwrap(), HashMap::from([(10, AntiCheat::Works), (20, AntiCheat::Blocked)]));
        assert_eq!(tier(r#"{"tier":"gold","total":9}"#).unwrap().as_deref(), Some("gold"));
        assert_eq!(tier(r#"{"tier":"pending"}"#).unwrap(), None);
        assert!(tier("<html>").is_err());
    }

    #[test]
    fn asks_only_for_missing_and_old_ratings() {
        let ratings = Ratings::from([(1, (Some("gold".into()), now())), (2, (None, 5))]);
        assert_eq!(unrated(&ratings, [1, 2, 3].into_iter()), [2, 3]);
    }
}

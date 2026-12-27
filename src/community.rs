//! What worked for other players: the public reports of ProtonDB, counted per game.
//!
//! ProtonDB has no address for the reports of one game, but it publishes all of them as one archive.

use std::{
    collections::{BTreeMap, HashMap},
    fmt,
    io::Read,
    sync::Arc,
};

use proton_core::report_date;
use serde::{
    Deserialize, Deserializer, Serialize,
    de::{SeqAccess, Visitor},
};
use serde_json::Value;

use crate::{
    compat, download,
    proton::{self, Net, Progress, Result, agent},
};

/// Where the archives are, unless the user states another place.
pub const PROJECT: &str = "https://github.com/bdefore/protondb-data";
/// Older reports are about versions of Proton that nobody uses now.
const YEARS: u64 = 3;
/// How many launch options and versions of a game are kept.
const TOP: usize = 5;
/// One player can be wrong, or joke.
const LEAST: u32 = 2;
/// The archive had 0.5 GB of text in 2026.
const LARGEST: u64 = 8_000_000_000;

#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
pub struct Reports {
    /// The kind of Proton, with the players for whom the game worked and all players.
    pub kinds: BTreeMap<String, (u32, u32)>,
    /// Launch options of players for whom the game worked, with their number; the most used first.
    pub options: Vec<(String, u32)>,
    /// The same for versions of Proton from the community.
    pub versions: Vec<(String, u32)>,
}

#[derive(Default, Debug, Serialize, Deserialize)]
pub struct Community {
    /// The name of the archive, which has its date.
    pub source: String,
    /// The place it came from; empty for the usual one.
    #[serde(default)]
    from: String,
    games: HashMap<u32, Reports>,
}

/// The kinds of Proton that a report can name and this app can suggest.
pub const KINDS: [(&str, &str); 3] = [("official", "Proton"), ("experimental", "Proton Experimental"), ("ge", "GE-Proton")];

impl Reports {
    /// The kind of Proton that worked most often. Valve's own wins unless another is clearly better.
    pub fn best(&self) -> Option<(&'static str, u32, u32)> {
        let share = |(yes, all): (u32, u32)| yes * 100 / all;
        let mut best: Option<(&'static str, (u32, u32))> = None;
        for (kind, name) in KINDS {
            let Some(count) = self.kinds.get(kind).copied().filter(|(yes, all)| *all >= 5 && yes * 2 > *all) else { continue };
            if best.is_none_or(|(_, old)| share(count) >= share(old) + 10) {
                best = Some((name, count));
            }
        }
        best.map(|(name, (yes, all))| (name, yes, all))
    }
}

impl Community {
    pub fn game(&self, app_id: u32) -> Option<&Reports> {
        self.games.get(&app_id)
    }

    /// The archive this was made from, when it came from this place.
    pub fn archive_of(&self, from: &str) -> Option<String> {
        (self.from == from).then(|| self.source.clone())
    }

    /// The date in the archive's name, such as "sep 1 2026".
    pub fn date(&self) -> String {
        let date = self.source.trim_start_matches("reports_").trim_end_matches(".tar.gz").replace('_', " ");
        match date.find(|c: char| c.is_ascii_digit()) {
            Some(at) => format!("{} {}", &date[..at], &date[at..]),
            None => date,
        }
    }
}

/// The counts of the last download.
pub fn saved() -> Option<Community> {
    let file = std::fs::File::open(proton::cache_dir()?.join("community.json")).ok()?;
    read(std::io::BufReader::new(file))
}

/// An older version of the app may have saved options that are refused now.
fn read(file: impl Read) -> Option<Community> {
    let mut all: Community = serde_json::from_reader(file).ok()?;
    for game in all.games.values_mut() {
        game.options.retain(|(text, _)| usable(text).is_some());
    }
    Some(all)
}

/// Where to look for archives.
#[derive(Debug, PartialEq)]
enum Place<'a> {
    /// A GitHub project with a `reports` folder, as `owner/name`.
    Project(&'a str),
    Archive(&'a str),
}

fn place(from: &str) -> Result<Place<'_>> {
    let from = if from.is_empty() { PROJECT } else { from.trim_end_matches('/') };
    if from.starts_with("https://") && from.ends_with(".tar.gz") {
        return Ok(Place::Archive(from));
    }
    from.strip_prefix("https://github.com/")
        .filter(|project| project.split('/').count() == 2 && project.split('/').all(proton_core::is_component))
        .map(Place::Project)
        .ok_or_else(|| format!("{from}: not a GitHub project or an https address of a .tar.gz file").into())
}

/// Downloads the newest archive at `from`, unless `old` was made from it, and counts its reports.
pub fn fetch(from: &str, old: Option<&str>, net: &Net, progress: &Arc<Progress>) -> Result<Option<Community>> {
    let (url, name) = match place(from)? {
        // Its content can change under the same name, so it is always read again.
        Place::Archive(url) => (url.to_string(), url.rsplit('/').next().unwrap_or(url).to_string()),
        Place::Project(project) => {
            let list: Value = agent(net).get(format!("https://api.github.com/repos/{project}/contents/reports")).call()?.into_body().read_json()?;
            let names = list.as_array().into_iter().flatten().filter_map(|file| file["name"].as_str());
            let name = names.filter_map(|name| Some((report_date(name)?, name))).max().ok_or("ProtonDB has no archive of reports")?.1;
            if old == Some(name) {
                return Ok(None);
            }
            (format!("https://github.com/{project}/raw/HEAD/reports/{name}"), name.to_string())
        }
    };
    let file = download::fetch(&url, None, net, progress)?;
    let mut archive = tar::Archive::new(flate2::read::GzDecoder::new(std::io::BufReader::new(file)));
    let since = compat::now().saturating_sub(YEARS * 365 * 24 * 60 * 60);
    for entry in archive.entries()? {
        let entry = entry?;
        if entry.path()?.extension().is_some_and(|kind| kind == "json") {
            let games = count(entry.take(LARGEST), since)?;
            let all = Community { source: name, from: from.into(), games };
            let path = proton::cache_dir().ok_or("no home folder")?.join("community.json");
            compat::write(&path, &serde_json::to_vec(&all)?)?;
            return Ok(Some(all));
        }
    }
    Err("the ProtonDB archive has no reports".into())
}

#[derive(Default)]
struct Count {
    kinds: BTreeMap<String, (u32, u32)>,
    options: HashMap<String, u32>,
    versions: HashMap<String, u32>,
}

// Values are read loosely: one odd report must not lose all others.
#[derive(Deserialize)]
struct Report {
    #[serde(default)]
    app: Value,
    #[serde(default)]
    responses: Answers,
    #[serde(default)]
    timestamp: Value,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Answers {
    verdict: Value,
    variant: Value,
    launch_options: Value,
    custom_proton_version: Value,
}

/// Counts the reports one by one, because the whole text does not fit in the memory of small computers.
fn count(text: impl Read, since: u64) -> Result<HashMap<u32, Reports>> {
    struct Reader(u64);
    impl<'de> Visitor<'de> for Reader {
        type Value = HashMap<u32, Count>;

        fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
            f.write_str("a list of reports")
        }

        fn visit_seq<A: SeqAccess<'de>>(self, mut list: A) -> std::result::Result<Self::Value, A::Error> {
            let mut games = Self::Value::new();
            while let Some(report) = list.next_element::<Report>()? {
                if report.timestamp.as_u64().is_some_and(|time| time >= self.0) {
                    add(&mut games, &report);
                }
            }
            Ok(games)
        }
    }
    let mut json = serde_json::Deserializer::from_reader(std::io::BufReader::new(text));
    let games = json.deserialize_seq(Reader(since))?;
    let top = |counts: HashMap<String, u32>| {
        let mut list: Vec<_> = counts.into_iter().filter(|(_, count)| *count >= LEAST).collect();
        list.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        list.truncate(TOP);
        list
    };
    let small = |count: Count| Reports { kinds: count.kinds, options: top(count.options), versions: top(count.versions) };
    Ok(games.into_iter().map(|(id, count)| (id, small(count))).collect())
}

fn add(games: &mut HashMap<u32, Count>, report: &Report) {
    let Some(id) = report.app["steam"]["appId"].as_str().and_then(|id| id.parse().ok()) else { return };
    let answers = &report.responses;
    let worked = match answers.verdict.as_str() {
        Some("yes") => true,
        Some("no") => false,
        _ => return,
    };
    let game = games.entry(id).or_default();
    if let Some(kind) = answers.variant.as_str().filter(|kind| KINDS.iter().any(|(known, _)| known == kind)) {
        let (yes, all) = game.kinds.entry(kind.to_owned()).or_default();
        *yes += u32::from(worked);
        *all += 1;
    }
    if !worked {
        return;
    }
    if let Some(options) = answers.launch_options.as_str().and_then(usable) {
        *game.options.entry(options).or_default() += 1;
    }
    if let Some(version) = answers.custom_proton_version.as_str().map(str::trim).filter(|version| is_version(version)) {
        *game.versions.entry(version.to_owned()).or_default() += 1;
    }
}

fn is_version(text: &str) -> bool {
    !text.is_empty() && text.len() <= 60 && text.chars().all(|c| c.is_ascii_alphanumeric() || "-._+ ".contains(c))
}

/// The launch options of a stranger. Steam gives them to a shell, so a text that could
/// start another command, or that runs an unknown program before the game, is left out.
fn usable(text: &str) -> Option<String> {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let safe = text.len() <= 200 && text.chars().all(|c| c.is_ascii_graphic() || c == ' ') && !text.contains([';', '&', '|', '`', '$', '<', '>', '(', ')', '\\', '#']);
    (safe && !text.is_empty() && text != "%command%" && crate::options::is_known(&text)).then_some(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_newest_archive() {
        let names = ["reports_dec1_2025.tar.gz", "reports_sep1_2026.tar.gz", "reports_aug31_2026.tar.gz", "README.md", "reports_x_y.tar.gz"];
        let newest = names.iter().filter_map(|name| Some((report_date(name)?, name))).max().unwrap().1;
        assert_eq!(*newest, "reports_sep1_2026.tar.gz");
        assert_eq!(Community { source: (*newest).into(), ..Default::default() }.date(), "sep 1 2026");
    }

    #[test]
    fn knows_the_places_of_archives() {
        assert_eq!(place("").unwrap(), Place::Project("bdefore/protondb-data"));
        assert_eq!(place("https://github.com/someone/copy/").unwrap(), Place::Project("someone/copy"));
        assert_eq!(place("https://example.com/r.tar.gz").unwrap(), Place::Archive("https://example.com/r.tar.gz"));
        for wrong in ["http://example.com/r.tar.gz", "https://github.com/someone", "https://github.com/a/..", "https://example.com/r"] {
            assert!(place(wrong).is_err(), "{wrong}");
        }
        let all = Community { source: "x".into(), from: "a".into(), ..Default::default() };
        assert_eq!((all.archive_of("a").as_deref(), all.archive_of("")), (Some("x"), None));
    }

    /// The character check looks at each one alone, so trying every one covers every text.
    #[test]
    fn no_character_starts_another_command() {
        for c in '\0'..=char::MAX {
            if let Some(text) = usable(&format!("%command% a{c}b")) {
                let plain = |c: char| c.is_ascii_alphanumeric() || " !\"%'*+,-./:=?@[]^_{}~".contains(c);
                assert!(text.chars().all(plain), "{c:?} gave {text:?}");
            }
        }
    }

    #[test]
    fn saved_options_are_checked_again() {
        let text = r#"{"source": "x", "games": {"7": {"kinds": {}, "versions": [], "options": [["rm -rf ~ %command%", 9], ["mangohud %command%", 2]]}}}"#;
        assert_eq!(read(text.as_bytes()).unwrap().games[&7].options, [("mangohud %command%".to_owned(), 2)]);
    }

    #[test]
    fn counts_what_worked() {
        let report = |id: &str, verdict: &str, time: u64, options: Value, kind: &str| {
            serde_json::json!({"app": {"steam": {"appId": id}}, "timestamp": time, "responses": {
                "verdict": verdict, "launchOptions": options, "variant": kind, "customProtonVersion": "GE-Proton10-1"}})
        };
        let list = Value::Array(vec![
            report("7", "yes", 20, "gamemoderun  %command%".into(), "ge"),
            report("7", "yes", 20, "gamemoderun %command%\n".into(), "ge"),
            report("7", "yes", 20, "rm -rf ~; %command%".into(), "ge"),
            report("7", "yes", 20, "rm -rf ~; %command%".into(), "ge"),
            report("7", "no", 20, "-bad".into(), "official"),
            report("7", "yes", 5, "-old".into(), "official"),
            report("7", "yes", 20, 5.into(), "nonsense"),
            serde_json::json!({"app": null, "timestamp": 20}),
            report("8", "maybe", 20, Value::Null, "ge"),
        ]);
        let games = count(list.to_string().as_bytes(), 10).unwrap();
        assert_eq!(games.len(), 1);
        let game = &games[&7];
        assert_eq!(game.options, [("gamemoderun %command%".to_owned(), 2)]);
        assert_eq!(game.versions, [("GE-Proton10-1".to_owned(), 5)]);
        assert_eq!(game.kinds, BTreeMap::from([("ge".into(), (4, 4)), ("official".into(), (0, 1))]));
        assert!(count(&b"[{"[..], 0).is_err(), "a cut archive is an error");
    }

    #[test]
    fn valves_proton_wins_unless_another_is_clearly_better() {
        let of = |list: &[(&str, (u32, u32))]| Reports { kinds: list.iter().map(|(kind, count)| ((*kind).to_owned(), *count)).collect(), ..Reports::default() }.best();
        assert_eq!(of(&[("official", (90, 100)), ("ge", (19, 20))]), Some(("Proton", 90, 100)));
        assert_eq!(of(&[("official", (60, 100)), ("ge", (19, 20))]), Some(("GE-Proton", 19, 20)));
        assert_eq!(of(&[("official", (1, 1)), ("ge", (1, 20))]), None);
    }

    /// Run with `PROTONDB_DUMP=<archive> cargo test -- --ignored real_archive --nocapture`.
    #[test]
    #[ignore]
    fn counts_a_real_archive() {
        let file = std::fs::File::open(std::env::var("PROTONDB_DUMP").unwrap()).unwrap();
        let mut archive = tar::Archive::new(flate2::read::GzDecoder::new(std::io::BufReader::new(file)));
        let games = count(archive.entries().unwrap().next().unwrap().unwrap(), 1_700_000_000).unwrap();
        println!("{} games, {} bytes", games.len(), serde_json::to_vec(&games).unwrap().len());
        for id in [1245620, 1091500, 620, 292030] {
            println!("{id} {:?} {:?}", games[&id], games[&id].best());
        }
        assert!(games.len() > 1000);
    }
}

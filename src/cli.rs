//! The command line, for scripts and for a terminal without a desktop.

use std::{io::Write, sync::Arc, thread, time::Duration};

use proton_core::Provider;
use serde_json::{Value, json};

use crate::{
    catalog,
    history,
    launcher::{self, Launcher},
    proton::{self, Change, Entry, Installed, Net, Origin, Progress, Result, Source, Update},
    settings::Settings,
};

const HELP: &str = "\
Usage: proton-manager [--launcher ID] COMMAND

Without a command, the window opens.

  launchers              launchers on this computer
  list                   installed versions
  list TOOL              releases of a tool
  tools                  tools this launcher can use
  search TEXT            tools whose name or description has this text
  outdated               installed tools with a newer version
  install TOOL [VERSION] install a version, or the newest
  uninstall FOLDER       remove an installed version
  update [TOOL]          update every installed tool, or one
  cache                  where the release lists are kept, and their size
  cache clear            remove release lists and kept or unfinished downloads
  help                   this text

  --json                 with launchers, list, tools, search, outdated and
                         cache: print JSON";

pub fn run(args: &[String]) -> Result<()> {
    let (settings, problem) = Settings::load();
    if let Some(problem) = problem {
        eprintln!("proton-manager: the settings could not be read, so the defaults apply: {problem}");
    }
    let mut args: Vec<&str> = args.iter().map(String::as_str).collect();
    let mut wanted = None;
    if let Some(at) = args.iter().position(|arg| *arg == "--launcher") {
        args.remove(at);
        if at == args.len() {
            return Err("--launcher needs an ID; see `proton-manager launchers`".into());
        }
        wanted = Some(args.remove(at));
    }
    let json = args.iter().position(|arg| *arg == "--json").map(|at| args.remove(at)).is_some();
    if json && !matches!(args[..], ["launchers" | "list" | "tools" | "search" | "outdated" | "cache"] | ["list" | "search", _]) {
        return Err("--json works only with launchers, list, tools, search, outdated and cache".into());
    }
    let print = |items: Vec<(String, Value)>| {
        if json {
            println!("{}", Value::from_iter(items.into_iter().map(|(_, value)| value)));
        } else {
            items.iter().for_each(|(line, _)| println!("{line}"));
        }
    };
    // The built-in tools still work without the catalog.
    if let Err(e) = catalog::load(&settings.catalog, &Net::from_settings(&settings)) {
        eprintln!("proton-manager: the tool catalog could not be read: {e}");
        catalog::open(&settings.catalog).ok();
    }
    let launchers = launcher::launchers(&settings.custom_folders);
    let launcher = || -> Result<&Launcher> {
        match wanted {
            Some(id) => launchers.iter().find(|l| l.id == id).ok_or_else(|| format!("no launcher {id}").into()),
            None => launchers
                .iter()
                .find(|l| l.id == settings.launcher)
                .or(launchers.first())
                .ok_or_else(|| "no launcher was found".into()),
        }
    };
    let net = Net::from_settings(&settings);

    match args[..] {
        [] | ["help" | "--help" | "-h"] => println!("{HELP}"),
        ["--version" | "-V"] => println!("proton-manager {}", env!("CARGO_PKG_VERSION")),
        ["launchers"] => print(
            launchers
                .iter()
                .map(|l| {
                    let line = format!("{:<18} {}", l.id, l.root.display());
                    (line, json!({ "id": l.id, "name": l.name, "path": l.root }))
                })
                .collect(),
        ),
        ["tools"] => print(tools(launcher()?, "")),
        ["search", text] => {
            let found = tools(launcher()?, text);
            if found.is_empty() && !json {
                return Err(format!("no tool matches {text}").into());
            }
            print(found);
        }
        ["list"] => print(
            Installed::read(launcher()?)?
                .tools(&if json { proton::cached_releases() } else { Vec::new() })
                .into_iter()
                .map(|tool| {
                    let path = if let Origin::Folder(path) = &tool.origin { Some(path) } else { None };
                    let value = json!({ "tool": tool_id(&tool), "folder": tool.folder, "path": path });
                    (tool.folder.clone(), value)
                })
                .collect(),
        ),
        ["list", id] => print(
            releases(tool(id)?, &net)?
                .into_iter()
                .map(|release| {
                    let line = format!("{}{}", release.name, if release.preview { " (preview)" } else { "" });
                    let url = if let Origin::Url(url) = &release.origin { Some(url) } else { None };
                    let value = json!({
                        "tool": id, "version": release.name, "folder": release.folder, "preview": release.preview,
                        "size": release.size, "url": url, "sha256": release.sha256,
                    });
                    (line, value)
                })
                .collect(),
        ),
        ["outdated"] => print(
            updates(launcher()?, None, &net)?
                .into_iter()
                .map(|update| {
                    let (id, old) = (tool_id(&update.latest), proton::folder_name(&update.old));
                    let line = format!("{:<24} {old} -> {}", id.unwrap_or_default(), update.latest.folder);
                    (line, json!({ "tool": id, "installed": old, "latest": update.latest.folder }))
                })
                .collect(),
        ),
        ["cache"] => {
            let dir = proton::cache_dir().ok_or("no home folder")?;
            let size = proton::size_of(&dir);
            if json {
                println!("{}", json!({ "path": dir, "size": size }));
            } else {
                println!("{} {:.1} MB", dir.display(), size as f64 / 1e6);
            }
        }
        ["cache", "clear"] => proton::clear_cache()?,
        ["install", id] => {
            // Nightlies have no stable version.
            let entry = releases(tool(id)?, &net)?.into_iter().min_by_key(|e| e.preview).ok_or("no release found")?;
            install(launcher()?, &entry, &net)?;
        }
        ["install", id, version] => {
            let entry = releases(tool(id)?, &net)?
                .into_iter()
                .find(|e| e.name == version || e.folder == version)
                .map_or_else(|| proton::release(tool(id)?, version, &net), Ok)?;
            install(launcher()?, &entry, &net)?;
        }
        ["uninstall", folder] => {
            let launcher = launcher()?;
            let installed = Installed::read(launcher)?;
            let path = installed
                .folders
                .iter()
                .find(|path| proton::folder_name(path) == folder)
                .ok_or_else(|| format!("{folder} is not installed"))?;
            let users = proton::users(&launchers, path)?;
            if let Some(user) = users.iter().find(|user| user.fixed) {
                let (game, owner) = (&user.name, user.launcher.name);
                return Err(format!("{game} uses this version; choose another one for it in {owner} first").into());
            }
            if !users.is_empty() {
                save(users.into_iter().map(|user| (user.launcher, Change::Tool(user.app_id, None))).collect(), &launchers)?;
            }
            proton::uninstall(launcher, path)?;
            println!("removed {}", path.display());
        }
        ["update"] => update(launcher()?, &launchers, None, &net)?,
        ["update", id] => update(launcher()?, &launchers, Some(tool(id)?), &net)?,
        _ => return Err(format!("unknown command\n\n{HELP}").into()),
    }
    Ok(())
}

fn tool(id: &str) -> Result<&'static Provider> {
    catalog::provider(id).ok_or_else(|| format!("no tool {id}; see `proton-manager tools`").into())
}

fn releases(provider: &'static Provider, net: &Net) -> Result<Vec<Entry>> {
    // The list is cached under the first provider that shares it.
    let feed = proton::feeds().into_iter().find(|f| f.api.endpoint() == provider.api.endpoint()).unwrap_or(provider);
    let (mut entries, problem) = proton::releases(feed, net, false)?;
    if let Some(problem) = problem {
        eprintln!("{}: showing the saved list: {problem}", provider.title);
    }
    entries.retain(|entry| entry.source == Source::Provider(provider));
    Ok(entries)
}

fn install(launcher: &Launcher, entry: &Entry, net: &Net) -> Result<std::path::PathBuf> {
    let progress = Arc::<Progress>::default();
    let folder = thread::scope(|scope| {
        let worker = scope.spawn(|| proton::install(launcher, entry, net, progress.clone()));
        while !worker.is_finished() {
            eprint!("\r{} {:.0}%", entry.name, progress.fraction() * 100.);
            let _ = std::io::stderr().flush();
            thread::sleep(Duration::from_millis(200));
        }
        eprintln!();
        worker.join().unwrap_or_else(|_| Err("internal error".into()))
    })?;
    println!("installed {}", folder.display());
    if progress.is_unverified() {
        eprintln!("{} was not verified: its project gives no SHA-256 checksum", entry.name);
    }
    Ok(folder)
}

/// Edits the files of launchers, which is only safe while they are closed.
fn save(changes: Vec<(Launcher, Change)>, launchers: &[Launcher]) -> Result<()> {
    if let Some((launcher, _)) = changes.iter().find(|(launcher, _)| launcher.running()) {
        return Err(format!("games use this version; close {} first", launcher.name).into());
    }
    history::apply(changes, launchers)
}

/// The tools a launcher can use, as a line to print and as JSON.
fn tools(launcher: &Launcher, text: &str) -> Vec<(String, Value)> {
    let text = text.to_lowercase();
    catalog::providers()
        .filter(|p| launcher.supports(Source::Provider(p)))
        .filter(|p| [p.id, p.title, p.description].iter().any(|part| part.to_lowercase().contains(&text)))
        .map(|p| {
            let value = json!({ "id": p.id, "name": p.title, "description": p.description, "url": p.repository });
            (format!("{:<24} {}", p.id, p.title), value)
        })
        .collect()
}

fn tool_id(entry: &Entry) -> Option<&'static str> {
    if let Source::Provider(provider) = entry.source { Some(provider.id) } else { None }
}

/// The updates of one tool, or of every tool this launcher can use.
fn updates(launcher: &Launcher, only: Option<&'static Provider>, net: &Net) -> Result<Vec<Update>> {
    let installed = Installed::read(launcher)?;
    let mut online = Vec::new();
    let wanted = |p: &Provider| only.is_none_or(|only| only.id == p.id);
    for provider in catalog::providers().filter(|p| wanted(p) && launcher.supports(Source::Provider(p))) {
        // One list that cannot be read must not stop the other updates.
        match releases(provider, net) {
            Ok(entries) => online.extend(entries),
            Err(e) => eprintln!("{}: {e}", provider.title),
        }
    }
    Ok(installed.updates(&online, &Settings::load().0.kept))
}

fn update(launcher: &Launcher, launchers: &[Launcher], only: Option<&'static Provider>, net: &Net) -> Result<()> {
    let updates = updates(launcher, only, net)?;
    if updates.is_empty() {
        println!("everything is up to date");
    }
    for update in updates {
        let new = install(launcher, &update.latest, net)?;
        let kept = update.old.display();
        let saved = proton::replace(launchers, launcher, &update.old, &new).and_then(|changes| {
            let removes = changes.iter().any(|change| matches!(change, Change::Remove(_)));
            save(changes.into_iter().map(|change| (launcher.clone(), change)).collect(), launchers)?;
            Ok(removes)
        });
        match saved {
            Ok(true) => {}
            Ok(false) => println!("kept {kept}: other games may still use it"),
            Err(e) if update.old.exists() => println!("kept {kept}: {e}"),
            Err(e) => eprintln!("{e}"),
        }
    }
    Ok(())
}

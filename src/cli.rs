//! The command line, for scripts and for a terminal without a desktop.

use std::{io::Write, sync::Arc, thread, time::Duration};

use proton_core::{PROVIDERS, Provider};

use crate::{
    launcher::{self, Kind, Launcher},
    proton::{self, Change, Entry, Installed, Net, Progress, Result, Source},
    settings::Settings,
};

const HELP: &str = "\
Usage: proton-manager [--launcher ID] COMMAND

Without a command, the window opens.

  launchers              launchers on this computer
  list                   installed versions
  list TOOL              releases of a tool
  tools                  tools this launcher can use
  install TOOL [VERSION] install a version, or the newest
  uninstall FOLDER       remove an installed version
  update                 update every installed tool
  help                   this text";

pub fn run(args: &[String]) -> Result<()> {
    let settings = Settings::load();
    let mut args: Vec<&str> = args.iter().map(String::as_str).collect();
    let mut wanted = None;
    if let Some(at) = args.iter().position(|arg| *arg == "--launcher") {
        args.remove(at);
        if at == args.len() {
            return Err("--launcher needs an ID; see `proton-manager launchers`".into());
        }
        wanted = Some(args.remove(at));
    }
    let launchers = launcher::launchers();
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
        ["launchers"] => {
            for launcher in &launchers {
                println!("{:<18} {}", launcher.id, launcher.root.display());
            }
        }
        ["tools"] => {
            let launcher = launcher()?;
            for provider in PROVIDERS.iter().filter(|p| launcher.supports(Source::Provider(p))) {
                println!("{:<24} {}", provider.id, provider.title);
            }
        }
        ["list"] => {
            for tool in Installed::read(launcher()?)?.tools(&[]) {
                println!("{}", tool.folder);
            }
        }
        ["list", id] => {
            for release in releases(tool(id)?, &net)? {
                println!("{}{}", release.name, if release.preview { " (preview)" } else { "" });
            }
        }
        ["install", id] => {
            let entry = releases(tool(id)?, &net)?.into_iter().find(|e| !e.preview).ok_or("no release found")?;
            install(launcher()?, &entry, &net)?;
        }
        ["install", id, version] => {
            let entry = releases(tool(id)?, &net)?
                .into_iter()
                .find(|e| e.name == version || e.folder == version)
                .ok_or_else(|| format!("no version {version}; see `proton-manager list {id}`"))?;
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
            if launcher.kind == Kind::Steam {
                let users = proton::games_using(&launcher.root, path);
                if !users.is_empty() {
                    save(launcher, users.into_iter().map(|id| Change::Tool(id, None)).collect())?;
                }
            }
            proton::uninstall(launcher, path)?;
            println!("removed {}", path.display());
        }
        ["update"] => update(launcher()?, &net)?,
        _ => return Err(format!("unknown command\n\n{HELP}").into()),
    }
    Ok(())
}

fn tool(id: &str) -> Result<&'static Provider> {
    proton_core::provider(id).ok_or_else(|| format!("no tool {id}; see `proton-manager tools`").into())
}

fn releases(provider: &'static Provider, net: &Net) -> Result<Vec<Entry>> {
    // The list is cached under the first provider that shares it.
    let feed = proton::feeds().into_iter().find(|f| f.api.endpoint() == provider.api.endpoint()).unwrap_or(provider);
    let mut entries = proton::releases(feed, net, false)?;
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
    Ok(folder)
}

/// Edits Steam's files, which is only safe while Steam is closed.
fn save(launcher: &Launcher, changes: Vec<Change>) -> Result<()> {
    if launcher::steam_running() {
        return Err("games use this version; close Steam first".into());
    }
    proton::apply(changes.into_iter().map(|change| (launcher.clone(), change)).collect())
}

fn update(launcher: &Launcher, net: &Net) -> Result<()> {
    let installed = Installed::read(launcher)?;
    let mut online = Vec::new();
    for provider in PROVIDERS.iter().filter(|p| launcher.supports(Source::Provider(p))) {
        // One list that cannot be read must not stop the other updates.
        match releases(provider, net) {
            Ok(entries) => online.extend(entries),
            Err(e) => eprintln!("{}: {e}", provider.title),
        }
    }
    let updates = installed.updates(&online);
    if updates.is_empty() {
        println!("everything is up to date");
    }
    for update in updates {
        let new = install(launcher, &update.latest, net)?;
        let changes = proton::replace(launcher, &update.old, &new);
        if changes.is_empty() {
            println!("kept {}", update.old.display());
        } else if let Err(e) = save(launcher, changes) {
            println!("kept {}: {e}", update.old.display());
        }
    }
    Ok(())
}

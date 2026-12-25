use std::{
    collections::{HashMap, HashSet, VecDeque},
    path::{Path, PathBuf},
    sync::Arc,
    thread::JoinHandle,
    time::{Duration, Instant},
};

use gpui::{
    AnyElement, Context, Div, Entity, FontWeight, IntoElement, Render, Rgba, SharedString,
    Stateful, Window, div, prelude::*, px, relative, svg, uniform_list,
};
use gpui_component::{
    TitleBar,
    input::{Input, InputEvent, InputState},
    scroll::ScrollableElement,
    switch::Switch,
    tooltip::Tooltip,
};

use crate::{
    i18n::{self, LANGUAGES, t},
    launcher::{self, Kind, Launcher},
    proton::{self, Change, Entry, Game, Installed, Net, Origin, Progress, Source, Update},
    settings::{Settings, Theme},
    theme::Palette,
};
use proton_core::{Category, PROVIDERS};

#[derive(Clone, Copy, PartialEq)]
enum View {
    Tools,
    Games,
    Settings,
}

#[derive(Clone, Copy, PartialEq)]
enum Place {
    Overview,
    Installed,
    From(Source),
}

impl Place {
    fn label(self) -> &'static str {
        match self {
            Self::Overview => t("sidebar_overview"),
            Self::Installed => t("sidebar_installed"),
            Self::From(source) => source.name(),
        }
    }

    fn icon(self) -> &'static str {
        match self {
            Self::Overview => "icons/place-all.svg",
            Self::Installed => "icons/place-finished.svg",
            Self::From(source) => source_icon(source),
        }
    }
}

fn source_icon(source: Source) -> &'static str {
    match source {
        Source::Valve => "icons/kind-apps.svg",
        _ => "icons/kind-archives.svg",
    }
}

struct Notice {
    error: bool,
    text: String,
}

/// A download to run: the version, and the older folder it replaces.
struct Job {
    launcher: Launcher,
    entry: Entry,
    replace: Option<PathBuf>,
}

impl Job {
    fn is(&self, launcher: Option<&Launcher>, tool: &Entry) -> bool {
        Some(&self.launcher) == launcher && self.entry.source == tool.source && self.entry.name == tool.name
    }
}

struct Download {
    job: Job,
    progress: Arc<Progress>,
    worker: JoinHandle<Result<PathBuf, String>>,
}

struct Picker {
    app_id: u32,
    name: String,
    /// What the user reads, and what Steam stores.
    options: Vec<(String, Option<String>)>,
}

/// The id used by the picker when several games are changed at once.
const BULK_APP: u32 = u32::MAX;

/// Launch options that take one click.
const PRESETS: [(&str, &str); 8] = [
    ("MangoHud", "mangohud"),
    ("GameMode", "gamemoderun"),
    ("Gamescope", "gamescope -f --"),
    ("DXVK HUD", "DXVK_HUD=fps"),
    ("Wayland", "PROTON_ENABLE_WAYLAND=1"),
    ("HDR", "PROTON_ENABLE_HDR=1"),
    ("WineD3D", "PROTON_USE_WINED3D=1"),
    ("Proton log", "PROTON_LOG=1"),
];

/// Runs a program on its own, so it outlives this app and leaves no zombie.
fn run(command: &[&str]) {
    use std::os::unix::process::CommandExt;
    let mut process = std::process::Command::new(command[0]);
    process
        .args(&command[1..])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .process_group(0);
    std::thread::spawn(move || process.status());
}

pub struct Manager {
    view: View,
    place: Place,
    settings: Settings,
    online: Vec<Entry>,
    launchers: Vec<Launcher>,
    launcher: Option<Launcher>,
    installed: Installed,
    /// Installed tools, updates and Steam's names for the tools, kept between frames.
    installed_tools: Vec<Entry>,
    updates: Vec<Update>,
    tool_names: HashMap<PathBuf, String>,
    games: Vec<Game>,
    /// Edits that wait until Steam closes.
    pending: Vec<(Launcher, Change)>,
    /// Start Steam again once the waiting edits are saved.
    /// When Steam was asked to close; it is started again after the save.
    reopen_steam: Option<Instant>,
    polling: bool,
    /// An uninstall that needs a second click, because games use the version.
    confirming: Option<PathBuf>,
    loading: usize,
    notice: Option<Notice>,
    download: Option<Download>,
    removing: Option<String>,
    picker: Option<Picker>,
    search: Entity<InputState>,
    token: Entity<InputState>,
    proxy: Entity<InputState>,
    mirror: Entity<InputState>,
    limit: Entity<InputState>,
    launch_input: Entity<InputState>,
    default_tool: Option<String>,
    /// Downloads waiting to run after the current one.
    queue: VecDeque<Job>,
    startup_checked: bool,
    selected: HashSet<u32>,
    /// The game whose panel is open.
    editing: Option<u32>,
    window_active: bool,
}

impl Manager {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let settings = Settings::load();
        i18n::set_language(settings.language.as_deref());
        let search = cx.new(|cx| InputState::new(window, cx).placeholder(t("search")));
        cx.subscribe(&search, |_, _, event, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        })
        .detach();
        let token = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(t("github_token"))
                .default_value(settings.github_token.clone())
                .masked(true)
        });
        cx.subscribe(&token, |this, _, event, cx| {
            if matches!(event, InputEvent::Change) {
                this.settings.github_token = this.token.read(cx).unmask_value().trim().to_string();
                this.settings.save();
                cx.notify();
            }
        })
        .detach();
        let proxy = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(t("proxy_hint"))
                .default_value(settings.proxy.clone())
        });
        cx.subscribe(&proxy, |this, _, event, cx| {
            if matches!(event, InputEvent::Change) {
                this.settings.proxy = this.proxy.read(cx).value().trim().to_string();
                this.settings.save();
                cx.notify();
            }
        })
        .detach();
        let mirror = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(t("github_mirror_hint"))
                .default_value(settings.github_mirror.clone())
        });
        cx.subscribe(&mirror, |this, _, event, cx| {
            if matches!(event, InputEvent::Change) {
                this.settings.github_mirror = this.mirror.read(cx).value().trim().to_string();
                this.settings.save();
                cx.notify();
            }
        })
        .detach();
        let limit_text = if settings.download_limit_kb == 0 {
            String::new()
        } else {
            settings.download_limit_kb.to_string()
        };
        let limit = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("0")
                .default_value(limit_text)
        });
        cx.subscribe(&limit, |this, _, event, cx| {
            if matches!(event, InputEvent::Change) {
                this.settings.download_limit_kb = this.limit.read(cx).value().trim().parse().unwrap_or(0);
                this.settings.save();
                cx.notify();
            }
        })
        .detach();
        let launch_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(t("launch_options_hint"))
        });
        cx.subscribe(&launch_input, |_, _, event, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        })
        .detach();
        cx.observe_keystrokes(|this, event, _, cx| {
            if event.keystroke.key == "escape" && (this.picker.is_some() || this.editing.is_some()) {
                if this.picker.take().is_none() {
                    this.editing = None;
                }
                cx.notify();
            }
        })
        .detach();
        Palette::of(window.appearance(), settings.theme).apply(cx);
        cx.observe_window_appearance(window, |this, window, cx| {
            Palette::of(window.appearance(), this.settings.theme).apply(cx);
            cx.notify();
        })
        .detach();
        // Steam installs Valve's builds itself: see what it did when the user comes back.
        cx.observe_window_activation(window, |this, window, cx| {
            this.window_active = window.is_window_active();
            if this.window_active {
                this.find_launchers();
                this.read_installed();
                this.read_games();
                cx.notify();
            }
        })
        .detach();

        let mut this = Self {
            view: View::Tools,
            place: Place::Overview,
            settings,
            online: Vec::new(),
            launchers: Vec::new(),
            launcher: None,
            installed: Installed::default(),
            installed_tools: Vec::new(),
            updates: Vec::new(),
            tool_names: HashMap::new(),
            pending: Vec::new(),
            reopen_steam: None,
            polling: false,
            confirming: None,
            games: Vec::new(),
            loading: 0,
            notice: None,
            download: None,
            removing: None,
            picker: None,
            search,
            token,
            proxy,
            mirror,
            limit,
            launch_input,
            default_tool: None,
            queue: VecDeque::new(),
            startup_checked: false,
            selected: HashSet::new(),
            editing: None,
            window_active: true,
        };
        this.find_launchers();
        this.refresh(false, cx);
        this
    }

    fn net(&self) -> Net {
        Net::from_settings(&self.settings)
    }

    /// Looks for launchers, and keeps the one in use while it is still there.
    fn find_launchers(&mut self) {
        self.launchers = launcher::launchers();
        let wanted = self.launcher.as_ref().map_or(self.settings.launcher.as_str(), |launcher| launcher.id);
        self.launcher =
            self.launchers.iter().find(|launcher| launcher.id == wanted).or(self.launchers.first()).cloned();
        self.fit_view();
    }

    fn choose_launcher(&mut self, launcher: Launcher, cx: &mut Context<Self>) {
        self.settings.launcher = launcher.id.into();
        self.settings.save();
        self.launcher = Some(launcher);
        self.selected.clear();
        self.confirming = None;
        if self.view == View::Settings {
            self.view = View::Tools;
        }
        self.fit_view();
        self.refresh(false, cx);
    }

    /// Leaves a page that the current launcher does not have.
    fn fit_view(&mut self) {
        if self.view == View::Games && !self.is_steam() {
            self.view = View::Tools;
        }
        if matches!(self.place, Place::From(source) if !self.supports(source)) {
            self.place = Place::Overview;
        }
    }

    fn is_steam(&self) -> bool {
        self.launcher.as_ref().is_some_and(|launcher| launcher.kind == Kind::Steam)
    }

    fn supports(&self, source: Source) -> bool {
        self.launcher.as_ref().is_some_and(|launcher| launcher.supports(source))
    }

    /// Cancels a running download and gives it a moment to remove its files.
    pub fn stop(&mut self) {
        if let Some(download) = self.download.take() {
            download.progress.cancel();
            let end = Instant::now() + Duration::from_secs(3);
            while !download.worker.is_finished() && Instant::now() < end {
                std::thread::sleep(Duration::from_millis(20));
            }
        }
    }

    fn fail(&mut self, what: &'static str, why: impl std::fmt::Display) {
        self.notice = Some(Notice { error: true, text: format!("{}: {why}", t(what)) });
    }

    fn say(&mut self, text: String) {
        self.notice = Some(Notice { error: false, text });
    }

    fn read_installed(&mut self) {
        self.installed = match self.launcher.as_ref().map(Installed::read) {
            Some(Ok(installed)) => installed,
            Some(Err(e)) => return self.fail("load_failed", e),
            None => Installed::default(),
        };
        self.tool_names =
            self.installed.folders.iter().map(|path| (path.clone(), proton::tool_name(path))).collect();
        self.sort_out();
    }

    /// Works out what the lists say, after either of them changed.
    fn sort_out(&mut self) {
        self.installed_tools = self.installed.tools(&self.online);
        self.updates = self.installed.updates(&self.online);
    }

    /// Reads the games, as they will be once the waiting edits are saved.
    fn read_games(&mut self) {
        let Some(launcher) = self.launcher.clone().filter(|_| self.is_steam()) else {
            self.games = Vec::new();
            self.default_tool = None;
            return;
        };
        self.default_tool = proton::default_tool(&launcher.root);
        match proton::games(&launcher.root) {
            Ok(games) => self.games = games,
            Err(e) => self.fail("load_failed", e),
        }
        for (_, change) in self.pending.iter().filter(|(owner, _)| *owner == launcher) {
            match change {
                Change::Tool(0, tool) => self.default_tool = tool.clone(),
                Change::Tool(id, tool) => {
                    self.games.iter_mut().filter(|game| game.app_id == *id).for_each(|game| game.tool = tool.clone());
                }
                Change::LaunchOptions(id, options) => self
                    .games
                    .iter_mut()
                    .filter(|game| game.app_id == *id)
                    .for_each(|game| game.launch_options = options.clone()),
                Change::Remove(_) => {}
            }
        }
    }

    /// Saves edits to Steam's files now, or as soon as Steam is closed.
    fn change(&mut self, launcher: &Launcher, changes: Vec<Change>, cx: &mut Context<Self>) -> bool {
        for change in changes {
            self.pending.retain(|(owner, old)| owner != launcher || !old.same_target(&change));
            self.pending.push((launcher.clone(), change));
        }
        // Waiting edits have their own banner, so they are not reported as saved.
        let saved = self.save_pending() && self.pending.is_empty();
        if !self.pending.is_empty() && !self.polling {
            self.polling = true;
            cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor().timer(Duration::from_secs(2)).await;
                    let waiting = this.update(cx, |this, cx| {
                        this.save_pending();
                        this.polling = !this.pending.is_empty();
                        cx.notify();
                        this.polling
                    });
                    if !waiting.unwrap_or(false) {
                        break;
                    }
                }
            })
            .detach();
        }
        self.read_installed();
        self.read_games();
        cx.notify();
        saved
    }

    /// False when saving failed; edits that still wait are not a failure.
    fn save_pending(&mut self) -> bool {
        if self.pending.is_empty() || launcher::steam_running() {
            return true;
        }
        let pending = std::mem::take(&mut self.pending);
        let steam = pending[0].0.steam_command();
        let result = proton::apply(pending);
        if self.reopen_steam.take().is_some() {
            run(steam);
        }
        self.read_installed();
        self.read_games();
        if let Err(e) = result {
            self.fail("save_failed", e);
            return false;
        }
        true
    }

    fn close_steam(&mut self, cx: &mut Context<Self>) {
        if let Some((launcher, _)) = self.pending.first() {
            run(&[launcher.steam_command(), &["-shutdown"]].concat());
            self.reopen_steam = Some(Instant::now());
        }
        cx.notify();
    }

    /// Reads the release lists this launcher can use; `fresh` skips the cache.
    fn refresh(&mut self, fresh: bool, cx: &mut Context<Self>) {
        self.notice = None;
        self.read_installed();
        self.read_games();
        if self.launcher.is_none() {
            self.notice = Some(Notice { error: true, text: t("no_steam").into() });
        }
        let net = self.net();
        for feed in proton::feeds() {
            let endpoint = feed.api.endpoint();
            let same_feed = move |source: Source| {
                matches!(source, Source::Provider(provider) if provider.api.endpoint() == endpoint)
            };
            if !PROVIDERS.iter().any(|p| p.api.endpoint() == endpoint && self.supports(Source::Provider(p))) {
                continue;
            }
            self.loading += 1;
            let net = net.clone();
            let releases = cx.background_spawn(async move { proton::releases(feed, &net, fresh) });
            cx.spawn(async move |this, cx| {
                let releases = releases.await;
                this.update(cx, |this, cx| {
                    this.loading -= 1;
                    match releases {
                        Ok(tools) => {
                            this.online.retain(|tool| !same_feed(tool.source));
                            this.online.extend(tools);
                            this.online.sort_by_key(|tool| {
                                PROVIDERS.iter().position(|provider| tool.source == Source::Provider(provider))
                            });
                            this.sort_out();
                        }
                        Err(e) => this.fail("load_failed", format!("{}: {e}", feed.title)),
                    }
                    if this.loading == 0 && !this.startup_checked {
                        this.startup_checked = true;
                        let count = this.updates.len();
                        if this.settings.check_updates_on_start && count > 0 && this.notice.is_none() {
                            this.say(format!("{count} {}", t("updates_available")));
                        }
                    }
                    cx.notify();
                })
                .ok();
            })
            .detach();
        }
        cx.notify();
    }

    /// Installs a version, after the downloads that already run or wait.
    fn install(&mut self, tool: Entry, replace: Option<PathBuf>, cx: &mut Context<Self>) {
        let Some(launcher) = self.launcher.clone() else {
            return;
        };
        match tool.origin {
            Origin::Steam(id) => {
                cx.open_url(&format!("steam://install/{id}"));
                self.say(format!("{}: {}", t("sent_to_steam"), tool.name));
            }
            Origin::Url(_) => {
                self.notice = None;
                let busy = self.download.as_ref().is_some_and(|d| d.job.is(Some(&launcher), &tool));
                if !busy && !self.queue.iter().any(|job| job.is(Some(&launcher), &tool)) {
                    self.queue.push_back(Job { launcher, entry: tool, replace });
                }
                self.start_next(cx);
            }
            Origin::Folder(_) => {}
        }
        cx.notify();
    }

    fn start_next(&mut self, cx: &mut Context<Self>) {
        if self.download.is_some() {
            return;
        }
        let Some(job) = self.queue.pop_front() else {
            return;
        };
        let progress = Arc::<Progress>::default();
        let (shared, net) = (progress.clone(), self.net());
        let (launcher, entry) = (job.launcher.clone(), job.entry.clone());
        let worker = std::thread::spawn(move || {
            proton::install(&launcher, &entry, &net, shared).map_err(|e| e.to_string())
        });
        self.download = Some(Download { job, progress, worker });
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_millis(250)).await;
                if !this.update(cx, Self::follow).unwrap_or(false) {
                    break;
                }
            }
        })
        .detach();
    }

    /// The update that would replace this installed version.
    fn update_target(&self, tool: &Entry) -> Option<Update> {
        let folder = self.installed.folder_of(tool)?;
        self.updates.iter().find(|update| update.old == folder).cloned()
    }

    fn update_all(&mut self, cx: &mut Context<Self>) {
        for update in self.updates.clone() {
            self.install(update.latest, Some(update.old), cx);
        }
    }

    /// Reads how the download stands; false once it has ended.
    fn follow(&mut self, cx: &mut Context<Self>) -> bool {
        cx.notify();
        let Some(download) = self.download.take_if(|d| d.worker.is_finished()) else {
            return self.download.is_some();
        };
        let Job { launcher, replace, .. } = download.job;
        let result = download.worker.join().unwrap_or_else(|_| Err("internal error".into()));
        let mut summary = None;
        match result {
            Ok(folder) => {
                let mut text = format!("{} {}", t("downloaded_to"), folder.display());
                if let Some(old) = replace.filter(|old| *old != folder) {
                    let changes = proton::replace(&launcher, &old, &folder);
                    if changes.is_empty() {
                        text = format!("{text}. {}", t("old_kept"));
                    }
                    self.change(&launcher, changes, cx);
                }
                if launcher.kind == Kind::Steam && launcher::steam_running() {
                    text = format!("{text}. {}", t("restart_steam"));
                }
                // An earlier failure in the queue stays readable.
                if !self.notice.as_ref().is_some_and(|notice| notice.error) {
                    self.say(text.clone());
                }
                summary = Some(text);
            }
            Err(_) if download.progress.is_cancelled() => {}
            Err(why) => {
                summary = Some(format!("{}: {why}", t("download_failed")));
                self.fail("download_failed", why);
            }
        }
        self.read_installed();
        self.start_next(cx);
        if let Some(text) = summary.filter(|_| !self.window_active && self.download.is_none()) {
            run(&["notify-send", "Proton Manager", &text]);
        }
        false
    }

    /// How many games use an installed version; the default for all games counts as one.
    fn used_by(&self, tool: &Entry) -> usize {
        let valve = matches!(tool.origin, Origin::Steam(_)).then(|| proton::mapping_name(tool));
        let folder = self.installed.folder_of(tool).and_then(|path| self.tool_names.get(path));
        let Some(name) = valve.as_ref().or(folder) else {
            return 0;
        };
        self.games.iter().map(|game| &game.tool).chain([&self.default_tool]).flatten().filter(|t| *t == name).count()
    }

    fn uninstall(&mut self, tool: Entry, cx: &mut Context<Self>) {
        if let Origin::Steam(id) = tool.origin {
            cx.open_url(&format!("steam://uninstall/{id}"));
            self.say(format!("{}: {}", t("sent_to_steam"), tool.name));
            return cx.notify();
        }
        let (Some(launcher), Some(path)) =
            (self.launcher.clone(), self.installed.folder_of(&tool).map(Path::to_owned))
        else {
            return;
        };
        if self.used_by(&tool) > 0 && self.confirming.as_ref() != Some(&path) {
            self.confirming = Some(path);
            return cx.notify();
        }
        self.confirming = None;
        self.notice = None;
        self.removing = Some(tool.name.clone());
        // Games must not point at a version that is gone.
        let users = match launcher.kind {
            Kind::Steam => proton::games_using(&launcher.root, &path),
            _ => Vec::new(),
        };
        let label = tool.name;
        let owner = launcher.clone();
        let removed = cx.background_spawn(async move { proton::uninstall(&launcher, &path) });
        cx.spawn(async move |this, cx| {
            let removed = removed.await;
            this.update(cx, |this, cx| {
                this.removing = None;
                match removed {
                    Ok(()) => {
                        this.say(format!("{}: {label}", t("uninstalled")));
                        this.change(&owner, users.into_iter().map(|id| Change::Tool(id, None)).collect(), cx);
                    }
                    Err(e) => this.fail("uninstall_failed", e),
                }
                this.read_installed();
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    /// Opens the overlay that lets the user pick a Proton version.
    fn open_picker(&mut self, app_id: u32, name: String, cx: &mut Context<Self>) {
        let mut options = vec![(t("steam_default").to_string(), None)];
        for tool in self.installed_tools.iter().chain(&proton::system_tools()) {
            options.push((tool.name.clone(), Some(proton::mapping_name(tool))));
        }
        self.picker = Some(Picker { app_id, name, options });
        cx.notify();
    }

    fn toggle_selected(&mut self, app_id: u32, cx: &mut Context<Self>) {
        if !self.selected.remove(&app_id) {
            self.selected.insert(app_id);
        }
        cx.notify();
    }

    fn open_editor(&mut self, game: &Game, window: &mut Window, cx: &mut Context<Self>) {
        let value = game.launch_options.clone().unwrap_or_default();
        self.launch_input.update(cx, |state, cx| {
            state.set_value(value, window, cx);
            state.focus(window, cx);
        });
        self.editing = Some(game.app_id);
        cx.notify();
    }

    fn save_launch_options(&mut self, cx: &mut Context<Self>) {
        let (Some(app_id), Some(launcher)) = (self.editing.take(), self.launcher.clone()) else {
            return;
        };
        let value = self.launch_input.read(cx).value().trim().to_string();
        let change = Change::LaunchOptions(app_id, Some(value).filter(|value| !value.is_empty()));
        if self.change(&launcher, vec![change], cx) {
            self.say(t("launch_options_saved").into());
        }
        cx.notify();
    }

    fn choose_tool(&mut self, app_id: u32, tool: Option<String>, cx: &mut Context<Self>) {
        self.picker = None;
        let Some(launcher) = self.launcher.clone() else {
            return;
        };
        let ids = if app_id == BULK_APP { self.selected.drain().collect() } else { vec![app_id] };
        let text = match app_id {
            0 => t("default_tool_changed").to_string(),
            BULK_APP => format!("{}: {}", t("games_updated"), ids.len()),
            _ => t("tool_changed").to_string(),
        };
        if self.change(&launcher, ids.into_iter().map(|id| Change::Tool(id, tool.clone())).collect(), cx) {
            self.say(text);
        }
        cx.notify();
    }

    fn set_theme(&mut self, theme: Theme, window: &mut Window, cx: &mut Context<Self>) {
        self.settings.theme = theme;
        self.settings.save();
        Palette::of(window.appearance(), theme).apply(cx);
        cx.notify();
    }

    fn set_language(&mut self, code: Option<&str>, cx: &mut Context<Self>) {
        self.settings.language = code.map(str::to_owned);
        self.settings.save();
        i18n::set_language(code);
        cx.notify();
    }

    /// True when the source is not hidden by the niche or legacy options.
    fn source_visible(&self, source: Source) -> bool {
        match source {
            Source::Provider(provider) => {
                !provider.hidden(self.settings.show_niche, self.settings.show_legacy)
            }
            _ => true,
        }
    }

    fn available(&self) -> Vec<Entry> {
        proton::valve()
            .into_iter()
            .chain(
                self.online
                    .iter()
                    .filter(|tool| {
                        !tool.preview || self.settings.show_previews
                    })
                    .cloned(),
            )
            .filter(|tool| self.supports(tool.source) && self.source_visible(tool.source))
            .collect()
    }

    fn shown(&self, cx: &Context<Self>) -> Vec<Entry> {
        let mut tools = match self.place {
            Place::Installed => self.installed_tools.clone(),
            _ => self.available(),
        };
        let wanted = self.search.read(cx).value().trim().to_lowercase();
        tools.retain(|tool| {
            !matches!(self.place, Place::From(source) if source != tool.source)
                && tool.name.to_lowercase().contains(&wanted)
        });
        tools
    }

    fn shown_games(&self, cx: &Context<Self>) -> Vec<Game> {
        let wanted = self.search.read(cx).value().trim().to_lowercase();
        self.games
            .iter()
            .filter(|game| game.name.to_lowercase().contains(&wanted))
            .cloned()
            .collect()
    }

    fn title(&self) -> SharedString {
        match self.view {
            View::Tools if self.place == Place::Overview => {
                self.launcher.as_ref().map_or("Proton Manager", |launcher| launcher.name).into()
            }
            View::Tools => self.place.label().into(),
            View::Games => t("sidebar_games").into(),
            View::Settings => t("sidebar_settings").into(),
        }
    }

    fn place_row(&self, place: Place, p: Palette, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let chosen = self.view == View::Tools && self.place == place;
        sidebar_row(chosen, place.icon(), place.label(), p).on_click(cx.listener(move |this, _, _, cx| {
            this.view = View::Tools;
            this.place = place;
            this.picker = None;
            cx.notify();
        }))
    }

    fn view_row(&self, view: View, icon: &'static str, label: &'static str, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let chosen = self.view == view;
        sidebar_row(chosen, icon, label, p).on_click(cx.listener(move |this, _, _, cx| {
            this.view = view;
            this.picker = None;
            cx.notify();
        }))
    }

    /// The sources of this launcher, with a heading for each kind when there are several.
    fn source_rows(&self, p: Palette, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let sources: Vec<Source> = proton::sources()
            .into_iter()
            .filter(|source| self.supports(*source) && self.source_visible(*source))
            .collect();
        let kind = |source: &Source| match source {
            Source::Provider(provider) => provider.category,
            _ => Category::Proton,
        };
        let mut rows = Vec::new();
        for category in Category::ALL {
            let group: Vec<_> = sources.iter().filter(|source| kind(source) == category).collect();
            if !group.is_empty() && group.len() < sources.len() {
                rows.push(section(category.name(), p).into_any_element());
            }
            rows.extend(group.into_iter().map(|source| self.place_row(Place::From(*source), p, cx).into_any_element()));
        }
        rows
    }

    fn sidebar(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex_none()
            .w(px(208.))
            .flex()
            .flex_col()
            .gap(px(2.))
            .p_2()
            .bg(p.sidebar)
            .border_r_1()
            .border_color(p.separator)
            .when(self.launchers.len() > 1, |bar| {
                bar.child(section(t("launchers"), p))
                    .children(self.launchers.iter().map(|launcher| {
                        let owned = launcher.clone();
                        let chosen = self.launcher.as_ref() == Some(launcher);
                        sidebar_row(chosen, "icons/place-games.svg", launcher.name, p)
                            .on_click(cx.listener(move |this, _, _, cx| this.choose_launcher(owned.clone(), cx)))
                    }))
                    .child(div().h(px(1.)).mx_2().my(px(6.)).bg(p.separator))
            })
            .child(self.place_row(Place::Overview, p, cx))
            .child(self.place_row(Place::Installed, p, cx))
            .when(self.is_steam(), |bar| {
                bar.child(self.view_row(View::Games, "icons/place-games.svg", t("sidebar_games"), p, cx))
            })
            .child(div().h(px(1.)).mx_2().my(px(6.)).bg(p.separator))
            .child(
                div().flex_1().min_h_0().flex().flex_col().gap(px(2.)).overflow_y_scrollbar().children(
                    self.source_rows(p, cx),
                ),
            )
            .child(div().h(px(1.)).mx_2().my(px(6.)).bg(p.separator))
            .child(self.view_row(View::Settings, "icons/place-settings.svg", t("sidebar_settings"), p, cx))
    }

    fn toolbar(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex_none()
            .flex()
            .items_center()
            .justify_between()
            .h(px(52.))
            .px_2()
            .bg(p.sidebar)
            .border_b_1()
            .border_color(p.separator)
            .child(
                div().w(px(280.)).child(
                    Input::new(&self.search)
                        .prefix(icon("icons/search.svg", 16., p.muted))
                        .h(px(34.))
                        .rounded(px(8.))
                        .bg(p.field),
                ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .when(self.view == View::Games && !self.selected.is_empty(), |bar| {
                        bar.child(
                            pill(
                                "modify",
                                format!("{} ({})", t("change_selected"), self.selected.len()),
                                Look::Main,
                                true,
                                p,
                            )
                            .h(px(34.))
                            .on_click(cx.listener(|this, _, _, cx| {
                                let name = format!("{} {}", this.selected.len(), t("selected"));
                                this.open_picker(BULK_APP, name, cx);
                            })),
                        )
                    })
                    .when(self.view == View::Tools, |bar| {
                        bar.child(
                            pill(
                                "toggle-preview",
                                t("preview"),
                                if self.settings.show_previews { Look::Main } else { Look::Plain },
                                true,
                                p,
                            )
                            .h(px(34.))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.settings.show_previews = !this.settings.show_previews;
                                this.settings.save();
                                cx.notify();
                            })),
                        )
                        .when(!self.updates.is_empty(), |bar| {
                            bar.child(
                                pill("update-all", t("update_all"), Look::Main, true, p)
                                    .h(px(34.))
                                    .on_click(cx.listener(|this, _, _, cx| this.update_all(cx))),
                            )
                        })
                    })
                    .child(
                        pill("refresh", t("refresh"), Look::Main, self.loading == 0, p)
                            .h(px(34.))
                            .px_4()
                            .when(self.loading == 0, |b| {
                                b.on_click(cx.listener(|this, _, _, cx| this.refresh(true, cx)))
                            }),
                    ),
            )
    }

    /// Says that edits wait for Steam to close, and offers to close it.
    fn pending_banner(&self, p: Palette, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        // Steam can ignore the request, such as while it updates, so it can be asked again.
        let can_close = self.reopen_steam.is_none_or(|asked| asked.elapsed() > Duration::from_secs(30));
        (!self.pending.is_empty()).then(|| {
            div()
                .flex_none()
                .flex()
                .items_center()
                .gap_2()
                .min_h(px(44.))
                .px_3()
                .py_1()
                .bg(p.chosen())
                .border_b_1()
                .border_color(p.separator)
                .child(icon("icons/details.svg", 16., p.accent_text))
                .child(div().flex_1().min_w_0().child(t("steam_is_running")))
                .child(
                    pill("close-steam", t("close_steam"), Look::Main, can_close, p)
                        .when(can_close, |b| b.on_click(cx.listener(|this, _, _, cx| this.close_steam(cx)))),
                )
        })
    }

    fn banner(&self, p: Palette, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let notice = self.notice.as_ref()?;
        let (path, colour) = if notice.error {
            ("icons/details.svg", p.warning)
        } else {
            ("icons/place-finished.svg", p.success)
        };
        Some(
            div()
                .flex_none()
                .flex()
                .items_center()
                .gap_2()
                .min_h(px(37.))
                .px_3()
                .py_1()
                .border_b_1()
                .border_color(p.separator)
                .child(icon(path, 16., colour))
                .child(div().flex_1().min_w_0().child(notice.text.clone()))
                .child(
                    div()
                        .id("hide-notice")
                        .p_1()
                        .rounded(px(6.))
                        .cursor_pointer()
                        .tab_index(0)
                        .focus_visible(move |s| s.bg(p.hover))
                        .hover(move |s| s.bg(p.hover))
                        .child(icon("icons/close.svg", 16., p.muted))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.notice = None;
                            cx.notify();
                        })),
                ),
        )
    }

    fn row(&self, nth: usize, tool: &Entry, p: Palette, cx: &mut Context<Self>) -> AnyElement {
        let running = self.download.as_ref().filter(|d| d.job.is(self.launcher.as_ref(), tool));
        let waiting = self.queue.iter().any(|job| job.is(self.launcher.as_ref(), tool));
        let installed = self.installed.has(tool);
        let folder = self.installed.folder_of(tool).map(Path::to_owned);
        let users = if installed { self.used_by(tool) } else { 0 };

        let (status, colour) = if let Some(d) = running {
            let percent = d.progress.fraction() * 100.;
            (format!("{} · {percent:.0}%", t("installing")), p.text)
        } else if waiting {
            (t("waiting").into(), p.text)
        } else if users > 0 {
            (format!("{} {users}", t("used_by")), p.success)
        } else if installed {
            (t("sidebar_installed").into(), p.success)
        } else {
            (t("not_installed").into(), p.muted)
        };

        let mut buttons = div().flex().items_center().justify_end().gap_2();
        if let Some(path) = folder.clone() {
            buttons = buttons.child(
                icon_button(("folder", nth), "icons/kind-archives.svg", t("open_folder"), p)
                    .on_click(cx.listener(move |_, _, _, cx| cx.open_with_system(&path))),
            );
        } else if let Some(page) = tool.page() {
            buttons = buttons.child(
                icon_button(("notes", nth), "icons/details.svg", t("release_notes"), p)
                    .on_click(cx.listener(move |_, _, _, cx| cx.open_url(&page))),
            );
        }
        if running.is_some() || waiting {
            let tool = tool.clone();
            buttons = buttons.child(
                pill(("cancel", nth), t("cancel"), Look::Plain, true, p)
                    .on_click(cx.listener(move |this, _, _, cx| this.cancel(&tool, cx))),
            );
        } else if installed {
            if let Some(update) = self.update_target(tool) {
                buttons = buttons.child(pill(("update", nth), t("update"), Look::Main, true, p).on_click(
                    cx.listener(move |this, _, _, cx| {
                        this.install(update.latest.clone(), Some(update.old.clone()), cx);
                    }),
                ));
            }
            let sure = folder.is_some() && self.confirming == folder;
            let word = if sure { t("confirm_uninstall") } else { t("uninstall") };
            let enabled = self.removing.is_none();
            let tool = tool.clone();
            buttons = buttons.child(pill(("uninstall", nth), word, Look::Danger, enabled, p).when(enabled, |b| {
                b.on_click(cx.listener(move |this, _, _, cx| this.uninstall(tool.clone(), cx)))
            }));
        } else {
            let tool = tool.clone();
            buttons = buttons.child(
                pill(("install", nth), t("install"), Look::Plain, true, p)
                    .on_click(cx.listener(move |this, _, _, cx| this.install(tool.clone(), None, cx))),
            );
        }

        div()
            .relative()
            .w_full()
            .h(px(54.))
            .when(running.is_some() || nth % 2 == 1, |row| {
                row.child(
                    div()
                        .absolute()
                        .top(px(1.))
                        .bottom(px(1.))
                        .left(px(4.))
                        .right(px(4.))
                        .rounded(px(8.))
                        .bg(if running.is_some() { p.chosen() } else { p.stripe })
                        .when(running.is_some(), |card| card.child(chosen_bar(p))),
                )
            })
            .child(
                columns(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(icon(source_icon(tool.source), 16., p.muted))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_2()
                                        .child(div().truncate().child(tool.name.clone()))
                                        .when(tool.preview, |line| {
                                            line.child(tag_label(t("preview"), p.muted, p))
                                        })
                                        .when(
                                            matches!(tool.source, Source::Provider(provider) if provider.tag.is_some()),
                                            |line| {
                                                let word = match tool.source {
                                                    Source::Provider(provider) => provider.tag.unwrap_or(""),
                                                    _ => "",
                                                };
                                                line.child(tag_label(word, p.accent_text, p))
                                            },
                                        ),
                                )
                                .children(running.map(|d| hairline(d.progress.fraction(), p))),
                        ),
                    tool.source.name().into(),
                    tool.size.map_or("—".into(), size_text).into(),
                    div().text_color(colour).child(status),
                    buttons,
                )
                .relative()
                .size_full(),
            )
            .into_any_element()
    }

    /// The name a person knows for the name Steam stores.
    fn tool_label(&self, name: &str) -> String {
        proton::valve()
            .iter()
            .find(|tool| proton::mapping_name(tool) == name)
            .map_or_else(|| name.to_owned(), |tool| tool.name.clone())
    }

    fn game_row(&self, nth: usize, game: &Game, p: Palette, cx: &mut Context<Self>) -> AnyElement {
        let tool = match &game.tool {
            Some(tool) => self.tool_label(tool),
            None => t("steam_default").to_string(),
        };
        let game = game.clone();
        let selected = self.selected.contains(&game.app_id);
        let select_id = game.app_id;
        let edit_game = game.clone();
        let change_game = game.clone();
        div()
            .relative()
            .w_full()
            .h(px(54.))
            .when(nth % 2 == 1, |row| {
                row.child(
                    div()
                        .absolute()
                        .top(px(1.))
                        .bottom(px(1.))
                        .left(px(4.))
                        .right(px(4.))
                        .rounded(px(8.))
                        .bg(p.stripe),
                )
            })
            .child(
                div()
                    .relative()
                    .size_full()
                    .flex()
                    .items_center()
                    .gap_3()
                    .px_3()
                    .child(
                        div()
                            .id(("select", select_id))
                            .flex_none()
                            .size(px(18.))
                            .rounded(px(4.))
                            .border_1()
                            .border_color(if selected { p.bar } else { p.separator })
                            .when(selected, |mark| mark.bg(p.bar))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(11.))
                            .text_color(p.on_accent)
                            .cursor_pointer()
                            .tab_index(0)
                            .focus_visible(move |s| s.border_color(p.accent_text))
                            .child(if selected { "✓" } else { "" })
                            .on_click(cx.listener(move |this, _, _, cx| this.toggle_selected(select_id, cx))),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .flex_1()
                            .min_w_0()
                            .child(icon("icons/place-games.svg", 16., p.muted))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .min_w_0()
                                    .child(div().truncate().child(game.name.clone()))
                                    .children(game.launch_options.clone().map(|options| {
                                        div()
                                            .truncate()
                                            .text_size(px(11.))
                                            .text_color(p.muted)
                                            .child(options)
                                    })),
                            ),
                    )
                    .child(div().flex_none().w(px(80.)).text_size(px(12.)).text_color(p.muted).child(game.app_id.to_string()))
                    .child(
                        div()
                            .flex_none()
                            .w(px(160.))
                            .truncate()
                            .child(tool),
                    )
                    .child(
                        div()
                            .flex_none()
                            .w(px(190.))
                            .flex()
                            .items_center()
                            .justify_end()
                            .gap_2()
                            .child(
                                pill(("edit", nth), t("modify"), Look::Plain, true, p).on_click(
                                    cx.listener(move |this, _, window, cx| this.open_editor(&edit_game, window, cx)),
                                ),
                            )
                            .child(
                                pill(("change", nth), t("change"), Look::Plain, true, p)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.open_picker(change_game.app_id, change_game.name.clone(), cx);
                                    })),
                            ),
                    ),
            )
            .into_any_element()
    }

    /// Cancels one download, running or waiting; the others go on.
    fn cancel(&mut self, tool: &Entry, cx: &mut Context<Self>) {
        let launcher = self.launcher.clone();
        self.queue.retain(|job| !job.is(launcher.as_ref(), tool));
        if let Some(download) = self.download.as_ref().filter(|d| d.job.is(launcher.as_ref(), tool)) {
            download.progress.cancel();
        }
        cx.notify();
    }

    fn cancel_all(&mut self, cx: &mut Context<Self>) {
        self.queue.clear();
        if let Some(download) = &self.download {
            download.progress.cancel();
        }
        cx.notify();
    }

    fn table(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let tools = self.shown(cx);
        let header = columns(
            div().child(t("version")),
            t("source").into(),
            t("size").into(),
            div().child(t("status")),
            div(),
        )
        .flex_none()
        .h(px(38.))
        .text_size(px(12.))
        .text_color(p.muted)
        .border_b_1()
        .border_color(p.separator);

        let body = if tools.is_empty() {
            let words = if self.loading > 0 && self.place != Place::Installed { "…" } else { t("empty") };
            empty_state(words, p).into_any_element()
        } else {
            uniform_list(
                "versions",
                tools.len(),
                cx.processor(move |this, range: std::ops::Range<usize>, _, cx| {
                    range.map(|nth| this.row(nth, &tools[nth], p, cx)).collect::<Vec<_>>()
                }),
            )
            .flex_1()
            .into_any_element()
        };
        div().flex_1().min_h_0().flex().flex_col().child(header).child(body)
    }

    fn games_table(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let games = self.shown_games(cx);
        let header = div()
            .flex_none()
            .flex()
            .items_center()
            .gap_3()
            .px_3()
            .h(px(38.))
            .text_size(px(12.))
            .text_color(p.muted)
            .border_b_1()
            .border_color(p.separator)
            .child(div().flex_none().w(px(18.)))
            .child(div().flex_1().child(t("game")))
            .child(div().flex_none().w(px(80.)).child(t("app_id")))
            .child(div().flex_none().w(px(160.)).child(t("current_proton")))
            .child(div().flex_none().w(px(190.)));

        let body = if games.is_empty() {
            empty_state(t("no_games"), p).into_any_element()
        } else {
            uniform_list(
                "games",
                games.len(),
                cx.processor(move |this, range: std::ops::Range<usize>, _, cx| {
                    range.map(|nth| this.game_row(nth, &games[nth], p, cx)).collect::<Vec<_>>()
                }),
            )
            .flex_1()
            .into_any_element()
        };
        div().flex_1().min_h_0().flex().flex_col().child(header).child(body)
    }

    fn settings_view(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let heading = |word: &'static str| {
            div().px_2().pb_1().text_size(px(12.)).font_weight(FontWeight::SEMIBOLD).text_color(p.muted).child(word)
        };

        let themes = [
            (Theme::System, t("theme_system")),
            (Theme::Light, t("theme_light")),
            (Theme::Dark, t("theme_dark")),
            (Theme::Adwaita, "Adwaita"),
            (Theme::Breeze, "Breeze"),
            (Theme::Steamos, "SteamOS"),
            (Theme::Oled, "OLED"),
        ];
        let theme_control = div().flex().flex_wrap().justify_end().max_w(px(440.)).gap_1().children(themes.into_iter().map(|(theme, word)| {
            let chosen = self.settings.theme == theme;
            let id = format!("theme-{}", word);
            pill(id, word, if chosen { Look::Main } else { Look::Plain }, true, p).on_click(
                cx.listener(move |this, _, window, cx| this.set_theme(theme, window, cx)),
            )
        }));

        let active_language = self.settings.language.clone();
        let mut language_rows: Vec<AnyElement> = Vec::new();
        for (code, name) in std::iter::once((None, t("language_system"))).chain(
            LANGUAGES.iter().map(|language| (Some(language.code), language.name)),
        ) {
            let chosen = match (&active_language, code) {
                (None, None) => true,
                (Some(active), Some(code)) => active == code,
                _ => false,
            };
            let owned = code.map(str::to_owned);
            language_rows.push(
                div()
                    .id(format!("language-{}", code.unwrap_or("system")))
                    .flex()
                    .items_center()
                    .justify_between()
                    .min_h(px(44.))
                    .px_4()
                    .cursor_pointer()
                    .tab_index(0)
                    .focus_visible(move |s| s.bg(p.hover))
                    .hover(move |s| s.bg(p.hover))
                    .border_b_1()
                    .border_color(p.separator)
                    .child(div().child(name))
                    .child(div().size(px(16.)).rounded_full().border_1().border_color(if chosen { p.bar } else { p.separator }).when(chosen, |dot| dot.bg(p.bar)))
                    .on_click(cx.listener(move |this, _, _, cx| this.set_language(owned.as_deref(), cx)))
                    .into_any_element(),
            );
        }

        let launcher_folder = self.launcher.as_ref().map_or_else(
            || t("no_steam").to_string(),
            |launcher| launcher.root.display().to_string(),
        );
        let default_label = self
            .default_tool
            .as_ref()
            .map(|tool| self.tool_label(tool))
            .unwrap_or_else(|| t("steam_default").to_string());
        let tool_input = |input: &Entity<InputState>, p: Palette| {
            div().w(px(230.)).child(
                Input::new(input)
                    .h(px(34.))
                    .rounded(px(8.))
                    .bg(p.field),
            )
        };
        let hint = |title: &'static str, subtitle: &'static str| {
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(div().child(title))
                .child(div().text_size(px(11.)).text_color(p.muted).child(subtitle))
        };

        div().flex_1().min_h_0().overflow_y_scrollbar().child(
            div().w_full().flex().justify_center().child(
                div()
                    .w(px(640.))
                    .max_w_full()
                    .p_6()
                    .flex()
                    .flex_col()
                    .gap_5()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(heading(t("settings_appearance")))
                            .child(
                                card(p)
                                    .child(setting_row(t("settings_theme"), theme_control, p)),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(heading(t("settings_language")))
                            .child(card(p).children(language_rows)),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(heading(t("settings_tools")))
                            .child(
                                card(p)
                                    .child(setting_row(
                                        t("show_previews"),
                                        Switch::new("show-previews")
                                            .checked(self.settings.show_previews)
                                            .on_click(cx.listener(|this, value: &bool, _, cx| {
                                                this.settings.show_previews = *value;
                                                this.settings.save();
                                                cx.notify();
                                            })),
                                        p,
                                    ))
                                    .child(setting_row(
                                        t("show_niche"),
                                        Switch::new("show-niche")
                                            .checked(self.settings.show_niche)
                                            .on_click(cx.listener(|this, value: &bool, _, cx| {
                                                this.settings.show_niche = *value;
                                                this.settings.save();
                                                cx.notify();
                                            })),
                                        p,
                                    ))
                                    .child(setting_row(
                                        t("show_legacy"),
                                        Switch::new("show-legacy")
                                            .checked(self.settings.show_legacy)
                                            .on_click(cx.listener(|this, value: &bool, _, cx| {
                                                this.settings.show_legacy = *value;
                                                this.settings.save();
                                                cx.notify();
                                            })),
                                        p,
                                    ))
                                    .child(setting_row(
                                        t("check_updates_on_start"),
                                        Switch::new("updates-on-start")
                                            .checked(self.settings.check_updates_on_start)
                                            .on_click(cx.listener(|this, value: &bool, _, cx| {
                                                this.settings.check_updates_on_start = *value;
                                                this.settings.save();
                                                cx.notify();
                                            })),
                                        p,
                                    )),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(heading(self.launcher.as_ref().map_or("Steam", |launcher| launcher.name)))
                            .child(
                                card(p)
                                    .child(setting_row(
                                        t("launcher_folder"),
                                        div().min_w(px(260.)).text_size(px(12.)).text_color(p.muted).truncate().child(launcher_folder),
                                        p,
                                    ))
                                    .when(self.is_steam(), |card| card.child(setting_row(
                                        t("steam_default_setting"),
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_2()
                                            .child(
                                                div()
                                                    .min_w(px(180.)).max_w(px(260.))
                                                    .truncate()
                                                    .text_size(px(12.))
                                                    .text_color(p.muted)
                                                    .child(default_label),
                                            )
                                            .child(
                                                pill("change-default", t("change"), Look::Plain, true, p)
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.open_picker(0, t("steam_default_setting").into(), cx);
                                                    })),
                                            ),
                                        p,
                                    ))),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(heading(t("settings_network")))
                            .child(
                                card(p)
                                    .child(setting_row(
                                        hint(t("github_token"), t("github_token_hint")),
                                        tool_input(&self.token, p),
                                        p,
                                    ))
                                    .child(setting_row(
                                        hint(t("proxy"), t("proxy_hint")),
                                        tool_input(&self.proxy, p),
                                        p,
                                    ))
                                    .child(setting_row(
                                        hint(t("github_mirror"), t("github_mirror_hint")),
                                        tool_input(&self.mirror, p),
                                        p,
                                    ))
                                    .child(setting_row(
                                        hint(t("download_limit"), t("download_limit_hint")),
                                        tool_input(&self.limit, p),
                                        p,
                                    )),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(heading(t("maintenance")))
                            .child(
                                card(p).child(setting_row(
                                    t("clear_cache"),
                                    pill("clear-cache", t("clear_cache"), Look::Plain, true, p)
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            match proton::clear_cache() {
                                                Ok(()) => this.say(t("cache_cleared").into()),
                                                Err(e) => this.fail("cache_failed", e),
                                            }
                                            cx.notify();
                                        })),
                                    p,
                                )),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(heading(t("settings_about")))
                            .child(
                                card(p)
                                    .child(setting_row(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap_1()
                                            .child(div().font_weight(FontWeight::SEMIBOLD).child("Proton Manager"))
                                            .child(div().text_size(px(12.)).text_color(p.muted).child(t("about_text"))),
                                        div().flex_none().text_size(px(12.)).text_color(p.muted).child(format!("v{}", env!("CARGO_PKG_VERSION"))),
                                        p,
                                    ))
                                    .child(setting_row(
                                        t("credits_label"),
                                        div().min_w(px(260.)).text_size(px(12.)).text_color(p.muted).truncate().child("EDM · pranavo72bex · GPL-3.0-or-later icons"),
                                        p,
                                    )),
                            ),
                    ),
            ),
        )
    }

    fn footer(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let pending = self.updates.len();
        let counts = match self.view {
            View::Games => format!("{} {}", self.games.len(), t("games")),
            _ => {
                let base = format!(
                    "{} {} · {} {}",
                    self.available().len(),
                    t("available"),
                    self.installed_tools.len(),
                    t("sidebar_installed").to_lowercase(),
                );
                if pending > 0 {
                    format!("{base} · {pending} {}", t("updates_available"))
                } else {
                    base
                }
            }
        };
        div()
            .flex_none()
            .flex()
            .items_center()
            .gap_3()
            .h(px(36.))
            .px_4()
            .bg(p.sidebar)
            .border_t_1()
            .border_color(p.separator)
            .text_size(px(12.))
            .text_color(p.muted)
            .child(counts)
            .children(self.download.as_ref().map(|d| {
                let fraction = d.progress.fraction();
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .justify_end()
                    .gap_2()
                    .child(div().truncate().child(match self.queue.len() {
                        0 => d.job.entry.name.clone(),
                        more => format!("{} +{more}", d.job.entry.name),
                    }))
                    .child(div().w(px(120.)).flex_none().child(hairline(fraction, p)))
                    .child(format!("{:.0}%", fraction * 100.))
                    .child(
                        pill("cancel-download", t("cancel"), Look::Plain, true, p)
                            .h(px(22.))
                            .on_click(cx.listener(|this, _, _, cx| this.cancel_all(cx))),
                    )
            }))
    }

    fn picker_overlay(&self, p: Palette, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let picker = self.picker.as_ref()?;
        let current = if picker.app_id == 0 {
            self.default_tool.clone()
        } else {
            self.games
                .iter()
                .find(|game| game.app_id == picker.app_id)
                .and_then(|game| game.tool.clone())
        };
        let app_id = picker.app_id;
        let mut rows: Vec<AnyElement> = Vec::new();
        for (index, (label, tool)) in picker.options.iter().cloned().enumerate() {
            let chosen = app_id != BULK_APP && current == tool;
            let owned = tool.clone();
            rows.push(
                div()
                    .id(("pick", index))
                    .flex()
                    .items_center()
                    .justify_between()
                    .min_h(px(40.))
                    .px_4()
                    .gap_3()
                    .cursor_pointer()
                    .tab_index(0)
                    .focus_visible(move |s| s.bg(p.hover))
                    .hover(move |s| s.bg(p.hover))
                    .border_b_1()
                    .border_color(p.separator)
                    .child(div().min_w_0().truncate().child(label))
                    .child(div().size(px(14.)).flex_none().rounded_full().border_1().border_color(if chosen { p.bar } else { p.separator }).when(chosen, |dot| dot.bg(p.bar)))
                    .on_click(cx.listener(move |this, _, _, cx| this.choose_tool(app_id, owned.clone(), cx)))
                    .into_any_element(),
            );
        }
        Some(
            div()
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .occlude()
                .flex()
                .items_center()
                .justify_center()
                .bg(gpui::Rgba { r: 0., g: 0., b: 0., a: 0.45 })
                .on_mouse_down(gpui::MouseButton::Left, cx.listener(|this, _, _, cx| {
                    this.picker = None;
                    cx.notify();
                }))
                .child(
                    div()
                        .w(px(420.))
                        .max_w_full()
                        .max_h(px(520.))
                        .flex()
                        .flex_col()
                        .rounded(px(12.))
                        .border_1()
                        .border_color(p.separator)
                        .bg(p.background)
                        .overflow_hidden()
                        .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .child(
                            div()
                                .flex_none()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap_3()
                                .px_4()
                                .py_3()
                                .border_b_1()
                                .border_color(p.separator)
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap_1()
                                        .min_w_0()
                                        .child(div().font_weight(FontWeight::SEMIBOLD).child(t("choose_proton")))
                                        .child(div().text_size(px(12.)).text_color(p.muted).truncate().child(picker.name.clone())),
                                )
                                .child(
                                    div()
                                        .id("close-picker")
                                        .p_1()
                                        .rounded(px(6.))
                                        .cursor_pointer()
                                        .tab_index(0)
                                        .hover(move |s| s.bg(p.hover))
                                        .child(icon("icons/close.svg", 16., p.muted))
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.picker = None;
                                            cx.notify();
                                        })),
                                ),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_h_0()
                                .overflow_y_scrollbar()
                                .flex()
                                .flex_col()
                                .children(rows),
                        ),
                ),
        )
    }

    /// The panel of one game: its launch options, and shortcuts to what belongs to it.
    fn editor_overlay(&self, p: Palette, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let game = self.games.iter().find(|game| Some(game.app_id) == self.editing)?;
        let id = game.app_id;
        let options = self.launch_input.read(cx).value().to_string();
        let heading = |word: &'static str| div().text_size(px(12.)).text_color(p.muted).child(word);
        let presets = PRESETS.map(|(name, option)| {
            let look = if proton::has_option(&options, option) { Look::Main } else { Look::Plain };
            pill(name, name, look, true, p)
                .tooltip(move |window, cx| Tooltip::new(option).build(window, cx))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.launch_input.update(cx, |state, cx| {
                        let value = proton::toggle_option(&state.value(), option);
                        state.set_value(value, window, cx);
                    });
                    cx.notify();
                }))
        });
        let folder = |id: &'static str, word: &'static str, path: &Path, cx: &mut Context<Self>| {
            let (there, path) = (path.is_dir(), path.to_owned());
            pill(id, word, Look::Plain, there, p).when(there, |b| {
                b.on_click(cx.listener(move |_, _, _, cx| cx.open_with_system(&path)))
            })
        };
        let link = |id: &'static str, word: &'static str, url: String, cx: &mut Context<Self>| {
            pill(id, word, Look::Plain, true, p).on_click(cx.listener(move |_, _, _, cx| cx.open_url(&url)))
        };
        let close = |this: &mut Self, cx: &mut Context<Self>| {
            this.editing = None;
            cx.notify();
        };
        Some(
            div()
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .occlude()
                .flex()
                .items_center()
                .justify_center()
                .bg(gpui::Rgba { r: 0., g: 0., b: 0., a: 0.45 })
                .on_mouse_down(gpui::MouseButton::Left, cx.listener(move |this, _, _, cx| close(this, cx)))
                .child(
                    div()
                        .w(px(520.))
                        .max_w_full()
                        .flex()
                        .flex_col()
                        .gap_3()
                        .p_4()
                        .rounded(px(12.))
                        .border_1()
                        .border_color(p.separator)
                        .bg(p.background)
                        .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .child(div().truncate().font_weight(FontWeight::SEMIBOLD).child(game.name.clone()))
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .gap_2()
                                .child(link("play", t("play"), format!("steam://rungameid/{id}"), cx))
                                .child(link("protondb", "ProtonDB", format!("https://www.protondb.com/app/{id}"), cx))
                                .child(folder("game-folder", t("open_folder"), &game.folder, cx))
                                .child(folder("game-prefix", t("open_prefix"), &game.prefix, cx)),
                        )
                        .child(heading(t("launch_options")))
                        .child(Input::new(&self.launch_input).h(px(34.)).rounded(px(8.)).bg(p.field))
                        .child(div().flex().flex_wrap().gap_2().children(presets))
                        .child(
                            div()
                                .flex()
                                .justify_end()
                                .gap_2()
                                .child(
                                    pill("close-editor", t("cancel"), Look::Plain, true, p)
                                        .on_click(cx.listener(move |this, _, _, cx| close(this, cx))),
                                )
                                .child(
                                    pill("save-options", t("save"), Look::Main, true, p)
                                        .on_click(cx.listener(|this, _, _, cx| this.save_launch_options(cx))),
                                ),
                        ),
                ),
        )
    }
}

impl Render for Manager {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::of(window.appearance(), self.settings.theme);
        let content = match self.view {
            View::Tools => div()
                .flex_1()
                .min_w_0()
                .min_h_0()
                .flex()
                .flex_col()
                .child(self.table(p, cx))
                .into_any_element(),
            View::Games => self.games_table(p, cx).into_any_element(),
            View::Settings => self.settings_view(p, cx).into_any_element(),
        };
        div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .bg(p.background)
            .text_color(p.text)
            .text_size(px(13.))
            .child(
                TitleBar::new().child(
                    div()
                        .flex_1()
                        .text_center()
                        .text_size(px(13.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(self.title()),
                ),
            )
            .when(self.view != View::Settings, |root| root.child(self.toolbar(p, cx)))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .child(self.sidebar(p, cx))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .min_h_0()
                            .flex()
                            .flex_col()
                            .children(self.pending_banner(p, cx))
                            .children(self.banner(p, cx))
                            .child(content),
                    ),
            )
            .child(self.footer(p, cx))
            .children(self.editor_overlay(p, cx))
            .children(self.picker_overlay(p, cx))
    }
}

fn sidebar_row(chosen: bool, icon_path: &'static str, label: &'static str, p: Palette) -> Stateful<Div> {
    div()
        .id(label)
        .relative()
        .flex()
        .items_center()
        .gap_2()
        .h(px(28.))
        .px_2()
        .rounded(px(6.))
        .cursor_pointer()
        .tab_index(0)
        .focus_visible(move |s| s.border_2().border_color(p.accent_text))
        .map(|row| {
            if chosen {
                row.bg(p.chosen()).text_color(p.accent_text).child(chosen_bar(p))
            } else {
                row.hover(move |s| s.bg(p.hover))
            }
        })
        .child(icon(icon_path, 16., if chosen { p.accent_text } else { p.muted }))
        .child(div().truncate().child(label))
}

fn section(word: &'static str, p: Palette) -> Div {
    div().px_2().pt_2().pb_1().text_size(px(11.)).font_weight(FontWeight::SEMIBOLD).text_color(p.muted).child(word)
}

fn icon_button(id: impl Into<gpui::ElementId>, path: &'static str, word: &'static str, p: Palette) -> Stateful<Div> {
    div()
        .id(id)
        .flex_none()
        .p_1()
        .rounded(px(6.))
        .border_1()
        .border_color(gpui::transparent_black())
        .cursor_pointer()
        .tab_index(0)
        .focus_visible(move |s| s.border_color(p.accent_text))
        .hover(move |s| s.bg(p.hover))
        .tooltip(move |window, cx| Tooltip::new(word).build(window, cx))
        .child(icon(path, 16., p.muted))
}

fn empty_state(words: &'static str, p: Palette) -> impl IntoElement {
    div()
        .flex_1()
        .flex()
        .items_center()
        .justify_center()
        .text_color(p.muted)
        .child(words)
}

fn card(p: Palette) -> Div {
    div()
        .flex()
        .flex_col()
        .rounded(px(10.))
        .border_1()
        .border_color(p.separator)
        .bg(p.sidebar)
        .overflow_hidden()
}

fn setting_row(label: impl IntoElement, control: impl IntoElement, p: Palette) -> Div {
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap_3()
        .min_h(px(52.))
        .px_4()
        .py_2()
        .border_b_1()
        .border_color(p.separator)
        .child(div().flex_1().min_w_0().child(label))
        .child(control)
}

fn icon(path: &'static str, points: f32, colour: Rgba) -> impl IntoElement {
    svg().path(path).size(px(points)).flex_none().text_color(colour)
}

fn chosen_bar(p: Palette) -> Div {
    div()
        .absolute()
        .left_0()
        .top(px(5.))
        .bottom(px(5.))
        .w(px(3.))
        .rounded_full()
        .bg(p.accent_text)
}

fn hairline(fraction: f32, p: Palette) -> Div {
    div()
        .w_full()
        .h(px(4.))
        .rounded_full()
        .bg(p.separator)
        .child(div().h_full().w(relative(fraction)).rounded_full().bg(p.bar))
}

fn columns(
    name: Div,
    source: SharedString,
    size: SharedString,
    status: Div,
    action: impl IntoElement,
) -> Div {
    div()
        .flex()
        .items_center()
        .gap_3()
        .px_3()
        .child(name.flex_1().min_w_0())
        .child(div().flex_none().w(px(120.)).truncate().child(source))
        .child(div().flex_none().w(px(72.)).text_right().child(size))
        .child(status.flex_none().w(px(110.)).truncate())
        .child(div().flex_none().w(px(210.)).flex().justify_end().child(action))
}

fn tag_label(word: &'static str, colour: Rgba, p: Palette) -> Div {
    div()
        .flex_none()
        .px_1()
        .py(px(1.))
        .rounded(px(4.))
        .border_1()
        .border_color(p.separator)
        .text_size(px(10.))
        .text_color(colour)
        .child(word)
}

#[derive(Clone, Copy, PartialEq)]
enum Look {
    Main,
    Plain,
    Danger,
}

fn pill(
    id: impl Into<gpui::ElementId>,
    word: impl Into<SharedString>,
    look: Look,
    enabled: bool,
    p: Palette,
) -> Stateful<Div> {
    let word = word.into();
    div()
        .id(id)
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .h(px(26.))
        .px_3()
        .rounded_full()
        .border_1()
        .text_size(px(12.))
        .map(|b| match look {
            Look::Main => b
                .bg(p.accent)
                .border_color(p.accent)
                .text_color(p.on_accent)
                .font_weight(FontWeight::SEMIBOLD),
            Look::Plain => b.border_color(p.separator).text_color(p.text),
            Look::Danger => b.border_color(p.separator).text_color(p.warning),
        })
        .map(|b| {
            if enabled {
                b.cursor_pointer()
                    .tab_index(0)
                    .focus_visible(move |s| s.border_color(p.accent_text))
                    .hover(move |s| if look == Look::Main { s.opacity(0.9) } else { s.bg(p.hover) })
            } else {
                b.opacity(0.4)
            }
        })
        .child(word)
}

fn size_text(bytes: u64) -> String {
    format!("{:.1} MB", bytes as f64 / 1e6)
}

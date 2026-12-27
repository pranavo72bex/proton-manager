use std::{
    collections::{HashMap, HashSet, VecDeque},
    path::{Path, PathBuf},
    sync::Arc,
    thread::JoinHandle,
    time::{Duration, Instant, SystemTime},
};

use gpui::{
    AnyElement, App, Context, Div, Entity, FocusHandle, FontWeight, IntoElement, Keystroke, PathPromptOptions, PlatformInput,
    Render, Rgba, SharedString, Stateful, Task, Window, WindowBounds, div, point, prelude::*, px, relative, svg, uniform_list,
};
use gpui_component::{
    FocusTrapElement, TitleBar,
    input::{Input, InputEvent, InputState},
    scroll::ScrollableElement,
    switch::Switch,
    tooltip::Tooltip,
};

use crate::{
    catalog, cleanup,
    compat::{self, AntiCheat},
    folders,
    gamepad::{Echo, Pads, Press, SCAN_TIME},
    help::{self, Setup},
    history,
    i18n::{self, LANGUAGES, t},
    launcher::{self, Kind, Launcher},
    log, lutris, optiscaler,
    proton::{self, Change, Entry, Game, Installed, Net, Origin, Progress, Source, Update},
    runner,
    settings::{Settings, Theme},
    status::{self, Problem},
    store,
    system::{self, System},
    theme::Palette,
    tinkergame,
};
use proton_core::Category;

mod editor;
mod health;
mod shelf;

#[derive(Clone, Copy, Debug, PartialEq)]
enum View {
    /// Every launcher at once.
    All,
    Tools,
    Games,
    System,
    Settings,
}

/// Where the keyboard and a controller can go.
struct Focus {
    sidebar: FocusHandle,
    content: FocusHandle,
    overlay: FocusHandle,
    /// What had the focus before the overlay opened.
    before: Option<FocusHandle>,
    in_overlay: bool,
}

/// The list on the page, which draws only the rows in view.
#[derive(Default)]
struct Rows {
    focus: Option<FocusHandle>,
    scroll: gpui::UniformListScrollHandle,
    drawn: std::ops::Range<usize>,
    count: usize,
}

impl Rows {
    fn drew(&mut self, range: &std::ops::Range<usize>, count: usize) {
        (self.drawn, self.count) = (range.clone(), count);
    }

    fn track(&self, list: gpui::UniformList) -> gpui::UniformList {
        list.track_scroll(&self.scroll).when_some(self.focus.as_ref(), |list, focus| list.track_focus(focus))
    }
}

/// The column of a game's Proton version.
const VERSION_WIDTH: gpui::Pixels = px(170.);

#[derive(Clone, Copy, Debug, PartialEq)]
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

    fn image(self) -> Image {
        match self {
            Self::Overview => Image::Icon("icons/place-all.svg"),
            Self::Installed => Image::Icon("icons/place-finished.svg"),
            Self::From(source) => source_image(source),
        }
    }
}

/// What stands before a name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Image {
    Icon(&'static str),
    Initials(&'static str),
}

fn source_image(source: Source) -> Image {
    let provider = match source {
        Source::Valve => return Image::Icon("icons/kind-apps.svg"),
        Source::Other => return Image::Icon("icons/kind-archives.svg"),
        Source::Provider(provider) => provider,
    };
    Image::Initials(match provider.id {
        "proton-ge" => "GE",
        "proton-cachyos" => "CO",
        "dw-proton" => "DW",
        "proton-cachyos-wineland" => "WL",
        "proton-em" => "EM",
        "proton-tkg" => "TK",
        "luxtorpeda" => "LX",
        "tinkergame" => "TG",
        "steamtinkerlaunch" => "ST",
        "proton-ge-rtsp" => "RT",
        "rosemary" => "RO",
        "we-proton" => "WE",
        "proton-anime" => "AN",
        "proton-hevc" => "HE",
        "boxtron" => "BX",
        "roberta" => "RB",
        "wine-vanilla" => "WV",
        "wine-staging" => "WS",
        "wine-proton" => "WP",
        "wine-staging-tkg" => "WT",
        "dxvk-doitsujin" => "DX",
        "dxvk-sarek" => "DS",
        "dxvk-gplasync-ph42on" => "DG",
        "dxvk-nightly" => "DN",
        "vkd3d-proton" => "VK",
        "vkd3d-lutris" => "VL",
        "vkd3d-proton-nightly" => "VN",
        _ => return Image::Icon("icons/kind-archives.svg"),
    })
}

fn launcher_icon(kind: Kind) -> &'static str {
    match kind {
        Kind::Steam => "icons/launcher-steam.svg",
        Kind::Lutris => "icons/launcher-lutris.svg",
        Kind::Heroic => "icons/launcher-heroic.svg",
        Kind::Epic | Kind::EpicLinux => "icons/launcher-epic.svg",
        Kind::Bottles => "icons/launcher-bottles.svg",
        Kind::WineZgui => "icons/launcher-winezgui.svg",
        Kind::Faugus => "icons/launcher-faugus.svg",
        Kind::ProtonAutogen => "icons/launcher-protonautogen.svg",
        Kind::Custom => "icons/kind-archives.svg",
    }
}

/// The name of a page in the settings file.
fn page_name(view: View, place: Place) -> String {
    match (view, place) {
        (View::All, _) => "all".into(),
        (View::Games, _) => "games".into(),
        (View::System, _) => "system".into(),
        (View::Settings, _) => "settings".into(),
        (View::Tools, Place::Overview) => "overview".into(),
        (View::Tools, Place::Installed) => "installed".into(),
        (View::Tools, Place::From(source)) => match source {
            Source::Provider(provider) => format!("source:{}", provider.id),
            _ => format!("source:{}", source.name()),
        },
    }
}

fn page_named(name: &str) -> (View, Place) {
    let pages = [
        (View::All, Place::Overview),
        (View::Games, Place::Overview),
        (View::System, Place::Overview),
        (View::Settings, Place::Overview),
        (View::Tools, Place::Installed),
    ];
    let sources = proton::sources().into_iter().map(|source| (View::Tools, Place::From(source)));
    let mut pages = pages.into_iter().chain(sources);
    pages.find(|(view, place)| page_name(*view, *place) == name).unwrap_or((View::Tools, Place::Overview))
}

#[derive(Clone, Copy, PartialEq)]
enum GameFilter {
    All,
    Custom,
    Options,
    Missing,
}

/// Sorts games by name, or by the version they use: families together, the newest first.
fn sort_games(games: &mut [Game], by_tool: bool, label: impl Fn(&str) -> String) {
    games.sort_by_cached_key(|game| {
        let tool = game.tool.as_deref().filter(|_| by_tool).map(|tool| system::version_order(&label(tool)));
        (by_tool && tool.is_none(), tool, game.name.to_lowercase())
    });
}

/// A list that opens over the page.
#[derive(Clone, Copy, PartialEq)]
enum List {
    Welcome,
    Languages,
    Downloads,
}

/// A word with the keys that do the same.
fn with_keys(word: &'static str, key: &str) -> SharedString {
    format!("{} ({}+{key})", t(word), t("ctrl_key")).into()
}

/// The short guide with pictures.
const GUIDE: &str = "https://github.com/pranavo72bex/proton-manager#install-choose-play";

#[derive(Default)]
struct Notice {
    error: bool,
    text: String,
    /// What the user can do about an error.
    next: Option<&'static str>,
    retry: Option<Retry>,
    /// The changes that bring back what was there before.
    undo: Vec<(Launcher, Change)>,
}

enum Retry {
    Lists,
    Download(Box<Job>),
}

/// What to do about an error that `fail` shows.
fn next_step(what: &str) -> &'static str {
    match what {
        "badges_failed" | "catalog_failed" | "community_failed" | "download_failed" | "load_failed" | "saved_list" => t("next_online"),
        "file_failed" => t("next_file"),
        "add_folder_failed" | "folder_is_known" => t("next_folder"),
        "games_lose_tool" => t("next_choose"),
        "lsfg_failed" | "optiscaler_failed" | "restart_failed" | "run_failed" | "setup_failed" => t("next_check"),
        _ => t("next_files"),
    }
}

/// The change that brings back what `change` replaces.
fn undo_of(change: &Change, games: &[Game], default_tool: Option<&String>) -> Option<Change> {
    let game = |id: u32| games.iter().find(|game| game.app_id == id);
    match change {
        Change::Tool(0, _) => Some(Change::Tool(0, default_tool.cloned())),
        Change::Tool(id, _) => Some(Change::Tool(*id, game(*id)?.tool.clone())),
        Change::LaunchOptions(id, _) => Some(Change::LaunchOptions(*id, game(*id)?.launch_options.clone())),
        Change::Setting(id, section, key, _) => Some(Change::Setting(*id, section, key, game(*id)?.settings[*section][*key].clone())),
        Change::Remove(_) => None,
    }
}

/// What a new version still needs before a game uses it.
struct Offer {
    launcher: Launcher,
    /// The name Steam stores; none for a tool that is not a Proton build.
    tool: Option<String>,
    restart: bool,
    /// A game runs, and the user was told that it closes with Steam.
    warned: bool,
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

/// How often automatic updates look for new releases while the app is open.
const AUTO_UPDATE_TIME: Duration = Duration::from_secs(60 * 60);
/// How long a game may take to open its window.
const GAME_START_TIME: Duration = Duration::from_secs(60);

/// Runs a program on its own, so it outlives this app and leaves no zombie.
fn run(command: &[impl AsRef<std::ffi::OsStr>]) -> std::io::Result<()> {
    use std::os::unix::process::CommandExt;
    let mut process = std::process::Command::new(&command[0]);
    let mut child = process
        .args(&command[1..])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .process_group(0)
        .spawn()?;
    std::thread::spawn(move || child.wait());
    Ok(())
}

pub struct Manager {
    view: View,
    place: Place,
    settings: Settings,
    online: Vec<Entry>,
    shelves: Vec<shelf::Shelf>,
    /// Show only the games, or only the tools, of every launcher.
    shelf_filter: Option<View>,
    /// Files of this launcher that could not be read, and why its files cannot be changed.
    unread: Vec<String>,
    blocked: Vec<String>,
    /// The warnings that the user closed; others appear again.
    hidden_warnings: Vec<String>,
    /// The text for a bug report, once it was asked for.
    report: Option<SharedString>,
    /// For each installed folder: whether it came from elsewhere, and whether it is whole.
    states: HashMap<PathBuf, (bool, bool)>,
    /// What stands in the way of each game.
    problems: HashMap<u32, Vec<Problem>>,
    /// The size on disk, for the folder as it was at that time.
    sizes: HashMap<PathBuf, (Option<SystemTime>, u64)>,
    launchers: Vec<Launcher>,
    launcher: Option<Launcher>,
    installed: Installed,
    /// Installed tools, updates and Steam's names for the tools, kept between frames.
    installed_tools: Vec<Entry>,
    updates: Vec<Update>,
    /// A newer version of this app.
    newer: Option<String>,
    backups: Vec<cleanup::Backup>,
    tool_names: HashMap<PathBuf, String>,
    games: Vec<Game>,
    /// Edits that wait until their launcher closes.
    pending: Vec<(Launcher, Change)>,
    /// Start Steam again once the waiting edits are saved.
    /// When Steam was asked to close; it is started again after the save.
    reopen_steam: Option<Instant>,
    offer: Option<Offer>,
    polling: bool,
    /// Edits that are being written now.
    saving: Vec<(Launcher, Change)>,
    /// Held by the thread that writes them, so that closing the window can wait for it.
    writing: Arc<()>,
    saved_text: Option<String>,
    /// What brings back the state before the edits that `saved_text` is about.
    saved_undo: Vec<(Launcher, Change)>,
    /// The user was told that closing loses the waiting edits.
    close_warned: bool,
    /// An uninstall that needs a second click, because games use the version.
    confirming: Option<PathBuf>,
    loading: usize,
    notice: Option<Notice>,
    download: Option<Download>,
    removing: Option<String>,
    picker: Option<Picker>,
    list: Option<List>,
    /// The page, launcher and language that the search field was prepared for.
    shown_page: Option<(View, Place, Option<&'static str>, Option<String>)>,
    /// The lists that could not be read: an endpoint, "installed" or "games".
    failed: HashSet<&'static str>,
    game_filter: GameFilter,
    sort_by_tool: bool,
    search: Entity<InputState>,
    token: Entity<InputState>,
    proxy: Entity<InputState>,
    mirror: Entity<InputState>,
    limit: Entity<InputState>,
    catalog: Entity<InputState>,
    reports: Entity<InputState>,
    launch_input: Entity<InputState>,
    default_tool: Option<String>,
    /// Downloads waiting to run after the current one.
    queue: VecDeque<Job>,
    startup_checked: bool,
    selected: HashSet<u32>,
    /// The game whose panel is open.
    editor: Option<editor::Editor>,
    focus: Focus,
    rows: Rows,
    /// Tells presses of a controller from the same presses that Steam sends as keys.
    echo: Echo<bool>,
    from_gamepad: bool,
    /// OptiScaler being put beside a game; the editor can be closed meanwhile.
    scaling: Option<Arc<Progress>>,
    /// What other players report, once the user looked at it.
    community: Option<crate::community::Community>,
    counting: Option<Arc<Progress>>,
    scaler: Option<optiscaler::Release>,
    window_active: bool,
    gamepads: Task<()>,
    resized: bool,
    /// When a game was started from here; the controller belongs to it from then on.
    playing: Option<Instant>,
    system: System,
    /// A backup, a deletion or a search for unused files is running.
    tidying: bool,
    unused: Option<health::Unused>,
    anti_cheat: HashMap<u32, AntiCheat>,
    ratings: compat::Ratings,
    /// True while badges load, and after they failed, so that it is not tried on every visit.
    badges_asked: bool,
}

impl Manager {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let (settings, settings_problem) = Settings::load();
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
                this.save_settings();
                cx.notify();
            }
        })
        .detach();
        let proxy = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("http://127.0.0.1:8080")
                .default_value(settings.proxy.clone())
        });
        cx.subscribe(&proxy, |this, _, event, cx| {
            if matches!(event, InputEvent::Change) {
                this.settings.proxy = this.proxy.read(cx).value().trim().to_string();
                this.save_settings();
                cx.notify();
            }
        })
        .detach();
        let mirror = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("https://")
                .default_value(settings.github_mirror.clone())
        });
        cx.subscribe(&mirror, |this, _, event, cx| {
            if matches!(event, InputEvent::Change) {
                this.settings.github_mirror = this.mirror.read(cx).value().trim().to_string();
                this.save_settings();
                cx.notify();
            }
        })
        .detach();
        let catalog = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("/home/…/tools.json, https://")
                .default_value(settings.catalog.clone())
        });
        cx.subscribe(&catalog, |this, _, event, cx| {
            if matches!(event, InputEvent::Change) {
                this.settings.catalog = this.catalog.read(cx).value().trim().to_string();
                this.save_settings();
                cx.notify();
            }
        })
        .detach();
        let reports = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(crate::community::PROJECT)
                .default_value(settings.reports.clone())
        });
        cx.subscribe(&reports, |this, _, event, cx| {
            if matches!(event, InputEvent::Change) {
                this.settings.reports = this.reports.read(cx).value().trim().to_string();
                this.save_settings();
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
                this.save_settings();
                cx.notify();
            }
        })
        .detach();
        let launch_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(t("launch_options_hint"))
        });
        cx.subscribe_in(&launch_input, window, |this, _, event, window, cx| {
            if matches!(event, InputEvent::Change) {
                this.show_custom(window, cx);
                cx.notify();
            }
        })
        .detach();
        cx.observe_keystrokes(|this, event, window, cx| {
            let key = event.keystroke.key.as_str();
            if this.in_overlay() {
                if key == "escape" {
                    this.escape(cx);
                }
                return;
            }
            if event.keystroke.modifiers != gpui::Modifiers::control() {
                return;
            }
            match key {
                "f" if this.has_toolbar() => this.search.update(cx, |search, cx| search.focus(window, cx)),
                "r" if this.loading == 0 => this.refresh(true, cx),
                "b" => this.toggle_sidebar(cx),
                "," => this.view = View::Settings,
                _ => return,
            }
            cx.notify();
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
                this.playing = None;
                this.find_launchers();
                this.read_installed(cx);
                this.read_games();
                this.read_badges(cx);
                this.gamepads = Self::read_gamepads(window, cx);
                cx.notify();
            } else {
                this.gamepads = Task::ready(());
            }
        })
        .detach();

        cx.observe_window_bounds(window, |this, window, _| {
            // A maximized window keeps the size it had before.
            if let WindowBounds::Windowed(bounds) = window.window_bounds() {
                this.settings.window = Some((bounds.size.width.into(), bounds.size.height.into()));
                this.resized = true;
            }
        })
        .detach();

        // The sources of the user must be there before the page that was open last.
        let opened = catalog::open(&settings.catalog);
        let (view, place) = page_named(&settings.page);
        let mut this = Self {
            view,
            place,
            list: (!settings.welcomed).then_some(List::Welcome),
            settings,
            online: Vec::new(),
            shelves: Vec::new(),
            shelf_filter: None,
            unread: Vec::new(),
            blocked: Vec::new(),
            hidden_warnings: Vec::new(),
            report: None,
            states: HashMap::new(),
            problems: HashMap::new(),
            sizes: HashMap::new(),
            launchers: Vec::new(),
            launcher: None,
            installed: Installed::default(),
            installed_tools: Vec::new(),
            updates: Vec::new(),
            newer: None,
            backups: Vec::new(),
            tool_names: HashMap::new(),
            pending: Vec::new(),
            reopen_steam: None,
            offer: None,
            polling: false,
            saving: Vec::new(),
            writing: Arc::new(()),
            saved_text: None,
            saved_undo: Vec::new(),
            close_warned: false,
            confirming: None,
            games: Vec::new(),
            loading: 0,
            notice: None,
            download: None,
            removing: None,
            picker: None,
            shown_page: None,
            failed: HashSet::new(),
            game_filter: GameFilter::All,
            sort_by_tool: false,
            search,
            token,
            proxy,
            mirror,
            limit,
            catalog,
            reports,
            launch_input,
            default_tool: None,
            queue: VecDeque::new(),
            startup_checked: false,
            selected: HashSet::new(),
            editor: None,
            focus: Focus {
                sidebar: cx.focus_handle(),
                content: cx.focus_handle(),
                overlay: cx.focus_handle(),
                before: None,
                in_overlay: false,
            },
            rows: Rows::default(),
            echo: Echo::default(),
            from_gamepad: false,
            scaling: None,
            community: None,
            counting: None,
            scaler: None,
            window_active: true,
            gamepads: Task::ready(()),
            resized: false,
            playing: None,
            system: System::default(),
            tidying: false,
            unused: None,
            anti_cheat: HashMap::new(),
            ratings: compat::Ratings::new(),
            badges_asked: false,
        };
        this.find_launchers();
        this.refresh(false, cx);
        if let Some(problem) = settings_problem {
            this.fail("settings_damaged", problem);
        }
        if let Err(e) = opened {
            this.fail("catalog_failed", e);
        }
        if this.settings.check_updates_on_start {
            this.check_app(cx);
        }
        this.watch_gamepads(window, cx);
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(AUTO_UPDATE_TIME).await;
                let checked = this.update(cx, |this, cx| {
                    if this.settings.auto_update && this.loading == 0 {
                        this.refresh(false, cx);
                    }
                });
                if checked.is_err() {
                    break;
                }
            }
        })
        .detach();
        this
    }

    fn watch_gamepads(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let manager = cx.weak_entity();
        cx.intercept_keystrokes(move |event, _, cx| {
            let press = match event.keystroke.key.as_str() {
                "enter" => Press::Enter,
                "escape" => Press::Escape,
                _ => return,
            };
            let echo = manager.update(cx, |this, _| !this.from_gamepad && this.echo.repeats(&false, press, Instant::now()));
            if echo.unwrap_or(false) {
                cx.stop_propagation();
            }
        })
        .detach();
        self.gamepads = Self::read_gamepads(window, cx);
    }

    /// Runs only while the window is active. Dropping it closes the devices, so nothing of a game's input is read here.
    fn read_gamepads(window: &mut Window, cx: &mut Context<Self>) -> Task<()> {
        cx.spawn_in(window, async move |this, cx| {
            let mut pads = Pads::default();
            loop {
                // A game that never opened its window must not keep the controller for ever.
                let reads = |this: &Self, _: &App| this.playing.is_none_or(|start| start.elapsed() > GAME_START_TIME);
                let Ok(reads) = this.read_with(cx, reads) else {
                    break;
                };
                if reads {
                    for press in pads.poll(Instant::now()) {
                        // The manager must not be borrowed while the window handles a key.
                        let _ = cx.update(|window, cx| {
                            if let Some(this) = this.upgrade() {
                                Self::press(&this, press, window, cx);
                            }
                        });
                    }
                } else {
                    pads = Pads::default();
                }
                let wait = if pads.connected() { Duration::from_millis(16) } else { SCAN_TIME };
                cx.background_executor().timer(wait).await;
            }
        })
    }

    /// Does what a press on a controller means, mostly by typing the matching key.
    fn press(this: &Entity<Self>, press: Press, window: &mut Window, cx: &mut App) {
        let in_overlay = this.read(cx).in_overlay();
        match press {
            Press::Enter | Press::Escape => {
                if !this.update(cx, |this, _| this.echo.repeats(&true, press, Instant::now())) {
                    Self::type_key(this, if press == Press::Enter { "enter" } else { "escape" }, window, cx);
                }
            }
            Press::Down | Press::Up => Self::step(this, press == Press::Down, window, cx),
            Press::Right if in_overlay => Self::type_key(this, "tab", window, cx),
            Press::Left if in_overlay => Self::type_key(this, "shift-tab", window, cx),
            Press::Left | Press::Right => {
                let focus = &this.read(cx).focus;
                let side = if press == Press::Left { &focus.sidebar } else { &focus.content }.clone();
                window.focus(&side, cx);
                Self::type_key(this, "tab", window, cx);
            }
            Press::PreviousView | Press::NextView if !in_overlay => this.update(cx, |this, cx| {
                let mut views = vec![View::All, View::Tools, View::Games, View::System, View::Settings];
                views.retain(|view| match view {
                    View::All => this.launchers.len() > 1,
                    View::Games => this.has_library(),
                    _ => true,
                });
                let at = views.iter().position(|view| *view == this.view).unwrap_or(0);
                let step = if press == Press::NextView { 1 } else { views.len() - 1 };
                this.view = views[(at + step) % views.len()];
                cx.notify();
            }),
            Press::PreviousView | Press::NextView => {}
            Press::Scroll(down) => {
                // Scrolling reaches what is under the mouse: the lists are right of the middle.
                let size = window.viewport_size();
                let position = point(size.width * 0.6, size.height * 0.5);
                window.dispatch_event(
                    PlatformInput::MouseMove(gpui::MouseMoveEvent { position, pressed_button: None, modifiers: Default::default() }),
                    cx,
                );
                let delta = gpui::ScrollDelta::Pixels(point(px(0.), px(-18. * down)));
                window.dispatch_event(PlatformInput::Scroll(gpui::ScrollEvent { position, delta, ..Default::default() }), cx);
            }
        }
    }

    /// Moves the focus, and first scrolls when the next row of a list is not drawn yet.
    fn step(this: &Entity<Self>, down: bool, window: &mut Window, cx: &mut App) {
        let key = if down { "tab" } else { "shift-tab" };
        let list = this.read(cx).rows.focus.clone();
        let in_list = |window: &Window, cx: &App| list.as_ref().is_some_and(|list| !list.is_focused(window) && list.contains_focused(window, cx));
        let before = window.focused(cx).filter(|_| in_list(window, cx));
        Self::type_key(this, key, window, cx);
        let Some(before) = before.filter(|_| !in_list(window, cx)) else {
            return;
        };
        let rows = &this.read(cx).rows;
        let next = if down { Some(rows.drawn.end).filter(|next| *next < rows.count) } else { rows.drawn.start.checked_sub(1) };
        if let Some(next) = next {
            rows.scroll.scroll_to_item(next, gpui::ScrollStrategy::Nearest);
            window.focus(&before, cx);
            this.update(cx, |_, cx| cx.notify());
            // The window draws the new rows before it handles the key.
            Self::type_key(this, key, window, cx);
        }
    }

    fn type_key(this: &Entity<Self>, key: &'static str, window: &mut Window, cx: &mut App) {
        let Ok(keystroke) = Keystroke::parse(key) else {
            return;
        };
        this.update(cx, |this, _| this.from_gamepad = true);
        let down = gpui::KeyDownEvent { keystroke: keystroke.clone(), is_held: false, prefer_character_input: false };
        window.dispatch_event(PlatformInput::KeyDown(down), cx);
        window.dispatch_event(PlatformInput::KeyUp(gpui::KeyUpEvent { keystroke }), cx);
        this.update(cx, |this, _| this.from_gamepad = false);
    }

    fn in_overlay(&self) -> bool {
        self.picker.is_some() || self.list.is_some() || self.editor.is_some()
    }

    /// Closes what lies on top.
    fn escape(&mut self, cx: &mut Context<Self>) {
        if self.picker.is_some() || self.list.is_some() {
            return self.close_list(cx);
        }
        match &mut self.editor {
            Some(editor) if editor.leaving => editor.leaving = false,
            _ => self.leave_editor(cx),
        }
        cx.notify();
    }

    fn close_list(&mut self, cx: &mut Context<Self>) {
        self.picker = None;
        if self.list.take() == Some(List::Welcome) && !self.settings.welcomed {
            self.settings.welcomed = true;
            self.save_settings();
        }
        cx.notify();
    }

    fn set_advanced(&mut self, on: bool, cx: &mut Context<Self>) {
        self.settings.advanced = on;
        // Its row leaves the sidebar.
        if !on && matches!(self.place, Place::From(_)) {
            self.place = Place::Overview;
        }
        if !on && self.game_filter == GameFilter::Options {
            self.game_filter = GameFilter::All;
        }
        self.save_settings();
        cx.notify();
    }

    fn has_toolbar(&self) -> bool {
        matches!(self.view, View::All | View::Tools | View::Games)
    }

    fn toggle_sidebar(&mut self, cx: &mut Context<Self>) {
        self.settings.sidebar_collapsed = !self.settings.sidebar_collapsed;
        self.save_settings();
        cx.notify();
    }

    /// Empties the search and remembers the page when another one is shown.
    fn follow_page(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let launcher = self.launcher.as_ref().map(|launcher| launcher.id);
        let page = Some((self.view, self.place, launcher, self.settings.language.clone()));
        if self.shown_page == page {
            return;
        }
        self.shown_page = page;
        self.rows = Rows { focus: Some(cx.focus_handle()), ..Rows::default() };
        let hint = t(if self.view == View::Games { "search_games" } else { "search" });
        self.search.update(cx, |search, cx| {
            search.set_value("", window, cx);
            search.set_placeholder(hint, window, cx);
        });
        if self.view == View::All {
            self.read_shelves(cx);
        }
        let name = page_name(self.view, self.place);
        if self.settings.page != name {
            self.settings.page = name;
            self.save_settings();
        }
    }

    /// Moves the focus into an overlay that opened, and back when it closed.
    fn follow_overlay(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.list == Some(List::Downloads) && self.download.is_none() && self.queue.is_empty() {
            self.list = None;
        }
        let open = self.in_overlay();
        match (self.focus.in_overlay, open) {
            (false, false) => self.focus.before = window.focused(cx),
            // The editor focuses its own search field.
            (false, true) if self.editor.is_none() => window.focus(&self.focus.overlay, cx),
            (true, false) => {
                if let Some(before) = self.focus.before.take() {
                    window.focus(&before, cx);
                }
            }
            _ => {}
        }
        self.focus.in_overlay = open;
    }

    fn net(&self) -> Net {
        Net::from_settings(&self.settings)
    }

    /// Looks for launchers, and keeps the one in use while it is still there.
    fn find_launchers(&mut self) {
        self.launchers = launcher::launchers(&self.settings.custom_folders);
        let wanted = self.launcher.as_ref().map_or(self.settings.launcher.as_str(), |launcher| launcher.id);
        let found = self.launchers.iter().find(|launcher| launcher.id == wanted).or(self.launchers.first()).cloned();
        if found.as_ref().map(|launcher| launcher.id) != self.launcher.as_ref().map(|launcher| launcher.id) {
            // They belong to a game of the launcher that is gone.
            self.editor = None;
            self.picker = None;
            self.selected.clear();
            self.game_filter = GameFilter::All;
        }
        self.launcher = found;
        // shortcut: only the libraries of Steam are checked for NTFS, add the game folders of the others if someone needs it.
        let steam = self.launchers.iter().filter(|launcher| launcher.kind == Kind::Steam);
        let libraries: Vec<PathBuf> = steam.flat_map(|launcher| proton::libraries(&launcher.root)).filter(|path| path.is_dir()).collect();
        self.system = System::read(&libraries);
        self.fit_view();
    }

    fn choose_launcher(&mut self, launcher: Launcher, cx: &mut Context<Self>) {
        self.settings.launcher = launcher.id.into();
        self.save_settings();
        self.launcher = Some(launcher);
        self.selected.clear();
        self.game_filter = GameFilter::All;
        // Nothing of the other launcher may stay when a list of this one cannot be read.
        self.games.clear();
        self.unread.clear();
        self.installed = Installed::default();
        self.sort_out();
        self.confirming = None;
        self.unused = None;
        if matches!(self.view, View::All | View::System | View::Settings) {
            self.view = View::Tools;
        }
        self.fit_view();
        self.refresh(false, cx);
    }

    /// Leaves a page that the current launcher does not have.
    fn fit_view(&mut self) {
        if self.view == View::Games && !self.has_library() || self.view == View::All && self.launchers.len() < 2 {
            self.view = View::Tools;
        }
        if matches!(self.place, Place::From(source) if !self.supports(source)) {
            self.place = Place::Overview;
        }
    }

    fn is_steam(&self) -> bool {
        self.launcher.as_ref().is_some_and(|launcher| launcher.kind == Kind::Steam)
    }

    fn is_lutris(&self) -> bool {
        self.launcher.as_ref().is_some_and(|launcher| launcher.kind == Kind::Lutris)
    }

    fn has_library(&self) -> bool {
        self.launcher.as_ref().is_some_and(Launcher::has_library)
    }

    fn games_label(&self) -> &'static str {
        t(if self.is_steam() { "sidebar_games" } else { "sidebar_library" })
    }

    fn no_tool_label(&self) -> &'static str {
        t(if self.is_steam() { "steam_default" } else { "launcher_default" })
    }

    fn supports(&self, source: Source) -> bool {
        self.launcher.as_ref().is_some_and(|launcher| launcher.supports(source))
    }

    /// Cancels a running download and gives it a moment to remove its files; edits being written are finished.
    pub fn stop(&mut self) {
        if self.resized {
            self.save_settings();
        }
        if let Some(download) = self.download.take() {
            download.progress.cancel();
            let end = Instant::now() + Duration::from_secs(3);
            while !download.worker.is_finished() && Instant::now() < end {
                std::thread::sleep(Duration::from_millis(20));
            }
        }
        let end = Instant::now() + Duration::from_secs(10);
        while Arc::strong_count(&self.writing) > 1 && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    fn fail(&mut self, what: &'static str, why: impl std::fmt::Display) {
        let text = format!("{}: {why}", t(what));
        log::note(&text);
        let retry = matches!(what, "catalog_failed" | "load_failed" | "saved_list").then_some(Retry::Lists);
        // Lists load by themselves, so their errors must not cover one the user has not read.
        let unread = self.notice.as_ref().is_some_and(|notice| notice.error && !matches!(notice.retry, Some(Retry::Lists)));
        if retry.is_some() && unread {
            return;
        }
        self.notice = Some(Notice { error: true, text, next: Some(next_step(what)), retry, ..Default::default() });
    }

    /// Runs a program and says so when it cannot start.
    fn start_program(&mut self, command: &[impl AsRef<std::ffi::OsStr>]) -> bool {
        let result = run(command);
        if let Err(e) = &result {
            self.fail("run_failed", format!("{}: {e}", command[0].as_ref().display()));
        }
        result.is_ok()
    }

    /// Steam installs and removes Valve's own versions.
    fn ask_steam(&mut self, launcher: &Launcher, link: &str, tool: &Entry) {
        if self.start_program(&[launcher.steam_command(), &[link]].concat()) {
            self.say(format!("{}: {}", t("sent_to_steam"), tool.name));
        }
    }

    fn start_game(&mut self, command: &[impl AsRef<std::ffi::OsStr>], cx: &mut Context<Self>) {
        if self.start_program(command) {
            self.game_started(cx);
        }
        cx.notify();
    }

    fn say(&mut self, text: String) {
        self.notice = Some(Notice { text, ..Default::default() });
    }

    fn read_installed(&mut self, cx: &mut Context<Self>) {
        if self.view == View::All {
            self.read_shelves(cx);
        }
        self.blocked = self.launcher.iter().flat_map(|launcher| [launcher.config_problems(), launcher.tool_problems()].concat()).collect();
        self.failed.remove("installed");
        self.installed = match self.launcher.as_ref().map(Installed::read) {
            Some(Ok(installed)) => installed,
            Some(Err(e)) => {
                self.failed.insert("installed");
                return self.fail("read_failed", e);
            }
            None => Installed::default(),
        };
        // Steam reads the name from a file in the folder; Lutris uses the name of the folder.
        let name = if self.is_steam() { proton::tool_name } else { proton::folder_name };
        self.tool_names = self.installed.folders.iter().map(|path| (path.clone(), name(path))).collect();
        self.read_states(cx);
        self.sort_out();
    }

    fn read_states(&mut self, cx: &mut Context<Self>) {
        let own = match folders::own(&self.launchers) {
            Ok(own) => Some(own),
            Err(e) => {
                self.fail("save_failed", e);
                None
            }
        };
        let external = |path: &Path| own.as_ref().is_some_and(|own| folders::is_external(path, own));
        let state = |path: &PathBuf| (external(path), folders::is_whole(path) == Some(true));
        self.states = self.installed.folders.iter().map(|path| (path.clone(), state(path))).collect();
        self.read_problems();

        let changed = |path: &Path| path.metadata().and_then(|meta| meta.modified()).ok();
        let stale = |path: &&PathBuf| self.sizes.get(*path).is_none_or(|(time, _)| *time != changed(path));
        let wanted: Vec<PathBuf> = self.installed.folders.iter().filter(stale).cloned().collect();
        if wanted.is_empty() {
            return;
        }
        let sizes = cx.background_spawn(async move {
            let size = |path: PathBuf| (path.clone(), (changed(&path), proton::size_of(&path)));
            wanted.into_iter().map(size).collect::<Vec<_>>()
        });
        cx.spawn(async move |this, cx| {
            let sizes = sizes.await;
            this.update(cx, |this, cx| {
                this.sizes.extend(sizes);
                cx.notify();
            })
        })
        .detach();
    }

    fn add_folder(&mut self, cx: &mut Context<Self>) {
        let options = PathPromptOptions { files: false, directories: true, multiple: false, prompt: Some(t("add_folder").into()) };
        let chosen = cx.prompt_for_paths(options);
        cx.spawn(async move |this, cx| {
            let Ok(chosen) = chosen.await else {
                return;
            };
            this.update(cx, |this, cx| {
                match chosen {
                    Ok(paths) => {
                        for path in paths.into_iter().flatten() {
                            this.use_folder(path, cx);
                        }
                    }
                    Err(e) => this.fail("add_folder_failed", e),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn use_folder(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        let path = path.canonicalize().unwrap_or(path);
        let known = |launcher: &&Launcher| launcher.dirs().iter().any(|dir| dir.canonicalize().is_ok_and(|dir| dir == path));
        if let Some(launcher) = self.launchers.iter().find(known) {
            let name = launcher.name;
            return self.fail("folder_is_known", name);
        }
        self.settings.custom_folders.push(path.clone());
        self.save_settings();
        self.find_launchers();
        if let Some(launcher) = self.launchers.iter().find(|launcher| launcher.kind == Kind::Custom && launcher.root == path) {
            self.choose_launcher(launcher.clone(), cx);
        }
    }

    /// Takes an added folder out of the list; its files stay.
    fn drop_folder(&mut self, path: &Path, cx: &mut Context<Self>) {
        self.settings.custom_folders.retain(|folder| folder != path);
        self.save_settings();
        self.find_launchers();
        self.refresh(false, cx);
    }

    /// Works out what the lists say, after either of them changed.
    fn sort_out(&mut self) {
        self.installed_tools = self.installed.tools(&self.online);
        self.updates = self.installed.updates(&self.online, &self.settings.kept);
    }

    /// Reads the games, as they will be once the waiting edits are saved.
    fn read_games(&mut self) {
        self.backups = cleanup::backups();
        self.failed.remove("games");
        let Some(launcher) = self.launcher.clone().filter(Launcher::has_library) else {
            self.games = Vec::new();
            self.unread.clear();
            self.default_tool = None;
            return;
        };
        self.default_tool = proton::default_tool(&launcher.root).filter(|_| self.is_steam());
        match proton::library_with_problems(&launcher) {
            Ok((games, problems)) => (self.games, self.unread) = (games, problems),
            Err(e) => {
                self.failed.insert("games");
                self.fail("read_failed", e);
            }
        }
        for (_, change) in self.saving.iter().chain(&self.pending).filter(|(owner, _)| *owner == launcher) {
            match change {
                Change::Tool(0, tool) => self.default_tool = tool.clone(),
                _ => self.games.iter_mut().for_each(|game| edit_game(game, change)),
            }
        }
        self.read_problems();
    }

    fn read_problems(&mut self) {
        let Some(launcher) = &self.launcher else {
            return self.problems.clear();
        };
        // The check reads the tool's files, so games with the same tool and options share one.
        let mut found: HashMap<_, Vec<Problem>> = HashMap::new();
        let mut problems = HashMap::new();
        for game in &self.games {
            let (tool, set) = (self.tool_of(game), game.launch_options.as_deref().unwrap_or_default());
            let all = found.entry((tool, set)).or_insert_with(|| {
                status::problems(launcher, set, tool, &self.installed, &self.tool_names, &self.system)
            });
            problems.insert(game.app_id, all.clone());
        }
        self.problems = problems;
    }

    /// The tool that the game runs with, its own or the default one.
    fn tool_of<'a>(&'a self, game: &'a Game) -> Option<&'a str> {
        // Steam also has games for Linux, which have no prefix and do not use the default tool.
        let default = || self.default_tool.as_ref().filter(|_| !game.fixed_tool && runner::drive(&game.prefix).is_some());
        game.tool.as_ref().or_else(default).map(String::as_str)
    }

    /// The newer version of the game's tool.
    fn update_of(&self, game: &Game) -> Option<&Update> {
        let tool = self.tool_of(game)?;
        self.updates.iter().find(|update| self.tool_names.get(&update.old).is_some_and(|name| name == tool))
    }

    /// Shows a file picker in the game's drive C and runs what the user chooses.
    fn run_program(&mut self, game: Game, cx: &mut Context<Self>) {
        let (Some(launcher), Some(drive)) = (self.launcher.clone(), runner::drive(&game.prefix)) else {
            return;
        };
        let installed = self.installed.clone();
        cx.spawn(async move |this, cx| {
            let chosen = match pick_program(&drive).await {
                Ok(Some(path)) => path,
                Ok(None) => return,
                Err(e) => {
                    this.update(cx, |this, cx| {
                        this.fail("run_failed", e);
                        cx.notify();
                    })
                    .ok();
                    return;
                }
            };
            let name = proton::folder_name(&chosen);
            this.update(cx, |this, cx| {
                this.say(format!("{}: {name}", t("run_started")));
                cx.notify();
            })
            .ok();
            let started = runner::command(&launcher, &game, &installed, &chosen).and_then(|mut command| Ok(command.spawn()?));
            // An installer can stay open for hours, too long to block a thread of the pool.
            let ended = match started {
                Ok(mut child) => loop {
                    match child.try_wait() {
                        Ok(None) => cx.background_executor().timer(Duration::from_secs(1)).await,
                        Ok(Some(status)) if status.success() => break Ok(()),
                        Ok(Some(status)) => break Err(status.to_string()),
                        Err(e) => break Err(e.to_string()),
                    }
                },
                Err(e) => Err(e.to_string()),
            };
            if let Err(why) = ended {
                this.update(cx, |this, cx| {
                    this.fail("run_failed", format!("{name}: {why}"));
                    cx.notify();
                })
                .ok();
            }
        })
        .detach();
    }

    /// Saves edits to a launcher's files now, or as soon as it is closed; `done` is shown once they are saved.
    fn change(&mut self, launcher: &Launcher, changes: Vec<Change>, done: Option<String>, cx: &mut Context<Self>) {
        self.change_all(changes.into_iter().map(|change| (launcher.clone(), change)).collect(), done, cx);
    }

    fn change_all(&mut self, changes: Vec<(Launcher, Change)>, done: Option<String>, cx: &mut Context<Self>) {
        if changes.is_empty() {
            return;
        }
        let mut edits = changes.iter().filter(|(_, change)| !matches!(change, Change::Remove(_)));
        if let Some(why) = edits.find_map(|(launcher, _)| launcher.config_problems().into_iter().next()) {
            self.fail("save_failed", why);
            return cx.notify();
        }
        if done.is_some() {
            // Only the games of the shown launcher are known, and a removed version cannot come back.
            let undo = changes.iter().map(|(launcher, change)| {
                let known = Some(launcher) == self.launcher.as_ref();
                let undo = undo_of(change, &self.games, self.default_tool.as_ref()).filter(|_| known)?;
                Some((launcher.clone(), undo))
            });
            self.saved_undo = undo.collect::<Option<_>>().unwrap_or_default();
        }
        for (launcher, change) in changes {
            self.pending.retain(|(owner, old)| *owner != launcher || !old.same_target(&change));
            self.pending.push((launcher, change));
        }
        self.close_warned = false;
        self.saved_text = done.or(self.saved_text.take());
        self.save_pending(cx);
        if !self.pending.is_empty() && !self.polling {
            self.polling = true;
            cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor().timer(Duration::from_secs(2)).await;
                    let waiting = this.update(cx, |this, cx| {
                        this.save_pending(cx);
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
        self.read_games();
        cx.notify();
    }

    /// Writes the edits whose launcher is closed, in the background and one batch at a time.
    fn save_pending(&mut self, cx: &mut Context<Self>) {
        if !self.saving.is_empty() {
            return;
        }
        let mut running = HashMap::new();
        let (waiting, ready) = proton::split_waiting(std::mem::take(&mut self.pending), |launcher| {
            *running.entry(launcher.id).or_insert_with(|| launcher.running())
        });
        self.pending = waiting;
        if ready.is_empty() {
            return;
        }
        self.saving = ready.clone();
        let steam = ready.iter().find(|(launcher, _)| launcher.kind == Kind::Steam).map(|(steam, _)| steam.steam_command());
        let (launchers, writing) = (self.launchers.clone(), self.writing.clone());
        let applied = cx.background_spawn(async move {
            let result = history::apply(ready, &launchers).map_err(|e| e.to_string());
            // The window may be gone by now.
            if let Err(e) = &result {
                log::note(format!("the changes were not saved: {e}"));
            }
            drop(writing);
            result
        });
        cx.spawn(async move |this, cx| {
            let applied = applied.await;
            this.update(cx, |this, cx| {
                this.saving.clear();
                if let Some(steam) = steam
                    && this.reopen_steam.take().is_some()
                {
                    this.start_program(steam);
                }
                this.save_pending(cx);
                this.read_installed(cx);
                this.read_games();
                match applied {
                    Err(e) => {
                        this.saved_text = None;
                        // The log has it already.
                        let text = format!("{}: {e}", t("save_failed"));
                        this.notice = Some(Notice { error: true, text, next: Some(next_step("save_failed")), ..Default::default() });
                    }
                    Ok(()) if this.pending.is_empty() && this.saving.is_empty() => {
                        if let Some(text) = this.saved_text.take() {
                            let undo = std::mem::take(&mut this.saved_undo);
                            this.notice = Some(Notice { text, undo, ..Default::default() });
                        }
                    }
                    Ok(()) => {}
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// False the first time when edits would be lost, and says so.
    pub fn may_close(&mut self, cx: &mut Context<Self>) -> bool {
        if self.pending.is_empty() || self.close_warned {
            return true;
        }
        self.close_warned = true;
        self.notice = Some(Notice { error: true, text: t("close_waiting").into(), ..Default::default() });
        cx.notify();
        false
    }

    fn save_settings(&mut self) {
        if let Err(e) = self.settings.save() {
            self.fail("save_failed", e);
        }
    }

    fn copy_old_settings(&mut self, old: PathBuf, new: PathBuf, cx: &mut Context<Self>) {
        let copied = cx.background_spawn(async move { tinkergame::copy_settings(&old, &new) });
        cx.spawn(async move |this, cx| {
            let copied = copied.await;
            this.update(cx, |this, cx| {
                match copied {
                    Ok(None) => this.say(t("settings_copied").into()),
                    Ok(Some(backup)) => this.say(format!(
                        "{}. {} {}",
                        t("settings_copied"),
                        t("earlier_settings_in"),
                        backup.display()
                    )),
                    Err(e) => this.fail("copy_failed", e),
                }
                cx.notify();
            })
        })
        .detach();
    }

    fn close_steam(&mut self, cx: &mut Context<Self>) {
        if let Some((launcher, _)) = self.pending.iter().find(|(launcher, _)| launcher.kind == Kind::Steam) {
            let command = [launcher.steam_command(), &["-shutdown"]].concat();
            if self.start_program(&command) {
                self.reopen_steam = Some(Instant::now());
            }
        }
        cx.notify();
    }

    /// Closes Steam and starts it again; asks once more when that would close a game.
    fn restart_steam(&mut self, cx: &mut Context<Self>) {
        let Some(offer) = &mut self.offer else {
            return;
        };
        cx.notify();
        if !offer.warned && launcher::game_running() {
            offer.warned = true;
            return;
        }
        offer.restart = false;
        self.notice = None;
        let steam = offer.launcher.clone();
        if offer.tool.is_none() {
            self.offer = None;
        }
        if !self.start_program(&[steam.steam_command(), &["-shutdown"]].concat()) {
            return;
        }
        cx.spawn(async move |this, cx| {
            for _ in 0..60 {
                cx.background_executor().timer(Duration::from_secs(1)).await;
                let started = this.update(cx, |this, _| {
                    // Edits can be saved only while Steam is closed.
                    let closed = this.pending.is_empty() && this.saving.is_empty() && !steam.running();
                    if closed {
                        this.start_program(steam.steam_command());
                    }
                    closed
                });
                if started.unwrap_or(true) {
                    return;
                }
            }
            this.update(cx, |this, cx| {
                this.fail("restart_failed", "Steam");
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn check_app(&self, cx: &mut Context<Self>) {
        let net = self.net();
        let newer = cx.background_spawn(async move { proton::newer_app(&net) });
        cx.spawn(async move |this, cx| {
            let newer = newer.await.unwrap_or_else(|e| {
                log::note(format!("new version of the app: {e}"));
                None
            });
            this.update(cx, |this, cx| {
                this.newer = newer;
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Leaves a version out of updates, or takes it in again.
    fn toggle_kept(&mut self, folder: PathBuf, cx: &mut Context<Self>) {
        match self.settings.kept.iter().position(|path| *path == folder) {
            Some(at) => drop(self.settings.kept.remove(at)),
            None => self.settings.kept.push(folder),
        }
        self.save_settings();
        self.sort_out();
        cx.notify();
    }

    /// Reads the user's list of tool sources again.
    fn load_catalog(&mut self, asked: bool, cx: &mut Context<Self>) {
        let (place, net) = (self.settings.catalog.clone(), self.net());
        if place.is_empty() && !asked {
            return;
        }
        let loaded = cx.background_spawn(async move { catalog::load(&place, &net) });
        cx.spawn(async move |this, cx| {
            let loaded = loaded.await;
            this.update(cx, |this, cx| {
                let known = |source: Source| match source {
                    Source::Provider(old) => catalog::provider(old.id).is_some_and(|new| std::ptr::eq(new, old)),
                    _ => true,
                };
                match loaded {
                    Ok(changed) => {
                        if changed {
                            this.online.retain(|tool| known(tool.source));
                            if matches!(this.place, Place::From(source) if !known(source)) {
                                this.place = Place::Overview;
                            }
                            this.refresh(false, cx);
                        }
                        if asked {
                            let count = catalog::providers().filter(|provider| catalog::is_added(provider)).count();
                            this.say(format!("{}: {count}", t("catalog_loaded")));
                        }
                    }
                    Err(e) => this.fail("catalog_failed", e),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Reads the release lists this launcher can use; `fresh` skips the cache.
    fn refresh(&mut self, fresh: bool, cx: &mut Context<Self>) {
        self.notice = None;
        self.read_installed(cx);
        self.read_games();
        self.read_badges(cx);
        self.load_catalog(false, cx);
        let net = self.net();
        for feed in proton::feeds() {
            let endpoint = feed.api.endpoint();
            let same_feed = move |source: Source| {
                matches!(source, Source::Provider(provider) if provider.api.endpoint() == endpoint)
            };
            if !catalog::providers().any(|p| p.api.endpoint() == endpoint && self.supports(Source::Provider(p))) {
                continue;
            }
            self.loading += 1;
            self.failed.remove(endpoint);
            let net = net.clone();
            let releases = cx.background_spawn(async move { proton::releases(feed, &net, fresh) });
            cx.spawn(async move |this, cx| {
                let releases = releases.await;
                this.update(cx, |this, cx| {
                    this.loading -= 1;
                    match releases {
                        Ok((tools, problem)) => {
                            if let Some(problem) = problem {
                                this.fail("saved_list", format!("{}: {problem}", feed.title));
                            }
                            this.online.retain(|tool| !same_feed(tool.source));
                            this.online.extend(tools);
                            this.online.sort_by_key(|tool| {
                                catalog::providers().position(|provider| tool.source == Source::Provider(provider))
                            });
                            this.sort_out();
                        }
                        Err(e) => {
                            this.failed.insert(endpoint);
                            this.fail("load_failed", format!("{}: {e}", feed.title));
                        }
                    }
                    if this.loading == 0 && this.settings.auto_update {
                        this.update_all(cx);
                    }
                    if this.loading == 0 && !this.startup_checked {
                        this.startup_checked = true;
                        let count = this.updates.len();
                        if this.settings.check_updates_on_start && !this.settings.auto_update && count > 0 && this.notice.is_none() {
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

    /// True while this launcher downloads a tool, or has it in the queue.
    fn is_busy(&self, tool: &Entry) -> bool {
        self.download.iter().map(|download| &download.job).chain(&self.queue).any(|job| job.is(self.launcher.as_ref(), tool))
    }

    /// Installs a version, after the downloads that already run or wait.
    fn install(&mut self, tool: Entry, replace: Option<PathBuf>, cx: &mut Context<Self>) {
        let Some(launcher) = self.launcher.clone() else {
            return;
        };
        match tool.origin {
            Origin::Steam(id) => self.ask_steam(&launcher, &format!("steam://install/{id}"), &tool),
            Origin::Url(_) | Origin::Release => {
                self.notice = None;
                let folder = if let Source::Provider(provider) = tool.source { launcher.dir(provider.category) } else { None };
                if let Some(e) = folder.and_then(|folder| store::takes_files(folder).err()) {
                    self.fail("download_failed", e);
                    return cx.notify();
                }
                // A version restored for a game is only a name; the list also has its download.
                let known = self.online.iter().find(|entry| entry.source == tool.source && entry.folder == tool.folder);
                let tool = known.cloned().unwrap_or(tool);
                if !self.is_busy(&tool) {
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
        let Job { launcher, entry, replace } = download.job;
        let result = download.worker.join().unwrap_or_else(|_| Err("internal error".into()));
        let mut summary = None;
        match result {
            Ok(folder) => {
                // The user wants it again.
                self.pending.retain(|(_, change)| !matches!(change, Change::Remove(path) if *path == folder));
                let mut text = format!("{} {}", t("downloaded_to"), folder.display());
                let fresh = replace.is_none();
                if let Some(old) = replace.filter(|old| *old != folder) {
                    match proton::replace(&self.launchers, &launcher, &old, &folder) {
                        Ok(changes) => {
                            if !changes.iter().any(|change| matches!(change, Change::Remove(_))) {
                                text = format!("{text}. {}", t("old_kept"));
                            }
                            self.change(&launcher, changes, None, cx);
                        }
                        Err(e) => text = format!("{text}. {} ({e})", t("old_kept")),
                    }
                }
                if download.progress.is_unverified() {
                    text = format!("{text}. {}", t("unverified"));
                }
                if self.offer_next(launcher, &folder, fresh) {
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
                if let Some(notice) = &mut self.notice {
                    notice.retry = Some(Retry::Download(Box::new(Job { launcher, entry, replace })));
                }
            }
        }
        self.read_installed(cx);
        self.start_next(cx);
        if let Some(text) = summary.filter(|_| !self.window_active && self.download.is_none()) {
            // The notice in the window says the same.
            run(&["notify-send", "Proton Manager", &text]).ok();
        }
        false
    }

    /// Offers what a new version still needs, and says whether Steam must start again.
    fn offer_next(&mut self, launcher: Launcher, folder: &Path, fresh: bool) -> bool {
        if launcher.kind != Kind::Steam {
            return false;
        }
        // Edits that wait for Steam have their own banner, which asks to close it.
        let restart = self.pending.is_empty() && launcher.running();
        // Only a Proton build has this script; other tools do not suit every game.
        let tool = (fresh && folder.join("proton").is_file()).then(|| proton::tool_name(folder));
        if restart || tool.is_some() {
            self.offer = Some(Offer { launcher, tool, restart, warned: false });
        }
        restart
    }

    /// Installs the archives that were dropped on the window, one after another.
    fn install_files(&mut self, files: Vec<PathBuf>, cx: &mut Context<Self>) {
        let Some(launcher) = self.launcher.clone().filter(|_| !self.tidying) else {
            return;
        };
        self.tidying = true;
        self.say(format!("{}…", t("unpacking")));
        cx.spawn(async move |this, cx| {
            let (mut done, mut problem) = (Vec::new(), None);
            for file in files {
                let launcher = launcher.clone();
                let job = async move { (proton::install_file(&launcher, &file).map_err(|e| e.to_string()), file) };
                match cx.background_spawn(job).await {
                    (Ok(folder), _) => done.push(folder),
                    (Err(e), file) => problem = Some(format!("{}: {e}", file.file_name().unwrap_or_default().display())),
                }
            }
            this.update(cx, |this, cx| {
                this.tidying = false;
                if let Some(folder) = done.last() {
                    let names: Vec<_> = done.iter().map(|folder| folder.display().to_string()).collect();
                    let mut text = format!("{} {}", t("installed_to"), names.join(", "));
                    if this.offer_next(launcher, folder, true) {
                        text = format!("{text}. {}", t("restart_steam"));
                    }
                    this.say(text);
                    this.read_installed(cx);
                }
                if let Some(problem) = problem {
                    this.fail("file_failed", problem);
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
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
        if let (Origin::Steam(id), Some(launcher)) = (&tool.origin, self.launcher.clone()) {
            self.ask_steam(&launcher, &format!("steam://uninstall/{id}"), &tool);
            return cx.notify();
        }
        let (Some(launcher), Some(path)) =
            (self.launcher.clone(), self.installed.folder_of(&tool).map(Path::to_owned))
        else {
            return;
        };
        // Games must not point at a version that is gone.
        let waiting: Vec<_> = self.saving.iter().chain(&self.pending).cloned().collect();
        let found = path.parent().map_or(Ok(()), store::takes_files).and_then(|()| proton::users(&self.launchers, &path));
        let found = found.and_then(|users| Ok((proton::retire(&launcher, &path, &users, &waiting)?, users)));
        let (changes, users) = match found {
            Ok(found) => found,
            Err(e) => {
                self.fail("uninstall_failed", e);
                return cx.notify();
            }
        };
        if (!users.is_empty() || self.used_by(&tool) > 0) && self.confirming.as_ref() != Some(&path) {
            self.confirming = Some(path);
            let names = users.iter().map(|user| {
                let name = if user.name.is_empty() { t("steam_default_setting") } else { &user.name };
                format!("{name} ({})", user.launcher.name)
            });
            let names: Vec<String> = names.collect();
            if !names.is_empty() {
                self.fail("games_lose_tool", names.join(", "));
            }
            return cx.notify();
        }
        self.confirming = None;
        self.notice = None;
        if !users.is_empty() || changes.len() > 1 || !self.saving.is_empty() {
            return self.change_all(changes, Some(format!("{}: {}", t("uninstalled"), tool.name)), cx);
        }
        self.removing = Some(tool.name.clone());
        let label = tool.name;
        let removed = cx.background_spawn(async move { proton::uninstall(&launcher, &path) });
        cx.spawn(async move |this, cx| {
            let removed = removed.await;
            this.update(cx, |this, cx| {
                this.removing = None;
                match removed {
                    Ok(()) => this.say(format!("{}: {label}", t("uninstalled"))),
                    Err(e) => this.fail("uninstall_failed", e),
                }
                this.read_installed(cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    /// The versions a game can use: the name shown, and the one its launcher stores.
    fn tool_choices(&self) -> Vec<(String, Option<String>)> {
        let mut options = vec![(self.no_tool_label().to_string(), None)];
        let kind = self.launcher.as_ref().map(|launcher| launcher.kind);
        if kind == Some(Kind::Bottles) {
            options.clear();
        }
        if self.is_steam() {
            for tool in self.installed_tools.iter().chain(&proton::system_tools()) {
                options.push((tool.name.clone(), Some(proton::mapping_name(tool))));
            }
        } else {
            let dir = |category| self.launcher.as_ref().and_then(|launcher| launcher.dir(category));
            let runners = [dir(Category::Proton), dir(Category::Wine).filter(|_| kind == Some(Kind::Heroic))];
            for path in self.installed.folders.iter().filter(|path| path.parent().is_some_and(|dir| runners.contains(&Some(dir)))) {
                options.push((proton::folder_name(path), Some(proton::folder_name(path))));
            }
        }
        options
    }

    /// Opens the overlay that lets the user pick a Proton version.
    fn open_picker(&mut self, app_id: u32, name: String, cx: &mut Context<Self>) {
        self.picker = Some(Picker { app_id, name, options: self.tool_choices() });
        cx.notify();
    }

    fn toggle_selected(&mut self, app_id: u32, cx: &mut Context<Self>) {
        if !self.selected.remove(&app_id) {
            self.selected.insert(app_id);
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
        self.remember_setups(&ids);
        self.change(&launcher, ids.into_iter().map(|id| Change::Tool(id, tool.clone())).collect(), Some(text), cx);
        cx.notify();
    }

    /// Keeps the setup from before the first change, for games that stop working.
    fn remember_setups(&mut self, ids: &[u32]) {
        let games = self.games.iter().filter(|game| ids.contains(&game.app_id));
        let setups = games.map(|game| (game.app_id, Setup { tool: game.tool.clone(), options: game.launch_options.clone() })).collect();
        if let Some(launcher) = &self.launcher
            && let Err(e) = help::remember(launcher, setups, false)
        {
            self.fail("setup_failed", e);
        }
    }

    /// The launcher starts the game, not this app.
    fn open_label(&self) -> String {
        let name = self.launcher.as_ref().map_or("", |launcher| launcher.name);
        t("open_in").replace("{}", name.split(" (").next().unwrap_or(name))
    }

    /// Leaves the computer to the game that was just sent to its launcher.
    fn game_started(&mut self, cx: &mut Context<Self>) {
        self.playing = Some(Instant::now());
        if !self.settings.close_after_start {
            return;
        }
        cx.spawn(async move |this, cx| {
            // The launcher must have the request before this process ends.
            cx.background_executor().timer(Duration::from_secs(3)).await;
            this.update(cx, |this, cx| {
                let busy = this.download.is_some() || !this.queue.is_empty() || !this.pending.is_empty() || !this.saving.is_empty();
                if !busy && this.removing.is_none() && this.scaling.is_none() && !this.tidying {
                    cx.quit();
                }
            })
            .ok();
        })
        .detach();
    }

    /// Asks for the badges of the games shown, when the user wants them.
    fn read_badges(&mut self, cx: &mut Context<Self>) {
        if !self.settings.badges || !self.is_steam() || self.badges_asked {
            return;
        }
        if self.ratings.is_empty() {
            self.ratings = compat::saved_ratings();
        }
        let store = self.games.iter().filter(|game| game.program.is_none()).map(|game| game.app_id);
        let games = compat::unrated(&self.ratings, store);
        if games.is_empty() && !self.anti_cheat.is_empty() {
            return;
        }
        self.badges_asked = true;
        let net = self.net();
        cx.spawn(async move |this, cx| {
            let net_copy = net.clone();
            let list = cx.background_spawn(async move { compat::read_anti_cheat(&net_copy) }).await;
            let mut wanted = this.update(cx, |this, cx| {
                match list {
                    Ok(list) => this.anti_cheat = list,
                    Err(e) => this.fail("badges_failed", e),
                }
                cx.notify();
                this.settings.badges
            });
            for part in games.chunks(8) {
                if !matches!(wanted, Ok(true)) {
                    break;
                }
                let (part, net) = (part.to_vec(), net.clone());
                let rated = cx.background_spawn(async move { compat::rate(&part, &net) }).await;
                wanted = this.update(cx, |this, cx| {
                    let rated = rated.and_then(|rated| {
                        this.ratings.extend(rated);
                        compat::save_ratings(&this.ratings)
                    });
                    let done = rated.is_ok();
                    if let Err(e) = rated {
                        this.fail("badges_failed", e);
                    }
                    cx.notify();
                    done && this.settings.badges
                });
            }
            if matches!(wanted, Ok(true)) {
                this.update(cx, |this, _| this.badges_asked = false).ok();
            }
        })
        .detach();
    }

    fn status_badge(&self, game: &Game, p: Palette) -> impl IntoElement + use<> {
        let problems = self.problems.get(&game.app_id).map_or(&[][..], Vec::as_slice);
        let update = self.update_of(game).map(|update| {
            t("status_update_tip").replacen("{}", &proton::folder_name(&update.old), 1).replacen("{}", &update.latest.name, 1)
        });
        let (word, colour) = match problems.iter().map(|problem| problem.missing).max() {
            None if update.is_some() => ("status_update", p.accent_text),
            None => ("status_ready", p.success),
            Some(true) => ("status_missing", p.warning),
            Some(false) => ("status_conflict", p.warning),
        };
        let mut tip = problem_lines(problems);
        tip.extend(update);
        let tip = if tip.is_empty() { t("status_ready_tip").into() } else { tip.join("\n") };
        tag_label(t(word), colour, p)
            .id(("status", game.app_id as usize))
            .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
    }

    fn badges(&self, game: &Game, p: Palette) -> Vec<Div> {
        if !self.settings.badges || !self.is_steam() || game.program.is_some() {
            return Vec::new();
        }
        let rating = self.ratings.get(&game.app_id).and_then(|(tier, _)| tier.as_deref()).and_then(compat::rating_name);
        let rating = rating.map(|name| {
            let colour = match name {
                "Native" | "Platinum" | "Gold" => p.success,
                "Borked" => p.warning,
                _ => p.muted,
            };
            tag_label(name, colour, p)
        });
        let anti_cheat = self.anti_cheat.get(&game.app_id).map(|status| match status {
            AntiCheat::Works => tag_label(t("anti_cheat_works"), p.success, p),
            AntiCheat::Blocked => tag_label(t("anti_cheat_blocked"), p.warning, p),
            AntiCheat::Planned => tag_label(t("anti_cheat_planned"), p.muted, p),
        });
        anti_cheat.into_iter().chain(rating).collect()
    }

    fn set_theme(&mut self, theme: Theme, window: &mut Window, cx: &mut Context<Self>) {
        self.settings.theme = theme;
        self.save_settings();
        Palette::of(window.appearance(), theme).apply(cx);
        cx.notify();
    }

    fn set_language(&mut self, code: Option<&str>, cx: &mut Context<Self>) {
        self.settings.language = code.map(str::to_owned);
        self.save_settings();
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

    /// The version for people who do not want to choose.
    fn recommended(&self) -> Option<&Entry> {
        let stable = || self.online.iter().filter(|tool| !tool.preview && self.supports(tool.source) && self.source_visible(tool.source));
        let best = system::best_build(stable().map(|tool| tool.name.as_str()));
        stable().find(|tool| Some(tool.name.as_str()) == best).or_else(|| stable().next())
    }

    fn available(&self) -> Vec<Entry> {
        if !self.settings.advanced {
            return self.recommended().cloned().into_iter().collect();
        }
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
        let wanted = self.search.read(cx).value().to_lowercase();
        let words: Vec<_> = wanted.split_whitespace().collect();
        tools.retain(|tool| {
            // A search looks in every source, also from the page of one.
            if words.is_empty() {
                return !matches!(self.place, Place::From(source) if source != tool.source);
            }
            let text = format!("{} {}", tool.source.name(), tool.name).to_lowercase();
            words.iter().all(|word| text.contains(word))
        });
        tools
    }

    fn shown_games(&self, cx: &Context<Self>) -> Vec<Game> {
        let wanted = self.search.read(cx).value().trim().to_lowercase();
        let known: HashSet<String> = match self.game_filter {
            GameFilter::Missing if self.is_steam() => {
                let valve = proton::valve();
                self.tool_choices().into_iter().filter_map(|(_, name)| name).chain(valve.iter().map(proton::mapping_name)).collect()
            }
            _ => HashSet::new(),
        };
        let mut games: Vec<Game> = self
            .games
            .iter()
            .filter(|game| game.name.to_lowercase().contains(&wanted))
            .filter(|game| match self.game_filter {
                GameFilter::All => true,
                GameFilter::Custom => game.tool.is_some(),
                GameFilter::Options => game.launch_options.is_some(),
                GameFilter::Missing => game.tool.as_ref().is_some_and(|tool| match &self.launcher {
                    Some(_) if self.is_steam() => !known.contains(tool) && !tool.starts_with("steamlinuxruntime"),
                    // shortcut: other launchers also store names that are no folder, such as "system", so only GE-Proton is checked; list those names to check the rest.
                    Some(launcher) => proton::missing_version(launcher, &self.installed, tool).is_some(),
                    None => false,
                }),
            })
            .cloned()
            .collect();
        sort_games(&mut games, self.sort_by_tool, |tool| self.tool_label(tool));
        games
    }

    fn clear_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.search.update(cx, |search, cx| search.set_value("", window, cx));
        cx.notify();
    }

    fn clear_search_button(&self, p: Palette, cx: &mut Context<Self>) -> Stateful<Div> {
        pill("clear-search", t("clear_search"), Look::Main, true, p).on_click(cx.listener(|this, _, window, cx| this.clear_search(window, cx)))
    }

    fn try_again_button(&self, p: Palette, cx: &mut Context<Self>) -> Stateful<Div> {
        let ready = self.loading == 0;
        pill("try-again", t("try_again"), Look::Main, ready, p).when(ready, |b| b.on_click(cx.listener(|this, _, _, cx| this.refresh(true, cx))))
    }

    fn browse_button(&self, p: Palette, cx: &mut Context<Self>) -> Stateful<Div> {
        pill("browse", t("browse_tools"), Look::Main, true, p).on_click(cx.listener(|this, _, window, cx| {
            this.picker = None;
            this.view = View::Tools;
            this.place = Place::Overview;
            this.clear_search(window, cx);
        }))
    }

    /// Why the list of versions is empty, and what helps.
    fn no_tools(&self, p: Palette, cx: &mut Context<Self>) -> AnyElement {
        let failed = match self.place {
            Place::Installed => self.failed.contains("installed"),
            Place::Overview => self.failed.iter().any(|name| !matches!(*name, "installed" | "games")),
            Place::From(Source::Provider(provider)) => self.failed.contains(provider.api.endpoint()),
            Place::From(_) => false,
        };
        let (words, button) = if self.launcher.is_none() {
            (t("no_steam"), Some(steam_button(p, cx)))
        } else if self.loading > 0 && self.place != Place::Installed {
            ("…", None)
        } else if !self.search.read(cx).value().trim().is_empty() {
            (t("empty_search"), Some(self.clear_search_button(p, cx)))
        } else if failed {
            (t("empty_failed"), Some(self.try_again_button(p, cx)))
        } else if self.place == Place::Installed {
            (t("empty_installed"), Some(self.browse_button(p, cx)))
        } else {
            (t("empty"), None)
        };
        empty_state(words, button, p).into_any_element()
    }

    fn no_games(&self, p: Palette, cx: &mut Context<Self>) -> AnyElement {
        let (words, button) = if self.launcher.is_none() {
            (t("no_steam"), steam_button(p, cx))
        } else if !self.search.read(cx).value().trim().is_empty() {
            (t("empty_search"), self.clear_search_button(p, cx))
        } else if self.failed.contains("games") {
            (t("empty_failed"), self.try_again_button(p, cx))
        } else if self.game_filter != GameFilter::All {
            let all = pill("show-all", t("show_all_games"), Look::Main, true, p).on_click(cx.listener(|this, _, _, cx| {
                this.game_filter = GameFilter::All;
                cx.notify();
            }));
            (t("empty_filter"), all)
        } else {
            (t("no_games"), self.try_again_button(p, cx))
        };
        empty_state(words, Some(button), p).into_any_element()
    }

    fn title(&self) -> SharedString {
        match self.view {
            View::Tools if self.place == Place::Overview => {
                self.launcher.as_ref().map_or("Proton Manager", |launcher| launcher.name).into()
            }
            View::All => t("all_launchers").into(),
            View::Tools => self.place.label().into(),
            View::Games => self.games_label().into(),
            View::System => t("system").into(),
            View::Settings => t("sidebar_settings").into(),
        }
    }

    fn place_row(&self, place: Place, p: Palette, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let mark = if self.view == View::Tools && self.place == place { Mark::Page } else { Mark::Off };
        let collapsed = self.settings.sidebar_collapsed;
        let updates = if place == Place::Installed { self.updates.len() } else { 0 };
        let tip = (updates > 0).then(|| format!("{} · {updates} {}", place.label(), t("updates_available")).into());
        sidebar_row(place.label(), mark, place.image(), place.label(), tip, collapsed, p)
            .when(updates > 0, |row| match collapsed {
                true => row.child(div().absolute().top(px(3.)).right(px(3.)).size(px(7.)).rounded_full().bg(p.bar)),
                false => row.child(
                    div()
                        .ml_auto()
                        .flex_none()
                        .px(px(6.))
                        .rounded_full()
                        .bg(p.chosen())
                        .text_size(px(11.))
                        .text_color(p.accent_text)
                        .child(updates.to_string()),
                ),
            })
            .when(!collapsed && matches!(place, Place::From(Source::Provider(provider)) if provider.id == "proton-ge"), |row| {
                row.child(div().flex_1()).child(tag_label(t("start_here"), p.accent_text, p))
            })
            .on_click(cx.listener(move |this, _, _, cx| {
                this.view = View::Tools;
                this.place = place;
                this.picker = None;
                cx.notify();
            }))
    }

    fn launcher_row(&self, launcher: &Launcher, p: Palette, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let collapsed = self.settings.sidebar_collapsed;
        let (owned, root) = (launcher.clone(), launcher.root.clone());
        let mark = if self.launcher.as_ref() == Some(launcher) { Mark::Quiet } else { Mark::Off };
        let (name, packaging) = launcher.packaging();
        let custom = launcher.kind == Kind::Custom;
        let tip = if custom { Some(root.display().to_string().into()) } else { collapsed.then(|| launcher.name.into()) };
        sidebar_row(launcher.id, mark, Image::Icon(launcher_icon(launcher.kind)), name, tip, collapsed, p)
            .when(!collapsed, |row| {
                let word = packaging.map(|word| if word == "Native" { t("native") } else { word });
                row.child(div().flex_1()).children(word.map(|word| tag_label(word, p.muted, p))).when(custom, |row| {
                    row.child(icon_button(launcher.name, "icons/close.svg", t("remove_folder"), p).on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.drop_folder(&root, cx);
                    })))
                })
            })
            .on_click(cx.listener(move |this, _, _, cx| this.choose_launcher(owned.clone(), cx)))
    }

    fn view_row(
        &self,
        view: View,
        icon: &'static str,
        label: &'static str,
        tip: Option<SharedString>,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let mark = if self.view == view { Mark::Page } else { Mark::Off };
        sidebar_row(label, mark, Image::Icon(icon), label, tip, self.settings.sidebar_collapsed, p).on_click(cx.listener(move |this, _, _, cx| {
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
            if !self.settings.sidebar_collapsed && !group.is_empty() && group.len() < sources.len() {
                let why = match category {
                    Category::Proton => t("what_proton"),
                    Category::Wine => t("what_wine"),
                    Category::Dxvk => t("what_dxvk"),
                    Category::Vkd3d => t("what_vkd3d"),
                };
                rows.push(section(category.name(), p).id(category.name()).tooltip(tip(why)).into_any_element());
            }
            rows.extend(group.into_iter().map(|source| self.place_row(Place::From(*source), p, cx).into_any_element()));
        }
        rows
    }

    fn sidebar(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let collapsed = self.settings.sidebar_collapsed;
        let (many, known) = (self.launchers.len() > 1, self.launchers.iter().any(|launcher| launcher.kind != Kind::Custom));
        let (toggle_icon, toggle) = match collapsed {
            true => ("icons/sidebar-open.svg", "sidebar_open"),
            false => ("icons/sidebar-close.svg", "sidebar_close"),
        };
        div()
            .track_focus(&self.focus.sidebar)
            .flex_none()
            .w(sidebar_width(collapsed))
            .flex()
            .flex_col()
            .gap(px(2.))
            .p_2()
            .bg(p.sidebar)
            .border_r_1()
            .border_color(p.separator)
            // One scrolling list: in a low window the sources would otherwise get no room at all.
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .overflow_y_scrollbar()
                    .when(!collapsed && (many || known), |bar| bar.child(section(t("launchers"), p)))
                    .when(many, |bar| bar.child(self.view_row(View::All, "icons/place-all.svg", t("all_launchers"), None, p, cx)))
                    .children(self.launchers.iter().filter(|launcher| launcher.kind != Kind::Custom).map(|l| self.launcher_row(l, p, cx)))
                    .when(!collapsed, |bar| bar.child(section(t("custom_folders"), p)))
                    .children(self.launchers.iter().filter(|launcher| launcher.kind == Kind::Custom).map(|l| self.launcher_row(l, p, cx)))
                    .child(
                        sidebar_row("add-folder", Mark::Off, Image::Icon("icons/plus.svg"), t("add_folder"), None, collapsed, p)
                            .on_click(cx.listener(|this, _, _, cx| this.add_folder(cx))),
                    )
                    .child(div().h(px(1.)).mx_2().my(px(6.)).bg(p.separator))
                    .child(self.place_row(Place::Overview, p, cx))
                    .child(self.place_row(Place::Installed, p, cx))
                    .when(self.has_library(), |bar| {
                        bar.child(self.view_row(View::Games, "icons/place-games.svg", self.games_label(), None, p, cx))
                    })
                    .child(div().h(px(1.)).mx_2().my(px(6.)).bg(p.separator))
                    .map(|bar| match self.settings.advanced {
                        true => bar.children(self.source_rows(p, cx)),
                        false => bar.child(
                            sidebar_row("show-advanced", Mark::Off, Image::Icon("icons/plus.svg"), t("show_advanced"), None, collapsed, p)
                                .on_click(cx.listener(|this, _, _, cx| this.set_advanced(true, cx))),
                        ),
                    }),
            )
            .child(div().h(px(1.)).mx_2().my(px(6.)).bg(p.separator))
            .child(self.view_row(View::System, "icons/details.svg", t("system"), None, p, cx))
            .child(self.view_row(View::Settings, "icons/place-settings.svg", t("sidebar_settings"), Some(with_keys("sidebar_settings", ",")), p, cx))
            .child(
                sidebar_row(toggle, Mark::Off, Image::Icon(toggle_icon), t(toggle), Some(with_keys(toggle, "B")), collapsed, p)
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_sidebar(cx))),
            )
    }

    fn toolbar(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let hint = if self.view == View::Games { "search_games" } else { "search" };
        div()
            .flex_none()
            .flex()
            .items_center()
            .justify_between()
            .gap_2()
            .h(px(52.))
            .px_2()
            .bg(p.sidebar)
            .border_b_1()
            .border_color(p.separator)
            .child(
                div().id("search").flex_1().min_w(px(120.)).max_w(px(280.)).tooltip(move |window, cx| Tooltip::new(with_keys(hint, "F")).build(window, cx)).child(
                    Input::new(&self.search)
                        .cleanable(true)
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
                    .when(self.view == View::All, |bar| {
                        let choice = |view, word| {
                            let chosen = self.shelf_filter == Some(view);
                            pill(word, word, if chosen { Look::Chosen } else { Look::Plain }, true, p).on_click(cx.listener(move |this, _, _, cx| {
                                this.shelf_filter = (!chosen).then_some(view);
                                cx.notify();
                            }))
                        };
                        bar.child(choice(View::Games, t("sidebar_library"))).child(choice(View::Tools, t("compat_tools")))
                    })
                    .when(self.view != View::All && self.has_library() && self.selected.is_empty(), |bar| {
                        let look = |view| if self.view == view { Look::Chosen } else { Look::Plain };
                        let choice = |view, word| {
                            pill(word, word, look(view), true, p).on_click(cx.listener(move |this, _, _, cx| {
                                this.view = view;
                                this.picker = None;
                                cx.notify();
                            }))
                        };
                        bar.child(choice(View::Games, t("sidebar_library"))).child(choice(View::Tools, t("compat_tools")))
                    })
                    .when(self.view == View::Games && !self.selected.is_empty(), |bar| {
                        bar.child(
                            pill(
                                "modify",
                                format!("{} ({})", self.change_label(), self.selected.len()),
                                Look::Plain,
                                true,
                                p,
                            )
                            .h(px(34.))
                            .on_click(cx.listener(|this, _, _, cx| {
                                let name = format!("{} {}", this.selected.len(), t("selected"));
                                this.open_picker(BULK_APP, name, cx);
                            })),
                        )
                        .when(self.settings.advanced && (self.is_steam() || self.is_lutris()), |bar| {
                            bar.child(
                                pill("modify-options", t("launch_options"), Look::Plain, true, p)
                                    .h(px(34.))
                                    .on_click(cx.listener(|this, _, window, cx| this.open_bulk_editor(window, cx))),
                            )
                        })
                    })
                    .when(self.view == View::Tools, |bar| {
                        bar.when(self.settings.advanced, |bar| bar.child(
                            pill(
                                "toggle-preview",
                                t("preview"),
                                if self.settings.show_previews { Look::Chosen } else { Look::Plain },
                                true,
                                p,
                            )
                            .h(px(34.))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.settings.show_previews = !this.settings.show_previews;
                                this.save_settings();
                                cx.notify();
                            })),
                        ))
                        .when(!self.updates.is_empty(), |bar| {
                            bar.child(
                                pill("update-all", t("update_all"), Look::Main, true, p)
                                    .h(px(34.))
                                    .on_click(cx.listener(|this, _, _, cx| this.update_all(cx))),
                            )
                        })
                    })
                    .child(
                        icon_button("refresh", "icons/refresh.svg", with_keys("refresh", "R"), p)
                            .p_2()
                            .map(|b| match self.loading {
                                0 => b.on_click(cx.listener(|this, _, _, cx| this.refresh(true, cx))),
                                _ => b.opacity(0.4),
                            }),
                    ),
            )
    }

    /// Says that edits wait for a launcher to close, and offers to close Steam.
    fn pending_banner(&self, p: Palette, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        // Steam can ignore the request, such as while it updates, so it can be asked again.
        let can_close = self.reopen_steam.is_none_or(|asked| asked.elapsed() > Duration::from_secs(30));
        let steam = self.pending.iter().any(|(launcher, _)| launcher.kind == Kind::Steam);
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
                .child(div().flex_1().min_w_0().child(t(if steam {
                    "steam_is_running"
                } else {
                    "lutris_is_running"
                })))
                .when(steam, |bar| {
                    bar.child(
                        pill("close-steam", t("close_steam"), Look::Main, can_close, p)
                            .when(can_close, |b| b.on_click(cx.listener(|this, _, _, cx| this.close_steam(cx)))),
                    )
                })
        })
    }

    /// The next step after an install: which games use the version, and a restart of Steam.
    fn offer_banner(&self, p: Palette, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let offer = self.offer.as_ref().filter(|offer| self.launcher.as_ref() == Some(&offer.launcher))?;
        let text = match &offer.tool {
            _ if offer.warned && offer.restart => t("restart_warning").to_string(),
            Some(tool) => format!("{tool}: {}", t("use_question")),
            None => t("restart_steam").to_string(),
        };
        let tool = offer.tool.clone();
        Some(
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
                .child(div().flex_1().min_w_0().child(text))
                .when_some(tool, |bar, tool| {
                    bar.child(pill("offer-all", t("use_default"), Look::Main, true, p).on_click(cx.listener(move |this, _, _, cx| {
                        this.offer = None;
                        this.choose_tool(0, Some(tool.clone()), cx);
                    })))
                    .child(pill("offer-some", t("use_some"), Look::Plain, true, p).on_click(cx.listener(|this, _, _, cx| {
                        if let Some(offer) = &mut this.offer {
                            offer.tool = None;
                        }
                        this.offer.take_if(|offer| !offer.restart);
                        this.view = View::Games;
                        this.picker = None;
                        cx.notify();
                    })))
                })
                .when(offer.restart, |bar| {
                    let look = if offer.warned { Look::Danger } else { Look::Plain };
                    bar.child(
                        pill("offer-restart", t("restart_now"), look, true, p)
                            .on_click(cx.listener(|this, _, _, cx| this.restart_steam(cx))),
                    )
                })
                .child(icon_button("hide-offer", "icons/close.svg", t("hide_message"), p).on_click(cx.listener(|this, _, _, cx| {
                    this.offer = None;
                    cx.notify();
                }))),
        )
    }

    /// What this launcher keeps the app from reading or changing.
    fn warnings(&self) -> Vec<String> {
        let line = |what: &'static str| move |why: &String| format!("{}: {why}", t(what));
        self.blocked.iter().map(line("cannot_write")).chain(self.unread.iter().map(line("unread_files"))).collect()
    }

    fn warnings_banner(&self, p: Palette, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let warnings = self.warnings();
        let shown = matches!(self.view, View::Tools | View::Games) && !warnings.is_empty() && warnings != self.hidden_warnings;
        let more = warnings.len().saturating_sub(3);
        shown.then(|| {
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
                .child(icon("icons/details.svg", 16., p.warning))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .children(warnings.iter().take(3).map(|line| div().child(line.clone())))
                        .when(more > 0, |cell| cell.child(div().text_color(p.muted).child(format!("+{more}")))),
                )
                .child(
                    icon_button("hide-warnings", "icons/close.svg", t("hide_message"), p).on_click(cx.listener(move |this, _, _, cx| {
                        this.hidden_warnings = warnings.clone();
                        cx.notify();
                    })),
                )
        })
    }

    fn newer_banner(&self, p: Palette, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let version = self.newer.as_ref()?;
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
                .child(icon("icons/details.svg", 16., p.accent_text))
                .child(div().flex_1().min_w_0().child(format!("{}: {version}", t("new_app_version"))))
                .child(
                    pill("app-release", t("release_notes"), Look::Plain, true, p)
                        .on_click(|_, _, cx| cx.open_url("https://github.com/pranavo72bex/proton-manager/releases/latest")),
                )
                .child(icon_button("hide-newer", "icons/close.svg", t("hide_message"), p).on_click(cx.listener(|this, _, _, cx| {
                    this.newer = None;
                    cx.notify();
                }))),
        )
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
                .flex_wrap()
                .items_center()
                .gap_2()
                .min_h(px(37.))
                .px_3()
                .py_1()
                .border_b_1()
                .border_color(p.separator)
                .child(icon(path, 16., colour))
                .child(
                    div()
                        .flex_1()
                        // Below this width the buttons go under the text.
                        .min_w(px(280.))
                        .child(notice.text.clone())
                        .children(notice.next.map(|next| div().text_size(px(12.)).text_color(p.muted).child(next))),
                )
                .child(
                    div()
                        .ml_auto()
                        .flex()
                        .items_center()
                        .gap_2()
                        .when(!notice.undo.is_empty(), |bar| {
                            bar.child(pill("undo", t("undo"), Look::Plain, true, p).on_click(cx.listener(|this, _, _, cx| {
                                if let Some(notice) = this.notice.take() {
                                    this.change_all(notice.undo, Some(t("undone").into()), cx);
                                }
                            })))
                        })
                        .when(notice.retry.is_some(), |bar| {
                            bar.child(pill("try-notice-again", t("try_again"), Look::Main, true, p).on_click(cx.listener(|this, _, _, cx| {
                                match this.notice.take().and_then(|notice| notice.retry) {
                                    Some(Retry::Download(job)) => {
                                        if !this.queue.iter().any(|other| other.is(Some(&job.launcher), &job.entry)) {
                                            this.queue.push_back(*job);
                                        }
                                        this.start_next(cx);
                                    }
                                    Some(Retry::Lists) => this.refresh(true, cx),
                                    None => {}
                                }
                                cx.notify();
                            })))
                        })
                        .when(notice.next.is_some(), |bar| {
                            bar.child(
                                pill("copy-details", t("copy_details"), Look::Plain, true, p)
                                    .on_click(cx.listener(|this, _, _, cx| this.copy_report(cx))),
                            )
                        })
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
                ),
        )
    }

    fn row(&self, nth: usize, tool: &Entry, compact: bool, p: Palette, cx: &mut Context<Self>) -> AnyElement {
        let running = self.download.as_ref().filter(|d| d.job.is(self.launcher.as_ref(), tool));
        let waiting = self.queue.iter().any(|job| job.is(self.launcher.as_ref(), tool));
        let installed = self.installed.has(tool);
        let folder = self.installed.folder_of(tool).map(Path::to_owned);
        let users = if installed { self.used_by(tool) } else { 0 };
        let state = folder.as_ref().and_then(|path| self.states.get(path));
        let (external, broken) = state.map_or((false, false), |(external, whole)| (*external, !whole));
        let size = tool.size.or_else(|| Some(self.sizes.get(folder.as_ref()?)?.1));

        let (status, colour) = if let Some(d) = running {
            let percent = d.progress.fraction() * 100.;
            (rate_text(&d.progress).unwrap_or_else(|| format!("{} · {percent:.0}%", t("installing"))), p.text)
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
        let kept = folder.as_ref().is_some_and(|path| self.settings.kept.contains(path));
        if let Some(path) = folder.clone().filter(|_| matches!(tool.source, Source::Provider(_))) {
            buttons = buttons.child(
                icon_button(("keep", nth), "icons/lock.svg", t(if kept { "keep_stop" } else { "keep_version" }), p)
                    .when(kept, |b| b.bg(p.chosen()))
                    .on_click(cx.listener(move |this, _, _, cx| this.toggle_kept(path.clone(), cx))),
            );
        }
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
                    .on_click(cx.listener(move |this, _, _, cx| this.cancel(this.launcher.clone(), &tool, cx))),
            );
        } else if installed {
            // The version as its source offers it; an unknown one can only be removed.
            let again = folder.as_ref().filter(|_| broken);
            let again = again.and_then(|path| self.online.iter().find(|entry| self.installed.folder_of(entry) == Some(path)));
            if let Some(entry) = again.cloned() {
                let other = folder.clone().filter(|path| {
                    self.launcher.as_ref().is_some_and(|launcher| proton::folder_name(path) != launcher.folder(&entry))
                });
                buttons = buttons.child(
                    pill(("reinstall", nth), t("reinstall"), Look::Main, true, p)
                        .on_click(cx.listener(move |this, _, _, cx| this.install(entry.clone(), other.clone(), cx))),
                );
            } else if let Some(update) = self.update_target(tool) {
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
                pill(("install", nth), t("install"), Look::Main, true, p)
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
                    compact,
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(picture(source_image(tool.source), p.muted))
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
                                        .when(external, |line| line.child(tag_label(t("external"), p.muted, p)))
                                        .when(kept, |line| line.child(tag_label(t("kept"), p.muted, p)))
                                        .when(broken, |line| line.child(tag_label(t("incomplete"), p.warning, p)))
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
                                .when(compact, |cell| {
                                    let line = match size {
                                        Some(size) => format!("{} · {}", tool.source.name(), size_text(size)),
                                        None => tool.source.name().to_string(),
                                    };
                                    cell.child(div().truncate().text_size(px(11.)).text_color(p.muted).child(line))
                                })
                                .children(running.map(|d| hairline(d.progress.fraction(), p))),
                        ),
                    tool.source.name().into(),
                    size.map_or("—".into(), size_text).into(),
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

    fn change_label(&self) -> &'static str {
        t(if self.is_steam() { "change_selected" } else { "change_runner" })
    }

    /// Wide enough for the buttons of a game in every language, so the header lines up with the rows.
    fn game_actions_width(&self) -> gpui::Pixels {
        // "Fix a problem" is longer than "Modify".
        px(if self.is_steam() || self.is_lutris() { 230. } else { 330. } + if self.settings.advanced { 0. } else { 60. })
    }

    fn game_row(&self, nth: usize, game: &Game, compact: bool, p: Palette, cx: &mut Context<Self>) -> AnyElement {
        let tool = match &game.tool {
            Some(tool) => self.tool_label(tool),
            None => self.no_tool_label().to_string(),
        };
        let missing = game.tool.as_ref().zip(self.launcher.as_ref());
        let missing = missing.and_then(|(tool, launcher)| proton::missing_version(launcher, &self.installed, tool));
        let busy = missing.as_ref().is_some_and(|entry| self.is_busy(entry));
        let game = game.clone();
        let selected = self.selected.contains(&game.app_id);
        let select_id = game.app_id;
        let edit_game = game.clone();
        let change_game = game.clone();
        // Only Steam and Lutris games have launch options here.
        let editable = self.is_steam() || self.is_lutris();
        let start = game.start.clone();
        // A missing build shows its install button in place of its name, so the columns stay in line.
        let version = match missing {
            Some(entry) => {
                let label = SharedString::from(format!("{} {}", t(if busy { "installing" } else { "install_exact" }), entry.name));
                let tip = label.clone();
                pill(("exact", nth), label, Look::Main, !busy, p)
                    .max_w_full()
                    .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
                    .when(!busy, |b| b.on_click(cx.listener(move |this, _, _, cx| this.install(entry.clone(), None, cx))))
                    .into_any_element()
            }
            None => div().truncate().when(compact, |cell| cell.text_size(px(11.)).text_color(p.muted)).child(tool).into_any_element(),
        };
        let (under_name, in_column) = if compact { (Some(version), None) } else { (None, Some(version)) };
        let folders = [("game-folder", "open_folder", &game.folder), ("game-prefix", "open_prefix", &game.prefix)]
            .into_iter()
            .filter(|(_, _, path)| !editable && path.is_dir())
            .map(|(id, word, path)| {
                let path = path.to_owned();
                let image = if id == "game-folder" { "icons/kind-archives.svg" } else { "icons/kind-apps.svg" };
                icon_button((id, nth), image, t(word), p)
                    .on_click(cx.listener(move |_, _, _, cx| cx.open_with_system(&path)))
            })
            .collect::<Vec<_>>();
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
                        tick(("select", select_id), selected, p)
                            .map(|mark| {
                                if game.fixed_tool {
                                    return mark.invisible();
                                }
                                mark.on_click(cx.listener(move |this, _, _, cx| this.toggle_selected(select_id, cx)))
                            }),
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
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_2()
                                            .overflow_hidden()
                                            .child(self.status_badge(&game, p))
                                            .children(self.badges(&game, p))
                                            .children(under_name.map(|version| div().flex_none().max_w_full().child(version)))
                                            .children(game.launch_options.clone().filter(|_| self.settings.advanced).map(|options| {
                                                div().min_w_0().truncate().text_size(px(11.)).text_color(p.muted).child(options)
                                            })),
                                    ),
                            ),
                    )
                    .when(!compact, |row| {
                        row.child(div().flex_none().w(px(80.)).text_size(px(12.)).text_color(p.muted).when(editable, |cell| cell.child(game.app_id.to_string())))
                            .child(div().flex_none().w(VERSION_WIDTH).flex().children(in_column))
                    })
                    .child(
                        div()
                            .flex_none()
                            .min_w(self.game_actions_width())
                            .flex()
                            .items_center()
                            .justify_end()
                            .gap_2()
                            .children(folders)
                            .when(!start.is_empty(), |row| {
                                row.child(
                                    pill(("play", nth), self.open_label(), Look::Plain, true, p).on_click(cx.listener(move |this, _, _, cx| {
                                        this.start_game(&start, cx);
                                    })),
                                )
                            })
                            .when(editable, |row| {
                                row.child(pill(("edit", nth), t(if self.settings.advanced { "modify" } else { "fix_problem" }), Look::Plain, true, p).on_click(
                                    cx.listener(move |this, _, window, cx| this.open_editor(&edit_game, window, cx)),
                                ))
                            })
                            .when(!game.fixed_tool, |row| {
                                row.child(pill(("change", nth), self.change_label(), Look::Plain, true, p).on_click(
                                    cx.listener(move |this, _, _, cx| {
                                        this.open_picker(change_game.app_id, change_game.name.clone(), cx);
                                    }),
                                ))
                            }),
                    ),
            )
            .into_any_element()
    }

    /// Cancels one download, running or waiting; the others go on.
    fn cancel(&mut self, launcher: Option<Launcher>, tool: &Entry, cx: &mut Context<Self>) {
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

    /// Too narrow for every column: the lists then move some of them under the name.
    fn compact(&self, window: &Window) -> bool {
        window.viewport_size().width - sidebar_width(self.settings.sidebar_collapsed) < px(800.)
    }

    fn table(&self, compact: bool, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let tools = self.shown(cx);
        let header = columns(
            compact,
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
            self.no_tools(p, cx)
        } else {
            uniform_list(
                "versions",
                tools.len(),
                cx.processor(move |this, range: std::ops::Range<usize>, _, cx| {
                    this.rows.drew(&range, tools.len());
                    range.map(|nth| this.row(nth, &tools[nth], compact, p, cx)).collect::<Vec<_>>()
                }),
            )
            .map(|list| self.rows.track(list))
            .flex_1()
            .into_any_element()
        };
        div().flex_1().min_h_0().flex().flex_col().child(header).child(body)
    }

    /// The filters, and what is ticked.
    fn games_bar(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let mut filters = vec![(GameFilter::All, "filter_all"), (GameFilter::Custom, "filter_custom")];
        if self.settings.advanced && (self.is_steam() || self.is_lutris()) {
            filters.push((GameFilter::Options, "launch_options"));
        }
        filters.push((GameFilter::Missing, "filter_missing"));
        div()
            .flex_none()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_1()
            .px_3()
            .pt_2()
            .children(filters.into_iter().map(|(filter, word)| {
                let look = if self.game_filter == filter { Look::Chosen } else { Look::Plain };
                pill(word, t(word), look, true, p).on_click(cx.listener(move |this, _, _, cx| {
                    this.game_filter = filter;
                    cx.notify();
                }))
            }))
            .when(!self.selected.is_empty(), |bar| {
                bar.child(div().ml_auto().px_2().text_color(p.muted).child(format!("{} {}", self.selected.len(), t("selected")))).child(
                    pill("clear-selection", t("clear_selection"), Look::Plain, true, p).on_click(cx.listener(|this, _, _, cx| {
                        this.selected.clear();
                        cx.notify();
                    })),
                )
            })
    }

    /// A word in the header that sorts the games.
    fn sort_word(&self, word: &'static str, by_tool: bool, p: Palette, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let chosen = self.sort_by_tool == by_tool;
        div()
            .id(word)
            .flex_none()
            .cursor_pointer()
            .rounded(px(4.))
            .border_1()
            .border_color(gpui::transparent_black())
            .tab_index(0)
            .focus_visible(move |s| s.border_color(p.accent_text))
            .hover(move |s| s.text_color(p.text))
            .when(chosen, |head| head.text_color(p.accent_text))
            .tooltip(move |window, cx| Tooltip::new(format!("{} {}", t("sort_by"), t(word))).build(window, cx))
            .child(format!("{}{}", t(word), if chosen { " ↓" } else { "" }))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.sort_by_tool = by_tool;
                cx.notify();
            }))
    }

    fn games_table(&self, compact: bool, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let games = self.shown_games(cx);
        let ids: Vec<u32> = games.iter().filter(|game| !game.fixed_tool).map(|game| game.app_id).collect();
        let all = !ids.is_empty() && ids.iter().all(|id| self.selected.contains(id));
        let select_all = tick("select-all", all, p)
            .when(ids.is_empty(), |mark| mark.invisible())
            .tooltip(|window, cx| Tooltip::new(t("select_all")).build(window, cx))
            .on_click(cx.listener(move |this, _, _, cx| {
                match all {
                    true => this.selected.retain(|id| !ids.contains(id)),
                    false => this.selected.extend(&ids),
                }
                cx.notify();
            }));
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
            .child(select_all)
            .child(
                div()
                    .flex_1()
                    .flex()
                    .gap_3()
                    .child(self.sort_word("game", false, p, cx))
                    .when(compact, |cell| cell.child(self.sort_word("current_proton", true, p, cx))),
            )
            .when(!compact, |row| {
                row.child(div().flex_none().w(px(80.)).child(t("app_id")))
                    .child(div().flex_none().w(VERSION_WIDTH).flex().child(self.sort_word("current_proton", true, p, cx)))
            })
            .child(div().flex_none().w(self.game_actions_width()));

        let body = if games.is_empty() {
            self.no_games(p, cx)
        } else {
            uniform_list(
                "games",
                games.len(),
                cx.processor(move |this, range: std::ops::Range<usize>, _, cx| {
                    this.rows.drew(&range, games.len());
                    range.map(|nth| this.game_row(nth, &games[nth], compact, p, cx)).collect::<Vec<_>>()
                }),
            )
            .map(|list| self.rows.track(list))
            .flex_1()
            .into_any_element()
        };
        div().flex_1().min_h_0().flex().flex_col().child(self.games_bar(p, cx)).child(header).child(body)
    }

    fn settings_view(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let heading = |word: &'static str| heading(word, p);

        let themes = [
            (Theme::System, t("theme_system")),
            (Theme::Light, t("theme_light")),
            (Theme::Dark, t("theme_dark")),
            (Theme::Adwaita, "Adwaita"),
            (Theme::Breeze, "Breeze"),
            (Theme::Steamos, "SteamOS"),
            (Theme::Oled, "OLED"),
        ];
        let theme_control = div().flex().flex_wrap().justify_end().min_w_0().max_w(px(440.)).gap_1().children(themes.into_iter().map(|(theme, word)| {
            let chosen = self.settings.theme == theme;
            let id = format!("theme-{}", word);
            pill(id, word, if chosen { Look::Main } else { Look::Plain }, true, p).on_click(
                cx.listener(move |this, _, window, cx| this.set_theme(theme, window, cx)),
            )
        }));

        let language = self.settings.language.as_ref().and_then(|code| LANGUAGES.iter().find(|language| language.code == code));
        let language = language.map_or_else(|| t("language_system"), |language| language.name);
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
                                    .child(setting_row(t("settings_theme"), theme_control, p))
                                    .child(setting_row(
                                        t("settings_language"),
                                        pill("language", format!("{language}  ▾"), Look::Plain, true, p).on_click(cx.listener(|this, _, _, cx| {
                                            this.list = Some(List::Languages);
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
                            .child(heading(t("settings_tools")))
                            .child(
                                card(p)
                                    .child(setting_row(
                                        hint(t("show_advanced"), t("show_advanced_hint")),
                                        Switch::new("advanced")
                                            .checked(self.settings.advanced)
                                            .on_click(cx.listener(|this, value: &bool, _, cx| this.set_advanced(*value, cx))),
                                        p,
                                    ))
                                    .when(self.settings.advanced, |card| {
                                        card.child(setting_row(
                                        t("show_previews"),
                                        Switch::new("show-previews")
                                            .checked(self.settings.show_previews)
                                            .on_click(cx.listener(|this, value: &bool, _, cx| {
                                                this.settings.show_previews = *value;
                                                this.save_settings();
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
                                                this.save_settings();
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
                                                this.save_settings();
                                                cx.notify();
                                            })),
                                        p,
                                    ))
                                    })
                                    .child(setting_row(
                                        t("auto_update"),
                                        Switch::new("auto-update")
                                            .checked(self.settings.auto_update)
                                            .on_click(cx.listener(|this, value: &bool, _, cx| {
                                                this.settings.auto_update = *value;
                                                this.save_settings();
                                                if *value && this.loading == 0 {
                                                    this.update_all(cx);
                                                }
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
                                                this.save_settings();
                                                cx.notify();
                                            })),
                                        p,
                                    ))
                                    .child(setting_row(
                                        div().flex_1().min_w_0().child(t("badges")).child(div().text_size(px(11.)).text_color(p.muted).child(t("badges_hint"))),
                                        Switch::new("badges")
                                            .checked(self.settings.badges)
                                            .on_click(cx.listener(|this, value: &bool, _, cx| {
                                                this.settings.badges = *value;
                                                this.save_settings();
                                                this.badges_asked = false;
                                                this.read_badges(cx);
                                                cx.notify();
                                            })),
                                        p,
                                    ))
                                    .child(setting_row(
                                        t("close_after_start"),
                                        Switch::new("close-after-start")
                                            .checked(self.settings.close_after_start)
                                            .on_click(cx.listener(|this, value: &bool, _, cx| {
                                                this.settings.close_after_start = *value;
                                                this.save_settings();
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
                                                    .max_w(px(260.))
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
                                        hint(t("catalog"), t("catalog_hint")),
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_2()
                                            .child(pill("catalog-load", t("catalog_load"), Look::Plain, true, p).on_click(
                                                cx.listener(|this, _, _, cx| this.load_catalog(true, cx)),
                                            ))
                                            .child(tool_input(&self.catalog, p)),
                                        p,
                                    ))
                                    .when(self.settings.advanced, |card| {
                                        card.child(setting_row(
                                        hint(t("reports_place"), t("reports_place_hint")),
                                        tool_input(&self.reports, p),
                                        p,
                                    ))
                                    })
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
                                ))
                                .children(tinkergame::old_settings().map(|(old, new)| {
                                    setting_row(
                                        t("copy_old_settings"),
                                        pill("copy-settings", t("copy"), Look::Plain, true, p).on_click(cx.listener(
                                            move |this, _, _, cx| this.copy_old_settings(old.clone(), new.clone(), cx),
                                        )),
                                        p,
                                    )
                                })),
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
                                        t("first_steps"),
                                        div()
                                            .flex()
                                            .gap_2()
                                            .child(pill("welcome", t("welcome_again"), Look::Plain, true, p).on_click(cx.listener(|this, _, _, cx| {
                                                this.list = Some(List::Welcome);
                                                cx.notify();
                                            })))
                                            .child(pill("guide", t("guide"), Look::Plain, true, p).on_click(|_, _, cx| cx.open_url(GUIDE))),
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
            View::All => self.shelf_counts(),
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
                    .child(
                        div()
                            .id("downloads")
                            .min_w_0()
                            .flex()
                            .items_center()
                            .gap_2()
                            .px_2()
                            .py_1()
                            .rounded(px(6.))
                            .border_1()
                            .border_color(gpui::transparent_black())
                            .cursor_pointer()
                            .tab_index(0)
                            .focus_visible(move |s| s.border_color(p.accent_text))
                            .hover(move |s| s.bg(p.hover))
                            .tooltip(|window, cx| Tooltip::new(t("downloads")).build(window, cx))
                            .child(div().truncate().child(match self.queue.len() {
                                0 => d.job.entry.name.clone(),
                                more => format!("{} +{more}", d.job.entry.name),
                            }))
                            .child(div().w(px(120.)).flex_none().child(hairline(fraction, p)))
                            .child(match rate_text(&d.progress) {
                                Some(rate) => format!("{:.0}% · {rate}", fraction * 100.),
                                None => format!("{:.0}%", fraction * 100.),
                            })
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.list = Some(List::Downloads);
                                cx.notify();
                            })),
                    )
                    .child(
                        pill("cancel-download", t(if self.queue.is_empty() { "cancel" } else { "cancel_all" }), Look::Plain, true, p)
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
            rows.push(
                choice_row(("pick", index), label, chosen, p)
                    .on_click(cx.listener(move |this, _, _, cx| this.choose_tool(app_id, tool.clone(), cx)))
                    .into_any_element(),
            );
        }
        if picker.options.iter().all(|(_, tool)| tool.is_none()) {
            rows.push(div().py_6().child(empty_state(t("empty_installed"), Some(self.browse_button(p, cx)), p)).into_any_element());
        }
        Some(self.panel(t("choose_proton"), picker.name.clone(), rows, p, cx))
    }

    fn language_rows(&self, p: Palette, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let languages = LANGUAGES.iter().map(|language| (Some(language.code), language.name));
        std::iter::once((None, t("language_system")))
            .chain(languages)
            .map(|(code, name)| {
                choice_row(code.unwrap_or("system"), name, self.settings.language.as_deref() == code, p)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.list = None;
                        this.set_language(code, cx);
                    }))
                    .into_any_element()
            })
            .collect()
    }

    fn download_rows(&self, p: Palette, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let rate = self.download.as_ref().and_then(|download| rate_text(&download.progress));
        let running = self.download.iter().map(|download| (&download.job, Some(download.progress.fraction())));
        running
            .chain(self.queue.iter().map(|job| (job, None)))
            .enumerate()
            .map(|(nth, (job, fraction))| {
                let status = fraction.map_or(t("waiting").to_string(), |part| format!("{} · {:.0}%", t("installing"), part * 100.));
                let status = rate.iter().filter(|_| fraction.is_some()).fold(status, |status, rate| format!("{status} · {rate}"));
                let (launcher, tool) = (job.launcher.clone(), job.entry.clone());
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .min_h(px(52.))
                    .px_4()
                    .py_2()
                    .border_b_1()
                    .border_color(p.separator)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(div().truncate().child(tool.name.clone()))
                            .child(div().truncate().text_size(px(11.)).text_color(p.muted).child(format!("{} · {status}", launcher.name)))
                            .children(fraction.map(|part| hairline(part, p))),
                    )
                    .child(
                        pill(("cancel-job", nth), t("cancel"), Look::Plain, true, p)
                            .on_click(cx.listener(move |this, _, _, cx| this.cancel(Some(launcher.clone()), &tool, cx))),
                    )
                    .into_any_element()
            })
            .collect()
    }

    /// The guide for the first start.
    fn welcome_rows(&self, p: Palette, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let text = |words: String| div().text_size(px(12.)).text_color(p.muted).child(words);
        let label = |title: &'static str, words: String| div().flex().flex_col().gap_1().child(t(title)).child(text(words));
        let names: Vec<_> = self.launchers.iter().map(|launcher| launcher.name).collect();
        let problems = self.system.checks.iter().filter(|check| !check.ok).count();
        let checked = if problems == 0 { t("check_ok").to_string() } else { format!("{}: {problems}", t("check_fix")) };
        let system = pill("welcome-system", t("details"), Look::Plain, true, p).on_click(cx.listener(|this, _, _, cx| {
            this.close_list(cx);
            this.view = View::System;
        }));
        let version = self.recommended().map(|tool| {
            let have = self.installed.has(tool);
            let ready = !have && !self.is_busy(tool);
            let word = if have { "installed" } else { "install" };
            let entry = tool.clone();
            let install = pill("welcome-install", t(word), Look::Main, ready, p).when(ready, |b| {
                b.on_click(cx.listener(move |this, _, _, cx| {
                    this.close_list(cx);
                    this.install(entry.clone(), None, cx);
                }))
            });
            setting_row(label("recommended_version", tool.name.clone()), install, p)
        });
        let launchers = if names.is_empty() {
            setting_row(text(t("no_steam").into()), steam_button(p, cx), p)
        } else {
            setting_row(label("launchers", names.join(", ")), div(), p)
        };
        let guide = pill("welcome-guide", t("guide"), Look::Plain, true, p).on_click(|_, _, cx| cx.open_url(GUIDE));
        let mut rows = vec![div().px_4().py_3().child(t("welcome_text")).into_any_element(), launchers.into_any_element()];
        rows.push(setting_row(label("system", checked), system, p).into_any_element());
        rows.extend(version.map(IntoElement::into_any_element));
        rows.push(setting_row(text(t("guide_hint").into()), guide, p).into_any_element());
        rows
    }

    fn list_overlay(&self, p: Palette, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        Some(match self.list? {
            List::Welcome => self.panel(t("welcome"), String::new(), self.welcome_rows(p, cx), p, cx),
            List::Languages => self.panel(t("settings_language"), String::new(), self.language_rows(p, cx), p, cx),
            List::Downloads => self.panel(t("downloads"), String::new(), self.download_rows(p, cx), p, cx),
        })
    }

    /// A list over the page, with a title and a button to close it.
    fn panel(&self, title: &'static str, subtitle: String, rows: Vec<AnyElement>, p: Palette, cx: &mut Context<Self>) -> Div {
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
            .on_mouse_down(gpui::MouseButton::Left, cx.listener(|this, _, _, cx| this.close_list(cx)))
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
                                    .child(div().font_weight(FontWeight::SEMIBOLD).child(title))
                                    .when(!subtitle.is_empty(), |head| {
                                        head.child(div().text_size(px(12.)).text_color(p.muted).truncate().child(subtitle))
                                    }),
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
                                    .on_click(cx.listener(|this, _, _, cx| this.close_list(cx))),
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
            )
    }
}

impl Render for Manager {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::of(window.appearance(), self.settings.theme);
        self.follow_overlay(window, cx);
        self.follow_page(window, cx);
        let content = match self.view {
            View::Tools => div()
                .flex_1()
                .min_w_0()
                .min_h_0()
                .flex()
                .flex_col()
                .child(self.table(self.compact(window), p, cx))
                .into_any_element(),
            View::All => self.shelves_page(p, cx),
            View::Games => self.games_table(self.compact(window), p, cx).into_any_element(),
            View::System => self.system_view(p, cx).into_any_element(),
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
            .on_drop(cx.listener(|this, files: &gpui::ExternalPaths, _, cx| this.install_files(files.paths().to_vec(), cx)))
            .child(
                TitleBar::new().on_close_window(cx.listener(|this, _, window, cx| {
                    if this.may_close(cx) {
                        window.remove_window();
                    }
                })).child(
                    div()
                        .flex_1()
                        .text_center()
                        .text_size(px(13.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(self.title()),
                ),
            )
            .when(self.has_toolbar(), |root| root.child(self.toolbar(p, cx)))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .child(self.sidebar(p, cx))
                    .child(
                        div()
                            .track_focus(&self.focus.content)
                            .flex_1()
                            .min_w_0()
                            .min_h_0()
                            .flex()
                            .flex_col()
                            .children(self.pending_banner(p, cx))
                            .children(self.warnings_banner(p, cx))
                            .children(self.offer_banner(p, cx))
                            .children(self.newer_banner(p, cx))
                            .children(self.banner(p, cx))
                            .child(content),
                    ),
            )
            .child(self.footer(p, cx))
            .when(self.in_overlay(), |root| {
                let overlays = div().absolute().top_0().left_0().size_full();
                root.child(
                    overlays
                        .children(self.editor_overlay(p, cx))
                        .children(self.picker_overlay(p, cx))
                        .children(self.list_overlay(p, cx))
                        .focus_trap("overlay", &self.focus.overlay),
                )
            })
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Mark {
    Off,
    /// The launcher in use, which must not look like the page.
    Quiet,
    Page,
}

fn sidebar_row(
    id: &'static str,
    mark: Mark,
    image: Image,
    label: &'static str,
    tip: Option<SharedString>,
    collapsed: bool,
    p: Palette,
) -> Stateful<Div> {
    let tip = tip.or(collapsed.then(|| label.into()));
    div()
        .id(id)
        .relative()
        .flex()
        .items_center()
        .gap_2()
        .h(px(28.))
        .px_2()
        .rounded(px(6.))
        .border_1()
        .border_color(gpui::transparent_black())
        .cursor_pointer()
        .tab_index(0)
        .map(|row| match mark {
            Mark::Page => row.bg(p.chosen()).text_color(p.accent_text).child(chosen_bar(p)),
            Mark::Quiet => row.border_color(p.separator).font_weight(FontWeight::SEMIBOLD).hover(move |s| s.bg(p.hover)),
            Mark::Off => row.hover(move |s| s.bg(p.hover)),
        })
        .focus_visible(move |s| s.border_color(p.accent_text))
        .child(picture(image, match mark {
            Mark::Page => p.accent_text,
            Mark::Quiet => p.text,
            Mark::Off => p.muted,
        }))
        .when(!collapsed, |row| row.child(div().truncate().child(label)))
        .when_some(tip, |row, tip| row.tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx)))
}

fn picture(image: Image, colour: Rgba) -> AnyElement {
    match image {
        Image::Icon(path) => icon(path, 16., colour).into_any_element(),
        Image::Initials(letters) => div()
            .flex_none()
            .w(px(16.))
            .flex()
            .justify_center()
            .text_size(px(10.))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(colour)
            .child(letters)
            .into_any_element(),
    }
}

fn tick(id: impl Into<gpui::ElementId>, selected: bool, p: Palette) -> Stateful<Div> {
    div()
        .id(id)
        .flex_none()
        .size(px(18.))
        .rounded(px(4.))
        .border_1()
        .border_color(if selected { p.bar } else { p.muted })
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
}

/// One line of a list where one thing is chosen.
fn choice_row(id: impl Into<gpui::ElementId>, label: impl Into<SharedString>, chosen: bool, p: Palette) -> Stateful<Div> {
    div()
        .id(id)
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
        .child(div().min_w_0().truncate().child(label.into()))
        .child(div().size(px(14.)).flex_none().rounded_full().border_1().border_color(if chosen { p.bar } else { p.muted }).when(chosen, |dot| dot.bg(p.bar)))
}

fn section(word: &'static str, p: Palette) -> Div {
    div().px_2().pt_2().pb_1().text_size(px(11.)).font_weight(FontWeight::SEMIBOLD).text_color(p.muted).child(word)
}

/// A word that says on hover what it means.
fn explained(id: &'static str, word: &'static str, why: &'static str) -> Stateful<Div> {
    div().id(id).tooltip(tip(why)).child(word)
}

fn tip(words: &'static str) -> impl Fn(&mut Window, &mut App) -> gpui::AnyView {
    move |window, cx| Tooltip::new(words).build(window, cx)
}

fn icon_button(id: impl Into<gpui::ElementId>, path: &'static str, word: impl Into<SharedString>, p: Palette) -> Stateful<Div> {
    let word = word.into();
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
        .tooltip(move |window, cx| Tooltip::new(word.clone()).build(window, cx))
        .child(icon(path, 16., p.muted))
}

/// Opens Steam's page in the software store, or in the browser when no store takes such links.
fn steam_button(p: Palette, cx: &mut Context<Manager>) -> Stateful<Div> {
    pill("get-steam", t("get_steam"), Look::Main, true, p).on_click(cx.listener(|_, _, _, cx| {
        let store = cx.background_spawn(async {
            let answer = std::process::Command::new("xdg-mime").args(["query", "default", "x-scheme-handler/appstream"]).output();
            answer.is_ok_and(|answer| !answer.stdout.trim_ascii().is_empty())
        });
        cx.spawn(async move |_, cx| {
            let page = if store.await { "appstream://com.valvesoftware.Steam" } else { "https://flathub.org/apps/com.valvesoftware.Steam" };
            cx.update(|cx| cx.open_url(page));
        })
        .detach();
    }))
}

fn empty_state(words: &'static str, button: Option<Stateful<Div>>, p: Palette) -> impl IntoElement {
    div()
        .flex_1()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap_3()
        .text_color(p.muted)
        .child(words)
        .children(button)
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

fn heading(word: &'static str, p: Palette) -> Div {
    div().px_2().pb_1().text_size(px(12.)).font_weight(FontWeight::SEMIBOLD).text_color(p.muted).child(word)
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
        // A long control, such as a path, must not squeeze the label to nothing.
        .child(div().flex_1().min_w(relative(0.3)).child(label))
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

fn sidebar_width(collapsed: bool) -> gpui::Pixels {
    px(if collapsed { 49. } else { 208. })
}

fn columns(
    compact: bool,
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
        .when(!compact, |row| {
            row.child(div().flex_none().w(px(120.)).truncate().child(source))
                .child(div().flex_none().w(px(72.)).text_right().child(size))
        })
        .child(status.flex_none().w(px(110.)).truncate())
        .child(div().flex_none().min_w(px(240.)).flex().justify_end().child(action))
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
    /// A choice that is on.
    Chosen,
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
            Look::Chosen => b.bg(p.chosen()).border_color(p.accent_text).text_color(p.accent_text),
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
        .child(div().min_w_0().truncate().child(word))
}

/// Shows a saved change in the list, before the launcher reads it.
fn edit_game(game: &mut Game, change: &Change) {
    match change {
        Change::Tool(id, tool) if *id == game.app_id => game.tool = tool.clone(),
        Change::LaunchOptions(id, options) if *id == game.app_id => game.launch_options = options.clone(),
        Change::Setting(id, section, key, value) if *id == game.app_id => lutris::put(&mut game.settings, section, key, value),
        _ => {}
    }
}

fn problem_lines(problems: &[Problem]) -> Vec<String> {
    let text = |problem: &Problem| problem.words.iter().fold(t(problem.key).to_owned(), |text, word| text.replacen("{}", word, 1));
    problems.iter().map(text).collect()
}

/// The file picker of gpui cannot start in a folder.
async fn pick_program(drive: &Path) -> proton::Result<Option<PathBuf>> {
    use ashpd::desktop::file_chooser::{FileFilter, OpenFileRequest};
    let request = OpenFileRequest::default()
        .title(t("run_program"))
        .modal(true)
        .filter(FileFilter::new("Windows (.exe)").glob("*.[eE][xX][eE]"))
        .current_folder(drive)?;
    let files = match request.send().await?.response() {
        Ok(files) => files,
        // The user closed it.
        Err(ashpd::Error::Response(_)) => return Ok(None),
        Err(e) => return Err(e.into()),
    };
    let path = files.uris().first().and_then(|uri| url::Url::parse(uri.as_str()).ok()?.to_file_path().ok());
    Ok(Some(path.ok_or("no file on this computer was chosen")?))
}

/// The speed of a download and the time left, or that it lost its connection.
fn rate_text(progress: &Progress) -> Option<String> {
    if progress.is_retrying() {
        return Some(t("retrying").into());
    }
    let (speed, left) = progress.rate()?;
    let speed = format!("{}/s", size_text(speed));
    Some(match left.map(|left| left.as_secs()) {
        Some(left) => format!("{speed} · {}", t("time_left").replace("{}", &format!("{}:{:02}", left / 60, left % 60))),
        None => speed,
    })
}

fn size_text(bytes: u64) -> String {
    format!("{:.1} MB", bytes as f64 / 1e6)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_source_has_its_own_initials() {
        let images: HashSet<Image> = proton_core::PROVIDERS.iter().map(|provider| source_image(Source::Provider(provider))).collect();
        assert_eq!(images.len(), proton_core::PROVIDERS.len());
        assert!(images.iter().all(|image| matches!(image, Image::Initials(_))));
    }

    #[test]
    fn pages_are_found_again() {
        let mut pages = vec![(View::Tools, Place::Overview), (View::Tools, Place::Installed), (View::Games, Place::Overview)];
        pages.extend(proton::sources().into_iter().map(|source| (View::Tools, Place::From(source))));
        for (view, place) in pages {
            assert_eq!(page_named(&page_name(view, place)), (view, place));
        }
        assert_eq!(page_named("source:gone"), (View::Tools, Place::Overview));
    }

    #[test]
    fn undo_brings_back_the_old_setup() {
        let game = Game {
            app_id: 7,
            tool: Some("GE-Proton9-1".into()),
            settings: serde_json::json!({"wine": {"dxvk": true}}),
            ..Default::default()
        };
        let undo = |change| undo_of(&change, std::slice::from_ref(&game), Some(&"Default".to_string()));
        assert!(matches!(undo(Change::Tool(7, None)), Some(Change::Tool(7, Some(tool))) if tool == "GE-Proton9-1"));
        assert!(matches!(undo(Change::Tool(0, None)), Some(Change::Tool(0, Some(tool))) if tool == "Default"));
        assert!(matches!(undo(Change::LaunchOptions(7, Some("x".into()))), Some(Change::LaunchOptions(7, None))));
        let setting = undo(Change::Setting(7, "wine", "dxvk", serde_json::Value::Null));
        assert!(matches!(setting, Some(Change::Setting(7, "wine", "dxvk", value)) if value == true));
        assert!(undo(Change::Tool(8, None)).is_none() && undo(Change::Remove("x".into())).is_none());
    }

    #[test]
    fn games_sort_by_name_or_version() {
        let game = |name: &str, tool: Option<&str>| Game {
            app_id: 1,
            name: name.into(),
            tool: tool.map(str::to_owned),
            launch_options: None,
            folder: PathBuf::new(),
            prefix: PathBuf::new(),
            program: None,
            settings: Default::default(),
            start: Vec::new(),
            fixed_tool: false,
        };
        let mut games = [game("b", None), game("C", Some("GE-Proton9-7")), game("a", Some("GE-Proton10-2")), game("D", Some("dwproton-1"))];
        let names = |games: &[Game]| games.iter().map(|game| game.name.clone()).collect::<String>();
        sort_games(&mut games, false, str::to_owned);
        assert_eq!(names(&games), "abCD");
        sort_games(&mut games, true, str::to_owned);
        assert_eq!(names(&games), "DaCb");
    }
}

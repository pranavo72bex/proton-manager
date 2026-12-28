#[cfg(not(target_os = "linux"))]
compile_error!("Proton Manager runs on Linux only");

mod download;
mod catalog;
mod cleanup;
mod cli;
mod community;
mod compat;
mod folders;
mod gamepad;
mod help;
mod history;
mod i18n;
mod launcher;
mod library;
mod log;
mod lsfg;
mod lutris;
mod options;
mod optiscaler;
mod profiles;
mod proton;
mod runner;
mod settings;
mod shortcuts;
mod status;
mod store;
mod system;
mod theme;
mod tinkergame;
mod ui;

use std::borrow::Cow;

use gpui::{AppContext as _, AssetSource, SharedString, WindowBounds, WindowDecorations, WindowOptions, px, size};
use gpui_component::{Root, TitleBar};

struct Assets;

macro_rules! icons {
    ($path:expr, $($name:literal)*) => {
        match $path {
            $(concat!("icons/", $name, ".svg") => {
                Some(include_bytes!(concat!("../assets/icons/", $name, ".svg")).as_slice())
            })*
            _ => None,
        }
    };
}

impl AssetSource for Assets {
    fn load(&self, path: &str) -> gpui::Result<Option<Cow<'static, [u8]>>> {
        Ok(icons!(path,
            "close" "details" "kind-apps" "kind-archives" "launcher-bottles" "launcher-epic" "launcher-faugus" "launcher-heroic"
            "launcher-lutris" "launcher-protonautogen" "launcher-steam" "launcher-winezgui" "lock" "place-all" "place-finished"
            "place-games" "place-settings" "plus" "refresh" "search" "sidebar-close" "sidebar-open"
            "window-close" "window-maximize" "window-minimize" "window-restore"
        )
        .map(Cow::Borrowed))
    }

    fn list(&self, _: &str) -> gpui::Result<Vec<SharedString>> {
        Ok(Vec::new())
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if !args.is_empty() {
        if let Err(e) = cli::run(&args) {
            eprintln!("proton-manager: {e}");
            std::process::exit(1);
        }
        return;
    }
    gpui_platform::application().with_assets(Assets).run(|cx| {
        gpui_component::init(cx);
        let (width, height) = settings::Settings::load().0.window.unwrap_or((1060., 680.));
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::centered(None, size(px(width.max(720.)), px(height.max(480.))), cx)),
            window_min_size: Some(size(px(720.), px(480.))),
            window_decorations: Some(WindowDecorations::Client),
            app_id: Some("proton-manager".into()),
            ..TitleBar::window_options()
        };
        let opened = cx.open_window(options, |window, cx| {
            window.set_window_title("Proton Manager");
            let manager = cx.new(|cx| ui::Manager::new(window, cx));
            let asked = manager.clone();
            window.on_window_should_close(cx, move |_, cx| asked.update(cx, |manager, cx| manager.may_close(cx)));
            let closing = manager.clone();
            cx.on_window_closed(move |cx, _| {
                closing.update(cx, |manager, _| manager.stop());
                cx.quit();
            })
            .detach();
            cx.new(|cx| Root::new(manager, window, cx))
        });
        cx.spawn(async move |cx| {
            if let Err(e) = opened.await {
                eprintln!("proton-manager: the window could not be opened: {e}");
                std::process::exit(1);
            }
            cx.update(|cx| cx.activate(true));
        })
        .detach();
    });
}

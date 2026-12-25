#[cfg(not(target_os = "linux"))]
compile_error!("Proton Manager runs on Linux only");

mod cli;
mod i18n;
mod launcher;
mod proton;
mod settings;
mod theme;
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
            "close" "details" "kind-apps" "kind-archives" "place-all" "place-finished"
            "place-games" "place-settings" "search"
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
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::centered(size(px(1060.), px(680.)), cx)),
            window_min_size: Some(size(px(720.), px(400.))),
            window_decorations: Some(WindowDecorations::Client),
            app_id: Some("proton-manager".into()),
            ..TitleBar::window_options()
        };
        let opened = cx.open_window(options, |window, cx| {
            window.set_window_title("Proton Manager");
            let manager = cx.new(|cx| ui::Manager::new(window, cx));
            let closing = manager.clone();
            cx.on_window_closed(move |cx, _| {
                closing.update(cx, |manager, _| manager.stop());
                cx.quit();
            })
            .detach();
            cx.new(|cx| Root::new(manager, window, cx))
        });
        if let Err(e) = opened {
            eprintln!("proton-manager: the window could not be opened: {e}");
            std::process::exit(1);
        }
        cx.activate(true);
    });
}

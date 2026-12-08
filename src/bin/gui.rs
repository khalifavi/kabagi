//! Kabagi desktop GUI (GPUI).
//!
//! Run with `cargo run --features gui --bin kabagi-gui`.
//! Add `--fixture` to preview the Transfers screen with deterministic data;
//! live mode is honest about the transfer layer still being unavailable.

use gpui_kit::component::{Theme, ThemeMode};
use gpui_kit::*;
use kabagi::ui::actions::*;
use kabagi::ui::{RootView, Route};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let fixture = args.iter().any(|arg| arg == "--fixture");
    let initial_share = args
        .iter()
        .position(|arg| arg == "--share")
        .and_then(|index| args.get(index + 1))
        .map(std::path::PathBuf::from);
    let start_route = if args.iter().any(|arg| arg == "--peers") {
        Route::Peers
    } else if args.iter().any(|arg| arg == "--library") {
        Route::Library
    } else if args.iter().any(|arg| arg == "--settings") {
        Route::Settings
    } else {
        Route::Transfers
    };

    let app = gpui_kit::application().with_assets(gpui_kit::assets::Assets);

    app.run(move |cx| {
        gpui_kit::init(cx);
        Theme::change(ThemeMode::Dark, None, cx);

        cx.bind_keys([
            KeyBinding::new("ctrl-1", NavPeers, None),
            KeyBinding::new("ctrl-2", NavLibrary, None),
            KeyBinding::new("ctrl-3", NavTransfers, None),
            KeyBinding::new("ctrl-4", NavSettings, None),
            KeyBinding::new("space", PauseSelected, None),
            KeyBinding::new("ctrl-r", RefreshDiscovery, None),
        ]);

        let mut options = WindowOptions {
            window_bounds: Some(WindowBounds::centered(size(px(1180.), px(760.)), cx)),
            window_min_size: Some(size(px(900.), px(600.))),
            app_id: Some("dev.kabagi.gui".to_string()),
            titlebar: Some(TitlebarOptions {
                title: Some("Kabagi".into()),
                ..Default::default()
            }),
            ..Default::default()
        };
        options.window_decorations = Some(WindowDecorations::Server);

        gpui_kit::open_window(options, cx, move |_, cx| {
            cx.new(|cx| RootView::new(cx, fixture, start_route, initial_share))
        })
        .expect("failed to open the Kabagi window");
    });
}

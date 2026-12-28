#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod icons;
mod model;
mod net;
mod state;
mod store;
mod theme;
mod ui;

use crate::net::spawn_p2p_engine;
use crate::state::SharedCore;
use crate::ui::RocaBuzonApp;
use gpui::{AppContext, Bounds, WindowBounds, WindowOptions, px, size};
use std::sync::Arc;
use tokio::sync::mpsc;

fn main() {
    let (net_tx, net_rx) = mpsc::unbounded_channel();
    let (event_tx, event_rx) = mpsc::unbounded_channel();

    let core = Arc::new(
        SharedCore::load_default(net_tx).expect("No se pudo inicializar el almacenamiento local"),
    );

    spawn_p2p_engine(Arc::clone(&core.inner), net_rx, event_tx);

    gpui_platform::application().run(move |cx| {
        let bounds = Bounds::centered(None, size(px(1120.0), px(720.0)), cx);
        let core_ui = Arc::clone(&core);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            move |window, cx| {
                let app = cx.new(|cx| RocaBuzonApp::new(core_ui, event_rx, cx));
                let app_for_close = app.clone();
                window.on_window_should_close(cx, move |_window, cx| {
                    app_for_close.update(cx, |view, cx| view.handle_close_request(cx))
                });
                app
            },
        )
        .detach();
        cx.activate(true);
    });
}

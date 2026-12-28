#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod icons;
mod model;
mod net;
mod state;
mod store;
mod theme;
mod tray;
mod ui;

use crate::net::spawn_p2p_engine;
use crate::state::SharedCore;
use crate::ui::RocaBuzonApp;
use gpui::{AppContext, Bounds, WindowBounds, WindowOptions, px, size};
use std::sync::Arc;
use tokio::sync::mpsc;

#[cfg(target_os = "windows")]
fn acquire_single_instance() -> bool {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn CreateMutexW(
            lp_mutex_attributes: *mut core::ffi::c_void,
            b_initial_owner: i32,
            lp_name: *const u16,
        ) -> *mut core::ffi::c_void;
        fn GetLastError() -> u32;
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn MessageBoxW(
            h_wnd: *mut core::ffi::c_void,
            lp_text: *const u16,
            lp_caption: *const u16,
            u_type: u32,
        ) -> i32;
    }

    const ERROR_ALREADY_EXISTS: u32 = 183;
    const MB_OK: u32 = 0x0;
    const MB_ICONINFORMATION: u32 = 0x40;

    let name: Vec<u16> = OsStr::new("Global\\RocaBuzonSingleInstanceMutex")
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    unsafe {
        let handle = CreateMutexW(std::ptr::null_mut(), 0, name.as_ptr());
        if !handle.is_null() && GetLastError() == ERROR_ALREADY_EXISTS {
            let text: Vec<u16> = OsStr::new(
                "RocaBuzon ya está abierto en segundo plano.\nBúscalo en la bandeja del sistema (junto al reloj).",
            )
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
            let title: Vec<u16> = OsStr::new("RocaBuzon")
                .encode_wide()
                .chain(std::iter::once(0))
                .collect();
            MessageBoxW(
                std::ptr::null_mut(),
                text.as_ptr(),
                title.as_ptr(),
                MB_OK | MB_ICONINFORMATION,
            );
            return false;
        }
        // Intentionally leak mutex handle for process lifetime so OS holds it until exit.
        let _ = handle;
    }
    true
}

#[cfg(target_os = "linux")]
fn acquire_single_instance() -> bool {
    let dir = std::env::var_os("XDG_RUNTIME_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let lock_path = dir.join("rocabuzon.lock");
    if let Ok(content) = std::fs::read_to_string(&lock_path) {
        if let Ok(pid) = content.trim().parse::<u32>() {
            if pid != std::process::id() && std::path::Path::new(&format!("/proc/{pid}")).exists() {
                eprintln!("RocaBuzon ya está abierto (PID {pid}).");
                return false;
            }
        }
    }
    let _ = std::fs::write(&lock_path, std::process::id().to_string());
    true
}

#[cfg(not(any(target_os = "windows", target_os = "linux")))]
fn acquire_single_instance() -> bool {
    true
}

fn main() {
    if !acquire_single_instance() {
        return;
    }

    let (net_tx, net_rx) = mpsc::unbounded_channel();
    let (event_tx, event_rx) = mpsc::unbounded_channel();

    let core = Arc::new(
        SharedCore::load_default(net_tx).expect("No se pudo inicializar el almacenamiento local"),
    );

    spawn_p2p_engine(Arc::clone(&core.inner), net_rx, event_tx.clone());
    crate::state::spawn_update_checker(Arc::clone(&core.inner), event_tx);
    crate::tray::spawn_tray();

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

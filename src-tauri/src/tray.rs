use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};

use exbooster_core::settings;

use crate::AppState;

pub fn open_or_create_main(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.show();
        let _ = win.unminimize();
        let _ = win.set_focus();
    } else {
        let _ = WebviewWindowBuilder::new(app, "main", WebviewUrl::default())
            .title("EXBooster")
            .inner_size(1200.0, 760.0)
            .decorations(false)
            .build();
    }
}

pub fn setup_tray(app: &tauri::App) -> tauri::Result<()> {
    let open_item = MenuItem::with_id(app, "open", "Open EXBooster", true, None::<&str>)?;
    let toggle_item =
        MenuItem::with_id(app, "toggle_gm", "Toggle Game Mode", true, None::<&str>)?;
    let quit_item = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open_item, &toggle_item, &quit_item])?;

    let mut builder = TrayIconBuilder::with_id("exbooster-tray")
        .menu(&menu)
        .tooltip("EXBooster")
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "open" => open_or_create_main(app),
            "toggle_gm" => {
                let state = app.state::<AppState>();
                if let Ok(_op) = state.op_lock.lock() {
                    if let Ok(mut cfg) = state.settings.lock() {
                        cfg.game_mode_enabled = !cfg.game_mode_enabled;
                        let _ = settings::save(&state.settings_path, &cfg);
                    }
                };
            }
            "quit" => {
                crate::stop_gamemode(&app.state::<AppState>());
                app.exit(0);
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                open_or_create_main(tray.app_handle());
            }
        });

    if let Some(icon) = app.default_window_icon().cloned() {
        builder = builder.icon(icon);
    }

    builder.build(app)?;
    Ok(())
}

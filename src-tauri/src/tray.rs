use crate::core::{Core, Status};
use std::sync::Arc;
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Wry};

pub struct TrayItems {
    pause: CheckMenuItem<Wry>,
    lock: MenuItem<Wry>,
}

pub fn build(app: &AppHandle) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "open", "PassWriter'ı aç", true, None::<&str>)?;
    let pick = MenuItem::with_id(app, "pick", "Hızlı seçim", true, None::<&str>)?;
    let pause = CheckMenuItem::with_id(app, "pause", "Kısayolları duraklat", true, false, None::<&str>)?;
    let lock = MenuItem::with_id(app, "lock", "Kasayı kilitle", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Çıkış", true, None::<&str>)?;
    let sep = PredefinedMenuItem::separator(app)?;
    let sep2 = PredefinedMenuItem::separator(app)?;
    let menu = Menu::with_items(app, &[&open, &pick, &sep, &pause, &lock, &sep2, &quit])?;
    app.manage(TrayItems { pause, lock });

    TrayIconBuilder::with_id("main")
        .icon(app.default_window_icon().cloned().expect("icon"))
        .tooltip("PassWriter")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, ev| {
            let core = app.state::<Arc<Core>>();
            match ev.id().as_ref() {
                "open" => core.show_main(),
                "pick" => {
                    if core.status().unlocked {
                        core.show_palette(crate::winutil::foreground());
                    } else {
                        core.show_main();
                    }
                }
                "pause" => {
                    let p = !core.status().paused;
                    core.set_paused(p);
                }
                "lock" => core.lock(),
                "quit" => {
                    core.lock();
                    app.exit(0);
                }
                _ => {}
            }
        })
        .on_tray_icon_event(|tray, ev| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = ev {
                tray.app_handle().state::<Arc<Core>>().show_main();
            }
        })
        .build(app)?;
    Ok(())
}

pub fn refresh(app: &AppHandle, s: &Status) {
    if let Some(items) = app.try_state::<TrayItems>() {
        let _ = items.pause.set_checked(s.paused);
        let _ = items.lock.set_enabled(s.unlocked);
    }
    if let Some(tray) = app.tray_by_id("main") {
        let state = match (s.unlocked, s.paused) {
            (false, _) => "kilitli",
            (true, true) => "duraklatıldı",
            (true, false) => "etkin",
        };
        let _ = tray.set_tooltip(Some(format!("PassWriter — {state}")));
    }
}

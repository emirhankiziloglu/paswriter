mod commands;
mod core;
mod error;
mod generator;
mod health;
mod hooks;
mod model;
mod otp;
mod template;
mod transfer;
mod tray;
mod typer;
mod vault;
mod winutil;

use std::sync::Arc;
use tauri::{Manager, WindowEvent};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| {
            if let Some(core) = app.try_state::<Arc<core::Core>>() {
                core.show_main();
            }
        }))
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec!["--minimized"]),
        ))
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let handle = app.handle().clone();
            let core = core::Core::new(handle.clone());
            app.manage(core.clone());
            if let Some(main) = app.get_webview_window("main") {
                if let Ok(h) = main.hwnd() {
                    winutil::set_clipboard_owner(h.0 as winutil::Hwnd);
                }
            }
            tray::build(&handle)?;
            core.apply_capture_setting();
            core.emit_status();
            let minimized = std::env::args().any(|a| a == "--minimized");
            if !minimized {
                core.show_main();
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                // Close = hide to tray; the app keeps serving shortcuts.
                api.prevent_close();
                let _ = window.hide();
            }
            if let WindowEvent::Focused(false) = event {
                if window.label() == "palette" {
                    let _ = window.hide();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::status,
            commands::create_vault,
            commands::unlock,
            commands::unlock_quick,
            commands::lock,
            commands::change_master,
            commands::set_quick_unlock,
            commands::list_entries,
            commands::save_entry,
            commands::delete_entry,
            commands::reveal_secret,
            commands::totp_code,
            commands::copy_field,
            commands::copy_text,
            commands::list_bindings,
            commands::save_binding,
            commands::delete_binding,
            commands::set_binding_enabled,
            commands::test_binding,
            commands::validate_template,
            commands::start_recording,
            commands::stop_recording,
            commands::get_settings,
            commands::save_settings,
            commands::generate_password,
            commands::list_windows,
            commands::key_labels,
            commands::password_health,
            commands::list_activity,
            commands::clear_activity,
            commands::set_paused,
            commands::check_hooks,
            commands::get_autostart,
            commands::set_autostart,
            commands::palette_type,
            commands::palette_copy,
            commands::hide_palette,
            commands::export_backup,
            commands::pick_file,
            commands::import_backup,
            commands::import_csv,
        ])
        .run(tauri::generate_context!())
        .expect("error while running PassWriter");
}

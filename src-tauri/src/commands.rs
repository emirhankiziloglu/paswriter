//! Tauri commands exposed to the front-end. Secrets only cross this boundary
//! through `reveal_secret` and `totp_code`.

use crate::core::{Core, Status};
use crate::error::{AppError, AppResult};
use crate::generator::{self, Generated};
use crate::model::*;
use crate::otp::{self, TotpCode};
use crate::template;
use crate::transfer::{self, ImportReport};
use crate::winutil::{self, WindowInfo};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tauri::State;
use tauri_plugin_autostart::ManagerExt as _;
use tauri_plugin_dialog::DialogExt;

type C<'a> = State<'a, Arc<Core>>;

// ------------------------------------------------------------------ session

#[tauri::command]
pub fn status(core: C) -> Status {
    core.status()
}

#[tauri::command]
pub async fn create_vault(core: C<'_>, password: String) -> AppResult<()> {
    core.create(&password)
}

#[tauri::command]
pub async fn unlock(core: C<'_>, password: String) -> AppResult<()> {
    core.unlock(&password)
}

#[tauri::command]
pub async fn unlock_quick(core: C<'_>) -> AppResult<()> {
    core.unlock_quick()
}

#[tauri::command]
pub fn lock(core: C) {
    core.lock();
}

#[tauri::command]
pub async fn change_master(core: C<'_>, old: String, new: String) -> AppResult<()> {
    core.change_master(&old, &new)
}

#[tauri::command]
pub fn set_quick_unlock(core: C, enabled: bool) -> AppResult<()> {
    core.set_quick_unlock(enabled)
}

// ------------------------------------------------------------------ entries

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EntryView {
    id: String,
    title: String,
    username: String,
    url: String,
    tags: Vec<String>,
    color: String,
    favorite: bool,
    default_template: String,
    has_password: bool,
    password_length: usize,
    has_totp: bool,
    has_notes: bool,
    created: i64,
    updated: i64,
    last_used: i64,
    use_count: u64,
    binding_count: usize,
}

fn view(e: &Entry, d: &VaultData) -> EntryView {
    EntryView {
        id: e.id.clone(),
        title: e.title.clone(),
        username: e.username.clone(),
        url: e.url.clone(),
        tags: e.tags.clone(),
        color: e.color.clone(),
        favorite: e.favorite,
        default_template: e.default_template.clone(),
        has_password: !e.password.is_empty(),
        password_length: e.password.as_str().chars().count(),
        has_totp: !e.totp.is_empty(),
        has_notes: !e.notes.is_empty(),
        created: e.created,
        updated: e.updated,
        last_used: e.last_used,
        use_count: e.use_count,
        binding_count: d.bindings.iter().filter(|b| b.entry_id == e.id).count(),
    }
}

#[tauri::command]
pub fn list_entries(core: C) -> AppResult<Vec<EntryView>> {
    core.with(|s| Ok(s.data.entries.iter().map(|e| view(e, &s.data)).collect()))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EntryInput {
    id: Option<String>,
    title: String,
    username: String,
    /// None = keep the current value.
    password: Option<String>,
    url: String,
    notes: Option<String>,
    totp: Option<String>,
    tags: Vec<String>,
    color: String,
    favorite: bool,
    default_template: String,
}

#[tauri::command]
pub fn save_entry(core: C, input: EntryInput) -> AppResult<String> {
    if input.title.trim().is_empty() {
        return Err(AppError::Other("Başlık boş olamaz".into()));
    }
    if let Some(t) = &input.totp {
        if !t.trim().is_empty() && !otp::is_valid(t) {
            return Err(AppError::Other("TOTP anahtarı geçersiz (Base32 veya otpauth:// bekleniyor)".into()));
        }
    }
    if !input.default_template.trim().is_empty() {
        template::validate(&input.default_template).map_err(AppError::Other)?;
    }
    core.mutate(|d| {
        let t = now();
        let id = match input.id.as_deref().filter(|s| !s.is_empty()) {
            Some(id) => id.to_string(),
            None => {
                let id = new_id();
                d.entries.push(Entry { id: id.clone(), created: t, ..Default::default() });
                id
            }
        };
        let e = d.entries.iter_mut().find(|e| e.id == id).ok_or_else(|| AppError::NotFound("kayıt".into()))?;
        e.title = input.title.trim().to_string();
        e.username = input.username;
        if let Some(p) = input.password {
            e.password = Secret(p);
        }
        e.url = input.url.trim().to_string();
        if let Some(n) = input.notes {
            e.notes = Secret(n);
        }
        if let Some(t) = input.totp {
            e.totp = Secret(t.trim().to_string());
        }
        e.tags = input.tags.into_iter().map(|t| t.trim().to_string()).filter(|t| !t.is_empty()).collect();
        e.color = input.color;
        e.favorite = input.favorite;
        e.default_template = input.default_template;
        e.updated = t;
        Ok(id)
    })
}

#[tauri::command]
pub fn delete_entry(core: C, id: String) -> AppResult<usize> {
    let removed = core.mutate(|d| {
        d.entries.retain(|e| e.id != id);
        let before = d.bindings.len();
        d.bindings.retain(|b| b.entry_id != id);
        Ok(before - d.bindings.len())
    })?;
    core.rebuild_hooks();
    Ok(removed)
}

#[tauri::command]
pub fn reveal_secret(core: C, id: String, field: String) -> AppResult<String> {
    core.with(|s| {
        let e = s.data.entries.iter().find(|e| e.id == id).ok_or_else(|| AppError::NotFound("kayıt".into()))?;
        Ok(match field.as_str() {
            "password" => e.password.as_str().to_string(),
            "notes" => e.notes.as_str().to_string(),
            "totp" => e.totp.as_str().to_string(),
            _ => return Err(AppError::Other("bilinmeyen alan".into())),
        })
    })
}

#[tauri::command]
pub fn totp_code(core: C, id: String) -> AppResult<Option<TotpCode>> {
    core.with(|s| {
        let e = s.data.entries.iter().find(|e| e.id == id).ok_or_else(|| AppError::NotFound("kayıt".into()))?;
        Ok(otp::generate(e.totp.as_str()))
    })
}

#[tauri::command]
pub fn copy_field(core: C, id: String, field: String) -> AppResult<()> {
    let text = core.with(|s| {
        let e = s.data.entries.iter().find(|e| e.id == id).ok_or_else(|| AppError::NotFound("kayıt".into()))?;
        Ok(zeroize::Zeroizing::new(match field.as_str() {
            "password" => e.password.as_str().to_string(),
            "username" => e.username.clone(),
            "url" => e.url.clone(),
            "totp" => otp::generate(e.totp.as_str()).map(|c| c.code).unwrap_or_default(),
            _ => return Err(AppError::Other("bilinmeyen alan".into())),
        }))
    })?;
    if text.is_empty() {
        return Err(AppError::Other("Alan boş".into()));
    }
    core.inner().copy_secret(&text)
}

#[tauri::command]
pub fn copy_text(core: C, text: String) -> AppResult<()> {
    let text = zeroize::Zeroizing::new(text);
    core.inner().copy_secret(&text)
}

// ------------------------------------------------------------------ bindings

#[tauri::command]
pub fn list_bindings(core: C) -> AppResult<Vec<Binding>> {
    core.with(|s| Ok(s.data.bindings.clone()))
}

#[tauri::command]
pub fn save_binding(core: C, mut binding: Binding) -> AppResult<String> {
    template::validate(&binding.template).map_err(AppError::Other)?;
    if template::uses_entry(&binding.template) && binding.entry_id.is_empty() {
        return Err(AppError::Other("Bu şablon bir kayıt gerektiriyor".into()));
    }
    if let Some(Trigger::Mouse { mods, button: MouseButton::Left | MouseButton::Right }) = binding.trigger {
        if !mods.any() {
            return Err(AppError::Other("Sol/sağ tık en az bir değiştirici tuşla kullanılmalı".into()));
        }
    }
    let id = core.mutate(|d| {
        if binding.id.is_empty() {
            binding.id = new_id();
            binding.created = now();
            d.bindings.push(binding.clone());
        } else {
            let b = d
                .bindings
                .iter_mut()
                .find(|b| b.id == binding.id)
                .ok_or_else(|| AppError::NotFound("kısayol".into()))?;
            *b = binding.clone();
        }
        Ok(binding.id.clone())
    })?;
    core.rebuild_hooks();
    Ok(id)
}

#[tauri::command]
pub fn delete_binding(core: C, id: String) -> AppResult<()> {
    core.mutate(|d| {
        d.bindings.retain(|b| b.id != id);
        Ok(())
    })?;
    core.rebuild_hooks();
    Ok(())
}

#[tauri::command]
pub fn set_binding_enabled(core: C, id: String, enabled: bool) -> AppResult<()> {
    core.mutate(|d| {
        let b = d.bindings.iter_mut().find(|b| b.id == id).ok_or_else(|| AppError::NotFound("kısayol".into()))?;
        b.enabled = enabled;
        Ok(())
    })?;
    core.rebuild_hooks();
    Ok(())
}

#[tauri::command]
pub fn test_binding(core: C, id: String, delay_ms: u64) {
    core.inner().test_binding(id, delay_ms.min(10_000));
}

#[tauri::command]
pub fn validate_template(template: String) -> Result<(), String> {
    template::validate(&template)
}

#[tauri::command]
pub fn start_recording(core: C) {
    core.hooks.record(true);
}

#[tauri::command]
pub fn stop_recording(core: C) {
    core.hooks.record(false);
}

// ------------------------------------------------------------------ settings & misc

#[tauri::command]
pub fn get_settings(core: C) -> AppResult<Settings> {
    core.with(|s| Ok(s.data.settings.clone()))
}

#[tauri::command]
pub fn save_settings(core: C, settings: Settings) -> AppResult<()> {
    core.mutate(|d| {
        d.settings = settings;
        Ok(())
    })?;
    core.rebuild_hooks();
    core.apply_capture_setting();
    Ok(())
}

#[tauri::command]
pub fn generate_password(options: GeneratorOptions) -> Generated {
    generator::generate(&options)
}

#[tauri::command]
pub fn list_windows() -> Vec<WindowInfo> {
    let mut v = winutil::list_windows();
    v.sort_by(|a, b| a.process.to_lowercase().cmp(&b.process.to_lowercase()));
    v
}

#[tauri::command]
pub fn password_health(core: C) -> AppResult<Vec<crate::health::HealthItem>> {
    core.with(|s| Ok(crate::health::audit(&s.data, now())))
}

#[tauri::command]
pub fn key_labels(vks: Vec<u32>) -> Vec<String> {
    vks.into_iter().map(winutil::key_label).collect()
}

#[tauri::command]
pub fn list_activity(core: C) -> AppResult<Vec<Activity>> {
    core.with(|s| Ok(s.data.activity.clone()))
}

#[tauri::command]
pub fn clear_activity(core: C) -> AppResult<()> {
    core.mutate(|d| {
        d.activity.clear();
        Ok(())
    })
}

#[tauri::command]
pub fn set_paused(core: C, paused: bool) {
    core.set_paused(paused);
}

#[tauri::command]
pub async fn check_hooks(core: C<'_>) -> Result<bool, ()> {
    Ok(core.check_hooks())
}

#[tauri::command]
pub fn get_autostart(app: tauri::AppHandle) -> bool {
    app.autolaunch().is_enabled().unwrap_or(false)
}

#[tauri::command]
pub fn set_autostart(app: tauri::AppHandle, enabled: bool) -> Result<(), String> {
    let m = app.autolaunch();
    if enabled { m.enable() } else { m.disable() }.map_err(|e| e.to_string())
}

// ------------------------------------------------------------------ palette

#[tauri::command]
pub fn palette_type(core: C, entry_id: String, template: String) -> AppResult<()> {
    core.inner().palette_type(entry_id, template)
}

#[tauri::command]
pub fn palette_copy(core: C, entry_id: String, field: String) -> AppResult<()> {
    copy_field(core.clone(), entry_id, field)?;
    core.hide_palette(true);
    Ok(())
}

#[tauri::command]
pub fn hide_palette(core: C) {
    core.hide_palette(true);
}

// ------------------------------------------------------------------ backup / import

#[tauri::command]
pub async fn export_backup(app: tauri::AppHandle, core: C<'_>, password: String) -> AppResult<Option<String>> {
    let name = format!("PassWriter-yedek-{}.pwbak", chrono::Local::now().format("%Y%m%d-%H%M"));
    let Some(path) = app
        .dialog()
        .file()
        .add_filter("PassWriter yedeği", &["pwbak"])
        .set_file_name(&name)
        .blocking_save_file()
    else {
        return Ok(None);
    };
    let path = path.into_path().map_err(|e| AppError::Other(e.to_string()))?;
    core.with(|s| transfer::export_backup(&s.data, &password, &path))?;
    Ok(Some(path.display().to_string()))
}

#[tauri::command]
pub async fn pick_file(app: tauri::AppHandle, kind: String) -> Option<String> {
    let (label, ext): (&str, &[&str]) = if kind == "csv" {
        ("CSV dosyası", &["csv"])
    } else {
        ("PassWriter yedeği", &["pwbak", "pwv"])
    };
    app.dialog()
        .file()
        .add_filter(label, ext)
        .blocking_pick_file()
        .and_then(|p| p.into_path().ok())
        .map(|p| p.display().to_string())
}

#[tauri::command]
pub async fn import_backup(core: C<'_>, path: String, password: String) -> AppResult<ImportReport> {
    let data = transfer::read_backup(std::path::Path::new(&path), &password)?;
    let r = core.mutate(|d| Ok(transfer::merge(d, data)))?;
    core.rebuild_hooks();
    Ok(r)
}

#[tauri::command]
pub async fn import_csv(core: C<'_>, path: String) -> AppResult<ImportReport> {
    core.mutate(|d| transfer::import_csv(d, std::path::Path::new(&path)))
}

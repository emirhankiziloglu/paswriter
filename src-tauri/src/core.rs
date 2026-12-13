//! Application core: vault session, hook dispatch, typing worker, auto-lock, OSD.

use crate::error::{AppError, AppResult};
use crate::hooks::{self, Action, Candidate, HookEvent, HookHandle, HookTable};
use crate::model::*;
use crate::template;
use crate::typer::{self, TypeError, TypeJob};
use crate::vault::{self, Envelope, Key};
use crate::winutil::{self, Hwnd};
use crate::otp;
use crossbeam_channel::{Receiver, Sender};
use parking_lot::Mutex;
use serde::Serialize;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};

pub struct Session {
    pub env: Envelope,
    pub dek: Key,
    pub data: VaultData,
}

pub struct Core {
    pub app: AppHandle,
    pub session: Mutex<Option<Session>>,
    pub hooks: HookHandle,
    pub palette_target: Mutex<Hwnd>,
    pub recovered_from_backup: AtomicBool,
    pub hooks_ok: AtomicBool,
    job_tx: Sender<Job>,
    osd_gen: Arc<AtomicU64>,
    /// Bumped on every lock; jobs created under an older epoch are cancelled.
    epoch: Arc<AtomicU64>,
    clip_gen: AtomicU64,
}

struct Job {
    job: TypeJob,
    activity: Activity,
    entry_id: String,
    show_osd: bool,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub exists: bool,
    pub unlocked: bool,
    pub quick_unlock: bool,
    pub paused: bool,
    pub hooks_ok: bool,
    pub recovered_from_backup: bool,
    pub vault_path: String,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Osd {
    pub kind: String,
    pub title: String,
    pub message: String,
}

impl Core {
    pub fn new(app: AppHandle) -> Arc<Self> {
        let (hooks, rx) = hooks::start();
        let (job_tx, job_rx) = crossbeam_channel::unbounded::<Job>();
        let installed = hooks.installed.load(Ordering::SeqCst);
        let core = Arc::new(Self {
            app,
            session: Mutex::new(None),
            hooks,
            palette_target: Mutex::new(0),
            recovered_from_backup: AtomicBool::new(false),
            hooks_ok: AtomicBool::new(installed),
            job_tx,
            osd_gen: Arc::new(AtomicU64::new(0)),
            epoch: Arc::new(AtomicU64::new(0)),
            clip_gen: AtomicU64::new(0),
        });
        Self::spawn_dispatcher(core.clone(), rx);
        Self::spawn_typer(core.clone(), job_rx);
        Self::spawn_watchdog(core.clone());
        core
    }

    // ------------------------------------------------------------ status

    pub fn status(&self) -> Status {
        Status {
            exists: vault::vault_path().exists() || vault::vault_path().with_extension("pwv.bak").exists(),
            unlocked: self.session.lock().is_some(),
            quick_unlock: vault::quick_path().exists(),
            paused: self.hooks.paused.load(Ordering::SeqCst),
            hooks_ok: self.hooks_ok.load(Ordering::SeqCst),
            recovered_from_backup: self.recovered_from_backup.load(Ordering::SeqCst),
            vault_path: vault::vault_path().display().to_string(),
        }
    }

    pub fn emit_status(&self) {
        let _ = self.app.emit("status", self.status());
        crate::tray::refresh(&self.app, &self.status());
    }

    // ------------------------------------------------------------ session

    pub fn with<T>(&self, f: impl FnOnce(&Session) -> AppResult<T>) -> AppResult<T> {
        let g = self.session.lock();
        f(g.as_ref().ok_or(AppError::Locked)?)
    }

    /// Mutates vault data and persists it. The in-memory state only changes after the
    /// encrypted file was written successfully.
    pub fn mutate<T>(&self, f: impl FnOnce(&mut VaultData) -> AppResult<T>) -> AppResult<T> {
        let mut g = self.session.lock();
        let s = g.as_mut().ok_or(AppError::Locked)?;
        let mut data = s.data.clone();
        let out = f(&mut data)?;
        let mut env = s.env.clone();
        env.encrypt(&s.dek, &data)?;
        vault::write_atomic(&vault::vault_path(), &env.to_bytes())?;
        s.data = data;
        s.env = env;
        Ok(out)
    }

    pub fn create(&self, password: &str) -> AppResult<()> {
        if vault::vault_path().exists() {
            return Err(AppError::VaultExists);
        }
        if password.chars().count() < 8 {
            return Err(AppError::Other("Ana şifre en az 8 karakter olmalı".into()));
        }
        let (mut env, dek) = Envelope::create(password, vault::DEFAULT_KDF)?;
        let data = VaultData::default();
        env.encrypt(&dek, &data)?;
        vault::write_atomic(&vault::vault_path(), &env.to_bytes())?;
        *self.session.lock() = Some(Session { env, dek, data });
        self.after_unlock();
        Ok(())
    }

    pub fn unlock(&self, password: &str) -> AppResult<()> {
        let opened = vault::open_vault(&vault::vault_path(), &|env| env.unwrap_dek(password))?;
        self.open_with(opened)
    }

    pub fn unlock_quick(&self) -> AppResult<()> {
        let blob = std::fs::read(vault::quick_path()).map_err(|_| AppError::Other("Hızlı açılış kurulu değil".into()))?;
        let raw = winutil::dpapi_unprotect(&blob).ok_or_else(|| {
            AppError::Other("Hızlı açılış anahtarı bu Windows hesabında çözülemedi".into())
        })?;
        if raw.len() != 32 {
            return Err(AppError::Corrupt("hızlı açılış anahtarı".into()));
        }
        let opened = vault::open_vault(&vault::vault_path(), &|_| {
            let mut dek: Key = zeroize::Zeroizing::new([0u8; 32]);
            dek.copy_from_slice(&raw);
            Ok(Some(dek))
        })
        .map_err(|e| match e {
            AppError::WrongPassword => AppError::Other("Hızlı açılış anahtarı bu kasaya ait değil".into()),
            e => e,
        })?;
        self.open_with(opened)
    }

    fn open_with(&self, o: vault::Opened) -> AppResult<()> {
        self.recovered_from_backup.store(o.recovered, Ordering::SeqCst);
        *self.session.lock() = Some(Session { env: o.env, dek: o.dek, data: o.data });
        self.after_unlock();
        Ok(())
    }

    fn after_unlock(&self) {
        self.prune_activity();
        self.rebuild_hooks();
        self.apply_capture_setting();
        self.emit_status();
    }

    pub fn lock(&self) {
        // Bump the epoch while holding the session lock: jobs are built under that lock,
        // so none can capture the new epoch and still see the old session.
        let was = {
            let mut g = self.session.lock();
            self.epoch.fetch_add(1, Ordering::SeqCst);
            g.take().is_some()
        };
        if was {
            if let Some(p) = self.app.get_webview_window("palette") {
                let _ = p.hide();
            }
            self.hooks.record(false);
            self.emit_status();
        }
    }

    pub fn change_master(&self, old: &str, new: &str) -> AppResult<()> {
        if new.chars().count() < 8 {
            return Err(AppError::Other("Yeni ana şifre en az 8 karakter olmalı".into()));
        }
        let mut g = self.session.lock();
        let s = g.as_mut().ok_or(AppError::Locked)?;
        if s.env.unwrap_dek(old)?.is_none() {
            return Err(AppError::WrongPassword);
        }
        let mut env = s.env.clone();
        env.rewrap(new, &s.dek)?;
        env.encrypt(&s.dek, &s.data)?;
        vault::write_atomic(&vault::vault_path(), &env.to_bytes())?;
        vault::sync_backup(&vault::vault_path())?;
        s.env = env;
        Ok(())
    }

    pub fn set_quick_unlock(&self, enabled: bool) -> AppResult<()> {
        if !enabled {
            let _ = std::fs::remove_file(vault::quick_path());
            self.emit_status();
            return Ok(());
        }
        let blob = self.with(|s| {
            winutil::dpapi_protect(s.dek.as_ref()).ok_or_else(|| AppError::Crypto("DPAPI başarısız".into()))
        })?;
        std::fs::write(vault::quick_path(), blob)?;
        self.emit_status();
        Ok(())
    }

    // ------------------------------------------------------------ hooks

    pub fn rebuild_hooks(&self) {
        let g = self.session.lock();
        let Some(s) = g.as_ref() else { return };
        let mut t = HookTable::default();
        for b in s.data.bindings.iter().filter(|b| b.enabled) {
            if let Some(tr) = b.trigger {
                t.add(tr, Candidate::new(Action::Binding(b.id.clone()), &b.context));
            }
        }
        let st = &s.data.settings;
        let global = ContextRule::default();
        if let Some(tr) = st.quick_pick_trigger {
            t.add(tr, Candidate::new(Action::QuickPick, &global));
        }
        if let Some(tr) = st.pause_trigger {
            t.add(tr, Candidate::new(Action::Pause, &global));
        }
        if let Some(tr) = st.lock_trigger {
            t.add(tr, Candidate::new(Action::Lock, &global));
        }
        self.hooks.set_table(t);
    }

    pub fn set_paused(&self, paused: bool) {
        self.hooks.paused.store(paused, Ordering::SeqCst);
        self.emit_status();
    }

    pub fn apply_capture_setting(&self) {
        let excluded = self
            .session
            .lock()
            .as_ref()
            .map(|s| s.data.settings.exclude_from_capture)
            .unwrap_or(true)
            // Debug builds only: allow screenshots for UI testing.
            && !(cfg!(debug_assertions) && std::env::var_os("PASSWRITER_ALLOW_CAPTURE").is_some());
        for label in ["main", "palette"] {
            if let Some(w) = self.app.get_webview_window(label) {
                if let Ok(h) = w.hwnd() {
                    winutil::set_capture_excluded(h.0 as Hwnd, excluded);
                }
            }
        }
    }

    pub fn check_hooks(&self) -> bool {
        let (k, m) = self.hooks.probe();
        let ok = k && m;
        if !ok {
            self.hooks.reinstall();
            std::thread::sleep(Duration::from_millis(100));
        }
        let ok = ok || {
            let (k, m) = self.hooks.probe();
            k && m
        };
        let changed = self.hooks_ok.swap(ok, Ordering::SeqCst) != ok;
        if changed {
            self.emit_status();
        }
        ok
    }

    // ------------------------------------------------------------ typing

    fn resolve_mode(mode: OutputMode, settings: &Settings) -> OutputMode {
        match mode {
            OutputMode::Default => match settings.default_mode {
                OutputMode::Default => OutputMode::Unicode,
                m => m,
            },
            m => m,
        }
    }

    fn totp_of(e: &Entry) -> Option<String> {
        otp::generate(e.totp.as_str()).map(|c| c.code)
    }

    /// Builds a typing job for a binding. Must be called without holding the session lock.
    fn job_for_binding(&self, binding_id: &str, target: Hwnd, verify: Option<bool>) -> AppResult<Job> {
        self.with(|s| {
            let b = s
                .data
                .bindings
                .iter()
                .find(|b| b.id == binding_id)
                .ok_or_else(|| AppError::NotFound("kısayol".into()))?;
            let entry = s.data.entries.iter().find(|e| !b.entry_id.is_empty() && e.id == b.entry_id);
            if !b.entry_id.is_empty() && entry.is_none() {
                return Err(AppError::NotFound("bağlı kayıt silinmiş".into()));
            }
            let steps = template::render(&b.template, entry, &Self::totp_of).map_err(AppError::Other)?;
            let st = &s.data.settings;
            let info = winutil::window_info(target);
            Ok(Job {
                job: TypeJob {
                    steps,
                    mode: Self::resolve_mode(b.mode, st),
                    char_delay_ms: b.char_delay_ms.unwrap_or(st.char_delay_ms),
                    target,
                    verify_target: verify.unwrap_or(st.verify_target),
                    target_pid: info.pid,
                    cancelled: self.cancel_token(),
                    modifier_timeout_ms: st.modifier_release_timeout_ms,
                },
                activity: Activity {
                    ts: now(),
                    entry_title: entry.map(|e| e.title.clone()).unwrap_or_default(),
                    binding_name: if b.name.is_empty() { "Kısayol".into() } else { b.name.clone() },
                    process: info.process,
                    window_title: info.title,
                    ..Default::default()
                },
                entry_id: b.entry_id.clone(),
                show_osd: st.show_osd,
            })
        })
    }

    fn job_for_entry(&self, entry_id: &str, tpl: &str, target: Hwnd) -> AppResult<Job> {
        self.with(|s| {
            let e = s
                .data
                .entries
                .iter()
                .find(|e| e.id == entry_id)
                .ok_or_else(|| AppError::NotFound("kayıt".into()))?;
            let tpl = if tpl.trim().is_empty() {
                if e.default_template.trim().is_empty() { "{PASS}" } else { e.default_template.as_str() }
            } else {
                tpl
            };
            let steps = template::render(tpl, Some(e), &Self::totp_of).map_err(AppError::Other)?;
            let st = &s.data.settings;
            let info = winutil::window_info(target);
            Ok(Job {
                job: TypeJob {
                    steps,
                    mode: Self::resolve_mode(OutputMode::Default, st),
                    char_delay_ms: st.char_delay_ms,
                    target,
                    verify_target: true,
                    target_pid: info.pid,
                    cancelled: self.cancel_token(),
                    modifier_timeout_ms: st.modifier_release_timeout_ms,
                },
                activity: Activity {
                    ts: now(),
                    entry_title: e.title.clone(),
                    binding_name: "Hızlı seçim".into(),
                    process: info.process,
                    window_title: info.title,
                    ..Default::default()
                },
                entry_id: e.id.clone(),
                show_osd: st.show_osd,
            })
        })
    }

    fn cancel_token(&self) -> Arc<dyn Fn() -> bool + Send + Sync> {
        let epoch = self.epoch.clone();
        let at = epoch.load(Ordering::SeqCst);
        Arc::new(move || epoch.load(Ordering::SeqCst) != at)
    }

    fn enqueue(&self, job: Job) {
        let _ = self.job_tx.send(job);
    }

    pub fn fire_binding(&self, binding_id: &str, target: Hwnd) {
        if self.session.lock().is_none() {
            self.osd("warning", "Kasa kilitli", "Kısayolu kullanmak için kasayı açın");
            self.show_main();
            return;
        }
        let info = winutil::window_info(target);
        if target != 0 && winutil::target_is_elevated(info.pid) {
            self.osd(
                "error",
                "Yazılamadı",
                &format!("{} yönetici olarak çalışıyor; Windows girdiyi engelliyor", info.process),
            );
            self.log(Activity {
                ts: now(),
                process: info.process,
                window_title: info.title,
                outcome: "failed".into(),
                detail: "Hedef yükseltilmiş (UIPI)".into(),
                ..Default::default()
            });
            return;
        }
        match self.job_for_binding(binding_id, target, None) {
            Ok(job) => self.enqueue(job),
            Err(e) => self.osd("error", "Kısayol çalışmadı", &e.to_string()),
        }
    }

    /// Types `binding` into whatever is focused after `delay_ms` (UI "test" button).
    pub fn test_binding(self: &Arc<Self>, binding_id: String, delay_ms: u64) {
        let me = self.clone();
        // A lock (even followed by an unlock) during the countdown cancels the test.
        let cancelled = self.cancel_token();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(delay_ms));
            if cancelled() {
                return;
            }
            let target = winutil::foreground();
            match me.job_for_binding(&binding_id, target, Some(true)) {
                Ok(job) => me.enqueue(job),
                Err(e) => me.osd("error", "Test başarısız", &e.to_string()),
            }
        });
    }

    pub fn palette_type(self: &Arc<Self>, entry_id: String, tpl: String) -> AppResult<()> {
        let target = *self.palette_target.lock();
        let job = self.job_for_entry(&entry_id, &tpl, target)?;
        self.hide_palette(false);
        let me = self.clone();
        std::thread::spawn(move || {
            if target == 0 || !winutil::activate(target) {
                me.osd("warning", "Yazılmadı", "Önceki pencereye geri dönülemedi");
                return;
            }
            std::thread::sleep(Duration::from_millis(60));
            me.enqueue(job);
        });
        Ok(())
    }

    fn spawn_typer(core: Arc<Self>, rx: Receiver<Job>) {
        std::thread::Builder::new()
            .name("pw-typer".into())
            .spawn(move || {
                for mut j in rx.iter() {
                    let result = typer::run(&j.job);
                    match &result {
                        Ok(()) => {
                            j.activity.outcome = "typed".into();
                            if j.show_osd {
                                let what = if j.activity.entry_title.is_empty() {
                                    j.activity.binding_name.clone()
                                } else {
                                    j.activity.entry_title.clone()
                                };
                                core.osd("success", "Yazıldı", &format!("{what} → {}", j.activity.process));
                            }
                        }
                        Err(TypeError::Aborted(m)) => {
                            j.activity.outcome = "aborted".into();
                            j.activity.detail = m.clone();
                            core.osd("warning", "Yazma durduruldu", m);
                        }
                        Err(TypeError::Failed(m)) => {
                            j.activity.outcome = "failed".into();
                            j.activity.detail = m.clone();
                            core.osd("error", "Yazılamadı", m);
                        }
                    }
                    let ok = result.is_ok();
                    let entry_id = j.entry_id.clone();
                    let _ = core.mutate(|d| {
                        if ok {
                            if let Some(e) = d.entries.iter_mut().find(|e| e.id == entry_id) {
                                e.use_count += 1;
                                e.last_used = now();
                            }
                        }
                        push_activity(d, j.activity.clone());
                        Ok(())
                    });
                    let _ = core.app.emit("activity", j.activity.clone());
                }
            })
            .expect("spawn typer");
    }

    pub fn log(&self, a: Activity) {
        let _ = self.mutate(|d| {
            push_activity(d, a.clone());
            Ok(())
        });
        let _ = self.app.emit("activity", a);
    }

    fn prune_activity(&self) {
        let mut g = self.session.lock();
        if let Some(s) = g.as_mut() {
            let days = s.data.settings.keep_activity_days.max(1) as i64;
            let cutoff = now() - days * 86_400_000;
            s.data.activity.retain(|a| a.ts >= cutoff);
        }
    }

    // ------------------------------------------------------------ clipboard

    pub fn copy_secret(self: &Arc<Self>, text: &str) -> AppResult<()> {
        let seq = winutil::clipboard_set_text(text, true).ok_or_else(|| AppError::Other("Pano kullanılamıyor".into()))?;
        let secs = self.with(|s| Ok(s.data.settings.clipboard_clear_seconds)).unwrap_or(20);
        if secs > 0 {
            let gen = self.clip_gen.fetch_add(1, Ordering::SeqCst) + 1;
            let me = self.clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_secs(secs as u64));
                if me.clip_gen.load(Ordering::SeqCst) == gen && winutil::clipboard_sequence() == seq {
                    winutil::clipboard_cleanup(seq, None);
                }
            });
        }
        Ok(())
    }

    // ------------------------------------------------------------ windows / OSD

    pub fn show_main(&self) {
        if let Some(w) = self.app.get_webview_window("main") {
            let _ = w.unminimize();
            let _ = w.show();
            let _ = w.set_focus();
        }
    }

    pub fn show_palette(&self, target: Hwnd) {
        *self.palette_target.lock() = target;
        let Some(w) = self.app.get_webview_window("palette") else { return };
        if let Some(m) = self.cursor_monitor() {
            let size = w.outer_size().unwrap_or(tauri::PhysicalSize::new(620, 440));
            let x = m.position().x + (m.size().width as i32 - size.width as i32) / 2;
            let y = m.position().y + (m.size().height as i32 - size.height as i32) / 3;
            let _ = w.set_position(tauri::PhysicalPosition::new(x, y));
        }
        let _ = self.app.emit_to("palette", "palette-open", winutil::window_info(target));
        let _ = w.show();
        let _ = w.set_focus();
    }

    pub fn hide_palette(&self, restore_focus: bool) {
        if let Some(w) = self.app.get_webview_window("palette") {
            let _ = w.hide();
        }
        if restore_focus {
            let t = *self.palette_target.lock();
            if t != 0 {
                winutil::activate(t);
            }
        }
    }

    fn cursor_monitor(&self) -> Option<tauri::Monitor> {
        let p = self.app.cursor_position().ok()?;
        self.app.monitor_from_point(p.x, p.y).ok().flatten().or_else(|| self.app.primary_monitor().ok().flatten())
    }

    pub fn osd(&self, kind: &str, title: &str, message: &str) {
        let payload = Osd { kind: kind.into(), title: title.into(), message: message.into() };
        let Some(w) = self.app.get_webview_window("osd") else { return };
        if let Some(m) = self.cursor_monitor() {
            let wa = m.work_area();
            let size = w.outer_size().unwrap_or(tauri::PhysicalSize::new(380, 96));
            let margin = (16.0 * m.scale_factor()) as i32;
            let x = wa.position.x + wa.size.width as i32 - size.width as i32 - margin;
            let y = wa.position.y + wa.size.height as i32 - size.height as i32 - margin;
            let _ = w.set_position(tauri::PhysicalPosition::new(x, y));
        }
        let _ = self.app.emit_to("osd", "osd", payload);
        if let Ok(h) = w.hwnd() {
            winutil::show_no_activate(h.0 as Hwnd);
        }
        let gen = self.osd_gen.fetch_add(1, Ordering::SeqCst) + 1;
        let app = self.app.clone();
        let counter = self.osd_gen.clone();
        let duration = if kind == "success" { 1800 } else { 3500 };
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(duration));
            if counter.load(Ordering::SeqCst) == gen {
                if let Some(w) = app.get_webview_window("osd") {
                    let _ = w.hide();
                }
            }
        });
    }

    // ------------------------------------------------------------ background threads

    fn spawn_dispatcher(core: Arc<Self>, rx: Receiver<HookEvent>) {
        std::thread::Builder::new()
            .name("pw-dispatch".into())
            .spawn(move || {
                for ev in rx.iter() {
                    match ev {
                        HookEvent::Triggered { action, target } => match action {
                            Action::Binding(id) => core.fire_binding(&id, target),
                            Action::QuickPick => {
                                if core.session.lock().is_none() {
                                    core.show_main();
                                } else {
                                    core.show_palette(target);
                                }
                            }
                            Action::Pause => {
                                let p = !core.hooks.paused.load(Ordering::SeqCst);
                                core.set_paused(p);
                                core.osd(
                                    "info",
                                    if p { "Kısayollar duraklatıldı" } else { "Kısayollar etkin" },
                                    if p { "Aynı kısayolla geri açabilirsiniz" } else { "Şifre kısayolları tekrar çalışıyor" },
                                );
                            }
                            Action::Lock => {
                                core.lock();
                                core.osd("info", "Kasa kilitlendi", "Kısayollar kilit açılana kadar çalışmaz");
                            }
                        },
                        HookEvent::Recorded(t) => {
                            core.hooks.recording.store(false, Ordering::SeqCst);
                            let _ = core.app.emit("record-result", t);
                        }
                        HookEvent::SessionLock => {
                            let lock = core.with(|s| Ok(s.data.settings.lock_on_session_lock)).unwrap_or(false);
                            if lock {
                                core.lock();
                            }
                        }
                        HookEvent::Suspend => {
                            let lock = core.with(|s| Ok(s.data.settings.lock_on_sleep)).unwrap_or(false);
                            if lock {
                                core.lock();
                            }
                        }
                        HookEvent::SessionUnlock | HookEvent::Resume => {
                            let c = core.clone();
                            std::thread::spawn(move || {
                                std::thread::sleep(Duration::from_millis(1500));
                                c.check_hooks();
                            });
                        }
                    }
                }
            })
            .expect("spawn dispatcher");
    }

    fn spawn_watchdog(core: Arc<Self>) {
        std::thread::Builder::new()
            .name("pw-watchdog".into())
            .spawn(move || {
                let mut tick: u64 = 0;
                loop {
                    std::thread::sleep(Duration::from_secs(5));
                    tick += 1;
                    let minutes = core.with(|s| Ok(s.data.settings.auto_lock_minutes)).ok();
                    if let Some(m) = minutes {
                        if m > 0 && winutil::idle_ms() > m as u64 * 60_000 {
                            core.lock();
                        }
                    }
                    if tick % 12 == 0 && !core.hooks.recording.load(Ordering::SeqCst) {
                        core.check_hooks();
                    }
                }
            })
            .expect("spawn watchdog");
    }
}

pub fn push_activity(d: &mut VaultData, a: Activity) {
    d.activity.insert(0, a);
    d.activity.truncate(1000);
}

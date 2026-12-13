//! Low-level keyboard + mouse hooks on a dedicated message-loop thread.
//!
//! Rules (from the design review):
//! - The hook procs never block: no locks, no I/O, no IPC. Matches are sent over a channel.
//! - Injected events are ignored (our own SendInput is additionally tagged with INJECT_MARK).
//! - Modifiers are never swallowed. A matched trigger swallows both its down and its up event;
//!   auto-repeat downs are swallowed without firing again.
//! - When Alt/Win is held, a dummy "mask" key is injected so releasing it does not open
//!   a menu bar or the Start menu.
//! - A watchdog injects a tagged no-op event; if the hook does not see it, hooks are reinstalled
//!   (Windows silently removes hooks that exceed LowLevelHooksTimeout).

use crate::model::{ContextRule, Mods, MouseButton, Trigger};
use crate::winutil::{self, Hwnd};
use crossbeam_channel::{Receiver, Sender};
use std::cell::RefCell;
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU32, Ordering};
use std::sync::Arc;
use wildmatch::WildMatch;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::RemoteDesktop::{WTSRegisterSessionNotification, NOTIFY_FOR_THIS_SESSION};
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// dwExtraInfo tag for events we inject ourselves.
pub const INJECT_MARK: usize = 0x5057_5752;
const VK_HEARTBEAT: u32 = 0x97; // unassigned
const VK_MASK: u16 = 0xE8; // unassigned, used to "mask" Alt/Win releases

const WM_HOOK_CMD: u32 = WM_APP + 1;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    Binding(String),
    QuickPick,
    Pause,
    Lock,
}

#[derive(Debug)]
pub enum HookEvent {
    Triggered { action: Action, target: Hwnd },
    Recorded(Option<Trigger>),
    SessionLock,
    SessionUnlock,
    Suspend,
    Resume,
}

#[derive(Clone)]
pub struct Candidate {
    pub action: Action,
    pub process: Option<String>,
    pub title: Option<String>,
}

impl Candidate {
    pub fn new(action: Action, ctx: &ContextRule) -> Self {
        let norm = |s: &str| {
            let t = s.trim();
            (!t.is_empty()).then(|| t.to_lowercase())
        };
        Self { action, process: norm(&ctx.process), title: norm(&ctx.title) }
    }
    fn is_global(&self) -> bool {
        self.process.is_none() && self.title.is_none()
    }
}

/// Trigger -> candidates (most specific context wins at fire time).
#[derive(Clone, Default)]
pub struct HookTable {
    pub rows: Vec<(Trigger, Vec<Candidate>)>,
}

impl HookTable {
    pub fn add(&mut self, trigger: Trigger, c: Candidate) {
        match self.rows.iter_mut().find(|(t, _)| *t == trigger) {
            Some((_, v)) => v.push(c),
            None => self.rows.push((trigger, vec![c])),
        }
    }
}

enum Cmd {
    SetTable(HookTable),
    Record(bool),
    Reinstall,
}

pub struct HookHandle {
    thread_id: Arc<AtomicU32>,
    cmd_tx: Sender<Cmd>,
    pub paused: Arc<AtomicBool>,
    pub recording: Arc<AtomicBool>,
    pub kbd_heartbeat: Arc<AtomicI64>,
    pub mouse_heartbeat: Arc<AtomicI64>,
    pub installed: Arc<AtomicBool>,
}

impl HookHandle {
    fn post(&self, cmd: Cmd) {
        let _ = self.cmd_tx.send(cmd);
        let tid = self.thread_id.load(Ordering::SeqCst);
        if tid != 0 {
            unsafe { PostThreadMessageW(tid, WM_HOOK_CMD, 0, 0) };
        }
    }
    pub fn set_table(&self, t: HookTable) {
        self.post(Cmd::SetTable(t));
    }
    pub fn record(&self, on: bool) {
        self.recording.store(on, Ordering::SeqCst);
        self.post(Cmd::Record(on));
    }
    pub fn reinstall(&self) {
        self.post(Cmd::Reinstall);
    }

    /// Injects tagged no-op events and checks the hooks saw them. Returns (kbd_ok, mouse_ok).
    pub fn probe(&self) -> (bool, bool) {
        let before_k = self.kbd_heartbeat.load(Ordering::SeqCst);
        let before_m = self.mouse_heartbeat.load(Ordering::SeqCst);
        // Windows drops zero-length moves before the LL hook, so move +1/-1 px.
        // A live hook swallows both (cursor never moves); a dead one nets to zero.
        let mv = |dx: i32| INPUT {
            r#type: INPUT_MOUSE,
            Anonymous: INPUT_0 {
                mi: MOUSEINPUT { dx, dy: 0, mouseData: 0, dwFlags: MOUSEEVENTF_MOVE, time: 0, dwExtraInfo: INJECT_MARK },
            },
        };
        let inputs = [key_input(VK_HEARTBEAT as u16, true), mv(1), mv(-1)];
        let sent = unsafe { SendInput(inputs.len() as u32, inputs.as_ptr(), std::mem::size_of::<INPUT>() as i32) };
        if sent == 0 {
            // Secure desktop / locked session: cannot probe, assume fine.
            return (true, true);
        }
        for _ in 0..50 {
            std::thread::sleep(std::time::Duration::from_millis(10));
            let k = self.kbd_heartbeat.load(Ordering::SeqCst) != before_k;
            let m = self.mouse_heartbeat.load(Ordering::SeqCst) != before_m;
            if k && m {
                return (true, true);
            }
        }
        (
            self.kbd_heartbeat.load(Ordering::SeqCst) != before_k,
            self.mouse_heartbeat.load(Ordering::SeqCst) != before_m,
        )
    }
}

pub fn key_input(vk: u16, up: bool) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: 0,
                dwFlags: if up { KEYEVENTF_KEYUP } else { 0 },
                time: 0,
                dwExtraInfo: INJECT_MARK,
            },
        },
    }
}

// ------------------------------------------------------------------ hook thread state

#[derive(Default, Clone, Copy)]
struct ModState {
    lctrl: bool,
    rctrl: bool,
    lalt: bool,
    ralt: bool,
    lshift: bool,
    rshift: bool,
    lwin: bool,
    rwin: bool,
}

impl ModState {
    fn mods(&self) -> Mods {
        Mods {
            ctrl: self.lctrl || self.rctrl,
            alt: self.lalt || self.ralt,
            shift: self.lshift || self.rshift,
            win: self.lwin || self.rwin,
        }
    }
    fn update(&mut self, vk: u32, down: bool) -> bool {
        let slot = match vk as u16 {
            VK_LCONTROL | VK_CONTROL => &mut self.lctrl,
            VK_RCONTROL => &mut self.rctrl,
            VK_LMENU | VK_MENU => &mut self.lalt,
            VK_RMENU => &mut self.ralt,
            VK_LSHIFT | VK_SHIFT => &mut self.lshift,
            VK_RSHIFT => &mut self.rshift,
            VK_LWIN => &mut self.lwin,
            VK_RWIN => &mut self.rwin,
            _ => return false,
        };
        *slot = down;
        true
    }
}

struct State {
    table: HookTable,
    mods: ModState,
    suppress_key_up: [bool; 256],
    suppress_mouse_up: [bool; 8],
    recording: bool,
    tx: Sender<HookEvent>,
    paused: Arc<AtomicBool>,
    kbd_heartbeat: Arc<AtomicI64>,
    mouse_heartbeat: Arc<AtomicI64>,
    proc_cache: ((Hwnd, u32), String),
    kbd_hook: HHOOK,
    mouse_hook: HHOOK,
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

enum Decision {
    Pass,
    Swallow,
    SwallowMasked,
}

fn now_ms() -> i64 {
    crate::model::now()
}

fn mouse_slot(b: MouseButton) -> usize {
    b as usize
}

impl State {
    fn reset_input_state(&mut self) {
        self.mods = ModState::default();
        self.suppress_key_up = [false; 256];
        self.suppress_mouse_up = [false; 8];
    }

    fn process_of(&mut self, hwnd: Hwnd) -> String {
        // Keyed by (hwnd, pid): HWND values can be reused by another process.
        let pid = winutil::window_pid(hwnd);
        if self.proc_cache.0 != (hwnd, pid) {
            self.proc_cache = ((hwnd, pid), winutil::process_name(pid).to_lowercase());
        }
        self.proc_cache.1.clone()
    }

    /// Finds the action for `trigger` in the current foreground context.
    fn resolve(&mut self, trigger: &Trigger) -> Option<(Action, Hwnd)> {
        let row = self.table.rows.iter().find(|(t, _)| t == trigger)?.1.clone();
        let paused = self.paused.load(Ordering::SeqCst);
        let fg = winutil::foreground();
        let mut title: Option<String> = None;
        let mut best: Option<(u8, Action)> = None;
        for c in row.iter() {
            if paused && c.action != Action::Pause {
                continue;
            }
            let mut score = 0u8;
            if !c.is_global() {
                if let Some(p) = &c.process {
                    if !WildMatch::new(p).matches(&self.process_of(fg)) {
                        continue;
                    }
                    score += 2;
                }
                if let Some(t) = &c.title {
                    let tt = title.get_or_insert_with(|| winutil::window_title(fg).to_lowercase());
                    if !WildMatch::new(t).matches(tt) {
                        continue;
                    }
                    score += 1;
                }
            }
            if best.as_ref().map_or(true, |(s, _)| score > *s) {
                best = Some((score, c.action.clone()));
            }
        }
        best.map(|(_, a)| (a, fg))
    }

    fn on_trigger_down(&mut self, trigger: Trigger) -> Decision {
        let mods = self.mods.mods();
        if self.recording {
            self.recording = false;
            let cancel = matches!(trigger, Trigger::Key { vk: 0x1B, mods } if !mods.any());
            let _ = self.tx.send(HookEvent::Recorded(if cancel { None } else { Some(trigger) }));
            return if mods.alt || mods.win { Decision::SwallowMasked } else { Decision::Swallow };
        }
        match self.resolve(&trigger) {
            Some((action, target)) => {
                let _ = self.tx.send(HookEvent::Triggered { action, target });
                if mods.alt || mods.win {
                    Decision::SwallowMasked
                } else {
                    Decision::Swallow
                }
            }
            None => Decision::Pass,
        }
    }

    fn keyboard(&mut self, vk: u32, down: bool) -> Decision {
        if self.mods.update(vk, down) {
            return Decision::Pass; // never swallow modifiers
        }
        let idx = (vk & 0xFF) as usize;
        if !down {
            if self.suppress_key_up[idx] {
                self.suppress_key_up[idx] = false;
                return Decision::Swallow;
            }
            return Decision::Pass;
        }
        if self.suppress_key_up[idx] {
            return Decision::Swallow; // auto-repeat of a consumed trigger
        }
        let d = self.on_trigger_down(Trigger::Key { mods: self.mods.mods(), vk });
        if !matches!(d, Decision::Pass) {
            self.suppress_key_up[idx] = true;
        }
        d
    }

    fn mouse(&mut self, button: MouseButton, down: bool, has_up: bool) -> Decision {
        let slot = mouse_slot(button);
        if !down {
            if self.suppress_mouse_up[slot] {
                self.suppress_mouse_up[slot] = false;
                return Decision::Swallow;
            }
            return Decision::Pass;
        }
        let mods = self.mods.mods();
        // Plain left/right clicks are never triggers (and stay usable while recording).
        if matches!(button, MouseButton::Left | MouseButton::Right) && !mods.any() {
            return Decision::Pass;
        }
        let d = self.on_trigger_down(Trigger::Mouse { mods, button });
        if has_up && !matches!(d, Decision::Pass) {
            self.suppress_mouse_up[slot] = true;
        }
        d
    }
}

fn send_mask() {
    let inputs = [key_input(VK_MASK, false), key_input(VK_MASK, true)];
    unsafe { SendInput(2, inputs.as_ptr(), std::mem::size_of::<INPUT>() as i32) };
}

fn finish(d: Decision, code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    match d {
        Decision::Pass => unsafe { CallNextHookEx(null_mut(), code, w, l) },
        Decision::Swallow => 1,
        Decision::SwallowMasked => {
            send_mask();
            1
        }
    }
}

unsafe extern "system" fn kbd_proc(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    if code < 0 {
        return CallNextHookEx(null_mut(), code, w, l);
    }
    let k = &*(l as *const KBDLLHOOKSTRUCT);
    if k.dwExtraInfo == INJECT_MARK {
        if k.vkCode == VK_HEARTBEAT {
            STATE.with(|s| {
                if let Ok(s) = s.try_borrow() {
                    if let Some(s) = s.as_ref() {
                        s.kbd_heartbeat.store(now_ms(), Ordering::SeqCst);
                    }
                }
            });
            return 1;
        }
        return CallNextHookEx(null_mut(), code, w, l);
    }
    if k.flags & LLKHF_INJECTED != 0 {
        return CallNextHookEx(null_mut(), code, w, l);
    }
    let down = w as u32 == WM_KEYDOWN || w as u32 == WM_SYSKEYDOWN;
    let d = STATE.with(|s| match s.try_borrow_mut() {
        Ok(mut g) => match g.as_mut() {
            Some(st) => st.keyboard(k.vkCode, down),
            None => Decision::Pass,
        },
        Err(_) => Decision::Pass,
    });
    finish(d, code, w, l)
}

unsafe extern "system" fn mouse_proc(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    if code < 0 {
        return CallNextHookEx(null_mut(), code, w, l);
    }
    let m = &*(l as *const MSLLHOOKSTRUCT);
    if m.dwExtraInfo == INJECT_MARK {
        if w as u32 == WM_MOUSEMOVE {
            STATE.with(|s| {
                if let Ok(s) = s.try_borrow() {
                    if let Some(s) = s.as_ref() {
                        s.mouse_heartbeat.store(now_ms(), Ordering::SeqCst);
                    }
                }
            });
            return 1;
        }
        return CallNextHookEx(null_mut(), code, w, l);
    }
    if m.flags & LLMHF_INJECTED != 0 {
        return CallNextHookEx(null_mut(), code, w, l);
    }
    let hi = (m.mouseData >> 16) as u16;
    let ev: Option<(MouseButton, bool, bool)> = match w as u32 {
        WM_LBUTTONDOWN => Some((MouseButton::Left, true, true)),
        WM_LBUTTONUP => Some((MouseButton::Left, false, true)),
        WM_RBUTTONDOWN => Some((MouseButton::Right, true, true)),
        WM_RBUTTONUP => Some((MouseButton::Right, false, true)),
        WM_MBUTTONDOWN => Some((MouseButton::Middle, true, true)),
        WM_MBUTTONUP => Some((MouseButton::Middle, false, true)),
        WM_XBUTTONDOWN | WM_XBUTTONUP => {
            let b = if hi == 1 { MouseButton::X1 } else { MouseButton::X2 };
            Some((b, w as u32 == WM_XBUTTONDOWN, true))
        }
        WM_MOUSEWHEEL => {
            let delta = hi as i16;
            Some((if delta > 0 { MouseButton::WheelUp } else { MouseButton::WheelDown }, true, false))
        }
        _ => None,
    };
    let Some((button, down, has_up)) = ev else {
        return CallNextHookEx(null_mut(), code, w, l);
    };
    let d = STATE.with(|s| match s.try_borrow_mut() {
        Ok(mut g) => match g.as_mut() {
            Some(st) => st.mouse(button, down, has_up),
            None => Decision::Pass,
        },
        Err(_) => Decision::Pass,
    });
    finish(d, code, w, l)
}

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    const WM_WTSSESSION_CHANGE: u32 = 0x02B1;
    const WTS_SESSION_LOCK: usize = 7;
    const WTS_SESSION_UNLOCK: usize = 8;
    const PBT_APMSUSPEND: usize = 4;
    const PBT_APMRESUMEAUTOMATIC: usize = 0x12;
    let ev = match (msg, w) {
        (WM_WTSSESSION_CHANGE, WTS_SESSION_LOCK) => Some(HookEvent::SessionLock),
        (WM_WTSSESSION_CHANGE, WTS_SESSION_UNLOCK) => Some(HookEvent::SessionUnlock),
        (WM_POWERBROADCAST, PBT_APMSUSPEND) => Some(HookEvent::Suspend),
        (WM_POWERBROADCAST, PBT_APMRESUMEAUTOMATIC) => Some(HookEvent::Resume),
        _ => None,
    };
    if let Some(ev) = ev {
        let reinstall = matches!(ev, HookEvent::SessionUnlock | HookEvent::Resume);
        STATE.with(|s| {
            if let Ok(mut g) = s.try_borrow_mut() {
                if let Some(st) = g.as_mut() {
                    st.reset_input_state();
                    let _ = st.tx.send(ev);
                }
            }
        });
        if reinstall {
            install_hooks();
        }
        if msg == WM_POWERBROADCAST {
            return 1;
        }
        return 0;
    }
    DefWindowProcW(hwnd, msg, w, l)
}

fn install_hooks() -> bool {
    STATE.with(|s| {
        let mut g = s.borrow_mut();
        let Some(st) = g.as_mut() else { return false };
        unsafe {
            if !st.kbd_hook.is_null() {
                UnhookWindowsHookEx(st.kbd_hook);
            }
            if !st.mouse_hook.is_null() {
                UnhookWindowsHookEx(st.mouse_hook);
            }
            let hmod = GetModuleHandleW(null());
            st.kbd_hook = SetWindowsHookExW(WH_KEYBOARD_LL, Some(kbd_proc), hmod, 0);
            st.mouse_hook = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_proc), hmod, 0);
            st.reset_input_state();
            !st.kbd_hook.is_null() && !st.mouse_hook.is_null()
        }
    })
}

fn create_notify_window() {
    unsafe {
        let class: Vec<u16> = "PassWriterNotify\0".encode_utf16().collect();
        let hinst = GetModuleHandleW(null());
        let wc = WNDCLASSW {
            style: 0,
            lpfnWndProc: Some(wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinst,
            hIcon: null_mut(),
            hCursor: null_mut(),
            hbrBackground: null_mut(),
            lpszMenuName: null(),
            lpszClassName: class.as_ptr(),
        };
        RegisterClassW(&wc);
        // A hidden top-level window (message-only windows miss power broadcasts).
        let hwnd = CreateWindowExW(0, class.as_ptr(), class.as_ptr(), 0, 0, 0, 0, 0, null_mut(), null_mut(), hinst, null());
        if !hwnd.is_null() {
            WTSRegisterSessionNotification(hwnd, NOTIFY_FOR_THIS_SESSION);
        }
    }
}

/// Starts the hook thread. Events arrive on the returned receiver.
pub fn start() -> (HookHandle, Receiver<HookEvent>) {
    let (tx, rx) = crossbeam_channel::unbounded::<HookEvent>();
    let (cmd_tx, cmd_rx) = crossbeam_channel::unbounded::<Cmd>();
    let handle = HookHandle {
        thread_id: Arc::new(AtomicU32::new(0)),
        cmd_tx,
        paused: Arc::new(AtomicBool::new(false)),
        recording: Arc::new(AtomicBool::new(false)),
        kbd_heartbeat: Arc::new(AtomicI64::new(0)),
        mouse_heartbeat: Arc::new(AtomicI64::new(0)),
        installed: Arc::new(AtomicBool::new(false)),
    };
    let tid = handle.thread_id.clone();
    let paused = handle.paused.clone();
    let recording = handle.recording.clone();
    let kh = handle.kbd_heartbeat.clone();
    let mh = handle.mouse_heartbeat.clone();
    let installed = handle.installed.clone();
    std::thread::Builder::new()
        .name("pw-hooks".into())
        .spawn(move || unsafe {
            // Force creation of the thread message queue before publishing the id.
            let mut msg: MSG = std::mem::zeroed();
            PeekMessageW(&mut msg, null_mut(), WM_USER, WM_USER, PM_NOREMOVE);
            STATE.with(|s| {
                *s.borrow_mut() = Some(State {
                    table: HookTable::default(),
                    mods: ModState::default(),
                    suppress_key_up: [false; 256],
                    suppress_mouse_up: [false; 8],
                    recording: false,
                    tx,
                    paused,
                    kbd_heartbeat: kh,
                    mouse_heartbeat: mh,
                    proc_cache: ((0, 0), String::new()),
                    kbd_hook: null_mut(),
                    mouse_hook: null_mut(),
                })
            });
            create_notify_window();
            installed.store(install_hooks(), Ordering::SeqCst);
            tid.store(GetCurrentThreadId(), Ordering::SeqCst);
            while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
                if msg.hwnd.is_null() && msg.message == WM_HOOK_CMD {
                    while let Ok(cmd) = cmd_rx.try_recv() {
                        match cmd {
                            Cmd::SetTable(t) => STATE.with(|s| {
                                if let Some(st) = s.borrow_mut().as_mut() {
                                    st.table = t;
                                }
                            }),
                            Cmd::Record(on) => STATE.with(|s| {
                                if let Some(st) = s.borrow_mut().as_mut() {
                                    st.recording = on;
                                }
                            }),
                            Cmd::Reinstall => installed.store(install_hooks(), Ordering::SeqCst),
                        }
                    }
                    // Keep the shared flag in sync (recording ends itself after one capture).
                    STATE.with(|s| {
                        if let Some(st) = s.borrow().as_ref() {
                            recording.store(st.recording, Ordering::SeqCst);
                        }
                    });
                    continue;
                }
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        })
        .expect("spawn hook thread");
    // Wait until the thread is ready to receive commands.
    for _ in 0..200 {
        if handle.thread_id.load(Ordering::SeqCst) != 0 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    (handle, rx)
}

#[cfg(test)]
mod tests {
    /// Real system test: installs the LL hooks and checks the heartbeat probe sees both.
    /// Run with `cargo test -- --ignored hooks_probe`.
    #[test]
    #[ignore]
    fn hooks_probe() {
        let (h, _rx) = super::start();
        assert!(h.installed.load(std::sync::atomic::Ordering::SeqCst), "hooks not installed");
        std::thread::sleep(std::time::Duration::from_millis(200));
        assert_eq!(h.probe(), (true, true));
    }
}

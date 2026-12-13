//! Typing engine: turns template steps into SendInput calls.
//!
//! Safety rules: the target window (HWND + PID) is checked before every small batch,
//! a lock cancels the job immediately, a partial SendInput releases any modifiers we
//! pressed, and clipboard mode always cleans up its write.

use crate::hooks::{key_input, INJECT_MARK};
use crate::model::OutputMode;
use crate::template::Step;
use crate::winutil::{self, Hwnd};
use std::sync::Arc;
use std::thread::sleep;
use std::time::{Duration, Instant};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;

/// Characters sent per SendInput call when there is no per-char delay. Small enough that
/// a focus change is noticed quickly, large enough to stay atomic for short secrets.
const CHUNK_CHARS: usize = 8;

pub struct TypeJob {
    pub steps: Vec<Step>,
    pub mode: OutputMode,
    pub char_delay_ms: u32,
    pub target: Hwnd,
    pub target_pid: u32,
    pub verify_target: bool,
    pub modifier_timeout_ms: u32,
    /// Returns true when the job must stop (vault locked).
    pub cancelled: Arc<dyn Fn() -> bool + Send + Sync>,
}

#[derive(Debug)]
pub enum TypeError {
    /// Focus moved away / target gone / vault locked: nothing more was typed.
    Aborted(String),
    /// Input was blocked or partially sent.
    Failed(String),
}

impl std::fmt::Display for TypeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TypeError::Aborted(s) | TypeError::Failed(s) => f.write_str(s),
        }
    }
}

type R = Result<(), TypeError>;

fn ki(vk: u16, scan: u16, flags: u32) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: vk, wScan: scan, dwFlags: flags, time: 0, dwExtraInfo: INJECT_MARK } },
    }
}

/// Releases every modifier we might have pressed (after a partial send).
fn release_our_modifiers() {
    let ups = [ki(VK_LSHIFT, 0, KEYEVENTF_KEYUP), ki(VK_LCONTROL, 0, KEYEVENTF_KEYUP), ki(VK_LMENU, 0, KEYEVENTF_KEYUP)];
    unsafe { SendInput(ups.len() as u32, ups.as_ptr(), std::mem::size_of::<INPUT>() as i32) };
}

fn send(inputs: &[INPUT]) -> R {
    if inputs.is_empty() {
        return Ok(());
    }
    for chunk in inputs.chunks(128) {
        let sent = unsafe { SendInput(chunk.len() as u32, chunk.as_ptr(), std::mem::size_of::<INPUT>() as i32) };
        if sent as usize != chunk.len() {
            release_our_modifiers();
            return Err(TypeError::Failed(
                "Windows girdiyi engelledi (hedef yönetici olarak çalışıyor olabilir)".into(),
            ));
        }
    }
    Ok(())
}

fn is_extended(vk: u16) -> bool {
    matches!(vk, 0x21..=0x28 | 0x2D | 0x2E | VK_RCONTROL | VK_RMENU | VK_LWIN | VK_RWIN | VK_DIVIDE | VK_NUMLOCK)
}

fn vk_press(vk: u16, out: &mut Vec<INPUT>) {
    let ext = if is_extended(vk) { KEYEVENTF_EXTENDEDKEY } else { 0 };
    let scan = unsafe { MapVirtualKeyW(vk as u32, MAPVK_VK_TO_VSC) } as u16;
    out.push(ki(vk, scan, ext));
    out.push(ki(vk, scan, ext | KEYEVENTF_KEYUP));
}

fn pressed(vk: u16) -> bool {
    unsafe { (GetAsyncKeyState(vk as i32) as u16 & 0x8000) != 0 }
}

const MODIFIERS: [u16; 8] = [VK_LSHIFT, VK_RSHIFT, VK_LCONTROL, VK_RCONTROL, VK_LMENU, VK_RMENU, VK_LWIN, VK_RWIN];

/// Waits for the user to release the trigger's modifiers; forces a release on timeout.
fn release_modifiers(timeout_ms: u32) -> R {
    let start = Instant::now();
    while MODIFIERS.iter().any(|&m| pressed(m)) {
        if start.elapsed() > Duration::from_millis(timeout_ms as u64) {
            let mut v = vec![key_input(0xE8, false), key_input(0xE8, true)]; // mask Alt/Win
            for m in MODIFIERS {
                if pressed(m) {
                    v.push(ki(m, 0, if is_extended(m) { KEYEVENTF_EXTENDEDKEY } else { 0 } | KEYEVENTF_KEYUP));
                }
            }
            send(&v)?;
            sleep(Duration::from_millis(30));
            break;
        }
        sleep(Duration::from_millis(10));
    }
    Ok(())
}

fn check_target(job: &TypeJob) -> R {
    if (job.cancelled)() {
        return Err(TypeError::Aborted("Kasa kilitlendi, yazma iptal edildi".into()));
    }
    if !job.verify_target || job.target == 0 {
        return Ok(());
    }
    if !winutil::is_window(job.target) {
        return Err(TypeError::Aborted("Hedef pencere kapandı".into()));
    }
    let fg = winutil::foreground();
    if fg != job.target || (job.target_pid != 0 && winutil::window_pid(fg) != job.target_pid) {
        return Err(TypeError::Aborted("Odak başka pencereye geçti, yazma durduruldu".into()));
    }
    Ok(())
}

fn pause(job: &TypeJob, ms: u32) -> R {
    if ms > 0 {
        sleep(Duration::from_millis(ms as u64));
    }
    check_target(job)
}

fn unicode_char(ch: char, out: &mut Vec<INPUT>) {
    match ch {
        '\n' => vk_press(VK_RETURN, out),
        '\r' => {}
        '\t' => vk_press(VK_TAB, out),
        _ => {
            let mut units = [0u16; 2];
            for &u in ch.encode_utf16(&mut units).iter() {
                out.push(ki(0, u, KEYEVENTF_UNICODE));
                out.push(ki(0, u, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP));
            }
        }
    }
}

fn type_unicode(text: &str, delay: u32, job: &TypeJob) -> R {
    let chars: Vec<char> = text.chars().collect();
    let per = if delay > 0 { 1 } else { CHUNK_CHARS };
    let mut batch: Vec<INPUT> = Vec::with_capacity(per * 4);
    let result = (|| -> R {
        for group in chars.chunks(per) {
            check_target(job)?;
            wipe(&mut batch);
            for &ch in group {
                unicode_char(ch, &mut batch);
            }
            send(&batch)?;
            if delay > 0 {
                sleep(Duration::from_millis(delay as u64));
            }
        }
        Ok(())
    })();
    // INPUT structs carry the secret's UTF-16 units; scrub them.
    wipe(&mut batch);
    let mut chars = chars;
    chars.iter_mut().for_each(|c| *c = '\0');
    result
}

fn wipe(v: &mut Vec<INPUT>) {
    unsafe { std::ptr::write_bytes(v.as_mut_ptr(), 0, v.len()) };
    v.clear();
}

/// ToUnicodeEx with flag 0x4 does not disturb the keyboard state (Win10 1607+).
fn is_dead_key(vk: u16, shift: bool, ctrl: bool, alt: bool, layout: HKL) -> bool {
    let mut state = [0u8; 256];
    if shift {
        state[VK_SHIFT as usize] = 0x80;
    }
    if ctrl {
        state[VK_CONTROL as usize] = 0x80;
    }
    if alt {
        state[VK_MENU as usize] = 0x80;
    }
    let mut buf = [0u16; 8];
    let scan = unsafe { MapVirtualKeyExW(vk as u32, MAPVK_VK_TO_VSC, layout) };
    let r = unsafe { ToUnicodeEx(vk as u32, scan, state.as_ptr(), buf.as_mut_ptr(), buf.len() as i32, 0x4, layout) };
    r < 0
}

fn type_keys(text: &str, delay: u32, job: &TypeJob) -> R {
    let layout = unsafe { GetKeyboardLayout(winutil::window_thread(job.target)) };
    let caps = unsafe { GetKeyState(VK_CAPITAL as i32) & 1 } != 0;
    if caps {
        let mut v = Vec::new();
        vk_press(VK_CAPITAL, &mut v);
        send(&v)?;
    }
    let result = (|| -> R {
        for ch in text.chars() {
            check_target(job)?;
            let mut batch = Vec::new();
            let mut units = [0u16; 2];
            let enc = ch.encode_utf16(&mut units);
            let scan_res = if enc.len() == 1 { unsafe { VkKeyScanExW(enc[0], layout) } } else { -1 };
            if ch == '\n' {
                vk_press(VK_RETURN, &mut batch);
            } else if ch == '\r' {
                continue;
            } else if scan_res == -1 || (scan_res as u16 & 0xFF) == 0xFF {
                // Not on this layout: fall back to unicode for this character.
                unicode_char(ch, &mut batch);
            } else {
                let vk = (scan_res as u16) & 0xFF;
                let st = ((scan_res as u16) >> 8) & 0xFF;
                let (shift, ctrl, alt) = (st & 1 != 0, st & 2 != 0, st & 4 != 0);
                let mods: Vec<u16> = [(shift, VK_LSHIFT), (ctrl, VK_LCONTROL), (alt, VK_LMENU)]
                    .iter()
                    .filter(|(on, _)| *on)
                    .map(|(_, vk)| *vk)
                    .collect();
                for &m in &mods {
                    batch.push(ki(m, 0, 0));
                }
                let scan = unsafe { MapVirtualKeyExW(vk as u32, MAPVK_VK_TO_VSC, layout) } as u16;
                let ext = if is_extended(vk) { KEYEVENTF_EXTENDEDKEY } else { 0 };
                batch.push(ki(vk, scan, ext));
                batch.push(ki(vk, scan, ext | KEYEVENTF_KEYUP));
                for &m in mods.iter().rev() {
                    batch.push(ki(m, 0, KEYEVENTF_KEYUP));
                }
                if is_dead_key(vk, shift, ctrl, alt, layout) {
                    // A dead key waits for the next char; space commits it on its own.
                    vk_press(VK_SPACE, &mut batch);
                }
            }
            send(&batch)?;
            if delay > 0 {
                sleep(Duration::from_millis(delay as u64));
            }
        }
        Ok(())
    })();
    if caps {
        let mut v = Vec::new();
        vk_press(VK_CAPITAL, &mut v);
        let _ = send(&v);
    }
    result
}

fn type_clipboard(text: &str, job: &TypeJob) -> R {
    check_target(job)?;
    let previous = winutil::clipboard_get_text();
    let seq = winutil::clipboard_set_text(text, true).ok_or_else(|| TypeError::Failed("Pano kullanılamıyor".into()))?;
    let result = (|| -> R {
        check_target(job)?;
        let mut v = vec![ki(VK_LCONTROL, 0, 0)];
        vk_press(0x56, &mut v); // V
        v.push(ki(VK_LCONTROL, 0, KEYEVENTF_KEYUP));
        send(&v)?;
        sleep(Duration::from_millis(250));
        Ok(())
    })();
    // Always remove the secret, but only if nobody copied something new meanwhile.
    if !winutil::clipboard_cleanup(seq, previous.as_deref().map(|s| s.as_str())) {
        return Err(TypeError::Failed("Pano başka bir uygulamada kilitli; şifre panoda kalmış olabilir".into()));
    }
    result
}

pub fn run(job: &TypeJob) -> R {
    release_modifiers(job.modifier_timeout_ms)?;
    check_target(job)?;
    for step in &job.steps {
        match step {
            Step::Text(t) => match job.mode {
                OutputMode::Keys => type_keys(t, job.char_delay_ms, job)?,
                OutputMode::Clipboard => type_clipboard(t, job)?,
                _ => type_unicode(t, job.char_delay_ms, job)?,
            },
            Step::Key { vk, ctrl } => {
                check_target(job)?;
                let mut v = Vec::new();
                if *ctrl {
                    v.push(ki(VK_LCONTROL, 0, 0));
                }
                vk_press(*vk, &mut v);
                if *ctrl {
                    v.push(ki(VK_LCONTROL, 0, KEYEVENTF_KEYUP));
                }
                send(&v)?;
                if job.char_delay_ms > 0 {
                    sleep(Duration::from_millis(job.char_delay_ms as u64));
                }
            }
            Step::Delay(ms) => pause(job, *ms)?,
        }
    }
    Ok(())
}

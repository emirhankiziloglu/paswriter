//! Small Win32 helpers: foreground window info, integrity levels, DPAPI,
//! clipboard, idle time, capture exclusion.

use serde::Serialize;
use std::ffi::c_void;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Security::Cryptography::*;
use windows_sys::Win32::Security::*;
use windows_sys::Win32::System::DataExchange::*;
use windows_sys::Win32::System::Memory::*;
use windows_sys::Win32::System::SystemInformation::GetTickCount;
use windows_sys::Win32::System::Threading::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

pub type Hwnd = isize;

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowInfo {
    pub hwnd: Hwnd,
    pub pid: u32,
    pub process: String,
    pub title: String,
}

pub fn foreground() -> Hwnd {
    unsafe { GetForegroundWindow() as Hwnd }
}

/// Title without sending messages to the target (safe even if it hangs).
pub fn window_title(hwnd: Hwnd) -> String {
    let mut buf = [0u16; 512];
    let n = unsafe { InternalGetWindowText(hwnd as HWND, buf.as_mut_ptr(), buf.len() as i32) };
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}

pub fn window_pid(hwnd: Hwnd) -> u32 {
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(hwnd as HWND, &mut pid) };
    pid
}

pub fn window_thread(hwnd: Hwnd) -> u32 {
    unsafe { GetWindowThreadProcessId(hwnd as HWND, null_mut()) }
}

pub fn process_name(pid: u32) -> String {
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() {
            return String::new();
        }
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, buf.as_mut_ptr(), &mut len);
        CloseHandle(h);
        if ok == 0 {
            return String::new();
        }
        let full = String::from_utf16_lossy(&buf[..len as usize]);
        full.rsplit(['\\', '/']).next().unwrap_or(&full).to_string()
    }
}

pub fn window_info(hwnd: Hwnd) -> WindowInfo {
    let pid = window_pid(hwnd);
    WindowInfo { hwnd, pid, process: process_name(pid), title: window_title(hwnd) }
}

/// Mandatory integrity RID of a process (e.g. 0x2000 medium, 0x3000 high). None if unknown.
pub fn integrity_level(pid: u32) -> Option<u32> {
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() {
            return None;
        }
        let mut tok: HANDLE = null_mut();
        let ok = OpenProcessToken(h, TOKEN_QUERY, &mut tok);
        CloseHandle(h);
        if ok == 0 {
            return None;
        }
        let mut needed = 0u32;
        GetTokenInformation(tok, TokenIntegrityLevel, null_mut(), 0, &mut needed);
        let mut buf = vec![0u8; needed as usize];
        let ok = GetTokenInformation(tok, TokenIntegrityLevel, buf.as_mut_ptr() as *mut c_void, needed, &mut needed);
        CloseHandle(tok);
        if ok == 0 {
            return None;
        }
        let label = &*(buf.as_ptr() as *const TOKEN_MANDATORY_LABEL);
        let sid = label.Label.Sid;
        let count = *GetSidSubAuthorityCount(sid);
        if count == 0 {
            return None;
        }
        Some(*GetSidSubAuthority(sid, count as u32 - 1))
    }
}

/// True when the target runs at a higher integrity level than us (UIPI blocks input).
pub fn target_is_elevated(pid: u32) -> bool {
    let me = integrity_level(std::process::id()).unwrap_or(0x2000);
    match integrity_level(pid) {
        Some(t) => t > me,
        // Cannot even query a process: usually protected/elevated.
        None => pid != 0,
    }
}

pub fn set_capture_excluded(hwnd: Hwnd, excluded: bool) {
    unsafe {
        SetWindowDisplayAffinity(hwnd as HWND, if excluded { WDA_EXCLUDEFROMCAPTURE } else { WDA_NONE });
    }
}

/// Show a window without activating it and make it click-through.
pub fn show_no_activate(hwnd: Hwnd) {
    unsafe {
        let ex = GetWindowLongPtrW(hwnd as HWND, GWL_EXSTYLE);
        SetWindowLongPtrW(
            hwnd as HWND,
            GWL_EXSTYLE,
            ex | (WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | WS_EX_LAYERED | WS_EX_TOOLWINDOW) as isize,
        );
        ShowWindow(hwnd as HWND, SW_SHOWNOACTIVATE);
        SetWindowPos(hwnd as HWND, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
    }
}

/// Bring a window to the foreground (we are allowed to while our window is foreground).
pub fn activate(hwnd: Hwnd) -> bool {
    unsafe {
        if IsIconic(hwnd as HWND) != 0 {
            ShowWindow(hwnd as HWND, SW_RESTORE);
        }
        SetForegroundWindow(hwnd as HWND);
        for _ in 0..25 {
            if foreground() == hwnd {
                return true;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        foreground() == hwnd
    }
}

pub fn is_window(hwnd: Hwnd) -> bool {
    unsafe { IsWindow(hwnd as HWND) != 0 }
}

/// Milliseconds since the last user input (any app).
pub fn idle_ms() -> u64 {
    unsafe {
        let mut lii = LASTINPUTINFO { cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
        if GetLastInputInfo(&mut lii) == 0 {
            return 0;
        }
        GetTickCount().wrapping_sub(lii.dwTime) as u64
    }
}

// ---------------------------------------------------------------- DPAPI

const DPAPI_ENTROPY: &[u8] = b"PassWriter quick-unlock v1";

pub fn dpapi_protect(data: &[u8]) -> Option<Vec<u8>> {
    unsafe {
        let input = CRYPT_INTEGER_BLOB { cbData: data.len() as u32, pbData: data.as_ptr() as *mut u8 };
        let entropy = CRYPT_INTEGER_BLOB { cbData: DPAPI_ENTROPY.len() as u32, pbData: DPAPI_ENTROPY.as_ptr() as *mut u8 };
        let mut out = CRYPT_INTEGER_BLOB { cbData: 0, pbData: null_mut() };
        if CryptProtectData(&input, null(), &entropy, null(), null(), CRYPTPROTECT_UI_FORBIDDEN, &mut out) == 0 {
            return None;
        }
        let v = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
        LocalFree(out.pbData as HLOCAL);
        Some(v)
    }
}

pub fn dpapi_unprotect(data: &[u8]) -> Option<zeroize::Zeroizing<Vec<u8>>> {
    unsafe {
        let input = CRYPT_INTEGER_BLOB { cbData: data.len() as u32, pbData: data.as_ptr() as *mut u8 };
        let entropy = CRYPT_INTEGER_BLOB { cbData: DPAPI_ENTROPY.len() as u32, pbData: DPAPI_ENTROPY.as_ptr() as *mut u8 };
        let mut out = CRYPT_INTEGER_BLOB { cbData: 0, pbData: null_mut() };
        if CryptUnprotectData(&input, null_mut(), &entropy, null(), null(), CRYPTPROTECT_UI_FORBIDDEN, &mut out) == 0 {
            return None;
        }
        let slice = std::slice::from_raw_parts_mut(out.pbData, out.cbData as usize);
        let v = zeroize::Zeroizing::new(slice.to_vec());
        slice.fill(0);
        LocalFree(out.pbData as HLOCAL);
        Some(v)
    }
}

// ---------------------------------------------------------------- Clipboard

const CF_UNICODETEXT: u32 = 13;

/// Window that owns our clipboard writes (SetClipboardData fails after EmptyClipboard
/// when the clipboard was opened with a NULL owner).
static CLIP_OWNER: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);

pub fn set_clipboard_owner(hwnd: Hwnd) {
    CLIP_OWNER.store(hwnd, std::sync::atomic::Ordering::SeqCst);
}

fn open_clipboard() -> bool {
    let owner = CLIP_OWNER.load(std::sync::atomic::Ordering::SeqCst) as HWND;
    for _ in 0..20 {
        if unsafe { OpenClipboard(owner) } != 0 {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(15));
    }
    false
}

pub fn clipboard_sequence() -> u32 {
    unsafe { GetClipboardSequenceNumber() }
}

pub fn clipboard_get_text() -> Option<zeroize::Zeroizing<String>> {
    unsafe {
        if IsClipboardFormatAvailable(CF_UNICODETEXT) == 0 || !open_clipboard() {
            return None;
        }
        let h = GetClipboardData(CF_UNICODETEXT);
        let mut result = None;
        if !h.is_null() {
            let p = GlobalLock(h as HGLOBAL) as *const u16;
            if !p.is_null() {
                // Another process wrote this block: never scan past its allocation.
                let max = GlobalSize(h as HGLOBAL) / 2;
                let units = std::slice::from_raw_parts(p, max);
                if let Some(len) = units.iter().position(|&u| u == 0) {
                    result = Some(zeroize::Zeroizing::new(String::from_utf16_lossy(&units[..len])));
                }
                GlobalUnlock(h as HGLOBAL);
            }
        }
        CloseClipboard();
        result
    }
}

fn set_dword_format(name: &str, value: u32) {
    unsafe {
        let wide: Vec<u16> = name.encode_utf16().chain(Some(0)).collect();
        let fmt = RegisterClipboardFormatW(wide.as_ptr());
        if fmt == 0 {
            return;
        }
        let h = GlobalAlloc(GMEM_MOVEABLE, 4);
        if h.is_null() {
            return;
        }
        let p = GlobalLock(h) as *mut u32;
        *p = value;
        GlobalUnlock(h);
        if SetClipboardData(fmt, h as HANDLE).is_null() {
            GlobalFree(h);
        }
    }
}

/// Puts text on the clipboard. `secret` excludes it from clipboard history and cloud sync.
/// Returns the new clipboard sequence number.
pub fn clipboard_set_text(text: &str, secret: bool) -> Option<u32> {
    unsafe {
        // Prepare the data first so a failed allocation never wipes the current clipboard.
        let h = alloc_text(text)?;
        if !open_clipboard() {
            free_text(h);
            return None;
        }
        EmptyClipboard();
        let ok = put_text_locked(h, secret);
        // Read the sequence while we still own the clipboard so it identifies our write.
        let seq = clipboard_sequence();
        CloseClipboard();
        ok.then_some(seq)
    }
}

unsafe fn alloc_text(text: &str) -> Option<HGLOBAL> {
    let wide: zeroize::Zeroizing<Vec<u16>> = zeroize::Zeroizing::new(text.encode_utf16().chain(Some(0)).collect());
    let h = GlobalAlloc(GMEM_MOVEABLE, wide.len() * 2);
    if h.is_null() {
        return None;
    }
    let p = GlobalLock(h) as *mut u16;
    std::ptr::copy_nonoverlapping(wide.as_ptr(), p, wide.len());
    GlobalUnlock(h);
    Some(h)
}

unsafe fn free_text(h: HGLOBAL) {
    let p = GlobalLock(h) as *mut u8;
    if !p.is_null() {
        std::ptr::write_bytes(p, 0, GlobalSize(h));
        GlobalUnlock(h);
    }
    GlobalFree(h);
}

/// Clipboard must be open and emptied by us.
unsafe fn put_text_locked(h: HGLOBAL, secret: bool) -> bool {
    let ok = !SetClipboardData(CF_UNICODETEXT, h as HANDLE).is_null();
    if !ok {
        free_text(h);
    }
    if ok && secret {
        set_dword_format("ExcludeClipboardContentFromMonitorProcessing", 0);
        set_dword_format("CanIncludeInClipboardHistory", 0);
        set_dword_format("CanUploadToCloudClipboard", 0);
    }
    ok
}

/// If the clipboard still holds our write `seq`, replaces it with `previous` (or empties it),
/// checking and writing in one open/close so a concurrent copy is never overwritten.
/// Returns false only when the clipboard could not be opened (caller should retry).
pub fn clipboard_restore_if(seq: u32, previous: Option<&str>) -> bool {
    unsafe {
        let prepared = previous.and_then(|p| alloc_text(p));
        if !open_clipboard() {
            if let Some(h) = prepared {
                free_text(h);
            }
            return false;
        }
        if clipboard_sequence() == seq {
            EmptyClipboard();
            if let Some(h) = prepared {
                put_text_locked(h, false);
            }
        } else if let Some(h) = prepared {
            free_text(h);
        }
        CloseClipboard();
        true
    }
}

/// Retries `clipboard_restore_if` for up to ~5 s while another app holds the clipboard.
pub fn clipboard_cleanup(seq: u32, previous: Option<&str>) -> bool {
    for _ in 0..50 {
        if clipboard_restore_if(seq, previous) {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    false
}

/// Human-readable key name for the current keyboard layout (e.g. "Ş" on Turkish Q).
pub fn key_label(vk: u32) -> String {
    unsafe {
        let scan = MapVirtualKeyW(vk, MAPVK_VK_TO_VSC);
        if scan == 0 {
            return String::new();
        }
        let ext: u32 = if matches!(vk, 0x21..=0x28 | 0x2D | 0x2E | 0x6F | 0x90) { 1 << 24 } else { 0 };
        let mut buf = [0u16; 64];
        let n = GetKeyNameTextW(((scan << 16) | ext) as i32, buf.as_mut_ptr(), buf.len() as i32);
        String::from_utf16_lossy(&buf[..n.max(0) as usize])
    }
}

/// Lists visible top-level windows (for the context-rule picker).
pub fn list_windows() -> Vec<WindowInfo> {
    unsafe extern "system" fn cb(hwnd: HWND, lp: LPARAM) -> BOOL {
        let out = &mut *(lp as *mut Vec<WindowInfo>);
        if IsWindowVisible(hwnd) != 0 && GetWindow(hwnd, GW_OWNER).is_null() {
            let title = window_title(hwnd as Hwnd);
            if !title.trim().is_empty() {
                let pid = window_pid(hwnd as Hwnd);
                if pid != std::process::id() {
                    out.push(WindowInfo { hwnd: hwnd as Hwnd, pid, process: process_name(pid), title });
                }
            }
        }
        1
    }
    let mut v: Vec<WindowInfo> = Vec::new();
    unsafe { EnumWindows(Some(cb), &mut v as *mut _ as LPARAM) };
    v
}

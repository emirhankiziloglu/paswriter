//! Data model stored (encrypted) inside the vault.

use serde::{Deserialize, Serialize};
use zeroize::{Zeroize, ZeroizeOnDrop};

/// A string that is wiped from memory when dropped.
#[derive(Clone, Default, Serialize, Deserialize, Zeroize, ZeroizeOnDrop, PartialEq, Eq)]
#[serde(transparent)]
pub struct Secret(pub String);

impl Secret {
    pub fn as_str(&self) -> &str {
        &self.0
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl std::fmt::Debug for Secret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Secret(***)")
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Entry {
    pub id: String,
    pub title: String,
    pub username: String,
    pub password: Secret,
    pub url: String,
    pub notes: Secret,
    /// Base32 secret or otpauth:// URI.
    pub totp: Secret,
    pub tags: Vec<String>,
    pub color: String,
    pub favorite: bool,
    /// Template used by the quick-pick palette "type" action.
    pub default_template: String,
    pub created: i64,
    pub updated: i64,
    pub last_used: i64,
    pub use_count: u64,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(default, rename_all = "camelCase")]
pub struct Mods {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub win: bool,
}

impl Mods {
    pub fn any(&self) -> bool {
        self.ctrl || self.alt || self.shift || self.win
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "camelCase")]
pub enum MouseButton {
    Left,
    Right,
    Middle,
    X1,
    X2,
    WheelUp,
    WheelDown,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Trigger {
    /// Virtual key code + modifiers.
    Key { mods: Mods, vk: u32 },
    Mouse { mods: Mods, button: MouseButton },
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum OutputMode {
    /// Use the global default.
    #[default]
    Default,
    /// KEYEVENTF_UNICODE (layout independent).
    Unicode,
    /// Virtual keys for the target's keyboard layout (games, RDP, legacy apps).
    Keys,
    /// Clipboard + Ctrl+V, previous clipboard restored.
    Clipboard,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ContextRule {
    /// Glob on process executable name, e.g. "chrome.exe". Empty = any.
    pub process: String,
    /// Glob on window title, e.g. "*GitHub*". Empty = any.
    pub title: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Binding {
    pub id: String,
    pub name: String,
    pub trigger: Option<Trigger>,
    /// Entry whose fields are used by {USER}/{PASS}/{TOTP}... Optional for pure text snippets.
    pub entry_id: String,
    pub template: String,
    pub context: ContextRule,
    pub mode: OutputMode,
    /// Per-character delay override in ms; None = global default.
    pub char_delay_ms: Option<u32>,
    pub enabled: bool,
    pub created: i64,
}

impl Default for Binding {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            trigger: None,
            entry_id: String::new(),
            template: "{PASS}".into(),
            context: ContextRule::default(),
            mode: OutputMode::Default,
            char_delay_ms: None,
            enabled: true,
            created: 0,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub auto_lock_minutes: u32,
    pub lock_on_session_lock: bool,
    pub lock_on_sleep: bool,
    pub clipboard_clear_seconds: u32,
    pub default_mode: OutputMode,
    pub char_delay_ms: u32,
    pub modifier_release_timeout_ms: u32,
    pub verify_target: bool,
    pub show_osd: bool,
    pub exclude_from_capture: bool,
    pub quick_pick_trigger: Option<Trigger>,
    pub pause_trigger: Option<Trigger>,
    pub lock_trigger: Option<Trigger>,
    pub keep_activity_days: u32,
    pub generator: GeneratorOptions,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            auto_lock_minutes: 15,
            lock_on_session_lock: true,
            lock_on_sleep: true,
            clipboard_clear_seconds: 20,
            default_mode: OutputMode::Unicode,
            char_delay_ms: 0,
            modifier_release_timeout_ms: 1500,
            verify_target: true,
            show_osd: true,
            exclude_from_capture: true,
            quick_pick_trigger: Some(Trigger::Key {
                mods: Mods { ctrl: true, alt: false, shift: true, win: false },
                vk: 0x20, // Space
            }),
            pause_trigger: Some(Trigger::Key {
                mods: Mods { ctrl: true, alt: true, shift: false, win: false },
                vk: 0x13, // Pause
            }),
            lock_trigger: None,
            keep_activity_days: 30,
            generator: GeneratorOptions::default(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct GeneratorOptions {
    pub length: u32,
    pub lower: bool,
    pub upper: bool,
    pub digits: bool,
    pub symbols: bool,
    pub exclude_ambiguous: bool,
    pub passphrase: bool,
    pub words: u32,
    pub separator: String,
}

impl Default for GeneratorOptions {
    fn default() -> Self {
        Self {
            length: 20,
            lower: true,
            upper: true,
            digits: true,
            symbols: true,
            exclude_ambiguous: true,
            passphrase: false,
            words: 5,
            separator: "-".into(),
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Activity {
    pub ts: i64,
    pub entry_title: String,
    pub binding_name: String,
    pub process: String,
    pub window_title: String,
    /// "typed" | "aborted" | "failed" | "copied"
    pub outcome: String,
    pub detail: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct VaultData {
    pub entries: Vec<Entry>,
    pub bindings: Vec<Binding>,
    pub settings: Settings,
    pub activity: Vec<Activity>,
}

pub fn now() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

pub fn new_id() -> String {
    uuid::Uuid::new_v4().to_string()
}

// Dev-only fake backend so the UI can be reviewed in a normal browser (`?mock`).
// Never bundled in production: main.tsx imports it only when import.meta.env.DEV.
import { mockIPC, mockWindows } from '@tauri-apps/api/mocks';
import { emit } from '@tauri-apps/api/event';
import type { Activity, Binding, EntryView, Settings, Status } from '../api';

const now = Date.now();
const view = window.location.hash.replace('#', '') || 'main';
const params = new URLSearchParams(window.location.search);

const status: Status = {
  exists: true,
  unlocked: params.get('mock') !== 'locked',
  quickUnlock: true,
  paused: false,
  hooksOk: true,
  recoveredFromBackup: false,
  vaultPath: 'C:\\Users\\demo\\AppData\\Roaming\\PassWriter\\vault.pwv',
};

const entries: (EntryView & { password: string })[] = [
  ['GitHub', 'emir@example.com', 'https://github.com', ['iş'], '#18181B', true, 'Gh!7vq2Lr#9xWp4Zt', true],
  ['Gmail', 'emir@example.com', 'https://mail.google.com', ['kişisel'], '#DC2626', true, 'Mavi-Deniz-42', true],
  ['Sunucu (RDP) — prod-01', 'administrator', 'rdp://10.0.0.12', ['iş', 'sunucu'], '#2563EB', false, 'P@ssw0rd', false],
  ['Banka', '12345678', 'https://bank.example', ['kişisel'], '#16A34A', false, 'P@ssw0rd', false],
  ['Steam', 'emirgamer', 'https://store.steampowered.com', ['oyun'], '#9333EA', false, 'kisa1', true],
  ['Windows yerel hesap', 'Emirhan', '', [], '', false, 'Kar.Kis.Yaz.Bahar.2026', false],
].map(([title, username, url, tags, color, favorite, password, totp], i) => ({
  id: `e${i}`,
  title: title as string,
  username: username as string,
  url: url as string,
  tags: tags as string[],
  color: color as string,
  favorite: favorite as boolean,
  defaultTemplate: i === 2 ? '{USER}{TAB}{PASS}{ENTER}' : '{PASS}',
  hasPassword: true,
  passwordLength: (password as string).length,
  hasTotp: totp as boolean,
  hasNotes: i === 0,
  created: now - (i + 1) * 86400000 * 40,
  updated: now - (i + 1) * 86400000 * (i === 3 ? 500 : 20),
  lastUsed: i < 4 ? now - i * 3600000 * 7 : 0,
  useCount: [42, 17, 9, 3, 0, 1][i],
  bindingCount: 0,
  password: password as string,
}));

const mods = (ctrl = false, alt = false, shift = false, win = false) => ({ ctrl, alt, shift, win });
let bindings: Binding[] = [
  { id: 'b1', name: 'GitHub şifresi', trigger: { kind: 'key', mods: mods(true, true), vk: 0x31 }, entryId: 'e0', template: '{PASS}', context: { process: '', title: '' }, mode: 'default', charDelayMs: null, enabled: true, created: now },
  { id: 'b2', name: 'Gmail girişi', trigger: { kind: 'mouse', mods: mods(), button: 'x2' }, entryId: 'e1', template: '{USER}{TAB}{PASS}{ENTER}', context: { process: 'chrome.exe', title: '*Gmail*' }, mode: 'default', charDelayMs: null, enabled: true, created: now },
  { id: 'b3', name: 'RDP yönetici', trigger: { kind: 'mouse', mods: mods(), button: 'x2' }, entryId: 'e2', template: '{PASS}{ENTER}', context: { process: 'mstsc.exe', title: '' }, mode: 'keys', charDelayMs: 15, enabled: true, created: now },
  { id: 'b4', name: 'Eski kısayol', trigger: { kind: 'key', mods: mods(true), vk: 0x43 }, entryId: 'e3', template: '{PASS}', context: { process: '', title: '' }, mode: 'clipboard', charDelayMs: null, enabled: false, created: now },
];

let settings: Settings = {
  autoLockMinutes: 15,
  lockOnSessionLock: true,
  lockOnSleep: true,
  clipboardClearSeconds: 20,
  defaultMode: 'unicode',
  charDelayMs: 0,
  modifierReleaseTimeoutMs: 1500,
  verifyTarget: true,
  showOsd: true,
  excludeFromCapture: true,
  quickPickTrigger: { kind: 'key', mods: mods(true, false, true), vk: 0x20 },
  pauseTrigger: { kind: 'key', mods: mods(true, true), vk: 0x13 },
  lockTrigger: null,
  keepActivityDays: 30,
  generator: { length: 20, lower: true, upper: true, digits: true, symbols: true, excludeAmbiguous: true, passphrase: false, words: 5, separator: '-' },
};

const activity: Activity[] = [
  { ts: now - 60000, entryTitle: 'GitHub', bindingName: 'GitHub şifresi', process: 'chrome.exe', windowTitle: 'Sign in to GitHub · GitHub — Google Chrome', outcome: 'typed', detail: '' },
  { ts: now - 3600000, entryTitle: 'Sunucu (RDP) — prod-01', bindingName: 'RDP yönetici', process: 'mstsc.exe', windowTitle: 'prod-01 - Uzak Masaüstü Bağlantısı', outcome: 'aborted', detail: 'Odak başka pencereye geçti, yazma durduruldu' },
  { ts: now - 7200000, entryTitle: '', bindingName: 'Kısayol', process: 'Taskmgr.exe', windowTitle: 'Görev Yöneticisi', outcome: 'failed', detail: 'Hedef yükseltilmiş (UIPI)' },
];

const withCounts = () =>
  entries.map(({ password: _p, ...e }) => ({ ...e, bindingCount: bindings.filter((b) => b.entryId === e.id).length }));

function health() {
  const counts = new Map<string, number>();
  entries.forEach((e) => counts.set(e.password, (counts.get(e.password) ?? 0) + 1));
  return entries.map((e) => {
    const bits = Math.round(e.password.length * Math.log2(70));
    const issues: string[] = [];
    if (bits < 50) issues.push('weak');
    if ((counts.get(e.password) ?? 0) > 1) issues.push('reused');
    if (now - e.updated > 365 * 86400000) issues.push('old');
    return { id: e.id, title: e.title, username: e.username, bits, issues, reusedWith: (counts.get(e.password) ?? 1) - 1, updated: e.updated };
  });
}

mockWindows(view, ...['main', 'palette', 'osd'].filter((w) => w !== view));
mockIPC(
  (cmd, args) => {
    const a = (args ?? {}) as Record<string, any>;
    switch (cmd) {
      case 'status':
        return status;
      case 'unlock':
      case 'unlock_quick':
        status.unlocked = true;
        emit('status', status);
        return;
      case 'lock':
        status.unlocked = false;
        emit('status', status);
        return;
      case 'set_paused':
        status.paused = a.paused;
        emit('status', status);
        return;
      case 'list_entries':
        return withCounts();
      case 'list_bindings':
        return bindings;
      case 'get_settings':
        return settings;
      case 'save_settings':
        settings = a.settings;
        return;
      case 'list_activity':
        return activity;
      case 'password_health':
        return health();
      case 'reveal_secret':
        return entries.find((e) => e.id === a.id)?.password ?? '';
      case 'totp_code': {
        const s = Math.floor(Date.now() / 1000);
        return { code: String((s / 30) | 0).slice(-6).padStart(6, '0'), remaining: 30 - (s % 30), period: 30 };
      }
      case 'generate_password':
        return { value: 'kX7#mQ2!vR9$wL4@pZ8&', entropyBits: 127.4 };
      case 'key_labels':
        return ['Ş', '=', 'Ö', '*', 'Ç', '.', '"', 'Ğ', ',', 'Ü', 'İ', '', '<'];
      case 'list_windows':
        return [
          { hwnd: 1, pid: 10, process: 'chrome.exe', title: 'Gmail - Google Chrome' },
          { hwnd: 2, pid: 11, process: 'mstsc.exe', title: 'prod-01 - Uzak Masaüstü Bağlantısı' },
        ];
      case 'save_binding':
        bindings = a.binding.id ? bindings.map((b) => (b.id === a.binding.id ? a.binding : b)) : [...bindings, { ...a.binding, id: `b${Date.now()}` }];
        return a.binding.id || 'new';
      case 'set_binding_enabled':
        bindings = bindings.map((b) => (b.id === a.id ? { ...b, enabled: a.enabled } : b));
        return;
      case 'get_autostart':
        return true;
      default:
        return null;
    }
  },
  { shouldMockEvents: true },
);

// Wait until the views have registered their listeners.
if (view === 'palette') setTimeout(() => emit('palette-open', { hwnd: 1, pid: 10, process: 'chrome.exe', title: 'Sign in to GitHub · GitHub — Google Chrome' }), 1000);
if (view === 'osd') setTimeout(() => emit('osd', { kind: params.get('kind') ?? 'success', title: 'Yazıldı', message: 'GitHub → chrome.exe' }), 1000);

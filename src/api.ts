import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';

export interface Status {
  exists: boolean;
  unlocked: boolean;
  quickUnlock: boolean;
  paused: boolean;
  hooksOk: boolean;
  recoveredFromBackup: boolean;
  vaultPath: string;
}

export interface Mods {
  ctrl: boolean;
  alt: boolean;
  shift: boolean;
  win: boolean;
}

export type MouseButton = 'left' | 'right' | 'middle' | 'x1' | 'x2' | 'wheelUp' | 'wheelDown';

export type Trigger = { kind: 'key'; mods: Mods; vk: number } | { kind: 'mouse'; mods: Mods; button: MouseButton };

export type OutputMode = 'default' | 'unicode' | 'keys' | 'clipboard';

export interface EntryView {
  id: string;
  title: string;
  username: string;
  url: string;
  tags: string[];
  color: string;
  favorite: boolean;
  defaultTemplate: string;
  hasPassword: boolean;
  passwordLength: number;
  hasTotp: boolean;
  hasNotes: boolean;
  created: number;
  updated: number;
  lastUsed: number;
  useCount: number;
  bindingCount: number;
}

export interface EntryInput {
  id?: string;
  title: string;
  username: string;
  password?: string | null;
  url: string;
  notes?: string | null;
  totp?: string | null;
  tags: string[];
  color: string;
  favorite: boolean;
  defaultTemplate: string;
}

export interface ContextRule {
  process: string;
  title: string;
}

export interface Binding {
  id: string;
  name: string;
  trigger: Trigger | null;
  entryId: string;
  template: string;
  context: ContextRule;
  mode: OutputMode;
  charDelayMs: number | null;
  enabled: boolean;
  created: number;
}

export interface GeneratorOptions {
  length: number;
  lower: boolean;
  upper: boolean;
  digits: boolean;
  symbols: boolean;
  excludeAmbiguous: boolean;
  passphrase: boolean;
  words: number;
  separator: string;
}

export interface Settings {
  autoLockMinutes: number;
  lockOnSessionLock: boolean;
  lockOnSleep: boolean;
  clipboardClearSeconds: number;
  defaultMode: OutputMode;
  charDelayMs: number;
  modifierReleaseTimeoutMs: number;
  verifyTarget: boolean;
  showOsd: boolean;
  excludeFromCapture: boolean;
  quickPickTrigger: Trigger | null;
  pauseTrigger: Trigger | null;
  lockTrigger: Trigger | null;
  keepActivityDays: number;
  generator: GeneratorOptions;
}

export interface Activity {
  ts: number;
  entryTitle: string;
  bindingName: string;
  process: string;
  windowTitle: string;
  outcome: 'typed' | 'aborted' | 'failed' | 'copied';
  detail: string;
}

export interface WindowInfo {
  hwnd: number;
  pid: number;
  process: string;
  title: string;
}

export interface TotpCode {
  code: string;
  remaining: number;
  period: number;
}

export interface ImportReport {
  added: number;
  updated: number;
  skipped: number;
  bindings: number;
}

export type HealthIssue = 'weak' | 'common' | 'reused' | 'old' | 'empty';

export interface HealthItem {
  id: string;
  title: string;
  username: string;
  bits: number;
  issues: HealthIssue[];
  reusedWith: number;
  updated: number;
}

export interface Osd {
  kind: 'success' | 'warning' | 'error' | 'info';
  title: string;
  message: string;
}

export const api = {
  status: () => invoke<Status>('status'),
  createVault: (password: string) => invoke<void>('create_vault', { password }),
  unlock: (password: string) => invoke<void>('unlock', { password }),
  unlockQuick: () => invoke<void>('unlock_quick'),
  lock: () => invoke<void>('lock'),
  changeMaster: (old: string, next: string) => invoke<void>('change_master', { old, new: next }),
  setQuickUnlock: (enabled: boolean) => invoke<void>('set_quick_unlock', { enabled }),

  listEntries: () => invoke<EntryView[]>('list_entries'),
  saveEntry: (input: EntryInput) => invoke<string>('save_entry', { input }),
  deleteEntry: (id: string) => invoke<number>('delete_entry', { id }),
  reveal: (id: string, field: 'password' | 'notes' | 'totp') => invoke<string>('reveal_secret', { id, field }),
  totp: (id: string) => invoke<TotpCode | null>('totp_code', { id }),
  copyField: (id: string, field: 'password' | 'username' | 'url' | 'totp') => invoke<void>('copy_field', { id, field }),
  copyText: (text: string) => invoke<void>('copy_text', { text }),

  listBindings: () => invoke<Binding[]>('list_bindings'),
  saveBinding: (binding: Binding) => invoke<string>('save_binding', { binding }),
  deleteBinding: (id: string) => invoke<void>('delete_binding', { id }),
  setBindingEnabled: (id: string, enabled: boolean) => invoke<void>('set_binding_enabled', { id, enabled }),
  testBinding: (id: string, delayMs: number) => invoke<void>('test_binding', { id, delayMs }),
  validateTemplate: (template: string) => invoke<void>('validate_template', { template }),
  startRecording: () => invoke<void>('start_recording'),
  stopRecording: () => invoke<void>('stop_recording'),

  getSettings: () => invoke<Settings>('get_settings'),
  saveSettings: (settings: Settings) => invoke<void>('save_settings', { settings }),
  generate: (options: GeneratorOptions) => invoke<{ value: string; entropyBits: number }>('generate_password', { options }),
  listWindows: () => invoke<WindowInfo[]>('list_windows'),
  keyLabels: (vks: number[]) => invoke<string[]>('key_labels', { vks }),
  passwordHealth: () => invoke<HealthItem[]>('password_health'),
  listActivity: () => invoke<Activity[]>('list_activity'),
  clearActivity: () => invoke<void>('clear_activity'),
  setPaused: (paused: boolean) => invoke<void>('set_paused', { paused }),
  checkHooks: () => invoke<boolean>('check_hooks'),
  getAutostart: () => invoke<boolean>('get_autostart'),
  setAutostart: (enabled: boolean) => invoke<void>('set_autostart', { enabled }),

  paletteType: (entryId: string, template: string) => invoke<void>('palette_type', { entryId, template }),
  paletteCopy: (entryId: string, field: 'password' | 'username' | 'totp') => invoke<void>('palette_copy', { entryId, field }),
  hidePalette: () => invoke<void>('hide_palette'),

  exportBackup: (password: string) => invoke<string | null>('export_backup', { password }),
  pickFile: (kind: 'csv' | 'backup') => invoke<string | null>('pick_file', { kind }),
  importBackup: (path: string, password: string) => invoke<ImportReport>('import_backup', { path, password }),
  importCsv: (path: string) => invoke<ImportReport>('import_csv', { path }),
};

export function on<T>(event: string, cb: (payload: T) => void): () => void {
  let un: UnlistenFn | undefined;
  let disposed = false;
  listen<T>(event, (e) => cb(e.payload)).then((f) => {
    if (disposed) f();
    else un = f;
  });
  return () => {
    disposed = true;
    un?.();
  };
}

export function errText(e: unknown): string {
  return typeof e === 'string' ? e : e instanceof Error ? e.message : JSON.stringify(e);
}

import type { Binding, Mods, Trigger } from '../api';

const VK_NAMES: Record<number, string> = {
  0x08: 'Backspace', 0x09: 'Tab', 0x0d: 'Enter', 0x13: 'Pause', 0x14: 'CapsLock', 0x1b: 'Esc', 0x20: 'Space',
  0x21: 'PgUp', 0x22: 'PgDn', 0x23: 'End', 0x24: 'Home', 0x25: '←', 0x26: '↑', 0x27: '→', 0x28: '↓',
  0x2c: 'PrtSc', 0x2d: 'Insert', 0x2e: 'Delete', 0x5d: 'Menu', 0x90: 'NumLock', 0x91: 'ScrollLock',
  0x6a: 'Num *', 0x6b: 'Num +', 0x6d: 'Num -', 0x6e: 'Num .', 0x6f: 'Num /',
  0xad: 'Sessiz', 0xae: 'Ses -', 0xaf: 'Ses +', 0xb0: 'Sonraki', 0xb1: 'Önceki', 0xb2: 'Durdur', 0xb3: 'Oynat',
};

/** Layout-specific labels for OEM keys (Ş, Ğ, Ü, İ, Ö, Ç... on Turkish Q), filled from Windows. */
const OEM_LABELS: Record<number, string> = {};
export const OEM_VKS = [0xba, 0xbb, 0xbc, 0xbd, 0xbe, 0xbf, 0xc0, 0xdb, 0xdc, 0xdd, 0xde, 0xdf, 0xe2];
export function setOemLabels(labels: string[]) {
  OEM_VKS.forEach((vk, i) => {
    if (labels[i]) OEM_LABELS[vk] = labels[i].toLocaleUpperCase('tr-TR');
  });
}

export function vkName(vk: number): string {
  if (VK_NAMES[vk]) return VK_NAMES[vk];
  if (OEM_LABELS[vk]) return OEM_LABELS[vk];
  if ((vk >= 0x30 && vk <= 0x39) || (vk >= 0x41 && vk <= 0x5a)) return String.fromCharCode(vk);
  if (vk >= 0x60 && vk <= 0x69) return `Num ${vk - 0x60}`;
  if (vk >= 0x70 && vk <= 0x87) return `F${vk - 0x6f}`;
  return `VK ${vk.toString(16).toUpperCase()}`;
}

const MOUSE_NAMES = {
  left: 'Sol tık',
  right: 'Sağ tık',
  middle: 'Orta tık',
  x1: 'Mouse Geri (X1)',
  x2: 'Mouse İleri (X2)',
  wheelUp: 'Tekerlek ↑',
  wheelDown: 'Tekerlek ↓',
} as const;

export function triggerParts(t: Trigger): string[] {
  const parts: string[] = [];
  if (t.mods.ctrl) parts.push('Ctrl');
  if (t.mods.alt) parts.push('Alt');
  if (t.mods.shift) parts.push('Shift');
  if (t.mods.win) parts.push('Win');
  parts.push(t.kind === 'key' ? vkName(t.vk) : MOUSE_NAMES[t.button]);
  return parts;
}

export function triggerText(t: Trigger | null | undefined): string {
  return t ? triggerParts(t).join(' + ') : 'Atanmadı';
}

export function sameTrigger(a: Trigger | null, b: Trigger | null): boolean {
  if (!a || !b || a.kind !== b.kind) return false;
  const m = (x: Mods, y: Mods) => x.ctrl === y.ctrl && x.alt === y.alt && x.shift === y.shift && x.win === y.win;
  if (!m(a.mods, b.mods)) return false;
  return a.kind === 'key' ? a.vk === (b as typeof a).vk : a.button === (b as typeof a).button;
}

/** Common system shortcuts a password binding should not take over. */
const SYSTEM: Array<{ mods: Partial<Mods>; vk: number; label: string }> = [
  { mods: { ctrl: true }, vk: 0x43, label: 'Kopyala' },
  { mods: { ctrl: true }, vk: 0x56, label: 'Yapıştır' },
  { mods: { ctrl: true }, vk: 0x58, label: 'Kes' },
  { mods: { ctrl: true }, vk: 0x5a, label: 'Geri al' },
  { mods: { ctrl: true }, vk: 0x41, label: 'Tümünü seç' },
  { mods: { ctrl: true }, vk: 0x53, label: 'Kaydet' },
  { mods: { alt: true }, vk: 0x09, label: 'Pencere değiştir' },
  { mods: { alt: true }, vk: 0x73, label: 'Pencereyi kapat' },
  { mods: { ctrl: true, alt: true }, vk: 0x2e, label: 'Güvenlik ekranı' },
  { mods: { win: true }, vk: 0x4c, label: 'Windows kilidi' },
  { mods: { win: true }, vk: 0x44, label: 'Masaüstünü göster' },
];

export function systemConflict(t: Trigger | null): string | null {
  if (!t || t.kind !== 'key') {
    if (t?.kind === 'mouse' && (t.button === 'left' || t.button === 'right') && !(t.mods.ctrl || t.mods.alt || t.mods.shift || t.mods.win))
      return 'Değiştiricisiz sol/sağ tık kullanılamaz';
    return null;
  }
  const hit = SYSTEM.find(
    (s) =>
      s.vk === t.vk &&
      !!s.mods.ctrl === t.mods.ctrl &&
      !!s.mods.alt === t.mods.alt &&
      !!s.mods.shift === t.mods.shift &&
      !!s.mods.win === t.mods.win,
  );
  if (hit) return `Windows kısayolu ile çakışıyor: ${hit.label}`;
  if (!t.mods.ctrl && !t.mods.alt && !t.mods.win && !(t.vk >= 0x70 && t.vk <= 0x87) && t.vk !== 0x13)
    return 'Değiştiricisiz tuş, normal yazarken tetiklenir';
  return null;
}

/** Bindings that would fire in the same context with the same trigger. */
export function bindingConflicts(b: Binding, all: Binding[]): Binding[] {
  return all.filter(
    (o) =>
      o.id !== b.id &&
      o.enabled &&
      sameTrigger(o.trigger, b.trigger) &&
      o.context.process.trim().toLowerCase() === b.context.process.trim().toLowerCase() &&
      o.context.title.trim().toLowerCase() === b.context.title.trim().toLowerCase(),
  );
}

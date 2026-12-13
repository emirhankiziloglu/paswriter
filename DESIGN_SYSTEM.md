# PassWriter design system

Material UI 9 behaviour with the Material × Watermelon surface (see `src/theme.ts`).

## Tokens
- Ink primary: `#18181B` light / `#FAFAFA` dark. Brand accent `#2563EB` only for small emphasis.
- Surfaces: frame `#FAFAFA`, canvas `#F4F4F5`, paper `#FFFFFF`, muted `#F7F7F8` (dark: `#0C0C0E`, `#121215`, `#18181C`, `#1F1F24`).
- Lines: `#E4E4E7` / strong `#D4D4D8` (dark `#2A2A30` / `#3A3A42`).
- Radii: controls 10, menus 12, cards/dialogs/sheets 16, workspace 20, pills full.
- Font: Segoe UI Variable (native Windows), Cascadia Mono for secrets/templates (`.mono`).

## Layout
- Shell: light sidebar (232px) with boxed nav icons, inset rounded workspace on the frame colour.
- Page header: h4 extrabold title, muted one-line description, one filled primary action.
- Records (Kayıtlar, Kısayollar, Etkinlik) are tables inside one card; editing happens in a right sheet (entries) or dialog (shortcuts).
- Settings: two columns of section cards with switch rows.

## Components
- `Keycaps`: shortcut display, kbd-style caps with a mouse icon for mouse triggers.
- `TriggerField`: record a shortcut through the global hooks; shows system/duplicate conflicts.
- `SecretField`: password input with reveal; secrets are fetched from Rust only on reveal.
- `StatusBadge`: dot + label (Yazıldı / Durduruldu / Başarısız).
- Palette & OSD windows: transparent frameless windows with one rounded paper surface.

## Language
Turkish UI copy, sentence case, no uppercase buttons, no exclamation marks.

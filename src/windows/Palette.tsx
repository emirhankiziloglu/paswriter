import { useEffect, useMemo, useRef, useState } from 'react';
import { Box, GlobalStyles, InputBase, Typography } from '@mui/material';
import SearchRounded from '@mui/icons-material/SearchRounded';
import StarRounded from '@mui/icons-material/StarRounded';
import { api, errText, on, type EntryView, type WindowInfo } from '../api';
import { Keycap } from '../ui/Keycaps';
import { ColorDot } from '../ui/common';
import { shadow } from '../theme';

const ACTIONS = [
  { keys: ['Enter'], label: 'Yaz', tpl: '' },
  { keys: ['Shift', 'Enter'], label: 'Giriş yap', tpl: '{USER}{TAB}{PASS}{ENTER}' },
  { keys: ['Alt', 'U'], label: 'Kullanıcı', tpl: '{USER}' },
  { keys: ['Alt', 'T'], label: '2FA', tpl: '{TOTP}' },
  { keys: ['Ctrl', 'C'], label: 'Kopyala', tpl: null },
];

export default function Palette() {
  const [entries, setEntries] = useState<EntryView[]>([]);
  const [q, setQ] = useState('');
  const [sel, setSel] = useState(0);
  const [target, setTarget] = useState<WindowInfo | null>(null);
  const [error, setError] = useState('');
  const input = useRef<HTMLInputElement>(null);
  // One action per opening: repeated Enter presses must not queue several typing jobs.
  const fired = useRef(false);
  const listRef = useRef<HTMLDivElement>(null);

  const refresh = () =>
    api
      .listEntries()
      .then(setEntries)
      .catch(() => setEntries([]));

  useEffect(() => {
    refresh();
    return on<WindowInfo>('palette-open', (w) => {
      fired.current = false;
      setTarget(w);
      setQ('');
      setSel(0);
      setError('');
      refresh();
      setTimeout(() => input.current?.focus(), 30);
    });
  }, []);

  const rows = useMemo(() => {
    const n = q.trim().toLocaleLowerCase('tr-TR');
    const hint = (target?.title + ' ' + target?.process).toLocaleLowerCase('tr-TR');
    return entries
      .filter((e) => !n || [e.title, e.username, e.url, ...e.tags].some((f) => f.toLocaleLowerCase('tr-TR').includes(n)))
      .map((e) => {
        // Rank entries whose title/url appears in the target window first.
        const host = e.url.replace(/^\w+:\/\//, '').split('/')[0].replace(/^www\./, '').toLocaleLowerCase('tr-TR');
        const ctx = (host && hint.includes(host.split('.')[0])) || (e.title && hint.includes(e.title.toLocaleLowerCase('tr-TR'))) ? 1 : 0;
        return { e, score: ctx * 1000 + (e.favorite ? 500 : 0) + Math.min(e.useCount, 400) };
      })
      .sort((a, b) => b.score - a.score || a.e.title.localeCompare(b.e.title, 'tr'))
      .map((r) => r.e);
  }, [entries, q, target]);

  useEffect(() => {
    listRef.current?.querySelector(`[data-idx="${sel}"]`)?.scrollIntoView({ block: 'nearest' });
  }, [sel]);

  const act = async (tpl: string | null, e = rows[sel]) => {
    if (!e || fired.current) return;
    fired.current = true;
    try {
      if (tpl === null) await api.paletteCopy(e.id, 'password');
      else await api.paletteType(e.id, tpl);
    } catch (err) {
      // Nothing was typed: allow another try.
      fired.current = false;
      setError(errText(err));
    }
  };

  const onKey = (ev: React.KeyboardEvent) => {
    if (ev.key === 'Escape') {
      ev.preventDefault();
      api.hidePalette();
    } else if (ev.key === 'ArrowDown') {
      ev.preventDefault();
      setSel((s) => Math.min(rows.length - 1, s + 1));
    } else if (ev.key === 'ArrowUp') {
      ev.preventDefault();
      setSel((s) => Math.max(0, s - 1));
    } else if (ev.key === 'Enter') {
      ev.preventDefault();
      act(ev.shiftKey ? '{USER}{TAB}{PASS}{ENTER}' : '');
    } else if (ev.altKey && ev.key.toLowerCase() === 'u') {
      ev.preventDefault();
      act('{USER}');
    } else if (ev.altKey && ev.key.toLowerCase() === 't') {
      ev.preventDefault();
      act('{TOTP}');
    } else if (ev.ctrlKey && ev.key.toLowerCase() === 'c' && !window.getSelection()?.toString()) {
      ev.preventDefault();
      act(null);
    }
  };

  return (
    <>
      <GlobalStyles styles={{ 'html, body, #root': { background: 'transparent !important', height: '100%', overflow: 'hidden' } }} />
      <Box sx={{ height: '100%', p: '10px' }} onKeyDown={onKey}>
        <Box
          sx={(t) => ({
            height: '100%',
            display: 'flex',
            flexDirection: 'column',
            borderRadius: '16px',
            bgcolor: 'background.paper',
            border: `1px solid ${t.vars!.palette.line.strong}`,
            boxShadow: shadow.menu,
            overflow: 'hidden',
          })}
        >
          <Box data-tauri-drag-region sx={{ display: 'flex', alignItems: 'center', gap: 1.5, px: 2, pt: 1.75, pb: 1.25 }}>
            <SearchRounded sx={{ color: 'text.secondary' }} />
            <InputBase
              inputRef={input}
              autoFocus
              fullWidth
              placeholder="Kayıt ara…"
              value={q}
              onChange={(e) => {
                setQ(e.target.value);
                setSel(0);
              }}
              sx={{ fontSize: 17, fontWeight: 500 }}
              slotProps={{ input: { spellCheck: false, 'aria-label': 'Kayıt ara' } }}
            />
          </Box>
          {target && (
            <Typography variant="caption" color="text.secondary" noWrap sx={{ px: 2, pb: 1 }} data-tauri-drag-region>
              Hedef: <b>{target.process || 'bilinmiyor'}</b> {target.title && `— ${target.title}`}
            </Typography>
          )}
          <Box sx={(t) => ({ borderTop: `1px solid ${t.vars!.palette.line.main}` })} />
          <Box ref={listRef} sx={{ flex: 1, overflow: 'auto', p: 0.75 }} role="listbox" aria-label="Kayıtlar">
            {rows.map((e, i) => (
              <Box
                key={e.id}
                data-idx={i}
                role="option"
                aria-selected={i === sel}
                onMouseMove={() => setSel(i)}
                onClick={() => act('', e)}
                sx={{
                  display: 'flex',
                  alignItems: 'center',
                  gap: 1.5,
                  px: 1.5,
                  py: 1,
                  borderRadius: '10px',
                  cursor: 'pointer',
                  bgcolor: i === sel ? 'background.muted' : 'transparent',
                }}
              >
                <ColorDot color={e.color} />
                <Box sx={{ flex: 1, minWidth: 0 }}>
                  <Typography sx={{ fontWeight: 600, fontSize: 14, display: 'flex', alignItems: 'center', gap: 0.5 }} noWrap>
                    {e.title}
                    {e.favorite && <StarRounded sx={{ fontSize: 14, color: 'warning.main' }} />}
                  </Typography>
                  <Typography variant="body2" color="text.secondary" noWrap>
                    {e.username || e.url || '—'}
                  </Typography>
                </Box>
                {e.hasTotp && (
                  <Typography variant="caption" color="text.secondary">
                    2FA
                  </Typography>
                )}
              </Box>
            ))}
            {rows.length === 0 && (
              <Typography color="text.secondary" sx={{ p: 3, textAlign: 'center' }}>
                {entries.length ? 'Eşleşen kayıt yok' : 'Kasa kilitli veya boş'}
              </Typography>
            )}
          </Box>
          {error && (
            <Typography variant="body2" color="error.main" sx={{ px: 2, pb: 1 }}>
              {error}
            </Typography>
          )}
          <Box
            sx={(t) => ({
              display: 'flex',
              flexWrap: 'wrap',
              gap: 1.5,
              px: 2,
              py: 1.25,
              borderTop: `1px solid ${t.vars!.palette.line.main}`,
              bgcolor: 'background.muted',
            })}
          >
            {ACTIONS.map((a) => (
              <Box key={a.label} sx={{ display: 'flex', alignItems: 'center', gap: 0.5 }}>
                {a.keys.map((k) => (
                  <Keycap key={k} dense>
                    {k}
                  </Keycap>
                ))}
                <Typography variant="caption" color="text.secondary" sx={{ ml: 0.25 }}>
                  {a.label}
                </Typography>
              </Box>
            ))}
          </Box>
        </Box>
      </Box>
    </>
  );
}

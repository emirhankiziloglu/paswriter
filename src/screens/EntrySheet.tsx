import { useState } from 'react';
import {
  Alert,
  Autocomplete,
  Box,
  Button,
  Dialog,
  DialogActions,
  DialogContent,
  DialogContentText,
  DialogTitle,
  Divider,
  Drawer,
  IconButton,
  InputAdornment,
  MenuItem,
  Stack,
  TextField,
  Tooltip,
  Typography,
} from '@mui/material';
import CloseRounded from '@mui/icons-material/CloseRounded';
import AutorenewRounded from '@mui/icons-material/AutorenewRounded';
import KeyboardRounded from '@mui/icons-material/KeyboardRounded';
import { api, errText, type EntryView } from '../api';
import { useNotify } from '../ui/Notifier';
import { ColorDot, ENTRY_COLORS, SecretField, Strength, SwitchRow } from '../ui/common';
import type { VaultCtx } from './Shell';
import { BindingDialog, newBinding } from './Bindings';
import TotpBadge from '../ui/TotpBadge';

export const TEMPLATE_PRESETS = [
  { value: '{PASS}', label: 'Sadece şifre' },
  { value: '{PASS}{ENTER}', label: 'Şifre + Enter' },
  { value: '{USER}{TAB}{PASS}', label: 'Kullanıcı adı + Tab + şifre' },
  { value: '{USER}{TAB}{PASS}{ENTER}', label: 'Kullanıcı adı + Tab + şifre + Enter' },
  { value: '{USER}', label: 'Sadece kullanıcı adı' },
  { value: '{TOTP}', label: 'Doğrulama kodu (TOTP)' },
  { value: '{TOTP}{ENTER}', label: 'Doğrulama kodu + Enter' },
];

interface Props {
  open: boolean;
  entry: EntryView | null;
  ctx: VaultCtx;
  onClose: () => void;
}

export default function EntrySheet({ open, entry, ctx, onClose }: Props) {
  const notify = useNotify();
  const [title, setTitle] = useState(entry?.title ?? '');
  const [username, setUsername] = useState(entry?.username ?? '');
  const [url, setUrl] = useState(entry?.url ?? '');
  const [tags, setTags] = useState<string[]>(entry?.tags ?? []);
  const [color, setColor] = useState(entry?.color ?? '');
  const [favorite, setFavorite] = useState(entry?.favorite ?? false);
  const [tpl, setTpl] = useState(entry?.defaultTemplate || '{PASS}');
  // Secret fields: null = untouched (kept as is on save), string = new value.
  const [password, setPassword] = useState<string | null>(entry ? null : '');
  const [totp, setTotp] = useState<string | null>(entry ? null : '');
  const [notes, setNotes] = useState<string | null>(entry ? null : '');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const [confirmDelete, setConfirmDelete] = useState(false);
  const [bindingFor, setBindingFor] = useState<string | null>(null);

  const allTags = [...new Set(ctx.entries.flatMap((e) => e.tags))];

  const reveal = async (field: 'password' | 'totp' | 'notes') => {
    if (!entry) return;
    const v = await api.reveal(entry.id, field);
    if (field === 'password') setPassword((p) => p ?? v);
    if (field === 'totp') setTotp((p) => p ?? v);
    if (field === 'notes') setNotes((p) => p ?? v);
  };

  const generate = async () => {
    const opts = ctx.settings?.generator;
    if (!opts) return;
    const g = await api.generate(opts);
    setPassword(g.value);
  };

  const save = async (thenBind = false) => {
    setBusy(true);
    setError('');
    try {
      const id = await api.saveEntry({
        id: entry?.id,
        title,
        username,
        password,
        url,
        totp,
        notes,
        tags,
        color,
        favorite,
        defaultTemplate: tpl,
      });
      await ctx.reload();
      notify(entry ? 'Kayıt güncellendi' : 'Kayıt eklendi');
      if (thenBind) setBindingFor(id);
      else onClose();
    } catch (e) {
      setError(errText(e));
    } finally {
      setBusy(false);
    }
  };

  const remove = async () => {
    if (!entry) return;
    try {
      const n = await api.deleteEntry(entry.id);
      await ctx.reload();
      notify(n ? `Kayıt ve ${n} kısayolu silindi` : 'Kayıt silindi');
      onClose();
    } catch (e) {
      notify(errText(e), 'error');
    }
  };

  const presetMatch = TEMPLATE_PRESETS.some((p) => p.value === tpl);

  return (
    <Drawer
      anchor="right"
      open={open}
      onClose={onClose}
      slotProps={{ paper: { sx: { width: 540, maxWidth: '100vw', borderRadius: '16px 0 0 16px', display: 'flex' } } }}
    >
      <Box sx={{ display: 'flex', alignItems: 'center', px: 3, py: 2 }}>
        <Typography variant="h6" sx={{ flex: 1 }}>
          {entry ? 'Kaydı düzenle' : 'Yeni kayıt'}
        </Typography>
        <IconButton aria-label="Kapat" onClick={onClose}>
          <CloseRounded />
        </IconButton>
      </Box>
      <Divider />
      <Box sx={{ flex: 1, overflow: 'auto', px: 3, py: 2.5 }}>
        <Stack spacing={2.25}>
          <TextField label="Başlık" value={title} onChange={(e) => setTitle(e.target.value)} autoFocus={!entry} required />
          <TextField
            label="Kullanıcı adı / e-posta"
            value={username}
            onChange={(e) => setUsername(e.target.value)}
            slotProps={{ htmlInput: { spellCheck: false, autoComplete: 'off' } }}
          />
          <Box>
            <SecretField
              label="Şifre"
              value={password ?? ''}
              placeholder={entry?.hasPassword ? `•••••••• (${entry.passwordLength} karakter, değiştirmek için yazın)` : ''}
              onChange={(e) => setPassword(e.target.value)}
              onReveal={() => reveal('password')}
              slotProps={{
                input: {
                  startAdornment: (
                    <InputAdornment position="start">
                      <Tooltip title="Güçlü şifre üret">
                        <IconButton size="small" edge="start" aria-label="Şifre üret" onClick={generate}>
                          <AutorenewRounded fontSize="small" />
                        </IconButton>
                      </Tooltip>
                    </InputAdornment>
                  ),
                },
              }}
            />
            {password !== null && password !== '' && (
              <Box sx={{ mt: 1 }}>
                <Strength value={password} />
              </Box>
            )}
          </Box>
          <TextField label="Web adresi" value={url} onChange={(e) => setUrl(e.target.value)} placeholder="https://" />
          <Box>
            <SecretField
              label="TOTP anahtarı (2FA)"
              value={totp ?? ''}
              placeholder={entry?.hasTotp ? '•••••••• (kayıtlı)' : 'Base32 anahtar veya otpauth:// adresi'}
              onChange={(e) => setTotp(e.target.value)}
              onReveal={() => reveal('totp')}
            />
            {entry?.hasTotp && totp === null && (
              <Box sx={{ mt: 1, display: 'flex', alignItems: 'center', gap: 1 }}>
                <Typography variant="body2" color="text.secondary">
                  Şu anki kod:
                </Typography>
                <TotpBadge id={entry.id} />
              </Box>
            )}
          </Box>
          <Autocomplete
            multiple
            freeSolo
            options={allTags}
            value={tags}
            onChange={(_, v) => setTags(v as string[])}
            renderInput={(p) => <TextField {...p} label="Etiketler" placeholder="Yazıp Enter'a basın" />}
          />
          <Box>
            <Typography variant="subtitle2" sx={{ mb: 1 }}>
              Renk
            </Typography>
            <Box sx={{ display: 'flex', gap: 1 }}>
              {ENTRY_COLORS.map((c) => (
                <Tooltip key={c || 'none'} title={c ? c : 'Renk yok'}>
                  <IconButton
                    size="small"
                    aria-label={c ? `Renk ${c}` : 'Renk yok'}
                    onClick={() => setColor(c)}
                    sx={(t) => ({ outline: color === c ? `2px solid ${t.vars!.palette.primary.main}` : 'none', outlineOffset: 1 })}
                  >
                    <ColorDot color={c} size={16} />
                  </IconButton>
                </Tooltip>
              ))}
            </Box>
          </Box>
          <TextField
            select
            label="Hızlı seçimde yazılacak"
            value={presetMatch ? tpl : '__custom'}
            onChange={(e) => setTpl(e.target.value === '__custom' ? tpl : e.target.value)}
            helperText="Hızlı seçim penceresinde Enter'a basınca bu sıra yazılır."
          >
            {TEMPLATE_PRESETS.map((p) => (
              <MenuItem key={p.value} value={p.value}>
                {p.label}
              </MenuItem>
            ))}
            <MenuItem value="__custom">Özel şablon…</MenuItem>
          </TextField>
          {!presetMatch && (
            <TextField label="Özel şablon" value={tpl} onChange={(e) => setTpl(e.target.value)} slotProps={{ htmlInput: { className: 'mono' } }} />
          )}
          <SecretField
            label="Notlar"
            multiline
            minRows={3}
            value={notes ?? ''}
            placeholder={entry?.hasNotes ? '•••••••• (kayıtlı, görmek için göz simgesi)' : ''}
            onChange={(e) => setNotes(e.target.value)}
            onReveal={() => reveal('notes')}
          />
          <SwitchRow label="Favori" description="Listede ve hızlı seçimde üstte gösterilir." checked={favorite} onChange={setFavorite} />
          {error && <Alert severity="error">{error}</Alert>}
        </Stack>
      </Box>
      <Divider />
      <Box sx={{ display: 'flex', gap: 1, px: 3, py: 2, alignItems: 'center' }}>
        {entry && (
          <Button color="error" onClick={() => setConfirmDelete(true)}>
            Sil
          </Button>
        )}
        <Box sx={{ flex: 1 }} />
        <Button variant="outlined" startIcon={<KeyboardRounded />} onClick={() => save(true)} disabled={busy || !title.trim()}>
          Kaydet ve kısayol ata
        </Button>
        <Button variant="contained" onClick={() => save(false)} disabled={busy || !title.trim()}>
          Kaydet
        </Button>
      </Box>

      <Dialog open={confirmDelete} onClose={() => setConfirmDelete(false)}>
        <DialogTitle>“{entry?.title}” silinsin mi?</DialogTitle>
        <DialogContent>
          <DialogContentText>
            Bu işlem geri alınamaz.
            {entry?.bindingCount ? ` Bu kayda bağlı ${entry.bindingCount} kısayol da silinecek.` : ''}
          </DialogContentText>
        </DialogContent>
        <DialogActions>
          <Button autoFocus onClick={() => setConfirmDelete(false)}>
            Vazgeç
          </Button>
          <Button color="error" variant="contained" onClick={remove}>
            Sil
          </Button>
        </DialogActions>
      </Dialog>

      {bindingFor && (
        <BindingDialog
          initial={{ ...newBinding(), entryId: bindingFor, name: title, template: tpl }}
          ctx={ctx}
          onClose={() => {
            setBindingFor(null);
            onClose();
          }}
        />
      )}
    </Drawer>
  );
}

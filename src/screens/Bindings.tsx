import { useEffect, useMemo, useState } from 'react';
import {
  Alert,
  Autocomplete,
  Box,
  Button,
  Card,
  Chip,
  Dialog,
  DialogActions,
  DialogContent,
  DialogTitle,
  Grid,
  IconButton,
  Menu,
  MenuItem,
  Stack,
  Switch,
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableRow,
  TextField,
  Tooltip,
  Typography,
} from '@mui/material';
import AddRounded from '@mui/icons-material/AddRounded';
import PlayArrowRounded from '@mui/icons-material/PlayArrowRounded';
import MoreVertRounded from '@mui/icons-material/MoreVertRounded';
import KeyboardRounded from '@mui/icons-material/KeyboardRounded';
import WarningAmberRounded from '@mui/icons-material/WarningAmberRounded';
import { api, errText, type Binding, type OutputMode, type WindowInfo } from '../api';
import { bindingConflicts, systemConflict, triggerText } from '../lib/keys';
import { useNotify } from '../ui/Notifier';
import Keycaps from '../ui/Keycaps';
import TriggerField from '../ui/TriggerField';
import { PageHeader, SwitchRow } from '../ui/common';
import type { VaultCtx } from './Shell';
import { TEMPLATE_PRESETS } from './EntrySheet';

export function newBinding(): Binding {
  return {
    id: '',
    name: '',
    trigger: null,
    entryId: '',
    template: '{PASS}',
    context: { process: '', title: '' },
    mode: 'default',
    charDelayMs: null,
    enabled: true,
    created: 0,
  };
}

const MODES: { value: OutputMode; label: string; help: string }[] = [
  { value: 'default', label: 'Varsayılan', help: 'Ayarlardaki genel yöntem kullanılır.' },
  { value: 'unicode', label: 'Unicode', help: 'Klavye düzeninden bağımsız; çoğu uygulama için en güvenilir yöntem.' },
  { value: 'keys', label: 'Tuş vuruşu', help: 'Gerçek tuşlar gibi gönderilir; oyunlar, uzak masaüstü ve eski uygulamalar için.' },
  { value: 'clipboard', label: 'Pano + yapıştır', help: 'Ctrl+V ile yapıştırır, eski pano geri yüklenir. Pano geçmişine girmez.' },
];

const TOKENS = ['{USER}', '{PASS}', '{TOTP}', '{TAB}', '{ENTER}', '{DELAY 300}', '{CLEARFIELD}', '{TITLE}', '{URL}', '{DATE}'];

export default function Bindings({ ctx }: { ctx: VaultCtx }) {
  const [editing, setEditing] = useState<Binding | null>(null);
  const [menu, setMenu] = useState<{ el: HTMLElement; b: Binding } | null>(null);
  const [testing, setTesting] = useState<{ id: string; left: number } | null>(null);
  const notify = useNotify();
  const entryTitle = (id: string) => ctx.entries.find((e) => e.id === id)?.title;

  const rows = useMemo(
    () => [...ctx.bindings].sort((a, b) => Number(b.enabled) - Number(a.enabled) || a.name.localeCompare(b.name, 'tr')),
    [ctx.bindings],
  );

  useEffect(() => {
    if (!testing) return;
    if (testing.left <= 0) {
      setTesting(null);
      return;
    }
    const t = setTimeout(() => setTesting((s) => s && { ...s, left: s.left - 1 }), 1000);
    return () => clearTimeout(t);
  }, [testing]);

  const toggle = async (b: Binding, enabled: boolean) => {
    try {
      await api.setBindingEnabled(b.id, enabled);
      await ctx.reload();
    } catch (e) {
      notify(errText(e), 'error');
    }
  };

  const test = async (b: Binding) => {
    await api.testBinding(b.id, 3000);
    setTesting({ id: b.id, left: 3 });
    notify('3 saniye içinde yazılacağı alana tıklayın', 'info');
  };

  const remove = async (b: Binding) => {
    await api.deleteBinding(b.id);
    await ctx.reload();
    notify('Kısayol silindi');
  };

  return (
    <>
      <PageHeader
        title="Kısayollar"
        description="Bir kısayola bastığınızda seçili içerik o an odaktaki pencereye yazılır."
        actions={
          <Button variant="contained" startIcon={<AddRounded />} onClick={() => setEditing(newBinding())}>
            Yeni kısayol
          </Button>
        }
      />

      {rows.length === 0 ? (
        <Card sx={{ p: 6, textAlign: 'center' }}>
          <KeyboardRounded sx={{ fontSize: 32, color: 'text.secondary', mb: 1 }} />
          <Typography variant="h6">Henüz kısayol yok</Typography>
          <Typography variant="body1" color="text.secondary" sx={{ mt: 0.5, mb: 2.5, maxWidth: 460, mx: 'auto' }}>
            Örneğin Ctrl+Alt+1 ile e-posta şifrenizi, mouse yan tuşuyla kullanıcı adı + şifre + Enter dizisini yazdırabilirsiniz.
          </Typography>
          <Button variant="contained" startIcon={<AddRounded />} onClick={() => setEditing(newBinding())}>
            Kısayol oluştur
          </Button>
        </Card>
      ) : (
        <Card>
          <Table size="small">
            <TableHead>
              <TableRow>
                <TableCell sx={{ width: 64 }}>Açık</TableCell>
                <TableCell>Kısayol</TableCell>
                <TableCell>Ad / kayıt</TableCell>
                <TableCell>Yazılacak</TableCell>
                <TableCell>Nerede</TableCell>
                <TableCell align="right" sx={{ width: 96 }} />
              </TableRow>
            </TableHead>
            <TableBody>
              {rows.map((b) => {
                const conflicts = bindingConflicts(b, ctx.bindings);
                const sys = systemConflict(b.trigger);
                const title = entryTitle(b.entryId);
                return (
                  <TableRow key={b.id} hover sx={{ opacity: b.enabled ? 1 : 0.6, cursor: 'pointer' }} onClick={() => setEditing(b)}>
                    <TableCell onClick={(e) => e.stopPropagation()}>
                      <Switch size="small" checked={b.enabled} onChange={(e) => toggle(b, e.target.checked)} slotProps={{ input: { 'aria-label': 'Kısayolu aç/kapat' } }} />
                    </TableCell>
                    <TableCell>
                      <Box sx={{ display: 'flex', alignItems: 'center', gap: 1 }}>
                        <Keycaps trigger={b.trigger} dense />
                        {(conflicts.length > 0 || sys) && (
                          <Tooltip title={conflicts.length ? `Aynı kısayol: ${conflicts.map((c) => c.name || 'adsız').join(', ')}` : sys!}>
                            <WarningAmberRounded fontSize="small" sx={{ color: conflicts.length ? 'error.main' : 'warning.main' }} />
                          </Tooltip>
                        )}
                      </Box>
                    </TableCell>
                    <TableCell>
                      <Typography variant="body1" sx={{ fontWeight: 600 }} noWrap>
                        {b.name || title || 'Adsız'}
                      </Typography>
                      {title && b.name && (
                        <Typography variant="body2" color="text.secondary" noWrap>
                          {title}
                        </Typography>
                      )}
                      {b.entryId && !title && (
                        <Typography variant="body2" color="error.main">
                          Bağlı kayıt yok
                        </Typography>
                      )}
                    </TableCell>
                    <TableCell>
                      <Typography className="mono" variant="body2" noWrap sx={{ maxWidth: 220 }}>
                        {b.template}
                      </Typography>
                    </TableCell>
                    <TableCell>
                      {b.context.process || b.context.title ? (
                        <Stack direction="row" spacing={0.5} sx={{ flexWrap: 'wrap' }}>
                          {b.context.process && <Chip size="small" variant="outlined" label={b.context.process} />}
                          {b.context.title && <Chip size="small" variant="outlined" label={`“${b.context.title}”`} />}
                        </Stack>
                      ) : (
                        <Typography variant="body2" color="text.secondary">
                          Her yerde
                        </Typography>
                      )}
                    </TableCell>
                    <TableCell align="right" onClick={(e) => e.stopPropagation()} sx={{ whiteSpace: 'nowrap' }}>
                      <Tooltip title={testing?.id === b.id ? `${testing.left} sn…` : 'Test et (3 sn sonra odaktaki alana yazar)'}>
                        <span>
                          <IconButton size="small" aria-label="Test et" disabled={!!testing} onClick={() => test(b)}>
                            {testing?.id === b.id ? (
                              <Typography variant="caption" sx={{ width: 20, fontWeight: 700 }}>
                                {testing.left}
                              </Typography>
                            ) : (
                              <PlayArrowRounded fontSize="small" />
                            )}
                          </IconButton>
                        </span>
                      </Tooltip>
                      <IconButton size="small" aria-label="Diğer işlemler" onClick={(e) => setMenu({ el: e.currentTarget, b })}>
                        <MoreVertRounded fontSize="small" />
                      </IconButton>
                    </TableCell>
                  </TableRow>
                );
              })}
            </TableBody>
          </Table>
        </Card>
      )}

      <Menu anchorEl={menu?.el} open={!!menu} onClose={() => setMenu(null)}>
        <MenuItem
          onClick={() => {
            setEditing(menu!.b);
            setMenu(null);
          }}
        >
          Düzenle
        </MenuItem>
        <MenuItem
          onClick={() => {
            setEditing({ ...menu!.b, id: '', name: `${menu!.b.name} (kopya)`, trigger: null });
            setMenu(null);
          }}
        >
          Çoğalt
        </MenuItem>
        <MenuItem
          sx={{ color: 'error.main' }}
          onClick={() => {
            remove(menu!.b);
            setMenu(null);
          }}
        >
          Sil
        </MenuItem>
      </Menu>

      {editing && <BindingDialog initial={editing} ctx={ctx} onClose={() => setEditing(null)} />}
    </>
  );
}

export function BindingDialog({ initial, ctx, onClose }: { initial: Binding; ctx: VaultCtx; onClose: () => void }) {
  const [b, setB] = useState<Binding>(initial);
  const [windows, setWindows] = useState<WindowInfo[]>([]);
  const [error, setError] = useState('');
  const [tplError, setTplError] = useState('');
  const [busy, setBusy] = useState(false);
  const notify = useNotify();
  const set = (patch: Partial<Binding>) => setB((x) => ({ ...x, ...patch }));

  useEffect(() => {
    api.listWindows().then(setWindows).catch(() => {});
  }, []);

  useEffect(() => {
    const t = setTimeout(() => {
      api
        .validateTemplate(b.template)
        .then(() => setTplError(''))
        .catch((e) => setTplError(errText(e)));
    }, 250);
    return () => clearTimeout(t);
  }, [b.template]);

  const conflicts = b.trigger ? bindingConflicts({ ...b, enabled: true }, ctx.bindings) : [];
  const globalHits = [
    { t: ctx.settings?.quickPickTrigger, name: 'Hızlı seçim' },
    { t: ctx.settings?.pauseTrigger, name: 'Duraklat' },
    { t: ctx.settings?.lockTrigger, name: 'Kilitle' },
  ].filter((g) => g.t && b.trigger && triggerText(g.t) === triggerText(b.trigger));
  const conflictMsgs = [
    ...conflicts.map((c) => `Aynı yerde aynı kısayolu kullanan başka bir kısayol var: ${c.name || 'adsız'}`),
    ...globalHits.map((g) => `Bu kısayol genel “${g.name}” kısayolu olarak kullanılıyor`),
  ];

  const processes = [...new Set(windows.map((w) => w.process).filter(Boolean))].sort();
  const titles = windows.filter((w) => !b.context.process || w.process.toLowerCase() === b.context.process.toLowerCase()).map((w) => w.title);
  const entry = ctx.entries.find((e) => e.id === b.entryId) ?? null;
  const mode = MODES.find((m) => m.value === b.mode)!;

  const insert = (tok: string) => set({ template: b.template + tok });

  const save = async () => {
    setBusy(true);
    setError('');
    try {
      await api.saveBinding(b);
      await ctx.reload();
      notify(initial.id ? 'Kısayol güncellendi' : 'Kısayol eklendi');
      onClose();
    } catch (e) {
      setError(errText(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <Dialog open onClose={onClose} maxWidth="md" fullWidth>
      <DialogTitle sx={{ fontWeight: 700 }}>{initial.id ? 'Kısayolu düzenle' : 'Yeni kısayol'}</DialogTitle>
      <DialogContent>
        <Grid container spacing={3} sx={{ pt: 1 }}>
          <Grid size={{ xs: 12, md: 6 }}>
            <Stack spacing={2.25}>
              <TriggerField label="Kısayol" value={b.trigger} onChange={(trigger) => set({ trigger })} conflicts={conflictMsgs} />
              <Autocomplete
                options={ctx.entries}
                value={entry}
                getOptionLabel={(e) => (e.username ? `${e.title} — ${e.username}` : e.title)}
                isOptionEqualToValue={(a, v) => a.id === v.id}
                onChange={(_, e) => set({ entryId: e?.id ?? '', name: b.name || e?.title || '' })}
                renderInput={(p) => <TextField {...p} label="Kayıt" helperText="Sabit metin kısayolu için boş bırakın." />}
              />
              <TextField label="Ad" value={b.name} onChange={(e) => set({ name: e.target.value })} placeholder="ör. Gmail girişi" />
            </Stack>
          </Grid>
          <Grid size={{ xs: 12, md: 6 }}>
            <Stack spacing={2.25}>
              <TextField
                select
                label="Hazır dizi"
                value={TEMPLATE_PRESETS.some((p) => p.value === b.template) ? b.template : '__custom'}
                onChange={(e) => e.target.value !== '__custom' && set({ template: e.target.value })}
              >
                {TEMPLATE_PRESETS.map((p) => (
                  <MenuItem key={p.value} value={p.value}>
                    {p.label}
                  </MenuItem>
                ))}
                <MenuItem value="__custom">Özel şablon</MenuItem>
              </TextField>
              <Box>
                <TextField
                  label="Yazılacak şablon"
                  value={b.template}
                  onChange={(e) => set({ template: e.target.value })}
                  multiline
                  minRows={2}
                  error={!!tplError}
                  helperText={tplError || 'Düz metin ve {ETİKET} birlikte kullanılabilir. {TAB 2}, {DELAY 500} gibi.'}
                  slotProps={{ htmlInput: { className: 'mono', spellCheck: false } }}
                />
                <Box sx={{ display: 'flex', flexWrap: 'wrap', gap: 0.5, mt: 1 }}>
                  {TOKENS.map((t) => (
                    <Chip key={t} size="small" variant="outlined" label={t} onClick={() => insert(t)} className="mono" />
                  ))}
                </Box>
              </Box>
            </Stack>
          </Grid>

          <Grid size={12}>
            <Typography variant="subtitle2">Nerede çalışsın?</Typography>
            <Typography variant="body2" color="text.secondary" sx={{ mb: 1.5 }}>
              Boş bırakırsanız her uygulamada çalışır. Aynı kısayol farklı uygulamalarda farklı kayıtları yazabilir; en özel kural kazanır.
            </Typography>
            <Grid container spacing={2}>
              <Grid size={{ xs: 12, md: 5 }}>
                <Autocomplete
                  freeSolo
                  options={processes}
                  value={b.context.process}
                  onInputChange={(_, v) => set({ context: { ...b.context, process: v } })}
                  renderInput={(p) => <TextField {...p} label="Uygulama (exe)" placeholder="chrome.exe, *.exe" />}
                />
              </Grid>
              <Grid size={{ xs: 12, md: 7 }}>
                <Autocomplete
                  freeSolo
                  options={titles}
                  value={b.context.title}
                  onInputChange={(_, v) => set({ context: { ...b.context, title: v } })}
                  renderInput={(p) => <TextField {...p} label="Pencere başlığı" placeholder="*GitHub*" helperText="* ve ? joker karakterleri kullanılabilir." />}
                />
              </Grid>
            </Grid>
          </Grid>

          <Grid size={{ xs: 12, md: 6 }}>
            <TextField select label="Yazma yöntemi" value={b.mode} onChange={(e) => set({ mode: e.target.value as OutputMode })} helperText={mode.help}>
              {MODES.map((m) => (
                <MenuItem key={m.value} value={m.value}>
                  {m.label}
                </MenuItem>
              ))}
            </TextField>
          </Grid>
          <Grid size={{ xs: 12, md: 6 }}>
            <TextField
              type="number"
              label="Karakter arası gecikme (ms)"
              value={b.charDelayMs ?? ''}
              placeholder={`Varsayılan (${ctx.settings?.charDelayMs ?? 0})`}
              onChange={(e) => set({ charDelayMs: e.target.value === '' ? null : Math.max(0, Math.min(500, Number(e.target.value))) })}
              helperText="Karakter kaçıran uygulamalarda 10–30 ms deneyin."
              slotProps={{ htmlInput: { min: 0, max: 500 } }}
            />
          </Grid>
          <Grid size={12}>
            <SwitchRow label="Etkin" checked={b.enabled} onChange={(enabled) => set({ enabled })} />
            {error && <Alert severity="error">{error}</Alert>}
          </Grid>
        </Grid>
      </DialogContent>
      <DialogActions sx={{ px: 3, pb: 2.5 }}>
        <Button onClick={onClose}>Vazgeç</Button>
        <Button variant="contained" onClick={save} disabled={busy || !!tplError || !b.trigger}>
          Kaydet
        </Button>
      </DialogActions>
    </Dialog>
  );
}

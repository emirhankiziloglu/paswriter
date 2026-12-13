import { useEffect, useRef, useState, type ReactNode } from 'react';
import {
  Alert,
  Box,
  Button,
  Card,
  CardContent,
  Dialog,
  DialogActions,
  DialogContent,
  DialogContentText,
  DialogTitle,
  Divider,
  Grid,
  MenuItem,
  Stack,
  TextField,
  Typography,
} from '@mui/material';
import { api, errText, type OutputMode, type Settings, type Status, type Trigger } from '../api';
import { useNotify } from '../ui/Notifier';
import { PageHeader, SecretField, Strength, SwitchRow } from '../ui/common';
import TriggerField from '../ui/TriggerField';
import type { VaultCtx } from './Shell';

function Section({ title, description, children }: { title: string; description?: string; children: ReactNode }) {
  return (
    <Card>
      <CardContent>
        <Typography variant="h6">{title}</Typography>
        {description && (
          <Typography variant="body2" color="text.secondary" sx={{ mt: 0.25 }}>
            {description}
          </Typography>
        )}
        <Divider sx={{ my: 2 }} />
        {children}
      </CardContent>
    </Card>
  );
}

type PwDialog = { kind: 'export' } | { kind: 'import'; path: string } | { kind: 'master' } | null;

export default function SettingsScreen({ ctx, status }: { ctx: VaultCtx; status: Status }) {
  const [s, setS] = useState<Settings | null>(ctx.settings);
  const [autostart, setAutostart] = useState(false);
  const [dialog, setDialog] = useState<PwDialog>(null);
  const [quickConfirm, setQuickConfirm] = useState(false);
  const notify = useNotify();

  // Latest settings + a save queue: rapid changes are applied in order and an older save
  // can never land after a newer one.
  const latest = useRef<Settings | null>(ctx.settings);
  const queue = useRef<Promise<void>>(Promise.resolve());
  const pending = useRef(0);

  useEffect(() => {
    // Ignore reloads that arrive while newer local changes are still being saved.
    if (pending.current > 0) return;
    latest.current = ctx.settings;
    setS(ctx.settings);
  }, [ctx.settings]);
  useEffect(() => {
    api.getAutostart().then(setAutostart).catch(() => {});
  }, []);

  if (!s) return null;

  const update = (patch: Partial<Settings>) => {
    const next = { ...(latest.current ?? s), ...patch };
    latest.current = next;
    setS(next);
    pending.current += 1;
    queue.current = queue.current
      .then(() => api.saveSettings(latest.current!))
      .catch((e) => notify(errText(e), 'error'))
      .finally(() => {
        pending.current -= 1;
        if (pending.current === 0) ctx.reload();
      });
  };

  const triggerUpdate = (key: 'quickPickTrigger' | 'pauseTrigger' | 'lockTrigger') => (t: Trigger | null) => update({ [key]: t });

  const importCsv = async () => {
    const path = await api.pickFile('csv');
    if (!path) return;
    try {
      const r = await api.importCsv(path);
      await ctx.reload();
      notify(`${r.added} kayıt eklendi${r.skipped ? `, ${r.skipped} satır atlandı` : ''}. CSV dosyasını şimdi silmeniz önerilir.`, 'success');
    } catch (e) {
      notify(errText(e), 'error');
    }
  };

  const importBackup = async () => {
    const path = await api.pickFile('backup');
    if (path) setDialog({ kind: 'import', path });
  };

  return (
    <>
      <PageHeader title="Ayarlar" />
      <Grid container spacing={3}>
        <Grid size={{ xs: 12, lg: 6 }}>
          <Stack spacing={3}>
            <Section title="Güvenlik">
              <Stack spacing={2}>
                <Grid container spacing={2}>
                  <Grid size={6}>
                    <TextField select label="Otomatik kilit" value={s.autoLockMinutes} onChange={(e) => update({ autoLockMinutes: Number(e.target.value) })}>
                      {[0, 1, 5, 15, 30, 60, 240].map((m) => (
                        <MenuItem key={m} value={m}>
                          {m === 0 ? 'Kapalı' : `${m} dk işlem yapılmazsa`}
                        </MenuItem>
                      ))}
                    </TextField>
                  </Grid>
                  <Grid size={6}>
                    <TextField
                      select
                      label="Panoyu temizle"
                      value={s.clipboardClearSeconds}
                      onChange={(e) => update({ clipboardClearSeconds: Number(e.target.value) })}
                    >
                      {[0, 10, 20, 30, 60, 120].map((m) => (
                        <MenuItem key={m} value={m}>
                          {m === 0 ? 'Temizleme' : `${m} sn sonra`}
                        </MenuItem>
                      ))}
                    </TextField>
                  </Grid>
                </Grid>
                <Box>
                  <SwitchRow label="Windows kilitlenince kilitle" checked={s.lockOnSessionLock} onChange={(v) => update({ lockOnSessionLock: v })} />
                  <SwitchRow label="Uyku moduna geçince kilitle" checked={s.lockOnSleep} onChange={(v) => update({ lockOnSleep: v })} />
                  <SwitchRow
                    label="Ekran görüntüsünden gizle"
                    description="Ekran kaydı ve paylaşımında PassWriter pencereleri siyah görünür."
                    checked={s.excludeFromCapture}
                    onChange={(v) => update({ excludeFromCapture: v })}
                  />
                  <SwitchRow
                    label="Bu Windows hesabıyla hızlı aç"
                    description="Ana şifre sormadan açılır. Bu hesapta çalışan herhangi bir program da kasayı açabilir."
                    checked={status.quickUnlock}
                    onChange={(v) => (v ? setQuickConfirm(true) : api.setQuickUnlock(false).then(() => notify('Hızlı açılış kapatıldı')))}
                  />
                </Box>
                <Box>
                  <Button variant="outlined" onClick={() => setDialog({ kind: 'master' })}>
                    Ana şifreyi değiştir
                  </Button>
                </Box>
              </Stack>
            </Section>

            <Section title="Yazma" description="Kısayolların metni nasıl gönderdiği.">
              <Stack spacing={2}>
                <Grid container spacing={2}>
                  <Grid size={6}>
                    <TextField select label="Varsayılan yöntem" value={s.defaultMode} onChange={(e) => update({ defaultMode: e.target.value as OutputMode })}>
                      <MenuItem value="unicode">Unicode (önerilen)</MenuItem>
                      <MenuItem value="keys">Tuş vuruşu</MenuItem>
                      <MenuItem value="clipboard">Pano + yapıştır</MenuItem>
                    </TextField>
                  </Grid>
                  <Grid size={6}>
                    <TextField
                      type="number"
                      label="Karakter arası gecikme (ms)"
                      value={s.charDelayMs}
                      onChange={(e) => update({ charDelayMs: Math.max(0, Math.min(500, Number(e.target.value))) })}
                    />
                  </Grid>
                </Grid>
                <Box>
                  <SwitchRow
                    label="Hedef pencereyi doğrula"
                    description="Yazarken odak başka pencereye geçerse anında durur. Kapatmanız önerilmez."
                    checked={s.verifyTarget}
                    onChange={(v) => update({ verifyTarget: v })}
                  />
                  <SwitchRow
                    label="Ekran köşesinde bildirim göster"
                    description="Yazma tamamlanınca veya durdurulunca küçük bir bildirim çıkar."
                    checked={s.showOsd}
                    onChange={(v) => update({ showOsd: v })}
                  />
                </Box>
              </Stack>
            </Section>
          </Stack>
        </Grid>

        <Grid size={{ xs: 12, lg: 6 }}>
          <Stack spacing={3}>
            <Section title="Genel kısayollar" description="Kasa açıkken her yerde çalışır.">
              <Stack spacing={2.5}>
                <TriggerField label="Hızlı seçim penceresi" value={s.quickPickTrigger} onChange={triggerUpdate('quickPickTrigger')} />
                <TriggerField label="Kısayolları duraklat / sürdür" value={s.pauseTrigger} onChange={triggerUpdate('pauseTrigger')} />
                <TriggerField label="Kasayı hemen kilitle" value={s.lockTrigger} onChange={triggerUpdate('lockTrigger')} />
              </Stack>
            </Section>

            <Section title="Yedekleme ve içe aktarma">
              <Stack spacing={1.5}>
                <Typography variant="body2" color="text.secondary">
                  Yedekler ayrı bir şifreyle şifrelenir. Chrome, Edge, Firefox, Bitwarden, 1Password ve KeePass CSV dışa aktarımları desteklenir.
                </Typography>
                <Stack direction="row" spacing={1} sx={{ flexWrap: 'wrap', gap: 1 }}>
                  <Button variant="outlined" onClick={() => setDialog({ kind: 'export' })}>
                    Şifreli yedek al
                  </Button>
                  <Button variant="outlined" onClick={importBackup}>
                    Yedekten geri yükle
                  </Button>
                  <Button variant="outlined" onClick={importCsv}>
                    CSV içe aktar
                  </Button>
                </Stack>
              </Stack>
            </Section>

            <Section title="Uygulama">
              <SwitchRow
                label="Windows ile başlat"
                description="Oturum açıldığında tepside kilitli olarak başlar."
                checked={autostart}
                onChange={async (v) => {
                  try {
                    await api.setAutostart(v);
                    setAutostart(v);
                  } catch (e) {
                    notify(errText(e), 'error');
                  }
                }}
              />
              <Box sx={{ display: 'flex', alignItems: 'center', gap: 2, mt: 1.5 }}>
                <TextField
                  select
                  label="Etkinlik geçmişi"
                  value={s.keepActivityDays}
                  onChange={(e) => update({ keepActivityDays: Number(e.target.value) })}
                  sx={{ maxWidth: 220 }}
                >
                  {[1, 7, 30, 90, 365].map((d) => (
                    <MenuItem key={d} value={d}>
                      {d} gün sakla
                    </MenuItem>
                  ))}
                </TextField>
                <Button
                  variant="outlined"
                  onClick={async () => {
                    const ok = await api.checkHooks();
                    notify(ok ? 'Klavye ve mouse dinleyicisi çalışıyor' : 'Dinleyici yanıt vermiyor; yeniden başlatıldı', ok ? 'success' : 'warning');
                  }}
                >
                  Dinleyiciyi sına
                </Button>
              </Box>
              <Typography variant="caption" color="text.secondary" component="p" sx={{ mt: 2 }} className="selectable">
                Kasa dosyası: {status.vaultPath}
              </Typography>
            </Section>
          </Stack>
        </Grid>
      </Grid>

      <Dialog open={quickConfirm} onClose={() => setQuickConfirm(false)} maxWidth="xs">
        <DialogTitle>Hızlı açılış açılsın mı?</DialogTitle>
        <DialogContent>
          <DialogContentText>
            Kasa anahtarı Windows DPAPI ile bu kullanıcı hesabına bağlanır. Ana şifre sormadan açılır, ancak bu hesapta çalışan bir zararlı yazılım da kasayı
            açabilir. Ana şifreniz yine de geçerli kalır.
          </DialogContentText>
        </DialogContent>
        <DialogActions>
          <Button autoFocus onClick={() => setQuickConfirm(false)}>
            Vazgeç
          </Button>
          <Button
            variant="contained"
            onClick={async () => {
              setQuickConfirm(false);
              try {
                await api.setQuickUnlock(true);
                notify('Hızlı açılış etkin');
              } catch (e) {
                notify(errText(e), 'error');
              }
            }}
          >
            Aç
          </Button>
        </DialogActions>
      </Dialog>

      {dialog && <PasswordDialog dialog={dialog} ctx={ctx} onClose={() => setDialog(null)} />}
    </>
  );
}

function PasswordDialog({ dialog, ctx, onClose }: { dialog: NonNullable<PwDialog>; ctx: VaultCtx; onClose: () => void }) {
  const [a, setA] = useState('');
  const [b, setB] = useState('');
  const [c, setC] = useState('');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const notify = useNotify();

  const meta = {
    export: { title: 'Şifreli yedek al', action: 'Yedeği kaydet' },
    import: { title: 'Yedekten geri yükle', action: 'Geri yükle' },
    master: { title: 'Ana şifreyi değiştir', action: 'Değiştir' },
  }[dialog.kind];

  const submit = async () => {
    setError('');
    if (dialog.kind === 'export' && a !== b) return setError('Şifreler eşleşmiyor.');
    if (dialog.kind === 'master' && b !== c) return setError('Yeni şifreler eşleşmiyor.');
    setBusy(true);
    try {
      if (dialog.kind === 'export') {
        const path = await api.exportBackup(a);
        if (path) notify(`Yedek kaydedildi: ${path}`);
      } else if (dialog.kind === 'import') {
        const r = await api.importBackup(dialog.path, a);
        await ctx.reload();
        notify(`${r.added} kayıt eklendi, ${r.updated} güncellendi${r.bindings ? `, ${r.bindings} kısayol (kapalı olarak) eklendi` : ''}`);
      } else {
        await api.changeMaster(a, b);
        notify('Ana şifre değiştirildi');
      }
      onClose();
    } catch (e) {
      setError(errText(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <Dialog open onClose={onClose} maxWidth="xs" fullWidth>
      <DialogTitle>{meta.title}</DialogTitle>
      <DialogContent>
        <Stack spacing={2} sx={{ pt: 1 }}>
          {dialog.kind === 'export' && (
            <>
              <Alert severity="info">Bu şifre olmadan yedek açılamaz. Ana şifrenizden farklı olabilir.</Alert>
              <SecretField label="Yedek şifresi" value={a} onChange={(e) => setA(e.target.value)} autoFocus />
              <Strength value={a} />
              <SecretField label="Yedek şifresi (tekrar)" value={b} onChange={(e) => setB(e.target.value)} />
            </>
          )}
          {dialog.kind === 'import' && (
            <>
              <Typography variant="body2" color="text.secondary" sx={{ wordBreak: 'break-all' }}>
                {dialog.path}
              </Typography>
              <SecretField label="Yedek şifresi" value={a} onChange={(e) => setA(e.target.value)} autoFocus />
            </>
          )}
          {dialog.kind === 'master' && (
            <>
              <SecretField label="Mevcut ana şifre" value={a} onChange={(e) => setA(e.target.value)} autoFocus />
              <SecretField label="Yeni ana şifre" value={b} onChange={(e) => setB(e.target.value)} />
              <Strength value={b} />
              <SecretField label="Yeni ana şifre (tekrar)" value={c} onChange={(e) => setC(e.target.value)} />
            </>
          )}
          {error && <Alert severity="error">{error}</Alert>}
        </Stack>
      </DialogContent>
      <DialogActions sx={{ px: 3, pb: 2.5 }}>
        <Button onClick={onClose}>Vazgeç</Button>
        <Button variant="contained" onClick={submit} disabled={busy || !a}>
          {busy ? 'Çalışıyor…' : meta.action}
        </Button>
      </DialogActions>
    </Dialog>
  );
}
